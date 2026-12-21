//! Téléchargement de mods depuis les releases de leurs auteurs.

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};

use crate::{
    archive,
    i18n::{fill, tx},
    import::store,
    library::{Library, ModInfo},
    manifest::version_at_least,
    net, storage,
};

/// La release dont vient un mod. Les numéros des fichiers changent aussi quand un
/// zip est remplacé sans changer de tag, et un fichier plus récent a un numéro
/// plus grand.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Version {
    pub tag: String,
    #[serde(default)]
    pub assets: Vec<u64>,
}

#[derive(Clone)]
pub struct Remote {
    pub url: String,
    pub size: u64,
    /// En hexadécimal. GitHub ne le donne pas pour les fichiers anciens.
    pub sha256: Option<String>,
    pub version: Version,
}

pub struct Downloaded {
    pub info: ModInfo,
    path: PathBuf,
    version: Version,
}

impl Downloaded {
    pub fn id(&self) -> &str {
        self.info.manifest.as_ref().map_or("", |manifest| &manifest.id)
    }
}

/// Télécharge à côté : rien n'est remplacé tant que tous les zips ne sont pas vérifiés.
/// `name` distingue les fichiers temporaires de deux téléchargements simultanés.
pub fn fetch(name: &str, zips: &[Remote], done: &AtomicU64) -> Result<Vec<Downloaded>, String> {
    let path = |i: usize| storage::mods_dir().join(format!("{name}-{i}.tmp"));
    let mut before = 0;
    let mods = zips
        .iter()
        .enumerate()
        .map(|(i, zip)| {
            let info = fetch_one(zip, path(i), |n| done.store(before + n, Ordering::Relaxed))?;
            before += zip.size;
            Ok(Downloaded { info, path: path(i), version: zip.version.clone() })
        })
        .collect();
    if Result::is_err(&mods) {
        (0..zips.len()).for_each(|i| drop(fs::remove_file(path(i))));
    }
    mods
}

fn fetch_one(zip: &Remote, path: PathBuf, progress: impl Fn(u64)) -> Result<ModInfo, String> {
    let failed = |err: &str| fill(tx().err_download, &[("err", err)]);
    fs::create_dir_all(storage::mods_dir()).map_err(|e| failed(&e.to_string()))?;
    let (size, sha256) = net::download_to(&zip.url, &path, zip.size, progress)
        .map_err(|e| failed(&e.to_string()))?;
    if size != zip.size || zip.sha256.as_ref().is_some_and(|expected| *expected != sha256) {
        return Err(tx().err_changed.to_owned());
    }
    archive::read_info(&path)
}

/// Range les mods dans la bibliothèque. Ceux qui accompagnent `main` ne remplacent pas
/// un mod déjà là et au moins aussi récent.
pub fn store_all(mods: Vec<Downloaded>, main: &str, library: &mut Library) -> Result<(), String> {
    let mut result = Ok(());
    for m in mods {
        let recent = m.info.manifest.as_ref().is_some_and(|new| {
            let known = library.find(&new.id).and_then(|m| m.info.manifest.as_ref());
            known.is_some_and(|known| version_at_least(&known.version, &new.version))
        });
        if m.id() != main && recent {
            let _ = fs::remove_file(m.path);
        } else if let Err(e) = store(m.info, &m.path, Some(m.version), library) {
            result = Err(e);
        }
    }
    result
}
