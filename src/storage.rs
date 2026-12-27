//! Ce qui est gardé d'un lancement à l'autre, dans le dossier de données de
//! l'utilisateur : `state.json` et les zips importés.

use std::{fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    archive,
    i18n::Lang,
    library::{Library, ModId, Source},
};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum View {
    #[default]
    List,
    Grid,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub view: View,
    pub game_folder: String,
    /// Choisi à la main ; vide, on cherche.
    pub saves_folder: String,
}

#[derive(Serialize, Deserialize)]
pub struct State {
    pub settings: Settings,
    pub library: Library,
}

pub fn data_dir() -> PathBuf {
    eframe::storage_dir(crate::APP_ID).unwrap_or_else(|| PathBuf::from("trophy-loader-data"))
}

pub fn mods_dir() -> PathBuf {
    data_dir().join("mods")
}

/// Les sauvegardes des parties.
pub fn saves_dir() -> PathBuf {
    data_dir().join("saves")
}

pub fn archive_path(id: ModId) -> PathBuf {
    mods_dir().join(format!("{id}.zip"))
}

pub fn load() -> State {
    let path = data_dir().join("state.json");
    if let Ok(text) = fs::read_to_string(&path) {
        match serde_json::from_str::<State>(&text) {
            Ok(mut state) => {
                state.library.remove_samples();
                forget_missing_archives(&mut state.library);
                read_manifests(&mut state.library);
                return state;
            }
            // On garde le fichier abîmé de côté plutôt que de l'écraser.
            Err(_) => drop(fs::rename(&path, path.with_extension("bad.json"))),
        }
    }
    State { settings: Settings::default(), library: Library::default() }
}

fn forget_missing_archives(library: &mut Library) {
    let missing: Vec<ModId> = library
        .mods
        .iter()
        .filter(|m| m.source == Source::Archive && !archive_path(m.id).exists())
        .map(|m| m.id)
        .collect();
    for id in missing {
        library.remove_mod(id);
    }
}

/// Les manifestes ne sont pas dans `state.json` : le zip fait foi.
fn read_manifests(library: &mut Library) {
    for m in &mut library.mods {
        if let Ok(info) = archive::read_info(&archive_path(m.id)) {
            m.info = info;
        }
    }
}

pub fn save(json: &str) -> io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("state.json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(tmp, dir.join("state.json"))
}
