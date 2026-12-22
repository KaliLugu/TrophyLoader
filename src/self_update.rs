//! Mise à jour de Trophy Loader lui-même depuis sa dernière release GitHub. Vérifiée une
//! fois au démarrage ; si une version plus récente a un exécutable pour cette plateforme,
//! un popup propose de la télécharger et de remplacer l'exécutable en place.
//!
//! Nom attendu de l'exécutable dans la release : `trophy-loader-<os>-<arch>[.exe]`,
//! par exemple `trophy-loader-linux-x86_64` ou `trophy-loader-windows-x86_64.exe`.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{channel, Receiver},
        Arc, OnceLock,
    },
    thread,
    time::Duration,
};

use eframe::egui::{self, Align, Frame, Layout, Modal, ProgressBar, RichText};
use serde::Deserialize;

use crate::{
    i18n::{fill, format_size, tx},
    manifest::version_at_least,
    net, theme, widgets,
};

const REPO: &str = "KaliLugu/TrophyLoader";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

pub struct Release {
    tag: String,
    url: String,
    size: u64,
    sha256: Option<String>,
}

enum Status {
    Checking(Receiver<Option<Release>>),
    /// Une version plus récente attend une réponse.
    Offered(Release),
    Downloading { done: Arc<AtomicU64>, size: u64, result: Receiver<Result<(), String>> },
    /// Le nouvel exécutable est en place ; il sera lancé au prochain démarrage.
    Installed,
    Failed(String),
    /// Rien à proposer, ou l'utilisateur a dit « plus tard ».
    Done,
}

pub struct SelfUpdater {
    status: Status,
}

impl SelfUpdater {
    /// Lance la vérification en arrière-plan. Hors ligne ou sans release : rien ne s'affiche.
    pub fn start(ctx: &egui::Context) -> Self {
        let _ = EXE.set(env::current_exe().and_then(fs::canonicalize).map_err(|e| e.to_string()));
        if exe().is_ok_and(|exe| packaged(exe)) {
            return Self { status: Status::Done };
        }
        remove_leftover();
        let (sender, receiver) = channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(latest().ok().flatten());
            ctx.request_repaint();
        });
        Self { status: Status::Checking(receiver) }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        self.poll();
        let status = std::mem::replace(&mut self.status, Status::Done);
        self.status = match status {
            Status::Offered(release) => offer(ctx, release),
            Status::Downloading { done, size, result } => {
                progress(ctx, &done, size);
                ctx.request_repaint_after(Duration::from_millis(200));
                Status::Downloading { done, size, result }
            }
            Status::Installed => installed(ctx),
            Status::Failed(error) => failed(ctx, error),
            other => other,
        };
    }

    fn poll(&mut self) {
        match &self.status {
            Status::Checking(receiver) => {
                if let Ok(found) = receiver.try_recv() {
                    self.status = found.map_or(Status::Done, Status::Offered);
                }
            }
            Status::Downloading { result, .. } => {
                if let Ok(result) = result.try_recv() {
                    self.status = result.map_or_else(Status::Failed, |()| Status::Installed);
                }
            }
            _ => {}
        }
    }
}

fn dialog<R>(ctx: &egui::Context, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = Frame::window(&ctx.style()).inner_margin(20);
    Modal::new("self_update".into())
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(380.0);
            add(ui)
        })
        .inner
}

fn offer(ctx: &egui::Context, release: Release) -> Status {
    let size = format_size(release.size);
    let choice = dialog(ctx, |ui| {
        let title = fill(tx().app_update_title, &[("version", &release.tag)]);
        ui.label(RichText::new(title).font(theme::strong(17.0)));
        let help = fill(tx().app_update_text, &[("current", CURRENT), ("size", &size)]);
        ui.label(RichText::new(help).color(theme::MUTED));
        ui.add_space(12.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::primary_button(ui, tx().app_update_now).clicked() {
                return Some(true);
            }
            ui.button(tx().later).clicked().then_some(false)
        })
        .inner
    });
    match choice {
        Some(true) => download(ctx, release),
        Some(false) => Status::Done,
        None => Status::Offered(release),
    }
}

fn progress(ctx: &egui::Context, done: &AtomicU64, size: u64) {
    dialog(ctx, |ui| {
        ui.label(RichText::new(tx().app_updating).font(theme::strong(17.0)));
        ui.add_space(8.0);
        let fraction = done.load(Ordering::Relaxed) as f32 / size.max(1) as f32;
        ui.add(ProgressBar::new(fraction).show_percentage());
    });
}

fn installed(ctx: &egui::Context) -> Status {
    let choice = dialog(ctx, |ui| {
        ui.label(RichText::new(tx().app_updated).font(theme::strong(17.0)));
        ui.add_space(12.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::primary_button(ui, tx().restart).clicked() {
                return Some(true);
            }
            ui.button(tx().later).clicked().then_some(false)
        })
        .inner
    });
    match choice {
        Some(true) => {
            // La fenêtre se ferme normalement (sauvegarde, attente de l'installeur), puis
            // la nouvelle version démarre.
            if let Ok(exe) = exe() {
                let _ = Command::new(exe).spawn();
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            Status::Done
        }
        Some(false) => Status::Done,
        None => Status::Installed,
    }
}

fn failed(ctx: &egui::Context, error: String) -> Status {
    let close = dialog(ctx, |ui| {
        ui.label(RichText::new(tx().app_update_failed).font(theme::strong(17.0)));
        ui.label(RichText::new(&error).color(theme::ERROR));
        ui.add_space(12.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.button(tx().close).clicked())
            .inner
    });
    if close {
        Status::Done
    } else {
        Status::Failed(error)
    }
}

fn download(ctx: &egui::Context, release: Release) -> Status {
    let done = Arc::new(AtomicU64::new(0));
    let (sender, result) = channel();
    let (ctx, counter, size) = (ctx.clone(), done.clone(), release.size);
    thread::spawn(move || {
        let _ = sender.send(replace_exe(&release, &counter));
        ctx.request_repaint();
    });
    Status::Downloading { done, size, result }
}

fn asset_name() -> String {
    format!("trophy-loader-{}-{}{}", env::consts::OS, env::consts::ARCH, env::consts::EXE_SUFFIX)
}

/// La release la plus récente si elle est plus récente que celle-ci et a un exécutable
/// pour cette plateforme.
fn latest() -> Result<Option<Release>, ureq::Error> {
    let json = net::download(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
    Ok(parse(&json, CURRENT, &asset_name()))
}

fn parse(json: &[u8], current: &str, wanted: &str) -> Option<Release> {
    #[derive(Deserialize)]
    struct Reply {
        tag_name: String,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        browser_download_url: String,
        digest: Option<String>,
    }
    let reply: Reply = serde_json::from_slice(json).ok()?;
    if version_at_least(current, &reply.tag_name) {
        return None;
    }
    let asset = reply.assets.into_iter().find(|asset| asset.name == wanted)?;
    Some(Release {
        tag: reply.tag_name,
        url: asset.browser_download_url,
        size: asset.size,
        sha256: asset.digest.and_then(|d| d.strip_prefix("sha256:").map(str::to_owned)),
    })
}

/// Retenu au démarrage : sous Linux, `current_exe` finit par « (deleted) » une fois
/// l'exécutable remplacé.
static EXE: OnceLock<Result<PathBuf, String>> = OnceLock::new();

fn exe() -> Result<&'static PathBuf, String> {
    EXE.get().ok_or_else(|| "current_exe".to_owned())?.as_ref().map_err(Clone::clone)
}

/// Installé par un gestionnaire de paquets (AUR…) : c'est lui qui fait les mises à jour,
/// et l'exécutable n'est de toute façon pas modifiable par l'utilisateur.
fn packaged(exe: &Path) -> bool {
    cfg!(unix) && exe.starts_with("/usr")
}

/// L'ancien exécutable, mis de côté sous Windows où on ne peut pas écraser un .exe lancé.
fn old_path(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

fn remove_leftover() {
    if let Ok(exe) = exe() {
        let _ = fs::remove_file(old_path(exe));
    }
}

/// Télécharge à côté de l'exécutable, vérifie, puis prend sa place.
fn replace_exe(release: &Release, done: &AtomicU64) -> Result<(), String> {
    let exe = exe()?;
    let new = exe.with_extension("new");
    let result = (|| -> Result<(), String> {
        let (size, sha256) =
            net::download_to(&release.url, &new, release.size, |n| done.store(n, Ordering::Relaxed))
                .map_err(|e| fill(tx().err_download, &[("err", &e.to_string())]))?;
        if size != release.size || release.sha256.as_ref().is_some_and(|s| *s != sha256) {
            return Err(tx().err_app_changed.to_owned());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&new, fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        // Un renommage sur le même disque : l'exécutable n'est jamais à moitié écrit.
        if cfg!(windows) {
            let old = old_path(&exe);
            let _ = fs::remove_file(&old);
            fs::rename(&exe, &old).map_err(|e| e.to_string())?;
            if let Err(e) = fs::rename(&new, &exe) {
                let _ = fs::rename(&old, &exe);
                return Err(e.to_string());
            }
        } else {
            fs::rename(&new, &exe).map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&new);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &[u8] = br#"{"tag_name": "v0.3.0", "assets": [
        {"name": "trophy-loader-windows-x86_64.exe", "size": 5, "browser_download_url": "w"},
        {"name": "trophy-loader-linux-x86_64", "size": 7, "browser_download_url": "l",
         "digest": "sha256:abc"}]}"#;

    #[test]
    #[cfg(unix)]
    fn packaged_installs_do_not_update_themselves() {
        assert!(packaged(Path::new("/usr/bin/trophy-loader")));
        assert!(!packaged(Path::new("/home/a/.local/bin/trophy-loader")));
        assert!(!packaged(Path::new("/usrlocal/trophy-loader")));
    }

    #[test]
    fn offers_only_a_newer_release_for_this_platform() {
        let release = parse(JSON, "0.2.0", "trophy-loader-linux-x86_64").unwrap();
        assert_eq!((release.tag.as_str(), release.url.as_str(), release.size), ("v0.3.0", "l", 7));
        assert_eq!(release.sha256.as_deref(), Some("abc"));
        assert!(parse(JSON, "0.3.0", "trophy-loader-linux-x86_64").is_none());
        assert!(parse(JSON, "0.4.0", "trophy-loader-linux-x86_64").is_none());
        assert!(parse(JSON, "0.2.0", "trophy-loader-macos-aarch64").is_none());
    }
}
