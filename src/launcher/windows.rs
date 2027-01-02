//! Un raccourci dans le menu Démarrer de l'utilisateur, le même que celui de l'installeur
//! (`packaging/windows/trophy-loader.iss`) : il n'y en a jamais deux.

use std::{
    ffi::OsString,
    fs, io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
        },
        UI::Shell::{
            FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
            SLGP_RAWPATH,
        },
    },
};

pub struct Target {
    link: PathBuf,
    exe: PathBuf,
}

impl Target {
    pub fn new(exe: &Path) -> Option<Self> {
        Some(Self { link: programs()?.join("Trophy Loader.lnk"), exe: exe.to_owned() })
    }

    pub fn installed(&self) -> bool {
        self.link.exists()
            && read(&self.link)
                .is_ok_and(|path| fs::canonicalize(path).is_ok_and(|path| path == self.exe))
    }

    pub fn install(&self) -> io::Result<()> {
        if let Some(folder) = self.link.parent() {
            fs::create_dir_all(folder)?;
        }
        Ok(write(&self.link, &plain(&self.exe))?)
    }

    pub fn remove(&self) -> io::Result<()> {
        match fs::remove_file(&self.link) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// `canonicalize` donne `\\?\C:\…`, que les raccourcis ne comprennent pas.
fn plain(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else { return path.to_owned() };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{share}"))
    } else {
        PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text))
    }
}

/// Le dossier « Programmes » du menu Démarrer.
fn programs() -> Option<PathBuf> {
    // SAFETY: la chaîne renvoyée est valide jusqu'à `CoTaskMemFree`, et copiée avant.
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None).ok()?;
        let copy = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Some(copy.into())
    }
}

/// Donne un raccourci vide à `work`, avec COM prêt sur ce thread.
fn with_link<T>(
    work: impl FnOnce(&IShellLinkW) -> windows::core::Result<T>,
) -> windows::core::Result<T> {
    // SAFETY: chaque initialisation réussie est rendue, une fois le raccourci libéré.
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .and_then(|link: IShellLinkW| work(&link));
        if ready {
            CoUninitialize();
        }
        result
    }
}

fn write(link: &Path, exe: &Path) -> windows::core::Result<()> {
    // SAFETY: les chaînes vivent pendant les appels.
    with_link(|shell| unsafe {
        shell.SetPath(&HSTRING::from(exe))?;
        if let Some(folder) = exe.parent() {
            shell.SetWorkingDirectory(&HSTRING::from(folder))?;
        }
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
    })
}

/// L'exécutable que lance un raccourci.
fn read(link: &Path) -> windows::core::Result<PathBuf> {
    // SAFETY: `GetPath` reçoit la taille du tampon et termine la chaîne par un zéro.
    with_link(|shell| unsafe {
        shell.cast::<IPersistFile>()?.Load(&HSTRING::from(link), STGM_READ)?;
        let mut path = [0; 1024];
        shell.GetPath(&mut path, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        let end = path.iter().position(|c| *c == 0).unwrap_or(path.len());
        Ok(OsString::from_wide(&path[..end]).into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_paths() {
        assert_eq!(plain(Path::new(r"\\?\C:\a\b.exe")), Path::new(r"C:\a\b.exe"));
        assert_eq!(plain(Path::new(r"\\?\UNC\pc\a.exe")), Path::new(r"\\pc\a.exe"));
        assert_eq!(plain(Path::new(r"C:\a.exe")), Path::new(r"C:\a.exe"));
    }

    #[test]
    fn installs_and_removes() {
        let folder = std::env::temp_dir().join(format!("tl-raccourci-é-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let at = |name: &str| {
            fs::write(folder.join(name), "").unwrap();
            let exe = fs::canonicalize(folder.join(name)).unwrap();
            Target { link: folder.join("menu").join("Trophy Loader.lnk"), exe }
        };
        let (here, elsewhere) = (at("a b.exe"), at("c.exe"));
        assert!(!here.installed());
        here.remove().unwrap();

        here.install().unwrap();
        assert!(here.installed() && !elsewhere.installed());
        elsewhere.install().unwrap();
        assert!(!here.installed() && elsewhere.installed());

        here.remove().unwrap();
        assert!(!here.link.exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
