//! La base de mods : un `index.json` qui ne contient que des liens vers les releases
//! des auteurs (dépôt tt3-mod-db). Tout le reste est lu chez eux.

use eframe::egui::{self, TextureHandle};
use serde::Deserialize;

use crate::{
    archive,
    fetch::{Remote, Version},
    i18n::{fill, tx},
    images,
    library::Library,
    manifest::version_at_least,
    net,
};

const SCHEMA: u64 = 1;
const GITHUB: &str = "https://github.com/";

/// `HEAD` : la branche par défaut du dépôt, quel que soit son nom.
/// `TROPHY_INDEX` permet d'essayer une autre base.
pub fn index_url() -> String {
    std::env::var("TROPHY_INDEX").unwrap_or_else(|_| {
        "https://raw.githubusercontent.com/KaliLugu/tt3-mod-db/HEAD/index.json".to_owned()
    })
}

#[derive(Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub format: i64,
    pub author: String,
    pub repo: String,
    tag: String,
    asset: u64,
    url: String,
    pub size: u64,
    sha256: String,
    dependencies: Vec<Need>,
    /// Contient des DLL.
    pub native: bool,
    pub tags: Vec<String>,
}

#[derive(Clone, Deserialize)]
struct Need {
    id: String,
    version_min: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Absent,
    Outdated,
    Installed,
}

impl Entry {
    pub fn page(&self) -> String {
        format!("{GITHUB}{}", self.repo)
    }

    pub fn state(&self, library: &Library) -> State {
        let Some(m) = library.find(&self.id) else { return State::Absent };
        let newest = m.release.as_ref().and_then(|release| release.assets.iter().max());
        let current = match (newest, &m.info.manifest) {
            (Some(newest), _) => self.asset <= *newest,
            (None, Some(manifest)) => version_at_least(&manifest.version, &self.version),
            (None, None) => false,
        };
        if current {
            State::Installed
        } else {
            State::Outdated
        }
    }
}

pub fn parse(json: &[u8]) -> Result<Vec<Entry>, String> {
    #[derive(Deserialize)]
    struct Index {
        schema: u64,
        mods: Vec<serde_json::Value>,
    }
    let index: Index = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    if index.schema != SCHEMA {
        return Err(tx().db_newer.to_owned());
    }
    let mut entries: Vec<Entry> =
        index.mods.into_iter().filter_map(|entry| serde_json::from_value(entry).ok()).collect();
    entries.retain(|entry| entry.url.starts_with(GITHUB));
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    Ok(entries)
}

/// Les zips à télécharger pour installer un mod : lui, et ses dépendances qui manquent.
/// Celles que la base ne connaît pas restent à importer à la main.
pub fn downloads(entries: &[Entry], id: &str, library: &Library) -> Vec<Remote> {
    let mut wanted: Vec<&Entry> = entries.iter().filter(|entry| entry.id == id).collect();
    let mut next = 0;
    while let Some(entry) = wanted.get(next).copied() {
        next += 1;
        for need in &entry.dependencies {
            let known = library.find(&need.id).and_then(|m| m.info.manifest.as_ref());
            let enough = known.is_some_and(|known| {
                need.version_min.as_ref().is_none_or(|min| version_at_least(&known.version, min))
            });
            if enough || wanted.iter().any(|entry| entry.id == need.id) {
                continue;
            }
            wanted.extend(entries.iter().find(|entry| entry.id == need.id));
        }
    }
    wanted
        .into_iter()
        .map(|entry| {
            // Tous les zips de la même release, comme la page Ghostrider les note.
            let mut assets: Vec<u64> = entries
                .iter()
                .filter(|other| other.repo == entry.repo && other.tag == entry.tag)
                .map(|other| other.asset)
                .collect();
            assets.sort_unstable();
            Remote {
                url: entry.url.clone(),
                size: entry.size,
                sha256: Some(entry.sha256.clone()),
                version: Version { tag: entry.tag.clone(), assets },
            }
        })
        .collect()
}

/// Ce que l'auteur dit de son mod, lu dans son zip sans le télécharger en entier.
pub struct Details {
    pub description: String,
    pub tested: bool,
    pub banner: Option<TextureHandle>,
}

pub fn details(ctx: &egui::Context, entry: &Entry) -> Result<Details, String> {
    let preview = archive::preview(net::RemoteFile::new(&entry.url, entry.size))
        .map_err(|e| fill(tx().err_details, &[("err", &e)]))?;
    Ok(Details {
        description: preview.manifest.description,
        tested: preview.manifest.tested,
        banner: preview.banner.and_then(|bytes| images::texture(ctx, &bytes)),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{library::ModInfo, manifest::Manifest};

    fn entry(id: &str, asset: u64, needs: &str) -> String {
        format!(
            r#"{{"id": "{id}", "name": "{id}", "version": "2", "format": 2, "author": "x",
            "repo": "x/y", "tag": "v2", "asset": {asset}, "url": "https://github.com/x/y/{id}.zip",
            "size": 1, "sha256": "", "dependencies": {needs}, "native": false, "tags": []}}"#
        )
    }

    fn index(mods: &[String]) -> Vec<Entry> {
        parse(format!(r#"{{"schema": 1, "mods": [{}]}}"#, mods.join(",")).as_bytes()).unwrap()
    }

    fn add(library: &mut Library, id: &str, version: &str, assets: Option<Vec<u64>>) {
        let toml = format!("format = 1\nid = \"{id}\"\nnom = \"n\"\nversion = \"{version}\"");
        let manifest = Some(Arc::new(Manifest::parse(&toml).unwrap()));
        let release = assets.map(|assets| Version { tag: "t".into(), assets });
        library.put(ModInfo { manifest, ..ModInfo::default() }, release);
    }

    #[test]
    fn bad_entries_are_skipped() {
        let elsewhere = entry("b", 1, "[]").replace("github.com", "github.com.evil.com");
        assert_eq!(index(&[entry("a", 1, "[]"), elsewhere, "{}".into()]).len(), 1);
        assert!(parse(br#"{"schema": 2, "mods": []}"#).is_err());
    }

    #[test]
    fn updates_are_offered_only_when_newer() {
        let entries = index(&[entry("a", 10, "[]")]);
        let state = |version, assets| {
            let mut library = Library::default();
            add(&mut library, "a", version, assets);
            entries[0].state(&library)
        };
        assert_eq!(entries[0].state(&Library::default()), State::Absent);
        assert_eq!(state("2", None), State::Installed);
        assert_eq!(state("1", None), State::Outdated);
        // Le zip fait foi, même si l'auteur a oublié de changer la version.
        assert_eq!(state("2", Some(vec![9])), State::Outdated);
        assert_eq!(state("2", Some(vec![8, 10])), State::Installed);
        // La base peut avoir du retard sur la release.
        assert_eq!(state("2", Some(vec![11])), State::Installed);
    }

    #[test]
    fn missing_dependencies_come_along() {
        let entries = index(&[
            entry("a", 1, r#"[{"id": "b"}, {"id": "inconnu"}]"#),
            entry("b", 2, r#"[{"id": "a"}, {"id": "c", "version_min": "2"}]"#),
            entry("c", 3, "[]"),
        ]);
        let urls = |library: &Library| -> Vec<String> {
            let zips = downloads(&entries, "a", library);
            assert!(zips.iter().all(|zip| zip.version.assets == [1, 2, 3]));
            zips.iter().map(|zip| zip.url.replace("https://github.com/x/y/", "")).collect()
        };
        let mut library = Library::default();
        assert_eq!(urls(&library), ["a.zip", "b.zip", "c.zip"]);
        add(&mut library, "c", "1", None);
        assert_eq!(urls(&library), ["a.zip", "b.zip", "c.zip"]);
        add(&mut library, "b", "1", None);
        assert_eq!(urls(&library), ["a.zip"]);
    }
}
