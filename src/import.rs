//! Import des .zip, en arrière-plan : certains mods pèsent plusieurs Go.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};

use eframe::egui;

use crate::{
    archive,
    i18n::{fill, tx},
    library::{Library, ModInfo, Source},
    storage,
};

struct Ready {
    info: ModInfo,
    copy: PathBuf,
}

struct Job {
    number: u32,
    label: String,
}

pub struct Importer {
    sender: Sender<(u32, Result<Ready, String>)>,
    receiver: Receiver<(u32, Result<Ready, String>)>,
    jobs: Vec<Job>,
    next: u32,
    /// Résultats des derniers imports, affichés sur l'accueil.
    pub messages: Vec<String>,
}

impl Default for Importer {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self { sender, receiver, jobs: Vec::new(), next: 0, messages: Vec::new() }
    }
}

impl Importer {
    pub fn pick(&mut self, ctx: &egui::Context) {
        let files =
            rfd::FileDialog::new().set_title(tx().import).add_filter("ZIP", &["zip"]).pick_files();
        for path in files.unwrap_or_default() {
            self.start(ctx, path);
        }
    }

    pub fn start(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.next += 1;
        if self.jobs.is_empty() {
            self.messages.clear();
        }
        let number = self.next;
        let label = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.jobs.push(Job { number, label });

        let (sender, ctx) = (self.sender.clone(), ctx.clone());
        thread::spawn(move || {
            // L'appli a pu se fermer entre-temps : tant pis pour le résultat.
            let _ = sender.send((number, prepare(&path, number)));
            ctx.request_repaint();
        });
    }

    pub fn status(&self) -> Option<String> {
        match self.jobs.first() {
            Some(job) => Some(fill(tx().importing, &[("name", &job.label)])),
            None if self.messages.is_empty() => None,
            None => Some(self.messages.join("\n")),
        }
    }

    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// Range les imports terminés dans la bibliothèque. Vrai s'il y en a eu.
    pub fn poll(&mut self, library: &mut Library) -> bool {
        let mut changed = false;
        while let Ok((number, result)) = self.receiver.try_recv() {
            self.jobs.retain(|job| job.number != number);
            let message = result.and_then(|ready| finish(ready, library));
            self.messages.push(message.unwrap_or_else(|error| error));
            changed = true;
        }
        changed
    }
}

fn prepare(path: &Path, number: u32) -> Result<Ready, String> {
    let info = archive::read_info(path)?;
    let copy = storage::mods_dir().join(format!("import-{number}.tmp"));
    let copied = fs::create_dir_all(storage::mods_dir()).and_then(|()| fs::copy(path, &copy));
    if let Err(e) = copied {
        let _ = fs::remove_file(&copy);
        return Err(fill(tx().err_copy, &[("name", &info.name), ("err", &e.to_string())]));
    }
    Ok(Ready { info, copy })
}

fn finish(ready: Ready, library: &mut Library) -> Result<String, String> {
    let Ready { info, copy } = ready;
    let name = info.name.clone();
    let known = library.find_archive(&name).map(|m| m.id);
    let id = known.unwrap_or_else(|| library.add_mod(Source::Archive, info.clone(), true));

    if let Err(e) = fs::rename(&copy, storage::archive_path(id)) {
        let _ = fs::remove_file(&copy);
        if known.is_none() {
            library.remove_mod(id);
        }
        return Err(fill(tx().err_copy, &[("name", &name), ("err", &e.to_string())]));
    }
    if let Some(m) = library.find_archive(&name) {
        m.info = info;
    }

    let text = if known.is_some() { tx().updated } else { tx().imported };
    Ok(fill(text, &[("name", &name)]))
}
