//! Les parties du joueur : le dossier trouvé, une sauvegarde en un clic, et la liste.

use std::{
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver},
    thread,
};

use eframe::egui::{
    self, vec2, Align, Key, Label, Layout, Margin, RichText, ScrollArea, Sense, TextEdit, Ui,
};

use crate::{
    game,
    i18n::{fill, format_size, tx},
    saves::{self, Backup},
    storage::{self, Settings},
    theme, widgets,
};

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Restore,
    Delete,
}

#[derive(Default)]
pub struct SavesPage {
    /// Dossiers trouvés ; `None` tant qu'on n'a pas cherché.
    found: Option<Vec<PathBuf>>,
    backups: Vec<Backup>,
    name: String,
    /// Le dernier dossier choisi ne contenait pas de parties.
    refused: bool,
    confirm: Option<(Ask, Backup)>,
    job: Option<Receiver<Result<&'static str, String>>>,
    outcome: Option<Result<&'static str, String>>,
}

impl SavesPage {
    /// À l'ouverture de la page : les dossiers ont pu changer depuis.
    pub fn reload(&mut self) {
        self.found = None;
        self.refused = false;
        self.outcome = None;
    }

    /// Fermer l'appli attend la fin de la copie en cours.
    pub fn wait(&mut self) {
        if let Some(job) = self.job.take() {
            let _ = job.recv();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, settings: &mut Settings) {
        if let Some(result) = self.job.as_ref().and_then(|job| job.try_recv().ok()) {
            self.job = None;
            self.outcome = Some(result);
            self.backups = saves::list(&storage::saves_dir());
        }
        if self.found.is_none() {
            self.found = Some(saves::detect(Path::new(settings.game_folder.trim())));
            self.backups = saves::list(&storage::saves_dir());
        }
        let folder = self.folder(settings);

        ui.heading(tx().saves);
        ui.label(RichText::new(tx().saves_help).color(theme::MUTED));
        ui.add_space(18.0);
        self.folder_choice(ui, settings, folder.as_deref());
        ui.add_space(20.0);
        if let Some(folder) = &folder {
            self.backup_row(ui, settings, folder);
        }
        self.status(ui);
        ui.add_space(12.0);
        self.list(ui, folder.is_some());
        self.dialog(ui, settings, folder);
    }

    /// Le dossier choisi à la main, sinon le seul trouvé.
    fn folder(&self, settings: &Settings) -> Option<PathBuf> {
        if !settings.saves_folder.is_empty() {
            return saves::accept(Path::new(&settings.saves_folder));
        }
        match self.found.as_deref() {
            Some([only]) => Some(only.clone()),
            _ => None,
        }
    }

    fn folder_choice(&mut self, ui: &mut Ui, settings: &mut Settings, folder: Option<&Path>) {
        ui.label(RichText::new(tx().saves_folder).font(theme::strong(14.0)));
        if let Some(folder) = folder {
            ui.add(Label::new(folder.display().to_string()).wrap().selectable(true));
        } else {
            let found = self.found.as_deref().unwrap_or_default();
            let several = found.len() > 1;
            ui.label(if several { tx().saves_several } else { tx().saves_none_found });
            for path in found.iter().filter(|_| several) {
                if ui.button(path.display().to_string()).clicked() {
                    settings.saves_folder = path.to_string_lossy().into_owned();
                }
            }
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                if ui.button(tx().browse).clicked() {
                    self.browse(settings, folder);
                }
                if ui.button(tx().search_again).clicked() {
                    settings.saves_folder.clear();
                    self.reload();
                }
            });
        });
        if self.refused {
            ui.label(RichText::new(tx().saves_refused).color(theme::ERROR));
        }
    }

    fn browse(&mut self, settings: &mut Settings, folder: Option<&Path>) {
        let mut dialog = rfd::FileDialog::new().set_title(tx().saves_folder);
        if let Some(folder) = folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(chosen) = dialog.pick_folder() {
            let accepted = saves::accept(&chosen);
            self.refused = accepted.is_none();
            if let Some(folder) = accepted {
                settings.saves_folder = folder.to_string_lossy().into_owned();
            }
        }
    }

    fn backup_row(&mut self, ui: &mut Ui, settings: &Settings, folder: &Path) {
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            ui.horizontal(|ui| {
                let name = ui.add(
                    TextEdit::singleline(&mut self.name)
                        .hint_text(RichText::new(tx().backup_name).color(theme::MUTED))
                        .margin(Margin::symmetric(10, 7))
                        .char_limit(60)
                        .desired_width(300.0),
                );
                let enter = name.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if widgets::primary_button(ui, tx().backup_now).clicked() || enter {
                    let (folder, name) = (folder.to_owned(), std::mem::take(&mut self.name));
                    self.start(ui.ctx(), settings, move || {
                        saves::backup(&folder, &storage::saves_dir(), &name)
                            .map(|_| tx().backup_done)
                    });
                }
            });
        });
    }

    /// Le jeu écrit ses parties quand il veut : rien ne se fait tant qu'il tourne.
    fn start(
        &mut self,
        ctx: &egui::Context,
        settings: &Settings,
        work: impl FnOnce() -> Result<&'static str, String> + Send + 'static,
    ) {
        let (sender, receiver) = channel();
        self.job = Some(receiver);
        self.outcome = None;
        let (game, ctx) = (PathBuf::from(settings.game_folder.trim()), ctx.clone());
        thread::spawn(move || {
            let _ = sender.send(if game::is_running(&game) {
                Err(tx().err_saves_running.to_owned())
            } else {
                work()
            });
            ctx.request_repaint();
        });
    }

    fn status(&self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(32.0);
            match &self.outcome {
                _ if self.job.is_some() => {
                    ui.spinner();
                    ui.label(tx().working);
                }
                Some(Ok(text)) => drop(ui.label(*text)),
                Some(Err(error)) => drop(ui.label(RichText::new(error).color(theme::ERROR))),
                None => {}
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, can_restore: bool) {
        let place = storage::saves_dir().display().to_string();
        let title = if self.backups.is_empty() {
            tx().backups_none.to_owned()
        } else {
            fill(tx().backups_where, &[("path", &place)])
        };
        ui.add(Label::new(RichText::new(title).color(theme::MUTED)).wrap().selectable(true));
        ui.add_space(4.0);

        ui.spacing_mut().item_spacing.y = 0.0;
        let idle = self.job.is_none();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for backup in &self.backups {
                let size = vec2(ui.available_width(), 54.0);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                widgets::hline(ui, rect);

                let mut text = rect.shrink2(vec2(0.0, 8.0));
                text.max.x -= 230.0;
                let (top, bottom) = text.split_top_bottom_at_fraction(0.54);
                widgets::cell(ui, top, backup.title(), theme::strong(14.0), theme::TEXT);
                let size = format_size(backup.size);
                // Sans nom, la date est déjà le titre.
                let details = match backup.name.is_empty() {
                    true => size,
                    false => format!("{}, {size}", backup.date),
                };
                widgets::cell(ui, bottom, &details, theme::body(13.0), theme::MUTED);

                let buttons = egui::UiBuilder::new()
                    .id_salt(&backup.id)
                    .max_rect(rect.with_min_x(text.right()))
                    .layout(Layout::right_to_left(Align::Center));
                ui.scope_builder(buttons, |ui| {
                    ui.add_enabled_ui(idle, |ui| {
                        if ui.button(tx().delete).clicked() {
                            self.confirm = Some((Ask::Delete, backup.clone()));
                        }
                    });
                    ui.add_enabled_ui(idle && can_restore, |ui| {
                        if ui.button(tx().restore).clicked() {
                            self.confirm = Some((Ask::Restore, backup.clone()));
                        }
                    });
                });
            }
        });
    }

    fn dialog(&mut self, ui: &Ui, settings: &Settings, folder: Option<PathBuf>) {
        let Some((ask, backup)) = self.confirm.clone() else { return };
        let (question, help, action) = match ask {
            Ask::Restore => (tx().restore_q, tx().restore_help, tx().restore),
            Ask::Delete => (tx().delete_q, tx().delete_backup_help, tx().delete),
        };
        let question = fill(question, &[("name", backup.title())]);
        let Some(yes) = widgets::confirm(ui, &question, help, action) else { return };
        self.confirm = None;
        match ask {
            _ if !yes => {}
            Ask::Restore => {
                let Some(folder) = folder else { return };
                self.start(ui.ctx(), settings, move || {
                    saves::restore(&folder, &storage::saves_dir(), &backup.id)
                        .map(|_| tx().restore_done)
                });
            }
            Ask::Delete => {
                self.outcome = saves::delete(&storage::saves_dir(), &backup.id).err().map(Err);
                self.backups = saves::list(&storage::saves_dir());
            }
        }
    }
}
