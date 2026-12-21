//! Installation et mise à jour du Ghostrider mod depuis sa dernière release GitHub. Sa livrée
//! noire est dans son archive : `black_gsxr` n'est plus téléchargé (les deux sont incompatibles).

use std::{
    sync::{
        atomic::AtomicU64,
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    thread,
};

use eframe::egui;
use serde::Deserialize;

use crate::{
    fetch::{fetch, store_all, Downloaded, Remote, Version},
    i18n::{fill, tx},
    library::Library,
    net,
};

pub const NAME: &str = "Ghostrider mod";
/// Son `id` dans `mod.toml`.
pub const ID: &str = "ghostrider";
const REPO: &str = "KaliLugu/ghostrider-tt3mods";

#[derive(Clone)]
pub struct Release {
    pub version: Version,
    pub size: u64,
    /// Les archives de la release.
    zips: Vec<Remote>,
}

pub enum Status {
    Idle,
    Checking,
    Ready(Release),
    Downloading { done: Arc<AtomicU64>, size: u64 },
    Failed(String),
}

enum Event {
    Checked(Result<Release, String>),
    Downloaded(Result<(Release, Vec<Downloaded>), String>),
}

pub struct Updater {
    sender: Sender<Event>,
    receiver: Receiver<Event>,
    pub status: Status,
}

impl Default for Updater {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self { sender, receiver, status: Status::Idle }
    }
}

impl Updater {
    pub fn check(&mut self, ctx: &egui::Context) {
        self.status = Status::Checking;
        self.spawn(ctx, || Event::Checked(latest()));
    }

    pub fn install(&mut self, ctx: &egui::Context, release: Release) {
        let done = Arc::new(AtomicU64::new(0));
        self.status = Status::Downloading { done: done.clone(), size: release.size };
        self.spawn(ctx, move || {
            let mods = fetch("ghostrider", &release.zips, &done);
            Event::Downloaded(mods.map(|mods| (release, mods)))
        });
    }

    fn spawn(&self, ctx: &egui::Context, work: impl FnOnce() -> Event + Send + 'static) {
        let (sender, ctx) = (self.sender.clone(), ctx.clone());
        thread::spawn(move || {
            let _ = sender.send(work());
            ctx.request_repaint();
        });
    }

    /// Range les mods téléchargés dans la bibliothèque. Vrai si quelque chose a changé.
    pub fn poll(&mut self, library: &mut Library) -> bool {
        let mut changed = false;
        while let Ok(event) = self.receiver.try_recv() {
            let result = match event {
                Event::Checked(result) => result,
                Event::Downloaded(result) => {
                    result.and_then(|(release, mods)| finish(release, mods, library))
                }
            };
            self.status = result.map_or_else(Status::Failed, Status::Ready);
            changed = true;
        }
        changed
    }
}

fn latest() -> Result<Release, String> {
    let json = net::download(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .map_err(|e| fill(tx().err_release, &[("err", &e.to_string())]))?;
    parse(&json).ok_or_else(|| tx().err_no_zip.to_owned())
}

fn parse(json: &[u8]) -> Option<Release> {
    #[derive(Deserialize)]
    struct Reply {
        tag_name: String,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        id: u64,
        name: String,
        size: u64,
        browser_download_url: String,
        digest: Option<String>,
    }
    let Reply { tag_name: tag, mut assets } = serde_json::from_slice(json).ok()?;
    assets.retain(|asset| asset.name.to_lowercase().ends_with(".zip"));
    assets.sort_by_key(|asset| asset.id);
    let version = Version { tag, assets: assets.iter().map(|asset| asset.id).collect() };
    let size = assets.iter().map(|asset| asset.size).sum();
    let zips: Vec<Remote> = assets
        .into_iter()
        .map(|asset| Remote {
            url: asset.browser_download_url,
            size: asset.size,
            sha256: asset.digest.and_then(|d| d.strip_prefix("sha256:").map(str::to_owned)),
            version: version.clone(),
        })
        .collect();
    (!zips.is_empty()).then_some(Release { version, size, zips })
}

fn finish(
    release: Release,
    mods: Vec<Downloaded>,
    library: &mut Library,
) -> Result<Release, String> {
    if !mods.iter().any(|m| m.id() == ID) {
        return Err(tx().err_no_zip.to_owned());
    }
    store_all(mods, ID, library)?;
    Ok(release)
}

#[cfg(test)]
mod tests {
    use std::{fs, time::Duration};

    use super::*;
    use crate::storage;

    #[test]
    fn finds_the_zip_of_a_release() {
        let json = br#"{"tag_name": "v1.1", "assets": [
            {"id": 1, "name": "notes.txt", "size": 2, "browser_download_url": "a"},
            {"id": 7, "name": "ghostrider.ZIP", "size": 9, "browser_download_url": "b"}]}"#;
        let release = parse(json).unwrap();
        assert_eq!(release.version, Version { tag: "v1.1".into(), assets: vec![7] });
        assert_eq!((release.size, release.zips[0].url.as_str()), (9, "b"));
        assert!(parse(br#"{"tag_name": "v1", "assets": []}"#).is_none());
    }

    /// À lancer avec un XDG_DATA_HOME temporaire : écrit dans le dossier de données.
    #[test]
    #[ignore = "télécharge la vraie release"]
    fn installs_then_updates_the_real_release() {
        fn wait(updater: &mut Updater, library: &mut Library) -> Release {
            while !updater.poll(library) {
                thread::sleep(Duration::from_millis(50));
            }
            match &updater.status {
                Status::Ready(release) => release.clone(),
                Status::Failed(error) => panic!("{error}"),
                _ => unreachable!(),
            }
        }
        let ctx = egui::Context::default();
        let (mut updater, mut library) = (Updater::default(), Library::default());
        updater.check(&ctx);
        let release = wait(&mut updater, &mut library);
        updater.install(&ctx, release.clone());
        wait(&mut updater, &mut library);
        let id = library.find(ID).unwrap().id;
        assert!(storage::archive_path(id).exists());

        library.set_enabled(&[id], false);
        library.get_mut(id).unwrap().release = None;
        updater.install(&ctx, release.clone());
        wait(&mut updater, &mut library);
        let m = library.find(ID).unwrap();
        assert_eq!((library.mods.len(), m.id, m.enabled), (release.zips.len(), id, false));
        assert_eq!(m.release.as_ref(), Some(&release.version));
        // Pas de fichier temporaire oublié.
        assert_eq!(fs::read_dir(storage::mods_dir()).unwrap().count(), release.zips.len());
    }
}
