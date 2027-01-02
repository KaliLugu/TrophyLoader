//! Les parties du joueur : les trouver, les copier dans un .zip, les remettre.
//!
//! Le jeu écrit dans `Documents\My Games\<nom du jeu>\SAVEDATA`. Tout le dossier du jeu
//! sous `My Games` est sauvegardé.
//!
//! Règles tenues à chaque étape, pour ne jamais perdre une partie :
//! - une sauvegarde n'existe sous son nom définitif qu'une fois relue et comparée ;
//! - restaurer prépare d'abord tout le nouveau dossier à côté, et met l'état actuel dans une
//!   sauvegarde : l'échange final n'est qu'un renommage, annulé s'il échoue.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

use crate::i18n::{fill, tx};

/// TT3 sur Steam.
const STEAM_ID: &str = "1924170";
const SAVEDATA: &str = "SAVEDATA";
const MY_GAMES: &str = "My Games";
/// Décrit la sauvegarde, dans le zip. Même fichier que l'outil `tt3-saves` : leurs
/// sauvegardes se lisent dans les deux sens.
const DESCRIPTION: &str = "tt3-saves.json";
const DATE: &str = "%Y-%m-%d %H:%M:%S";
/// Dossiers provisoires d'une restauration, à côté de celui des parties.
const NEW: &str = ".trophy-nouveau";
const OLD: &str = ".trophy-ancien";
/// Les parties pèsent quelques Mo ; au-delà, ce n'est pas le bon dossier ou le bon zip.
const MAX_SIZE: u64 = 1 << 30;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Description {
    nom: String,
    date: String,
    source: String,
    fichiers: usize,
    octets_partie: u64,
    version: String,
}

/// Une sauvegarde du dépôt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    /// Nom du fichier, sans `.zip`.
    pub id: String,
    pub name: String,
    pub date: String,
    pub size: u64,
}

impl Backup {
    pub fn title(&self) -> &str {
        if self.name.is_empty() {
            &self.date
        } else {
            &self.name
        }
    }
}

// --- Trouver les parties

/// Les dossiers de parties de cet ordinateur.
pub fn detect(game: &Path) -> Vec<PathBuf> {
    let documents: Vec<_> = if cfg!(windows) {
        dirs::document_dir().into_iter().map(|folder| (folder, false)).collect()
    } else {
        let home = dirs::home_dir().unwrap_or_default();
        proton_documents(&steam_folders(&home, game))
    };
    find_in(&documents)
}

/// `documents` : les dossiers Documents, et s'ils appartiennent à TT3 seul (préfixe Proton).
fn find_in(documents: &[(PathBuf, bool)]) -> Vec<PathBuf> {
    // Le même dossier peut se présenter par plusieurs liens symboliques.
    let mut found = BTreeSet::new();
    for (folder, only_tt3) in documents {
        for my_games in children(folder).filter(|path| named(path, MY_GAMES)) {
            for path in children(&my_games).filter_map(recover) {
                if has_saves(&path) && (*only_tt3 || is_tt3(&path)) {
                    // Sous Windows, le chemin canonique est illisible (`\\?\C:\…`).
                    found.extend(if cfg!(windows) { Ok(path) } else { path.canonicalize() });
                }
            }
        }
    }
    found.into_iter().collect()
}

/// Une restauration coupée en plein échange a laissé les parties sous leur nom provisoire :
/// on les remet. `None` pour un dossier provisoire qui ne sert plus.
fn recover(path: PathBuf) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    if let Some(original) = name.strip_suffix(OLD) {
        let original = path.with_file_name(original);
        return (!original.exists() && fs::rename(&path, &original).is_ok()).then_some(original);
    }
    (!name.ends_with(NEW)).then_some(path)
}

fn is_tt3(folder: &Path) -> bool {
    let name = folder.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    name.contains("isle of man") || name.contains("tt3") || name.contains("ride on the edge 3")
}

fn has_saves(folder: &Path) -> bool {
    children(folder).any(|path| named(&path, SAVEDATA))
}

fn steam_folders(home: &Path, game: &Path) -> BTreeSet<PathBuf> {
    let mut folders = BTreeSet::new();
    for steam in [
        ".steam/steam",
        ".steam/root",
        ".local/share/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        "snap/steam/common/.local/share/Steam",
    ] {
        let steam = home.join(steam);
        let list = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf"));
        folders.extend(libraries(&list.unwrap_or_default()));
        folders.insert(steam);
    }
    // La bibliothèque où le jeu est installé : `<bibliothèque>/steamapps/common/<jeu>`.
    if let Some(steamapps) = game.ancestors().find(|path| named(path, "steamapps")) {
        folders.extend(steamapps.parent().map(Path::to_owned));
    }
    folders
}

/// Les bibliothèques citées dans `libraryfolders.vdf` : `"path"  "/mnt/jeux"`.
fn libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let value = line.trim().strip_prefix("\"path\"")?.trim();
            Some(value.strip_prefix('"')?.strip_suffix('"')?.replace("\\\\", "\\").into())
        })
        .collect()
}

/// Les dossiers Documents de chaque préfixe Proton. Un jeu ajouté à la main dans Steam a un
/// préfixe au numéro imprévisible : on les regarde tous.
fn proton_documents(steam: &BTreeSet<PathBuf>) -> Vec<(PathBuf, bool)> {
    let mut documents = Vec::new();
    for prefix in steam.iter().flat_map(|steam| children(&steam.join("steamapps/compatdata"))) {
        let only_tt3 = named(&prefix, STEAM_ID);
        for user in children(&prefix.join("pfx/drive_c/users")) {
            // Les vieux préfixes ont « My Documents ».
            documents.push((user.join("Documents"), only_tt3));
            documents.push((user.join("My Documents"), only_tt3));
        }
    }
    documents
}

/// Les sous-dossiers, liens symboliques compris.
fn children(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).filter(|path| path.is_dir())
}

fn named(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|other| other.eq_ignore_ascii_case(name))
}

/// Le dossier à sauvegarder à partir de celui que l'utilisateur a choisi. Restaurer remplace
/// tout son contenu : on refuse ce qui n'est pas clairement un dossier de parties.
pub fn accept(chosen: &Path) -> Option<PathBuf> {
    let folder = if named(chosen, SAVEDATA) { chosen.parent()? } else { chosen };
    let in_my_games = folder.parent().is_some_and(|parent| named(parent, MY_GAMES));
    (folder.is_dir() && (has_saves(folder) || in_my_games)).then(|| folder.to_owned())
}

// --- Sauvegardes

/// Les sauvegardes du dépôt, de la plus récente à la plus ancienne.
pub fn list(store: &Path) -> Vec<Backup> {
    let entries = fs::read_dir(store).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut backups: Vec<Backup> = entries.filter_map(|path| describe(&path)).collect();
    backups.sort_by(|a, b| (&b.date, &b.id).cmp(&(&a.date, &a.id)));
    backups
}

fn describe(path: &Path) -> Option<Backup> {
    let id = path.file_name()?.to_str()?.strip_suffix(".zip")?.to_owned();
    let file = File::open(path).ok()?;
    let info = file.metadata().ok()?;
    let description: Description = ZipArchive::new(BufReader::new(file))
        .ok()
        .and_then(|mut zip| {
            let entry = zip.by_name(DESCRIPTION).ok()?;
            serde_json::from_reader(entry.take(1 << 16)).ok()
        })
        .unwrap_or_default();
    let date = if description.date.is_empty() {
        DateTime::<Local>::from(info.modified().ok()?).format(DATE).to_string()
    } else {
        description.date
    };
    Some(Backup { id, name: description.nom, date, size: info.len() })
}

/// Copie les parties dans un nouveau .zip du dépôt.
pub fn backup(folder: &Path, store: &Path, name: &str) -> Result<Backup, String> {
    let error = |e: io::Error| fill(tx().err_backup, &[("err", &e.to_string())]);
    let files = read_folder(folder).map_err(error)?;
    if files.is_empty() {
        return Err(fill(tx().err_no_saves, &[("path", &folder.display().to_string())]));
    }
    fs::create_dir_all(store).map_err(error)?;

    let now = Local::now();
    let id = free_id(store, &now.format("%Y-%m-%d_%H%M%S").to_string(), name);
    let description = Description {
        nom: name.trim().to_owned(),
        date: now.format(DATE).to_string(),
        source: folder.display().to_string(),
        fichiers: files.len(),
        octets_partie: files.values().map(|content| content.len() as u64).sum(),
        version: "1".to_owned(),
    };
    let path = store.join(format!("{id}.zip"));
    let part = store.join(format!("{id}.zip.part"));
    let written = write_zip(&part, &description, &files)
        // Relue depuis le disque, et comparée aux parties telles qu'elles sont maintenant.
        .and_then(|()| read_zip(&part))
        .and_then(|copy| match read_folder(folder)? == copy {
            true => fs::rename(&part, &path),
            false => Err(io::Error::other(tx().err_saves_changed)),
        });
    if let Err(e) = written {
        let _ = fs::remove_file(&part);
        return Err(error(e));
    }
    describe(&path).ok_or_else(|| error(io::ErrorKind::NotFound.into()))
}

/// `2026-12-27_143000_avant-mod` : lisible, triable, et permis partout.
fn free_id(store: &Path, date: &str, name: &str) -> String {
    let words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    let mut slug = words.join("-");
    slug.truncate(40);
    let slug = slug.trim_end_matches('-');
    let base = if slug.is_empty() { date.to_owned() } else { format!("{date}_{slug}") };
    let names = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}")));
    names
        .into_iter()
        .find(|id| !store.join(format!("{id}.zip")).exists())
        .expect("il y a toujours un nom libre")
}

/// Remet une sauvegarde. Renvoie celle de l'état d'avant, si le dossier n'était pas vide.
pub fn restore(folder: &Path, store: &Path, id: &str) -> Result<Option<Backup>, String> {
    let error = |e: io::Error| fill(tx().err_restore, &[("err", &e.to_string())]);
    // Un lien symbolique doit rester un lien : on échange le vrai dossier.
    let folder = folder.canonicalize().map_err(error)?;
    let path = store.join(format!("{id}.zip"));
    let files = read_zip(&path).map_err(error)?;
    if files.is_empty() {
        return Err(error(io::Error::other(tx().err_backup_empty)));
    }

    let (new, old) = (beside(&folder, NEW), beside(&folder, OLD));
    let _ = fs::remove_dir_all(&new);
    let restored = describe(&path);
    let name = restored.as_ref().map_or(id, Backup::title);
    let label = fill(tx().before_restore, &[("name", name)]);
    if old.exists() {
        // Reste d'une restauration coupée ou mal nettoyée : gardé avant d'être effacé.
        if !read_folder(&old).map_err(error)?.is_empty() {
            backup(&old, store, &label)?;
        }
        fs::remove_dir_all(&old).map_err(error)?;
    }
    let prepared = write_folder(&new, &files).and_then(|()| match read_folder(&new)? == files {
        true => Ok(()),
        false => Err(io::Error::other(tx().err_written)),
    });
    let result = prepared.map_err(error).and_then(|()| {
        let before = match read_folder(&folder).map_err(error)?.is_empty() {
            true => None,
            false => Some(backup(&folder, store, &label)?),
        };
        swap(&folder, &new, &old).map_err(error)?;
        Ok(before)
    });
    let _ = fs::remove_dir_all(&new);
    result
}

fn swap(folder: &Path, new: &Path, old: &Path) -> io::Result<()> {
    fs::rename(folder, old)?;
    if let Err(e) = fs::rename(new, folder) {
        fs::rename(old, folder)?;
        return Err(e);
    }
    // L'état d'avant est aussi dans une sauvegarde.
    let _ = fs::remove_dir_all(old);
    Ok(())
}

fn beside(folder: &Path, suffix: &str) -> PathBuf {
    let mut name = folder.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    folder.with_file_name(name)
}

pub fn delete(store: &Path, id: &str) -> Result<(), String> {
    fs::remove_file(store.join(format!("{id}.zip")))
        .map_err(|e| fill(tx().err_delete_backup, &[("err", &e.to_string())]))
}

// --- Fichiers

/// Contenu de chaque fichier, par chemin avec des `/`.
type Files = BTreeMap<String, Vec<u8>>;

fn read_folder(root: &Path) -> io::Result<Files> {
    fn walk(folder: &Path, prefix: &str, files: &mut Files, total: &mut u64) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let refused = || io::Error::other(entry.path().display().to_string());
            let name = entry.file_name().into_string().map_err(|_| refused())?;
            let path = format!("{prefix}{name}");
            // Suit les liens vers des fichiers, pas vers des dossiers : ils peuvent boucler.
            let info = fs::metadata(entry.path())?;
            if info.is_file() {
                *total += info.len();
                if *total > MAX_SIZE {
                    return Err(io::Error::other(tx().err_saves_too_big));
                }
                files.insert(path, fs::read(entry.path())?);
            } else if entry.file_type()?.is_dir() {
                walk(&entry.path(), &format!("{path}/"), files, total)?;
            } else {
                return Err(refused());
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    walk(root, "", &mut files, &mut 0)?;
    Ok(files)
}

fn write_folder(root: &Path, files: &Files) -> io::Result<()> {
    fs::create_dir_all(root)?;
    for (name, content) in files {
        let path = root.join(name);
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        let mut file = File::create(path)?;
        file.write_all(content)?;
        file.sync_all()?;
    }
    Ok(())
}

fn write_zip(path: &Path, description: &Description, files: &Files) -> io::Result<()> {
    let mut zip = ZipWriter::new(File::create(path)?);
    let options = SimpleFileOptions::default();
    zip.start_file(DESCRIPTION, options)?;
    zip.write_all(&serde_json::to_vec_pretty(description)?)?;
    for (name, content) in files {
        zip.start_file(name.as_str(), options)?;
        zip.write_all(content)?;
    }
    zip.finish()?.sync_all()
}

/// Lit tout le zip, CRC compris, et refuse ce qui sortirait du dossier.
fn read_zip(path: &Path) -> io::Result<Files> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(path)?))?;
    let (mut files, mut total) = (Files::new(), 0);
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        let name = entry.name().replace('\\', "/");
        if entry.is_dir() || name == DESCRIPTION {
            continue;
        }
        let safe = |part: &str| !matches!(part, "" | "." | "..") && !part.contains(':');
        if !name.split('/').all(safe) {
            return Err(io::Error::other(fill(tx().err_path, &[("path", &name)])));
        }
        let mut content = Vec::new();
        entry.take(MAX_SIZE - total + 1).read_to_end(&mut content)?;
        total += content.len() as u64;
        if total > MAX_SIZE {
            return Err(io::Error::other(tx().err_saves_too_big));
        }
        files.insert(name, content);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un faux ordinateur dans un dossier temporaire, supprimé à la fin.
    struct Fake(PathBuf);

    impl Fake {
        fn new(test: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("trophy-saves-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root.canonicalize().unwrap())
        }

        fn write(&self, path: &str, content: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        /// Un dossier de parties avec deux fichiers, et un dépôt vide.
        fn with_saves(test: &str) -> (Self, PathBuf, PathBuf) {
            let fake = Self::new(test);
            fake.write("My Games/TT Isle of Man 3/SAVEDATA/SAVE0", "partie 1");
            fake.write("My Games/TT Isle of Man 3/reglages.ini", "volume=3");
            let (folder, store) = (fake.0.join("My Games/TT Isle of Man 3"), fake.0.join("depot"));
            (fake, folder, store)
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn restoring_gives_back_the_saves_and_keeps_the_replaced_ones() {
        let (_fake, folder, store) = Fake::with_saves("retour");
        let before = read_folder(&folder).unwrap();
        let first = backup(&folder, &store, " Avant le mod ! ").unwrap();
        assert_eq!(first.name, "Avant le mod !");
        assert!(first.id.ends_with("_avant-le-mod"), "{}", first.id);

        fs::write(folder.join("SAVEDATA/SAVE0"), "partie 2").unwrap();
        fs::write(folder.join("SAVEDATA/SAVE1"), "nouvelle").unwrap();
        let changed = read_folder(&folder).unwrap();

        let replaced = restore(&folder, &store, &first.id).unwrap().unwrap();
        assert_eq!(read_folder(&folder).unwrap(), before);
        assert_eq!(list(&store).len(), 2);

        restore(&folder, &store, &replaced.id).unwrap();
        assert_eq!(read_folder(&folder).unwrap(), changed);
        // Rien ne traîne à côté du dossier.
        assert_eq!(fs::read_dir(folder.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_backup_changes_nothing() {
        let (_fake, folder, store) = Fake::with_saves("abime");
        let good = backup(&folder, &store, "").unwrap();
        let path = store.join(format!("{}.zip", good.id));
        let mut bytes = fs::read(&path).unwrap();
        let content = bytes.windows(8).position(|w| w == b"SAVEDATA").unwrap();
        bytes[content + 16] ^= 0xff;
        fs::write(&path, &bytes).unwrap();
        fs::write(store.join("coupee.zip"), &bytes[..bytes.len() / 2]).unwrap();

        let before = read_folder(&folder).unwrap();
        for id in [good.id.as_str(), "coupee", "absente"] {
            assert!(restore(&folder, &store, id).is_err(), "{id}");
            assert_eq!(read_folder(&folder).unwrap(), before, "{id}");
        }
        assert_eq!(fs::read_dir(folder.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_backup_cannot_write_outside_the_folder() {
        let (_fake, folder, store) = Fake::with_saves("evasion");
        fs::create_dir_all(&store).unwrap();
        for (i, name) in
            ["../dehors", "/dehors", "a/../../b", "C:/x", "a\\..\\b"].iter().enumerate()
        {
            let files = Files::from([((*name).to_owned(), b"x".to_vec())]);
            let path = store.join(format!("{i}.zip"));
            write_zip(&path, &Description::default(), &files).unwrap();
            assert!(restore(&folder, &store, &i.to_string()).is_err(), "{name}");
        }
        assert_eq!(read_folder(&folder).unwrap().len(), 2);
    }

    /// Coupé entre les deux renommages : le dossier n'existe plus, les parties sont à côté.
    #[test]
    fn an_interrupted_swap_is_repaired() {
        let (fake, folder, store) = Fake::with_saves("coupure");
        let before = read_folder(&folder).unwrap();
        let good = backup(&folder, &store, "").unwrap();
        let old = beside(&folder, OLD);
        let documents = [(fake.0.clone(), false)];

        fs::rename(&folder, &old).unwrap();
        assert_eq!(find_in(&documents), [folder.clone()]);
        assert_eq!(read_folder(&folder).unwrap(), before);

        // Le jeu a recréé son dossier entre-temps : les deux sont gardés.
        fs::rename(&folder, &old).unwrap();
        fs::create_dir_all(folder.join("SAVEDATA")).unwrap();
        fs::write(folder.join("SAVEDATA/SAVE0"), "recréée").unwrap();
        assert_eq!(find_in(&documents), [folder.clone()]);
        restore(&folder, &store, &good.id).unwrap();
        assert_eq!(read_folder(&folder).unwrap(), before);
        assert!(!old.exists());
        let kept: Vec<_> = list(&store)
            .iter()
            .map(|b| read_zip(&store.join(format!("{}.zip", b.id))).unwrap())
            .collect();
        assert_eq!(kept.iter().filter(|files| **files == before).count(), 2);
        assert!(kept.iter().any(|files| files["SAVEDATA/SAVE0"] == "recréée".as_bytes()));
    }

    #[test]
    fn an_empty_folder_has_nothing_to_back_up_but_can_be_restored() {
        let (_fake, folder, store) = Fake::with_saves("vide");
        let before = read_folder(&folder).unwrap();
        let good = backup(&folder, &store, "").unwrap();
        fs::remove_dir_all(&folder).unwrap();
        fs::create_dir_all(&folder).unwrap();
        assert!(backup(&folder, &store, "").is_err());
        assert_eq!(accept(&folder), Some(folder.clone()));
        assert_eq!(restore(&folder, &store, &good.id), Ok(None));
        assert_eq!(read_folder(&folder).unwrap(), before);
    }

    #[test]
    fn two_backups_in_the_same_second_are_both_kept() {
        let (_fake, folder, store) = Fake::with_saves("seconde");
        for _ in 0..3 {
            backup(&folder, &store, "x").unwrap();
        }
        assert_eq!(list(&store).len(), 3);
    }

    #[test]
    fn only_real_save_folders_are_accepted() {
        let (fake, folder, _) = Fake::with_saves("choix");
        assert_eq!(accept(&folder.join("SAVEDATA")), Some(folder.clone()));
        assert_eq!(accept(&folder), Some(folder));
        fake.write("Documents/lettre.txt", "important");
        assert_eq!(accept(&fake.0.join("Documents")), None);
        assert_eq!(accept(&fake.0.join("absent")), None);
    }

    #[test]
    fn finds_saves_in_every_steam_library() {
        let fake = Fake::new("steam");
        let library = fake.0.join("jeux");
        // Steam double les `\` des chemins Windows.
        let path = library.display().to_string().replace('\\', "\\\\");
        let vdf = format!("\"0\"\n{{\n\t\t\"path\"\t\t\"{path}\"\n}}");
        fake.write("home/.local/share/Steam/steamapps/libraryfolders.vdf", &vdf);
        let users = |steam: &str, prefix: &str, rest: &str| {
            fake.write(
                &format!("{steam}/steamapps/compatdata/{prefix}/pfx/drive_c/users/{rest}"),
                "",
            );
        };
        users("jeux", "1924170", "steamuser/Documents/My Games/TT3/SAVEDATA/SAVE0");
        // Un jeu ajouté à la main dans Steam, et un autre jeu qui range aussi ses parties là.
        users("jeux", "3141592653", "steamuser/Documents/My Games/TT Isle Of Man/SAVEDATA/S");
        users("jeux", "42", "steamuser/Documents/My Games/Autre jeu/SAVEDATA/S");
        // La bibliothèque du jeu, inconnue de Steam.
        users("autre", "1924170", "steamuser/My Documents/my games/TT3/savedata/SAVE0");

        let game = fake.0.join("autre/steamapps/common/TT3");
        let found = find_in(&proton_documents(&steam_folders(&fake.0.join("home"), &game)));
        let found: Vec<String> = found
            .iter()
            .map(|path| path.strip_prefix(&fake.0).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        let end = |path: &str, end: &str| path.ends_with(end);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(end(&found[0], "users/steamuser/My Documents/my games/TT3"));
        assert!(end(&found[1], "1924170/pfx/drive_c/users/steamuser/Documents/My Games/TT3"));
        assert!(end(&found[2], "Documents/My Games/TT Isle Of Man"));
    }
}
