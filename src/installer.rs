//! Lance l'application des mods au jeu en arrière-plan et suit son état.

use std::{
    fs,
    path::Path,
    sync::{
        mpsc::{channel, Receiver},
        Arc,
    },
    thread,
};

use eframe::egui;

use crate::{
    deploy::{deploy, Progress, Report, Wanted},
    game::{self, Journal, NO_MODS},
    i18n::tx,
    library::Library,
    storage,
};

struct Job {
    progress: Arc<Progress>,
    result: Receiver<Result<Report, String>>,
}

pub struct Installer {
    folder: String,
    /// Le dossier contient bien le jeu.
    pub found: bool,
    /// Signature des mods présents dans le jeu.
    applied: String,
    job: Option<Job>,
    /// Résultat de la dernière application, jusqu'à ce que l'utilisateur le ferme.
    pub outcome: Option<Result<Vec<String>, String>>,
}

impl Default for Installer {
    fn default() -> Self {
        let (folder, applied) = (String::new(), NO_MODS.to_owned());
        Self { folder, found: false, applied, job: None, outcome: None }
    }
}

impl Installer {
    /// À appeler à chaque image : suit le dossier choisi et la fin du travail en cours.
    pub fn update(&mut self, folder: &str) {
        if let Some(result) = self.job.as_ref().and_then(|job| job.result.try_recv().ok()) {
            self.finish(result);
        }
        if self.job.is_none() && self.folder != folder.trim() {
            self.folder = folder.trim().to_owned();
            self.outcome = None;
            self.reload();
        }
    }

    fn reload(&mut self) {
        let root = Path::new(&self.folder);
        self.found = game::is_game(root);
        self.applied = NO_MODS.to_owned();
        if self.found {
            match Journal::load(root) {
                Ok(journal) => self.applied = journal.signature,
                Err(e) => self.outcome = Some(Err(e)),
            }
        }
    }

    pub fn progress(&self) -> Option<&Progress> {
        self.job.as_ref().map(|job| &*job.progress)
    }

    /// La bibliothèque demande autre chose que ce qui est dans le jeu.
    pub fn pending(&self, library: &Library) -> bool {
        signature(library) != self.applied
    }

    pub fn start(&mut self, ctx: &egui::Context, library: &Library) {
        let wanted: Vec<Wanted> = library
            .mods
            .iter()
            .filter(|m| m.enabled)
            .map(|m| Wanted {
                name: m.info.name.clone(),
                path: storage::archive_path(m.id),
                options: m.options.clone(),
            })
            .collect();
        let (sender, result) = channel();
        let progress = Arc::new(Progress::default());
        self.job = Some(Job { progress: progress.clone(), result });
        self.outcome = None;
        let (root, signature, ctx) = (self.folder.clone(), signature(library), ctx.clone());
        thread::spawn(move || {
            let root = Path::new(&root);
            let _ = sender.send(if game::is_running(root) {
                Err(tx().err_running.to_owned())
            } else {
                deploy(root, &wanted, &signature, &progress)
            });
            ctx.request_repaint();
        });
    }

    /// Fermer l'appli attend la fin de l'écriture en cours.
    pub fn wait(&mut self) {
        if let Some(result) = self.job.as_ref().and_then(|job| job.result.recv().ok()) {
            self.finish(result);
        }
    }

    fn finish(&mut self, result: Result<Report, String>) {
        self.job = None;
        self.reload();
        self.outcome = Some(result.map(|report| {
            // Pour les auteurs de mods ; sans ce fichier, rien n'est perdu.
            let _ = fs::write(storage::data_dir().join("journal.txt"), report.log.join("\n"));
            let mut lines = vec![tx().applied.to_owned()];
            lines.extend(report.notices);
            lines
        }));
    }
}

/// Identifie les mods actifs, leur contenu et leurs options.
fn signature(library: &Library) -> String {
    let mods: Vec<_> = library
        .mods
        .iter()
        .filter(|m| m.enabled)
        .map(|m| {
            let manifest = m.info.manifest.as_ref();
            let options = manifest.map(|manifest| manifest.values(&m.options));
            (manifest.map_or(m.info.name.as_str(), |manifest| &manifest.id), m.info.digest, options)
        })
        .collect();
    serde_json::to_string(&mods).expect("toujours sérialisable")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_pending_without_mods() {
        assert!(!Installer::default().pending(&Library::default()));
    }
}
