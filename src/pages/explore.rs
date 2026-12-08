//! Recherche de mods dans une base en ligne : un `index.json` dans un dépôt Git.
//! Le dépôt n'existe pas encore, la page affiche donc l'erreur.

use std::{
    sync::mpsc::{channel, Receiver},
    thread,
};

use eframe::egui::{self, Label, RichText, Ui};

use crate::{
    i18n::{fill, tx},
    net, theme, widgets,
};

const INDEX_URL: &str = "https://raw.githubusercontent.com/trophy-loader/mods-db/main/index.json";

#[derive(Clone)]
enum Outcome {
    /// Le fichier répond, mais sa lecture reste à écrire.
    Found,
    RepoMissing,
    Unreachable(String),
}

#[derive(Default)]
enum Status {
    #[default]
    Idle,
    Loading(Receiver<Outcome>),
    Done(Outcome),
}

#[derive(Default)]
pub struct ExplorePage {
    status: Status,
}

impl ExplorePage {
    pub fn show(&mut self, ui: &mut Ui) {
        if let Status::Idle = self.status {
            self.status = Status::Loading(fetch(ui.ctx().clone()));
        }
        if let Status::Loading(receiver) = &self.status {
            if let Ok(outcome) = receiver.try_recv() {
                self.status = Status::Done(outcome);
            }
        }

        ui.heading(tx().explore);
        ui.add_space(8.0);
        ui.add_enabled_ui(false, |ui| {
            widgets::search_field(ui, &mut String::new(), tx().search, 420.0);
        });
        ui.add_space(26.0);

        let outcome = match &self.status {
            Status::Done(outcome) => outcome.clone(),
            _ => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tx().db_loading);
                });
                return;
            }
        };
        let (title, color, detail) = match outcome {
            Outcome::Found => (tx().explore_wip, theme::TEXT, String::new()),
            Outcome::RepoMissing => {
                (tx().db_missing, theme::ERROR, fill(tx().db_missing_help, &[("code", "404")]))
            }
            Outcome::Unreachable(error) => (tx().db_unreachable, theme::ERROR, error),
        };
        ui.label(RichText::new(title).font(theme::strong(17.0)).color(color));
        if !detail.is_empty() {
            ui.add(Label::new(detail).wrap());
        }
        ui.add(Label::new(RichText::new(INDEX_URL).color(theme::MUTED)).wrap().selectable(true));
        ui.add_space(10.0);
        if ui.button(tx().retry).clicked() {
            self.status = Status::Idle;
        }
    }
}

fn fetch(ctx: egui::Context) -> Receiver<Outcome> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        let outcome = match net::download(INDEX_URL) {
            Ok(_) => Outcome::Found,
            Err(ureq::Error::StatusCode(404)) => Outcome::RepoMissing,
            Err(error) => Outcome::Unreachable(error.to_string()),
        };
        // L'appli a pu se fermer entre-temps.
        let _ = sender.send(outcome);
        ctx.request_repaint();
    });
    receiver
}
