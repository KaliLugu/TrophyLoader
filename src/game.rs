//! Le dossier du jeu, et tout ce que Trophy Loader y écrit.
//!
//! Le jeu peut déjà porter des modifications faites à la main. Pour chaque
//! fichier touché, le journal (`trophy-loader/etat.json`, dans le dossier du jeu)
//! note donc l'état d'avant, et l'original est mis de côté dans
//! `trophy-loader/originaux`. Retirer les mods redonne exactement cet état.
//!
//! Règles tenues à chaque étape, pour survivre à une coupure :
//! - le journal est écrit avant de toucher aux fichiers qu'il décrit ;
//! - un original est sauvegardé avant d'être remplacé ;
//! - une entrée de PKG n'est jamais masquée sans fichier sur le disque : le jeu
//!   plante quand il ne trouve ni l'un ni l'autre.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    archive::GamePath,
    i18n::{fill, tx},
    pkg::Pkgs,
};

const FOLDER: &str = "trophy-loader";

/// Signature d'un jeu sans aucun de nos mods.
pub const NO_MODS: &str = "[]";

/// Taille et CRC32 : de quoi reconnaître un fichier.
pub type Stamp = (u64, u32);

#[derive(Serialize, Deserialize)]
pub struct Journal {
    /// Les mods appliqués ; vide tant qu'une application n'est pas allée au bout.
    pub signature: String,
    files: BTreeMap<String, Record>,
    /// Dossiers créés par nous.
    folders: BTreeSet<String>,
}

impl Default for Journal {
    fn default() -> Self {
        Self { signature: NO_MODS.to_owned(), files: BTreeMap::new(), folders: BTreeSet::new() }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    /// Chemin réel depuis le dossier du jeu, avec la casse du disque.
    path: String,
    /// Avant nous, l'entrée du PKG était déjà masquée.
    hidden: bool,
    /// Avant nous, il y avait déjà un fichier sur le disque.
    loose: bool,
    /// Ce que nous avons écrit, ou étions sur le point d'écrire, à cet endroit.
    ours: Vec<Stamp>,
}

impl Journal {
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = root.join(FOLDER).join("etat.json");
        let unreadable = |e: String| fill(tx().err_journal, &[("err", &e)]);
        match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| unreadable(e.to_string())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(unreadable(e.to_string())),
        }
    }
}

pub struct Game {
    root: PathBuf,
    pkgs: Pkgs,
    journal: Journal,
}

pub fn is_game(root: &Path) -> bool {
    !root.as_os_str().is_empty() && find(root, "TT3.exe").is_some()
}

impl Game {
    pub fn open(root: &Path) -> Result<Self, String> {
        let no_game = || fill(tx().err_no_game, &[("path", &root.display().to_string())]);
        if !is_game(root) {
            return Err(no_game());
        }
        let folder = root.join(real_path(root, ["WIN32", "PKG"]));
        let pkgs = Pkgs::open(&folder)?;
        if pkgs.is_empty() {
            return Err(no_game());
        }
        Ok(Self { root: root.to_owned(), pkgs, journal: Journal::load(root)? })
    }

    /// Le contenu d'avant tout mod.
    pub fn origin(&self, path: &GamePath) -> Result<Option<Vec<u8>>, String> {
        match self.pkgs.read(&path.key).map_err(|e| e.to_string())? {
            Some(bytes) => Ok(Some(bytes)),
            None => self.without_us(path),
        }
    }

    /// Le contenu que le jeu verrait sans nos mods, modifications à la main comprises.
    pub fn without_us(&self, path: &GamePath) -> Result<Option<Vec<u8>>, String> {
        let error = |e: io::Error| format!("{} : {e}", path.key);
        let (hidden, loose) = match self.journal.files.get(&path.key) {
            Some(record) => {
                let backup = self.backup(&path.key);
                let disk = self.root.join(&record.path);
                let ours = stamp(&disk).map_err(error)?.is_none_or(|s| record.ours.contains(&s));
                if !ours {
                    (self.pkgs.hidden(&path.key) == Some(true), Some(disk))
                } else if backup.exists() {
                    (record.hidden, Some(backup))
                } else {
                    (record.hidden, record.loose.then_some(disk))
                }
            }
            None => {
                let disk = self.root.join(real_path(&self.root, game_parts(path)));
                (self.pkgs.hidden(&path.key) == Some(true), disk.is_file().then_some(disk))
            }
        };
        let in_pkg = self.pkgs.hidden(&path.key).is_some();
        match loose {
            Some(file) if hidden || !in_pkg => match fs::read(file) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(error(e)),
            },
            _ => self.pkgs.read(&path.key).map_err(error),
        }
    }

    /// Met le jeu dans l'état voulu : exactement ces fichiers, et rien d'autre de nous.
    /// `write` écrit le contenu d'un fichier. En cas d'échec, tous nos mods sont retirés.
    pub fn apply(
        &mut self,
        files: &[(GamePath, Stamp)],
        signature: &str,
        mut write: impl FnMut(usize, &mut dyn Write) -> io::Result<()>,
    ) -> Result<(), String> {
        let result = self.try_apply(files, signature, &mut write);
        result.map_err(|error| match self.remove_all() {
            Ok(()) => fill(tx().err_undone, &[("err", &error.to_string())]),
            Err(e) => {
                fill(tx().err_not_undone, &[("err", &error.to_string()), ("undo", &e.to_string())])
            }
        })
    }

    fn try_apply(
        &mut self,
        files: &[(GamePath, Stamp)],
        signature: &str,
        write: &mut dyn FnMut(usize, &mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        let wanted: BTreeSet<&str> = files.iter().map(|(path, _)| path.key.as_str()).collect();
        let dropped: Vec<String> = self
            .journal
            .files
            .keys()
            .filter(|key| !wanted.contains(key.as_str()))
            .cloned()
            .collect();
        self.journal.signature.clear();
        self.save()?;
        self.remove(dropped)?;

        for (path, stamp) in files {
            self.announce(path, *stamp).map_err(|e| located(e, &path.key))?;
        }
        self.save()?;
        for (i, (path, stamp)) in files.iter().enumerate() {
            self.install(&path.key, *stamp, &mut |out| write(i, out))
                .map_err(|e| located(e, &path.key))?;
        }
        for (path, stamp) in files {
            if let Some(record) = self.journal.files.get_mut(&path.key) {
                record.ours = vec![*stamp];
            }
        }
        self.remove_empty_folders();
        self.journal.signature = signature.to_owned();
        self.save()
    }

    fn remove_all(&mut self) -> io::Result<()> {
        self.remove(self.journal.files.keys().cloned().collect())?;
        self.remove_empty_folders();
        self.journal.signature = NO_MODS.to_owned();
        self.save()
    }

    /// Note dans le journal l'état d'avant, sans rien toucher d'autre que des dossiers.
    fn announce(&mut self, path: &GamePath, new: Stamp) -> io::Result<()> {
        if let Some(record) = self.journal.files.get_mut(&path.key) {
            let now = stamp(&self.root.join(&record.path))?;
            if now.is_none_or(|now| record.ours.contains(&now)) {
                record.ours.push(new);
                return Ok(());
            }
            // Remplacé depuis par quelqu'un d'autre (Steam, un script) : c'est le nouvel
            // état d'avant.
            self.set_backup_aside(&path.key)?;
        }
        let relative = real_path(&self.root, game_parts(path));
        self.create_folders(&relative)?;
        let loose = self.root.join(&relative).is_file();
        // Masquée sans fichier sur le disque : le jeu planterait, on ne rendra pas ça.
        let hidden = loose && self.pkgs.hidden(&path.key) == Some(true);
        let record = Record { path: relative, hidden, loose, ours: vec![new] };
        self.journal.files.insert(path.key.clone(), record);
        Ok(())
    }

    fn install(
        &mut self,
        key: &str,
        new: Stamp,
        write: &mut dyn FnMut(&mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        let record = &self.journal.files[key];
        let (disk, backup) = (self.root.join(&record.path), self.backup(key));
        if record.loose && !backup.exists() {
            create_parent(&backup)?;
            replace(&backup, |out| io::copy(&mut File::open(&disk)?, out).map(drop))?;
        }
        if stamp(&disk)? != Some(new) {
            create_parent(&disk)?;
            replace(&disk, write)?;
            if stamp(&disk)? != Some(new) {
                return Err(io::Error::other(tx().err_written));
            }
        }
        self.pkgs.set_hidden(key, true)
    }

    fn remove(&mut self, keys: Vec<String>) -> io::Result<()> {
        // Un fichier qui résiste n'empêche pas de rendre les autres.
        let mut result = Ok(());
        for key in keys {
            match self.restore(&key) {
                Ok(()) => drop(self.journal.files.remove(&key)),
                Err(e) => result = Err(located(e, &key)),
            }
        }
        self.save()?;
        result
    }

    /// Rend un fichier à son état d'avant. Peut être rejoué sans risque.
    fn restore(&mut self, key: &str) -> io::Result<()> {
        let record = self.journal.files[key].clone();
        let (disk, backup) = (self.root.join(&record.path), self.backup(key));
        let _ = fs::remove_file(temporary(&disk));

        let now = stamp(&disk)?;
        if now.is_some_and(|now| !record.ours.contains(&now)) {
            // Pas notre fichier : jamais remplacé, ou remplacé depuis par quelqu'un d'autre.
            if backup.exists() && stamp(&backup)? == now {
                fs::remove_file(&backup)?;
            } else {
                self.set_backup_aside(key)?;
            }
        } else {
            if !record.hidden {
                self.pkgs.set_hidden(key, false)?;
            }
            if backup.exists() {
                create_parent(&disk)?;
                if fs::rename(&backup, &disk).is_err() {
                    replace(&disk, |out| io::copy(&mut File::open(&backup)?, out).map(drop))?;
                    fs::remove_file(&backup)?;
                }
            } else if !record.loose && now.is_some() {
                fs::remove_file(&disk)?;
            }
        }
        if !disk.exists() {
            self.pkgs.set_hidden(key, false)?;
        }
        Ok(())
    }

    fn backup(&self, key: &str) -> PathBuf {
        self.root.join(FOLDER).join("originaux").join(key)
    }

    /// Garde une sauvegarde devenue inutile plutôt que de la perdre.
    fn set_backup_aside(&self, key: &str) -> io::Result<()> {
        let backup = self.backup(key);
        if !backup.exists() {
            return Ok(());
        }
        let free = (1..).map(|n| self.backup(&format!("{key}.ancien{n}"))).find(|p| !p.exists());
        fs::rename(backup, free.expect("il y a toujours un nom libre"))
    }

    fn create_folders(&mut self, file: &str) -> io::Result<()> {
        for (end, _) in file.match_indices('/') {
            let folder = &file[..end];
            if !self.root.join(folder).exists() {
                fs::create_dir(self.root.join(folder))?;
                self.journal.folders.insert(folder.to_owned());
            }
        }
        Ok(())
    }

    fn remove_empty_folders(&mut self) {
        let root = &self.root;
        // Les plus profonds d'abord ; un dossier non vide refuse d'être supprimé.
        for folder in std::mem::take(&mut self.journal.folders).into_iter().rev() {
            if fs::remove_dir(root.join(&folder)).is_err() && root.join(&folder).exists() {
                self.journal.folders.insert(folder);
            }
        }
    }

    fn save(&self) -> io::Result<()> {
        let folder = self.root.join(FOLDER);
        let path = folder.join("etat.json");
        if self.journal.files.is_empty() && self.journal.signature == NO_MODS {
            // Plus rien de nous : on ne laisse pas de trace, sauf des sauvegardes gardées.
            if path.exists() {
                fs::remove_file(path)?;
            }
            remove_empty_tree(&folder);
            return Ok(());
        }
        fs::create_dir_all(&folder)?;
        let json = serde_json::to_vec(&self.journal)?;
        replace(&path, |out| out.write_all(&json))
    }
}

fn located(error: io::Error, key: &str) -> io::Error {
    io::Error::new(error.kind(), format!("{key} : {error}"))
}

/// Les dossiers du jeu : `RACINE/x` est `x`.
fn game_parts(path: &GamePath) -> impl Iterator<Item = &str> {
    let skip = usize::from(path.key.starts_with("RACINE/"));
    path.parts.iter().skip(skip).map(String::as_str)
}

/// Nom sur le disque de cet élément, quelle que soit sa casse.
fn find(folder: &Path, name: &str) -> Option<String> {
    let names: Vec<String> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    let same = |other: &&String| other.to_uppercase() == name.to_uppercase();
    names.iter().find(|other| *other == name).or_else(|| names.iter().find(same)).cloned()
}

/// Chemin depuis `root` qui reprend les dossiers existants, quelle que soit leur casse :
/// le jeu a un dossier `Common`, les mods écrivent `COMMON`.
fn real_path<'a>(root: &Path, parts: impl IntoIterator<Item = &'a str>) -> String {
    let mut path = String::new();
    for part in parts {
        let name = find(&root.join(&path), part).unwrap_or_else(|| part.to_owned());
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(&name);
    }
    path
}

fn create_parent(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)
}

fn temporary(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".trophy-tmp");
    name.into()
}

/// Écrit à côté puis renomme : le fichier est l'ancien ou le nouveau, jamais un bout.
fn replace(path: &Path, write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    let temporary = temporary(path);
    let result = File::create(&temporary)
        .and_then(|mut file| write(&mut file).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// `None` si le fichier n'existe pas.
fn stamp(path: &Path) -> io::Result<Option<Stamp>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let (mut size, mut crc) = (0, crc32fast::Hasher::new());
    let mut buffer = vec![0; 256 << 10];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(Some((size, crc.finalize())));
        }
        crc.update(&buffer[..n]);
        size += n as u64;
    }
}

fn remove_empty_tree(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            remove_empty_tree(&entry.path());
        }
    }
    let _ = fs::remove_dir(folder);
}

/// Écrire dans les PKG pendant que le jeu les lit finirait mal.
pub fn is_running(root: &Path) -> bool {
    if cfg!(target_os = "linux") {
        // Sous Proton, le processus porte le nom de l'exécutable Windows.
        let processes = fs::read_dir("/proc").into_iter().flatten().flatten();
        return processes
            .filter_map(|process| fs::read_to_string(process.path().join("comm")).ok())
            .any(|name| name.trim().eq_ignore_ascii_case("TT3.exe"));
    }
    if cfg!(windows) {
        // Windows refuse d'ouvrir en écriture un programme en cours d'exécution (erreur 32).
        let exe = fs::OpenOptions::new().append(true).open(root.join("TT3.exe"));
        return exe.is_err_and(|e| e.raw_os_error() == Some(32));
    }
    false
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::pkg;

    /// Un faux jeu dans un dossier temporaire, supprimé à la fin.
    pub struct Fake(pub PathBuf);

    impl Fake {
        pub fn new(test: &str, pkg: &[(&str, &[u8])]) -> Self {
            let root = std::env::temp_dir().join(format!("trophy-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("WIN32/PKG/CHUNK_0")).unwrap();
            fs::create_dir_all(root.join("Common/Settings")).unwrap();
            fs::write(root.join("TT3.exe"), "").unwrap();
            fs::write(root.join("WIN32/PKG/CHUNK_0/A.PKG"), pkg::build(pkg)).unwrap();
            Self(root)
        }

        /// Tous les fichiers du jeu, avec leur contenu.
        pub fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
            fn walk(folder: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
                for path in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
                    if path.is_dir() {
                        out.insert(path.clone(), Vec::new());
                        walk(&path, out);
                    } else {
                        out.insert(path.clone(), fs::read(&path).unwrap());
                    }
                }
            }
            let mut out = BTreeMap::new();
            walk(&self.0, &mut out);
            out
        }

        fn apply(&self, files: &[(&str, &[u8])]) -> Result<(), String> {
            let list: Vec<_> = files
                .iter()
                .map(|(path, content)| {
                    let stamp = (content.len() as u64, crc32fast::hash(content));
                    (GamePath::parse(path, 2).unwrap(), stamp)
                })
                .collect();
            let signature = if files.is_empty() { NO_MODS } else { "mods" };
            Game::open(&self.0)?.apply(&list, signature, |i, out| out.write_all(files[i].1))
        }

        pub fn hidden(&self, key: &str) -> bool {
            Game::open(&self.0).unwrap().pkgs.hidden(key).unwrap()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const PKG: [(&str, &[u8]); 3] =
        [("COMMON/A.LUA", b"a"), ("WIN32/LEVELS/B.PLM", b"bb"), ("WIN32/C.PLM", b"ccc")];

    #[test]
    fn removing_mods_gives_back_the_exact_previous_game() {
        let game = Fake::new("retour", &PKG);
        // Un mod posé à la main avant nous, et un fichier qui n'existe que sur le disque.
        fs::write(game.0.join("Common/a.lua"), "main").unwrap();
        fs::write(game.0.join("Common/Settings/X.DAT"), "reglages").unwrap();
        Game::open(&game.0).unwrap().pkgs.set_hidden("COMMON/A.LUA", true).unwrap();
        let before = game.snapshot();

        game.apply(&[
            ("COMMON/A.LUA", b"nous"),
            ("COMMON/SETTINGS/X.DAT", b"nous"),
            ("WIN32/LEVELS/B.PLM", b"nous"),
            ("WIN32/NOUVEAU/D.PLM", b"nous"),
            ("RACINE/m.ini", b"nous"),
        ])
        .unwrap();
        for path in ["Common/a.lua", "Common/Settings/X.DAT", "WIN32/LEVELS/B.PLM", "m.ini"] {
            assert_eq!(fs::read(game.0.join(path)).unwrap(), b"nous", "{path}");
        }
        assert!(game.hidden("WIN32/LEVELS/B.PLM") && !game.hidden("WIN32/C.PLM"));
        assert!(!game.0.join("COMMON").exists() || cfg!(not(target_os = "linux")));

        // Mise à jour, avec un fichier en moins.
        game.apply(&[("COMMON/A.LUA", b"nous 2"), ("WIN32/C.PLM", b"nous 2")]).unwrap();
        assert!(!game.hidden("WIN32/LEVELS/B.PLM") && game.hidden("WIN32/C.PLM"));
        let open = Game::open(&game.0).unwrap();
        let a = GamePath::parse("COMMON/A.LUA", 2).unwrap();
        assert_eq!(open.without_us(&a).unwrap().unwrap(), b"main");
        assert_eq!(open.origin(&a).unwrap().unwrap(), b"a");

        game.apply(&[]).unwrap();
        assert_eq!(game.snapshot(), before);
    }

    #[test]
    fn a_failure_puts_the_game_back() {
        let game = Fake::new("echec", &PKG);
        fs::write(game.0.join("Common/A.LUA"), "inutilisé").unwrap();
        let before = game.snapshot();
        let file = |path| (GamePath::parse(path, 2).unwrap(), (4, crc32fast::hash(b"nous")));
        let files = [file("COMMON/A.LUA"), file("WIN32/C.PLM")];
        let result = Game::open(&game.0).unwrap().apply(&files, "mods", |i, out| match i {
            0 => out.write_all(b"nous"),
            _ => out.write_all(b"tronq").and(Err(io::Error::other("disque plein"))),
        });
        assert!(result.unwrap_err().contains("disque plein"));
        assert_eq!(game.snapshot(), before);
    }

    /// Coupe l'application à chaque étape possible, comme une panne de courant, puis
    /// vérifie que le jeu reste lançable et que le retrait rend l'état d'avant.
    #[test]
    fn survives_being_cut_anywhere() {
        let key = "COMMON/A.LUA";
        for (hidden, loose) in [(false, false), (false, true), (true, true)] {
            for step in 0..4 {
                let game = Fake::new(&format!("coupure-{hidden}-{loose}-{step}"), &PKG);
                let disk = game.0.join("Common/A.LUA");
                if loose {
                    fs::write(&disk, "main").unwrap();
                }
                let mut open = Game::open(&game.0).unwrap();
                open.pkgs.set_hidden(key, hidden).unwrap();
                let before = game.snapshot();

                let path = GamePath::parse(key, 2).unwrap();
                open.journal.signature.clear();
                open.announce(&path, (4, crc32fast::hash(b"nous"))).unwrap();
                open.save().unwrap();
                if step > 0 && loose {
                    create_parent(&open.backup(key)).unwrap();
                    fs::copy(&disk, open.backup(key)).unwrap();
                }
                if step > 1 {
                    fs::write(&disk, "nous").unwrap();
                }
                if step > 2 {
                    open.pkgs.set_hidden(key, true).unwrap();
                }
                drop(open);
                assert!(!game.hidden(key) || disk.exists());
                game.apply(&[]).unwrap();
                assert_eq!(game.snapshot(), before, "{hidden} {loose} {step}");
            }
        }
    }

    #[test]
    fn files_changed_by_others_are_kept() {
        let game = Fake::new("autrui", &PKG);
        game.apply(&[("WIN32/C.PLM", b"nous")]).unwrap();
        fs::write(game.0.join("WIN32/C.PLM"), "quelqu'un").unwrap();
        game.apply(&[]).unwrap();
        assert_eq!(fs::read(game.0.join("WIN32/C.PLM")).unwrap(), b"quelqu'un");
        assert!(game.hidden("WIN32/C.PLM"));

        // Et s'ils changent entre deux applications, ils deviennent l'état à rendre.
        game.apply(&[("WIN32/C.PLM", b"nous")]).unwrap();
        fs::write(game.0.join("WIN32/C.PLM"), "encore").unwrap();
        game.apply(&[("WIN32/C.PLM", b"nous")]).unwrap();
        assert_eq!(fs::read(game.0.join("WIN32/C.PLM")).unwrap(), b"nous");
        game.apply(&[]).unwrap();
        assert_eq!(fs::read(game.0.join("WIN32/C.PLM")).unwrap(), b"encore");
    }
}
