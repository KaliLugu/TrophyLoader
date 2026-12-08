//! La page d'un mod : son nom, sa taille et ses fichiers.

use eframe::egui::{vec2, Align, Label, Layout, RichText, ScrollArea, Sense, Ui};

use crate::{
    i18n::{fill, format_size, tx},
    library::{Library, ModId},
    theme, widgets,
};

#[derive(Default)]
pub struct ModPage {
    confirm: bool,
}

pub enum Action {
    Back,
    Uninstall,
}

impl ModPage {
    pub fn show(&mut self, ui: &mut Ui, library: &mut Library, id: ModId) -> Option<Action> {
        let mut action = None;
        if ui.button(tx().back).clicked() {
            action = Some(Action::Back);
        }
        ui.add_space(10.0);

        let info = library.get(id)?.info.clone();
        ui.add(Label::new(RichText::new(&info.name).font(theme::title(32.0))).wrap());
        ui.horizontal(|ui| {
            ui.label(RichText::new(format_size(info.size)).color(theme::MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tx().uninstall).clicked() {
                    self.confirm = true;
                }
                let (rect, _) = ui.allocate_exact_size(vec2(50.0, 32.0), Sense::hover());
                widgets::mod_toggle(ui, library, id, rect.center());
            });
        });
        ui.add_space(16.0);

        let title = format!("{} ({})", tx().files, info.file_count);
        ui.label(RichText::new(title).font(theme::strong(15.0)));
        ui.add_space(4.0);
        ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
            for file in &info.files {
                ui.add(Label::new(RichText::new(file).size(13.0).color(theme::MUTED)).truncate());
            }
            let hidden = info.file_count.saturating_sub(info.files.len());
            if hidden > 0 {
                ui.label(fill(tx().more_files, &[("n", &hidden.to_string())]));
            }
        });

        if self.confirm {
            let question = fill(tx().uninstall_q, &[("name", &info.name)]);
            match widgets::confirm(ui, &question, tx().uninstall_help, tx().uninstall) {
                Some(true) => action = Some(Action::Uninstall),
                Some(false) => self.confirm = false,
                None => {}
            }
        }
        action
    }
}
