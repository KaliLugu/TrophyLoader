//! Calcule ce que les mods actifs changent dans le jeu, puis l'applique.
//!
//! Les `fichiers/` de tous les mods sont posés d'abord, puis les `setup.lua`
//! passent dans l'ordre de priorité : celui de la bibliothèque, corrigé pour
//! qu'un mod vienne après ses dépendances et ceux de sa liste `apres`.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::{
    archive::{Archive, GamePath},
    game::{Game, Stamp},
    i18n::{fill, tx},
    manifest::{version_at_least, Manifest, OptionValues},
    modloader, setup,
};

/// Un mod actif, au moment où l'utilisateur applique.
pub struct Wanted {
    pub name: String,
    pub path: PathBuf,
    pub options: OptionValues,
}

/// Avancement, en fichiers.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

pub struct Report {
    /// Ce que l'utilisateur doit savoir, même si tout s'est bien passé.
    pub notices: Vec<String>,
    /// Les lignes écrites par les scripts.
    pub log: Vec<String>,
}

enum Content {
    Zip { archive: usize, index: usize, stamp: Stamp },
    Bytes(Vec<u8>),
}

impl Content {
    fn stamp(&self) -> Stamp {
        match self {
            Self::Zip { stamp, .. } => *stamp,
            Self::Bytes(bytes) => (bytes.len() as u64, crc32fast::hash(bytes)),
        }
    }
}

struct Planned {
    path: GamePath,
    content: Content,
    /// Le mod qui remplace le fichier en entier : un seul y a droit.
    owner: Option<usize>,
    /// Le dernier mod à l'avoir modifié.
    editor: Option<usize>,
}

pub struct Plan<'a> {
    game: &'a Game,
    mods: Vec<Archive>,
    files: BTreeMap<String, Planned>,
    pub log: Vec<String>,
}

impl Plan<'_> {
    pub fn mod_file(&mut self, index: usize, path: &str) -> Result<Option<Vec<u8>>, String> {
        self.mods[index].file(path)
    }

    pub fn origin(&self, path: &GamePath) -> Result<Option<Vec<u8>>, String> {
        self.game.origin(path)
    }

    /// Le contenu, mods précédents compris.
    pub fn current(&mut self, path: &GamePath) -> Result<Option<Vec<u8>>, String> {
        match self.files.get(&path.key).map(|file| &file.content) {
            Some(Content::Bytes(bytes)) => Ok(Some(bytes.clone())),
            Some(Content::Zip { archive, index, .. }) => {
                self.mods[*archive].read_game_file(*index).map(Some)
            }
            None => self.game.without_us(path),
        }
    }

    pub fn write(&mut self, index: usize, path: GamePath, bytes: Vec<u8>) -> Result<(), String> {
        self.replace(index, path, Content::Bytes(bytes))
    }

    /// Le modloader en jeu, et ce qu'il lit, si des mods ont des DLL.
    fn add_modloader(&mut self, values: &[OptionValues]) -> Result<(), String> {
        let native: Vec<usize> =
            (0..self.mods.len()).filter(|i| modloader::has_native(&self.mods[*i].manifest)).collect();
        if native.is_empty() {
            return Ok(());
        }
        for &i in &native {
            let id = self.mods[i].manifest.id.clone();
            for (name, index, size, crc) in self.mods[i].own_files(&modloader::FOLDERS)? {
                let path = modloader::game_path(&format!("ttml/mods/{id}/{name}"));
                self.replace(i, path, Content::Zip { archive: i, index, stamp: (size, crc) })?;
            }
        }
        let list: Vec<_> =
            native.iter().map(|&i| (&*self.mods[i].manifest, values[i].clone())).collect();
        let text = modloader::mods_txt(&list).into_bytes();
        for (path, bytes) in [("ttml/mods.txt", text), ("dinput8.dll", modloader::DLL.to_vec())] {
            let path = modloader::game_path(path);
            let file = Planned { path, content: Content::Bytes(bytes), owner: None, editor: None };
            self.files.insert(file.path.key.clone(), file);
        }
        Ok(())
    }

    pub fn edit(&mut self, index: usize, path: GamePath, bytes: Vec<u8>) {
        let owner = self.files.get(&path.key).and_then(|file| file.owner);
        let content = Content::Bytes(bytes);
        let file = Planned { path, content, owner, editor: Some(index) };
        self.files.insert(file.path.key.clone(), file);
    }

    fn replace(&mut self, index: usize, path: GamePath, content: Content) -> Result<(), String> {
        if let Some(file) = self.files.get(&path.key) {
            // Remplacer un fichier déjà modifié perdrait la modification sans rien dire.
            let other = [file.owner, file.editor].into_iter().flatten().find(|i| *i != index);
            if let Some(other) = other.filter(|_| file.content.stamp() != content.stamp()) {
                let (a, b) = (&self.mods[other].manifest.name, &self.mods[index].manifest.name);
                return Err(fill(tx().err_conflict, &[("a", a), ("b", b), ("path", &path.key)]));
            }
        }
        let file = Planned { path, content, owner: Some(index), editor: None };
        self.files.insert(file.path.key.clone(), file);
        Ok(())
    }
}

/// Met le jeu, qui doit être fermé, dans l'état voulu. Tant que le plan n'est pas complet et valide, rien
/// n'est écrit.
pub fn deploy(
    root: &Path,
    wanted: &[Wanted],
    signature: &str,
    progress: &Progress,
) -> Result<Report, String> {
    let mut game = Game::open(root)?;

    let mut archives = Vec::new();
    for m in wanted {
        let archive = Archive::open(&m.path)
            .map_err(|e| fill(tx().err_mod, &[("name", &m.name), ("err", &e)]))?;
        archives.push((archive, &m.options));
    }
    check_together(&archives.iter().map(|(a, _)| &*a.manifest).collect::<Vec<_>>())?;
    let order = priority(&archives.iter().map(|(a, _)| &*a.manifest).collect::<Vec<_>>())?;
    let mut archives: Vec<_> = archives.into_iter().map(Some).collect();
    let (mods, options): (Vec<_>, Vec<_>) =
        order.into_iter().filter_map(|i| archives[i].take()).unzip();

    let mut plan = Plan { game: &game, mods, files: BTreeMap::new(), log: Vec::new() };
    for i in 0..plan.mods.len() {
        for file in std::mem::take(&mut plan.mods[i].game_files) {
            let stamp = (file.size, file.crc);
            let content = Content::Zip { archive: i, index: file.index, stamp };
            plan.replace(i, file.path, content)?;
        }
    }

    let manifests: Vec<_> = plan.mods.iter().map(|m| m.manifest.clone()).collect();
    let present: HashSet<String> = manifests.iter().map(|m| m.id.clone()).collect();
    let mut notices = Vec::new();
    let mut values = Vec::new();
    let plan = RefCell::new(plan);
    for (i, (manifest, options)) in manifests.iter().zip(options).enumerate() {
        let chosen = manifest.values(options);
        let starts = setup::install(&plan, i, manifest, &chosen, &present)
            .map_err(|e| fill(tx().err_mod, &[("name", &manifest.name), ("err", &e)]))?;
        // les DLL sont confiées au modloader ; la partie Lua (`demarrer`) pas encore
        if starts {
            notices.push(fill(tx().needs_modloader, &[("name", &manifest.name)]));
        }
        values.push(chosen);
    }

    let mut plan = plan.into_inner();
    plan.add_modloader(&values)?;
    let Plan { mut mods, files, log, .. } = plan;
    let files: Vec<Planned> = files.into_values().collect();
    let targets: Vec<_> = files.iter().map(|f| (f.path.clone(), f.content.stamp())).collect();
    progress.total.store(files.len(), Ordering::Relaxed);
    game.apply(&targets, signature, |i, out: &mut dyn Write| {
        progress.done.store(i, Ordering::Relaxed);
        match &files[i].content {
            Content::Bytes(bytes) => out.write_all(bytes),
            Content::Zip { archive, index, .. } => {
                let mut entry = mods[*archive].entry(*index).map_err(io::Error::other)?;
                io::copy(&mut entry, out).map(drop)
            }
        }
    })?;
    Ok(Report { notices, log })
}

/// Dépendances présentes, et pas de mods incompatibles entre eux.
fn check_together(mods: &[&Manifest]) -> Result<(), String> {
    let find = |id: &str| mods.iter().find(|m| m.id == id);
    for m in mods {
        for dependency in &m.dependencies {
            let min = dependency.version_min();
            let ok = find(dependency.id())
                .is_some_and(|found| min.is_none_or(|min| version_at_least(&found.version, min)));
            if !ok {
                let needed = format!("{} {}", dependency.id(), min.unwrap_or_default());
                let values = [("name", m.name.as_str()), ("needed", needed.trim())];
                return Err(fill(tx().err_dependency, &values));
            }
        }
        if let Some(other) = m.conflicts.iter().find_map(|id| find(id)) {
            return Err(fill(tx().err_incompatible, &[("a", &m.name), ("b", &other.name)]));
        }
    }
    Ok(())
}

/// Le premier mod de la liste dont tous les prérequis sont passés, et ainsi de suite.
fn priority(mods: &[&Manifest]) -> Result<Vec<usize>, String> {
    let mut order: Vec<usize> = Vec::new();
    while order.len() < mods.len() {
        let waiting = |id: &str| (0..mods.len()).any(|i| mods[i].id == id && !order.contains(&i));
        let next = (0..mods.len()).filter(|i| !order.contains(i)).find(|i| {
            let m = mods[*i];
            let mut before =
                m.dependencies.iter().map(|d| d.id()).chain(m.after.iter().map(|id| &**id));
            !before.any(|id| id != m.id && waiting(id))
        });
        order.push(next.ok_or(tx().err_order)?);
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{
        archive::write_zip,
        game::{tests::Fake, NO_MODS},
        setup::crypt,
    };

    fn toml(id: &str, extra: &str) -> String {
        format!("format = 2\nid = \"{id}\"\nnom = \"{id}\"\nversion = \"1\"\ndescription = \"d\"\n{extra}\n[dll]\n")
    }

    struct Bench {
        game: Fake,
        mods: Vec<Wanted>,
    }

    impl Bench {
        fn new(test: &str) -> Self {
            let game = Fake::new(test, &[("COMMON/A.LUA", b"a = 1\r\n"), ("WIN32/B.PLM", b"b")]);
            fs::write(game.0.join("Common/Settings/DUMMYS.DAT"), crypt(b"x = 1\r\n".to_vec()))
                .unwrap();
            Self { game, mods: Vec::new() }
        }

        fn add(&mut self, id: &str, toml: &str, files: &[(&str, &[u8])]) {
            let path = std::env::temp_dir().join(format!("trophy-{}-{id}.zip", std::process::id()));
            write_zip(&path, &[&[("mod.toml", toml.as_bytes())], files].concat());
            self.mods.push(Wanted { name: id.into(), path, options: OptionValues::new() });
        }

        fn deploy(&self) -> Result<Report, String> {
            deploy(&self.game.0, &self.mods, "mods", &Progress::default())
        }

        fn read(&self, path: &str) -> String {
            String::from_utf8(fs::read(self.game.0.join(path)).unwrap()).unwrap()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            for m in &self.mods {
                let _ = fs::remove_file(&m.path);
            }
        }
    }

    #[test]
    fn scripts_add_up_in_priority_order() {
        let mut bench = Bench::new("cumul");
        let before = bench.game.snapshot();
        // « cumul-fin » est premier dans la bibliothèque, mais demande à passer après.
        bench.add(
            "cumul-fin",
            &toml("cumul-fin", "apres = [\"cumul-debut\"]"),
            &[(
                "setup.lua",
                br#"return { installer = function(ttm)
                ttm.fichiers.modifier("COMMON/A.LUA", function(t) return t .. "fin\n" end)
                assert(ttm.fichiers.origine("COMMON/A.LUA") == "a = 1\r\n")
                assert(ttm.fichiers.lire("COMMON/absent") == nil)
                ttm.reglages.ajouter("DUMMYS", "Engine.X = 2;")
            end }"#,
            )],
        );
        let options = "[options.touche]\ntype = \"touche\"\ndefaut = \"V\"\n";
        bench.add(
            "cumul-debut",
            &(toml("cumul-debut", "") + options),
            &[
                ("lua/outils.lua", b"return { ligne = 'b = 2' }"),
                ("donnees/d.txt", b"donnee"),
                (
                    "setup.lua",
                    br#"local outils = require("outils")
                return { demarrer = function() end, installer = function(ttm)
                    ttm.lua.ajouter("COMMON/A.LUA", outils.ligne)
                    ttm.fichiers.ecrire("RACINE/m.ini", ttm.donnees("d.txt") .. ttm.options.touche)
                    ttm.journal("%s %d", ttm.mod.id, ttm.format)
                    assert(ttm.mod_present("cumul-fin") and not ttm.mod_present("x"))
                end }"#,
                ),
            ],
        );
        let report = bench.deploy().unwrap();
        assert_eq!(bench.read("Common/A.LUA"), "a = 1\r\nb = 2\r\nfin\n");
        assert_eq!(bench.read("m.ini"), "donnee86");
        let settings = fs::read(bench.game.0.join("Common/Settings/DUMMYS.DAT")).unwrap();
        assert_eq!(crypt(settings), b"x = 1\r\nEngine.X = 2;\r\n");
        assert_eq!(report.log, ["[cumul-debut] cumul-debut 2"]);
        assert_eq!(report.notices.len(), 1, "demarrer attend le modloader");

        // Rejouer donne le même résultat, et tout retirer rend le jeu d'avant.
        let applied = bench.game.snapshot();
        bench.deploy().unwrap();
        assert!(bench.game.snapshot() == applied);
        deploy(&bench.game.0, &[], NO_MODS, &Progress::default()).unwrap();
        assert_eq!(bench.game.snapshot(), before);
    }

    #[test]
    fn nothing_is_written_when_mods_do_not_fit_together() {
        let file = |content: &'static [u8]| [("fichiers/WIN32/B.PLM", content)];
        let cases: [(&str, &str, &str, &'static [u8]); 4] = [
            ("conflit", "", "", b"2"),
            ("absent", "dependances = [\"rien\"]", "", b"1"),
            ("vieux", "dependances = [{ id = \"vieux-b\", version_min = \"2\" }]", "", b"1"),
            ("refus", "", "incompatibles = [\"refus-a\"]", b"1"),
        ];
        for (test, a, b, content) in cases {
            let mut bench = Bench::new(test);
            let before = bench.game.snapshot();
            let (id_a, id_b) = (format!("{test}-a"), format!("{test}-b"));
            bench.add(&id_a, &toml(&id_a, a), &file(b"1"));
            bench.add(&id_b, &toml(&id_b, b), &file(content));
            assert!(bench.deploy().is_err(), "{test}");
            assert_eq!(bench.game.snapshot(), before, "{test}");
        }
    }

    #[test]
    fn native_mods_get_the_modloader() {
        let mut bench = Bench::new("natif");
        // un proxy posé à la main avant nous : remis en place quand les mods partent
        fs::write(bench.game.0.join("dinput8.dll"), b"ancien proxy").unwrap();
        let before = bench.game.snapshot();
        let dll = "[dll]\najoutees = [{ fichier = \"natif/Vue.dll\" }]\nmodifiees = []\n";
        let manifest = toml("natif-a", "[options.touche]\ntype = \"touche\"\ndefaut = \"K\"\n")
            .replace("[dll]\n", dll);
        bench.add(
            "natif-a",
            &manifest,
            &[("natif/Vue.dll", b"MZ vue"), ("donnees/axe.bin", b"axe"), ("lua/x.lua", b"")],
        );
        bench.add("natif-b", &toml("natif-b", ""), &[("fichiers/WIN32/B.PLM", b"2")]);
        let report = bench.deploy().unwrap();
        assert!(report.notices.is_empty(), "{:?}", report.notices);
        assert_eq!(fs::read(bench.game.0.join("dinput8.dll")).unwrap(), modloader::DLL);
        assert_eq!(bench.read("ttml/mods/natif-a/natif/vue.dll"), "MZ vue");
        assert_eq!(bench.read("ttml/mods/natif-a/donnees/axe.bin"), "axe");
        assert!(!bench.game.0.join("ttml/mods/natif-a/lua").exists());
        assert!(!bench.game.0.join("ttml/mods/natif-b").exists());
        assert_eq!(
            bench.read("ttml/mods.txt"),
            "ttml 1\nmod natif-a\nformat 2\ndll 1 0 natif/vue.dll\noption touche 75\nfin\n"
        );

        deploy(&bench.game.0, &[], NO_MODS, &Progress::default()).unwrap();
        assert_eq!(bench.game.snapshot(), before);
    }

    #[test]
    fn a_failing_script_changes_nothing() {
        let mut bench = Bench::new("script");
        let before = bench.game.snapshot();
        let script = b"return { installer = function() error('oups') end }";
        bench.add(
            "script-a",
            &toml("script-a", ""),
            &[("fichiers/WIN32/B.PLM", b"1"), ("setup.lua", script)],
        );
        assert!(bench.deploy().err().unwrap().contains("oups"));
        assert_eq!(bench.game.snapshot(), before);
    }

    /// Vrai mod, vrai jeu : `TROPHY_GAME` (une copie !) et `TROPHY_MODS` (des zips séparés
    /// par des virgules).
    #[test]
    #[ignore = "demande une copie du jeu"]
    fn deploys_real_mods() {
        let root = PathBuf::from(std::env::var("TROPHY_GAME").unwrap());
        let mods: Vec<Wanted> = std::env::var("TROPHY_MODS")
            .unwrap()
            .split(',')
            .filter(|path| !path.is_empty())
            .map(|path| Wanted {
                name: path.into(),
                path: path.into(),
                options: OptionValues::new(),
            })
            .collect();
        let signature = if mods.is_empty() { NO_MODS } else { "test" };
        let report = deploy(&root, &mods, signature, &Progress::default()).unwrap();
        println!("{:#?}", [report.notices, report.log]);
    }
}
