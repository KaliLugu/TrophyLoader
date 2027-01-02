//! Les règles de mise en page sont dans `docs/parametres.md`.

use std::{path::Path, sync::Arc};

use eframe::egui::{
    vec2, Align, Button, Color32, ComboBox, CornerRadius, FontId, Frame, Galley, Label, Layout,
    Margin, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder,
};

use crate::{
    i18n::{fill, set_lang, tx, Lang},
    launcher::Launcher,
    storage::Settings,
    theme, widgets,
};

const MAX_WIDTH: f32 = 760.0;
const PADDING: f32 = 16.0;
/// Tous les contrôles ont cette largeur, pour s'aligner d'une ligne à l'autre.
const CONTROL: f32 = 172.0;
const ROW_MIN: f32 = 60.0;

/// `found` : le jeu est bien dans le dossier choisi.
pub fn show(ui: &mut Ui, settings: &mut Settings, launcher: &mut Launcher, found: bool) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.set_max_width(ui.available_width().min(MAX_WIDTH));
        ui.heading(tx().settings);

        section(ui, tx().section_game, |ui| game_folder(ui, settings, found));
        section(ui, tx().section_app, |ui| {
            language(ui, settings);
            if launcher.available() {
                separator(ui);
                shortcut(ui, launcher);
            }
        });
        ui.add_space(28.0);
    });
}

fn game_folder(ui: &mut Ui, settings: &mut Settings, found: bool) {
    let folder = settings.game_folder.trim();
    let (help, color) = if !folder.is_empty() && !Path::new(folder).is_dir() {
        (tx().folder_missing, theme::ERROR)
    } else if !folder.is_empty() && !found {
        (tx().folder_not_game, theme::ERROR)
    } else {
        (tx().game_folder_help, theme::MUTED)
    };
    row(ui, tx().game_folder, help, color, |ui| {
        if control(ui, tx().browse) {
            let mut dialog = rfd::FileDialog::new().set_title(tx().game_folder);
            if Path::new(&settings.game_folder).is_dir() {
                dialog = dialog.set_directory(&settings.game_folder);
            }
            if let Some(folder) = dialog.pick_folder() {
                settings.game_folder = folder.to_string_lossy().into_owned();
            }
        }
    });
    let margin = Margin { left: PADDING as i8, right: PADDING as i8, top: 0, bottom: 14 };
    Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.add(
            TextEdit::singleline(&mut settings.game_folder)
                .hint_text(RichText::new(tx().game_folder_hint).color(theme::MUTED))
                .background_color(theme::BG)
                .margin(Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY),
        );
    });
}

fn language(ui: &mut Ui, settings: &mut Settings) {
    row(ui, tx().language, "", theme::MUTED, |ui| {
        let current = Lang::ALL.iter().find(|(lang, _)| *lang == settings.lang);
        ComboBox::from_id_salt("lang")
            .width(CONTROL)
            .selected_text(current.map_or("", |(_, label)| label))
            .show_ui(ui, |ui| {
                for (lang, label) in Lang::ALL {
                    if ui.selectable_value(&mut settings.lang, lang, label).clicked() {
                        set_lang(lang);
                    }
                }
            });
    });
}

fn shortcut(ui: &mut Ui, launcher: &mut Launcher) {
    let installed = launcher.installed();
    let title = if cfg!(windows) { tx().start_menu } else { tx().app_menu };
    let error = launcher.error.as_ref().map(|err| fill(tx().err_shortcut, &[("err", err)]));
    let help = error.as_deref().unwrap_or_default();
    let action = if installed { tx().shortcut_remove } else { tx().shortcut_create };
    if row(ui, title, help, theme::ERROR, |ui| control(ui, action)) {
        launcher.set(!installed);
    }
}

/// Un titre, puis ses réglages réunis dans un même cadre.
fn section(ui: &mut Ui, title: &str, rows: impl FnOnce(&mut Ui)) {
    ui.add_space(24.0);
    ui.label(RichText::new(title).font(theme::strong(15.0)));
    ui.add_space(4.0);
    Frame::new()
        .fill(theme::POPUP)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            rows(ui);
        });
}

fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    widgets::hline(ui, rect);
}

/// Un réglage : nom et explication (facultative) à gauche, un seul contrôle à droite. La
/// hauteur suit le texte, et le tout est centré verticalement.
fn row<T>(
    ui: &mut Ui,
    title: &str,
    help: &str,
    help_color: Color32,
    control: impl FnOnce(&mut Ui) -> T,
) -> T {
    let width = ui.available_width();
    let text_width = width - CONTROL - 3.0 * PADDING;
    let layout = |text: &str, font: FontId, color| -> Arc<Galley> {
        ui.painter().layout(text.to_owned(), font, color, text_width)
    };
    let title = layout(title, theme::body(14.0), theme::TEXT);
    let help = (!help.is_empty()).then(|| layout(help, theme::body(13.0), help_color));
    let text_height = title.size().y + help.as_ref().map_or(0.0, |help| 2.0 + help.size().y);

    let height = (text_height + 24.0).max(ROW_MIN);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let inner = rect.shrink2(vec2(PADDING, 0.0));

    let text = Rect::from_min_size(
        inner.left_center() - vec2(0.0, text_height / 2.0),
        vec2(text_width, text_height),
    );
    let mut left = ui.new_child(UiBuilder::new().max_rect(text));
    left.spacing_mut().item_spacing.y = 2.0;
    left.add(Label::new(title));
    if let Some(help) = help {
        left.add(Label::new(help));
    }

    let right = inner.with_min_x(inner.right() - CONTROL);
    let layout = Layout::right_to_left(Align::Center);
    control(&mut ui.new_child(UiBuilder::new().max_rect(right).layout(layout)))
}

fn control(ui: &mut Ui, label: &str) -> bool {
    ui.add(Button::new(label).min_size(vec2(CONTROL, 32.0))).clicked()
}
