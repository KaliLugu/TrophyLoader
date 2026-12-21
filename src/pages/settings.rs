use std::path::Path;

use eframe::egui::{Margin, RichText, TextEdit, Ui};

use crate::{
    i18n::{set_lang, tx, Lang},
    storage::Settings,
    theme,
};

/// `found` : le jeu est bien dans le dossier choisi.
pub fn show(ui: &mut Ui, settings: &mut Settings, found: bool) {
    ui.heading(tx().settings);
    ui.add_space(18.0);

    ui.label(RichText::new(tx().game_folder).font(theme::strong(14.0)));
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 120.0).min(520.0);
        ui.add(
            TextEdit::singleline(&mut settings.game_folder)
                .hint_text(RichText::new(tx().game_folder_hint).color(theme::MUTED))
                .margin(Margin::symmetric(10, 7))
                .desired_width(width - 20.0),
        );
        if ui.button(tx().browse).clicked() {
            let mut dialog = rfd::FileDialog::new().set_title(tx().game_folder);
            if Path::new(&settings.game_folder).is_dir() {
                dialog = dialog.set_directory(&settings.game_folder);
            }
            if let Some(folder) = dialog.pick_folder() {
                settings.game_folder = folder.to_string_lossy().into_owned();
            }
        }
    });
    let folder = settings.game_folder.trim();
    if !folder.is_empty() && !Path::new(folder).is_dir() {
        ui.label(RichText::new(tx().folder_missing).color(theme::ERROR));
    } else if !folder.is_empty() && !found {
        ui.label(RichText::new(tx().folder_not_game).color(theme::ERROR));
    }
    ui.add_space(24.0);

    ui.label(RichText::new(tx().language).font(theme::strong(14.0)));
    ui.horizontal(|ui| {
        for (lang, label) in Lang::ALL {
            if ui.selectable_value(&mut settings.lang, lang, label).clicked() {
                set_lang(lang);
            }
        }
    });
}
