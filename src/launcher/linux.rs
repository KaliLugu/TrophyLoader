//! Un fichier .desktop et ses icônes dans le dossier de l'utilisateur, aux mêmes endroits
//! que `install.sh`.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::APP_ID;

const DESKTOP: &str = include_str!("../../assets/trophy-loader.desktop");
const PNG: &[u8] = include_bytes!("../../assets/icon.png");
const SVG: &[u8] = include_bytes!("../../assets/icon.svg");

pub struct Target {
    /// `~/.local/share`
    data: PathBuf,
    entry: String,
}

/// Le .desktop avec le chemin absolu de l'exécutable. `None` si ce chemin ne peut pas s'y
/// écrire.
fn entry(exe: &Path) -> Option<String> {
    let exe = exe.to_str().filter(|path| !path.contains(char::is_control))?;
    let mut quoted = String::new();
    for c in exe.chars() {
        // Échappé deux fois : pour les guillemets d'Exec, puis pour le fichier lui-même.
        match c {
            '"' | '`' | '$' => quoted.extend(["\\\\", c.encode_utf8(&mut [0; 4])]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    Some(DESKTOP.replace("Exec=trophy-loader\n", &format!("Exec=\"{quoted}\"\n")))
}

impl Target {
    pub fn new(exe: &Path) -> Option<Self> {
        // Dans /usr, un paquet fournit déjà l'entrée.
        if !cfg!(target_os = "linux") || exe.starts_with("/usr") {
            return None;
        }
        let data = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")))?;
        Some(Self { data, entry: entry(exe)? })
    }

    fn desktop(&self) -> PathBuf {
        self.data.join(format!("applications/{APP_ID}.desktop"))
    }

    fn icons(&self) -> [(PathBuf, &'static [u8]); 2] {
        let icons = self.data.join("icons/hicolor");
        [
            (icons.join(format!("512x512/apps/{APP_ID}.png")), PNG),
            (icons.join(format!("scalable/apps/{APP_ID}.svg")), SVG),
        ]
    }

    pub fn installed(&self) -> bool {
        let exec = |text: &str| text.lines().find(|l| l.starts_with("Exec=")).map(str::to_owned);
        fs::read_to_string(self.desktop()).is_ok_and(|text| exec(&text) == exec(&self.entry))
    }

    pub fn install(&self) -> io::Result<()> {
        for (path, bytes) in self.icons() {
            write(&path, bytes)?;
        }
        write(&self.desktop(), self.entry.as_bytes())?;
        self.refresh();
        Ok(())
    }

    pub fn remove(&self) -> io::Result<()> {
        // Le .desktop d'abord : sans lui, des icônes restantes ne se voient pas.
        let [png, svg] = self.icons().map(|(path, _)| path);
        for path in [self.desktop(), png, svg] {
            match fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        self.refresh();
        Ok(())
    }

    /// Prévient le bureau. Ces outils sont facultatifs : beaucoup de bureaux surveillent
    /// déjà ces dossiers.
    fn refresh(&self) {
        let quiet = |command: &mut Command| {
            let _ = command.stdout(Stdio::null()).stderr(Stdio::null()).status();
        };
        quiet(Command::new("update-desktop-database").arg(self.data.join("applications")));
        quiet(
            Command::new("gtk-update-icon-cache").arg("-qtf").arg(self.data.join("icons/hicolor")),
        );
    }
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exec(exe: &str) -> String {
        let entry = entry(Path::new(exe)).unwrap();
        entry.lines().find(|l| l.starts_with("Exec=")).unwrap().to_owned()
    }

    #[test]
    fn the_path_is_quoted() {
        assert_eq!(exec("/home/a/Mes jeux/tl"), r#"Exec="/home/a/Mes jeux/tl""#);
        assert_eq!(exec(r#"/a/100%/$b"c\d"#), r#"Exec="/a/100%%/\\$b\\"c\\\\d""#);
        assert!(entry(Path::new("/a\nb")).is_none());
    }

    #[test]
    fn installs_and_removes() {
        let data = env::temp_dir().join(format!("tl-launcher-{}", std::process::id()));
        let at = |exe| Target { data: data.clone(), entry: entry(Path::new(exe)).unwrap() };
        let (here, elsewhere) = (at("/a/tl"), at("/b/tl"));
        assert!(!here.installed());
        here.remove().unwrap();

        here.install().unwrap();
        assert!(here.installed() && !elsewhere.installed());
        assert!(here.icons().iter().all(|(path, _)| path.exists()));

        here.remove().unwrap();
        assert!(!here.desktop().exists());
        assert!(here.icons().iter().all(|(path, _)| !path.exists()));
        fs::remove_dir_all(data).unwrap();
    }
}
