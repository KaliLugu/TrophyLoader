//! Page dédiée au Ghostrider mod : installation et mises à jour.

use std::{sync::atomic::Ordering, time::Duration};

use eframe::egui::{
    vec2, Align, Button, Frame, Layout, Margin, RichText, ScrollArea, TextureHandle, Ui,
};

use crate::{
    fetch::Version,
    i18n::{fill, format_size, tx},
    library::Library,
    release::{Status, Updater, ID, NAME},
    theme, widgets,
};

pub fn show(ui: &mut Ui, banner: Option<&TextureHandle>, library: &Library, updater: &mut Updater) {
    // Une seule vérification automatique par lancement.
    if matches!(updater.status, Status::Idle) {
        updater.check(ui.ctx());
    }
    let installed = library.find(ID).and_then(|m| m.release.as_ref());

    let viewport = ui.available_height();
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        if let Some(banner) = banner {
            widgets::hero(ui, banner, NAME, viewport - 130.0);
        }
        Frame::new().inner_margin(Margin::symmetric(28, 18)).show(ui, |ui| {
            if banner.is_none() {
                ui.label(RichText::new(NAME).font(theme::title(32.0)));
                ui.add_space(6.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.spacing_mut().button_padding = vec2(18.0, 11.0);
                action(ui, installed, updater);
                ui.add_space(20.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_max_width(ui.available_width().min(500.0));
                    ui.label(RichText::new(tx().ghost_text).size(15.0).line_height(Some(23.0)));
                    if let Some(version) = installed {
                        let up_to_date =
                            matches!(&updater.status, Status::Ready(r) if r.version == *version);
                        let text = if up_to_date { tx().up_to_date } else { tx().installed };
                        let text = fill(text, &[("version", &version.tag)]);
                        ui.label(RichText::new(text).color(theme::MUTED));
                    }
                    if let Status::Failed(error) = &updater.status {
                        ui.label(RichText::new(error).color(theme::ERROR));
                    }
                });
            });
        });
    });
}

fn action(ui: &mut Ui, installed: Option<&Version>, updater: &mut Updater) {
    match &updater.status {
        Status::Idle | Status::Checking => {
            ui.add_enabled(false, Button::new(tx().checking));
        }
        Status::Downloading { done, size } => {
            let percent = done.load(Ordering::Relaxed) * 100 / (*size).max(1);
            let text = fill(tx().downloading, &[("n", &percent.to_string())]);
            ui.add_enabled(false, Button::new(text));
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        Status::Failed(_) => {
            if ui.button(tx().retry).clicked() {
                updater.check(ui.ctx());
            }
        }
        Status::Ready(release) if installed == Some(&release.version) => {
            if ui.button(tx().check_updates).clicked() {
                updater.check(ui.ctx());
            }
        }
        Status::Ready(release) => {
            let text = if installed.is_some() { tx().update_to } else { tx().install };
            let size = format_size(release.size);
            let text = fill(text, &[("version", &release.version.tag), ("size", &size)]);
            if widgets::red_button(ui, &text).clicked() {
                let release = release.clone();
                updater.install(ui.ctx(), release);
            }
        }
    }
}
