//! Accueil : ce qui est installé, en deux onglets (mods et modpacks).

use eframe::egui::{Align, Label, Layout, RichText, Sense, Ui, WidgetInfo, WidgetType};

use super::{modpacks::ModpacksPage, mods::ModsPage};
use crate::{
    i18n::{fill, tx},
    import::Importer,
    library::{Library, ModId},
    storage::View,
    theme, widgets,
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Mods,
    Modpacks,
}

#[derive(Default)]
pub struct HomePage {
    tab: Tab,
    mods: ModsPage,
    modpacks: ModpacksPage,
}

impl HomePage {
    /// Renvoie le mod à ouvrir si on a cliqué dessus.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        importer: &mut Importer,
        view: &mut View,
    ) -> Option<ModId> {
        ui.horizontal(|ui| {
            self.tab(ui, Tab::Mods, tx().mods);
            ui.add_space(10.0);
            self.tab(ui, Tab::Modpacks, tx().modpacks);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match self.tab {
                Tab::Mods => {
                    if widgets::primary_button(ui, tx().import).clicked() {
                        importer.pick(ui.ctx());
                    }
                    if !library.mods.is_empty() {
                        ui.add_space(6.0);
                        let on = library.enabled_count().to_string();
                        let all = library.mods.len().to_string();
                        let count = fill(tx().enabled_of, &[("on", &on), ("all", &all)]);
                        ui.label(RichText::new(count).color(theme::MUTED));
                    }
                }
                Tab::Modpacks => {
                    if widgets::primary_button(ui, tx().new_pack).clicked() {
                        self.modpacks.create(library);
                    }
                }
            });
        });
        ui.add_space(8.0);

        if let Some(status) = importer.status() {
            ui.horizontal(|ui| {
                if importer.busy() {
                    ui.spinner();
                } else if ui.button(tx().close).clicked() {
                    importer.messages.clear();
                }
                ui.add(Label::new(status).wrap());
            });
            ui.add_space(6.0);
        }

        match self.tab {
            Tab::Mods => self.mods.show(ui, library, view),
            Tab::Modpacks => self.modpacks.show(ui, library),
        }
    }

    fn tab(&mut self, ui: &mut Ui, tab: Tab, label: &str) {
        let selected = self.tab == tab;
        let color = if selected { theme::TEXT } else { theme::MUTED };
        let text = RichText::new(label).heading().color(color);
        let response = ui.add(Label::new(text).sense(Sense::click()));
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label)
        });
        widgets::focus_ring(ui, &response, response.rect.expand(2.0));
        if response.clicked() {
            self.tab = tab;
        }
    }
}
