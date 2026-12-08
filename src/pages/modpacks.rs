//! Modpacks : la liste des packs à gauche, le contenu du pack choisi à droite.

use eframe::egui::{
    self, pos2,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
    vec2, Align, Color32, Frame, Layout, Margin, Popup, PopupCloseBehavior, RichText, ScrollArea,
    Sense, SidePanel, TextEdit, Ui, WidgetInfo, WidgetType,
};

use crate::{
    i18n::{count_mods, fill, format_size, tx},
    library::{Library, ModId, PackId, PackState},
    theme, widgets,
};

#[derive(Default)]
pub struct ModpacksPage {
    current: Option<PackId>,
    confirm_delete: Option<PackId>,
    focus_name: bool,
    search: String,
}

impl ModpacksPage {
    pub fn create(&mut self, library: &mut Library) {
        self.current = Some(library.add_pack(tx().new_pack, Vec::new()));
        self.focus_name = true;
    }

    /// Renvoie le mod à ouvrir si on a cliqué dessus.
    pub fn show(&mut self, ui: &mut Ui, library: &mut Library) -> Option<ModId> {
        if self.current.is_none_or(|id| library.pack(id).is_none()) {
            self.current = library.packs.first().map(|p| p.id);
        }

        let Some(current) = self.current else {
            ui.label(tx().no_packs);
            ui.label(RichText::new(tx().packs_help).color(theme::MUTED));
            return None;
        };

        SidePanel::left("packs")
            .exact_width(264.0)
            .resizable(false)
            .frame(Frame::new().inner_margin(Margin { right: 16, ..Margin::ZERO }))
            .show_inside(ui, |ui| self.pack_list(ui, library));

        let open = Frame::new()
            .inner_margin(Margin { left: 24, ..Margin::ZERO })
            .show(ui, |ui| self.pack_detail(ui, library, current))
            .inner;

        self.delete_dialog(ui, library);
        open
    }

    fn pack_list(&mut self, ui: &mut Ui, library: &mut Library) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let packs: Vec<_> = library
            .packs
            .iter()
            .map(|p| (p.id, p.name.clone(), p.mods.clone(), library.pack_state(p)))
            .collect();

        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (id, name, mods, state) in packs {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
                let response = ui.interact(rect, ui.id().with(("pack", id)), Sense::click());
                let selected = self.current == Some(id);
                response.widget_info(|| {
                    WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, &name)
                });
                let fill = if selected {
                    theme::SELECTED
                } else if response.contains_pointer() {
                    theme::HOVER
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, theme::RADIUS, fill);

                let mut text = rect.shrink2(vec2(12.0, 8.0));
                text.max.x -= 46.0;
                let (top, bottom) = text.split_top_bottom_at_fraction(0.54);
                widgets::cell(ui, top, widgets::pack_name(&name), theme::strong(14.0), theme::TEXT);
                let summary = summary(mods.len(), state);
                widgets::cell(ui, bottom, &summary, theme::body(13.0), theme::MUTED);

                let center = pos2(rect.right() - 29.0, rect.center().y);
                pack_toggle(ui, library, center, id, &name, &mods, state);
                widgets::focus_ring(ui, &response, rect.shrink(3.0));
                if response.clicked() {
                    self.current = Some(id);
                }
            }
        });
    }

    fn pack_detail(&mut self, ui: &mut Ui, library: &mut Library, id: PackId) -> Option<ModId> {
        let pack = library.pack_mut(id)?;

        ui.horizontal(|ui| {
            let width = (ui.available_width() - 110.0).max(80.0);
            let name = ui.add(
                TextEdit::singleline(&mut pack.name)
                    .id_salt(("pack-name", id))
                    .font(theme::strong(16.0))
                    .hint_text(tx().pack_name)
                    .margin(Margin::symmetric(10, 5))
                    .desired_width(width - 20.0),
            );
            if std::mem::take(&mut self.focus_name) {
                name.request_focus();
                select_all(ui.ctx(), name.id, &pack.name);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tx().delete).clicked() {
                    self.confirm_delete = Some(id);
                }
            });
        });
        ui.add_space(6.0);

        let mods = pack.mods.clone();
        ui.horizontal(|ui| {
            let total: u64 = mods.iter().filter_map(|m| library.get(*m)).map(|m| m.info.size).sum();
            let label = if mods.is_empty() {
                tx().pack_empty.to_owned()
            } else {
                format!("{}, {}", count_mods(mods.len()), format_size(total))
            };
            ui.label(RichText::new(label).color(theme::MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.add_mods_menu(ui, library, id);
            });
        });
        ui.add_space(4.0);

        ui.spacing_mut().item_spacing.y = 0.0;
        let mut open = None;
        ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
            for mod_id in mods {
                if pack_mod_row(ui, library, id, mod_id) {
                    open = Some(mod_id);
                }
            }
        });
        open
    }

    fn add_mods_menu(&mut self, ui: &mut Ui, library: &mut Library, pack: PackId) {
        let button = ui.button(tx().add_mods);
        if button.clicked() {
            self.search.clear();
        }
        Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(280.0);
            let search = widgets::search_field(ui, &mut self.search, tx().search, 280.0);
            if button.clicked() {
                search.request_focus();
            }
            let in_pack = library.pack(pack).map(|p| p.mods.clone()).unwrap_or_default();
            let mut choices: Vec<_> = library
                .mods
                .iter()
                .filter(|m| {
                    !in_pack.contains(&m.id) && widgets::matches(&m.info.name, &self.search)
                })
                .map(|m| (m.id, m.info.name.clone()))
                .collect();
            choices.sort_by_key(|(_, name)| name.to_lowercase());

            if choices.is_empty() {
                ui.label(RichText::new(tx().nothing_to_add).color(theme::MUTED));
            }
            ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                    for (id, name) in choices {
                        if ui.button(name).clicked() {
                            library.add_to_pack(pack, &[id]);
                        }
                    }
                });
            });
        });
    }

    fn delete_dialog(&mut self, ui: &Ui, library: &mut Library) {
        let Some(id) = self.confirm_delete else { return };
        let name = library.pack(id).map(|p| p.name.clone()).unwrap_or_default();
        let question = fill(tx().delete_q, &[("name", widgets::pack_name(&name))]);
        match widgets::confirm(ui, &question, tx().delete_pack_help, tx().delete) {
            Some(true) => {
                library.remove_pack(id);
                self.confirm_delete = None;
            }
            Some(false) => self.confirm_delete = None,
            None => {}
        }
    }
}

/// Vrai si on a cliqué sur la ligne pour ouvrir le mod.
fn pack_mod_row(ui: &mut Ui, library: &mut Library, pack: PackId, id: ModId) -> bool {
    let Some(m) = library.get(id) else { return false };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    let row = ui.interact(rect, ui.id().with(("row", id)), Sense::click());
    row.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &m.info.name));
    if row.contains_pointer() {
        ui.painter().rect_filled(rect, 0, theme::HOVER);
    }
    widgets::hline(ui, rect);

    let color = if m.enabled { theme::TEXT } else { theme::MUTED };
    let mut name = rect;
    name.min.x += 58.0;
    name.max.x -= 80.0;
    widgets::cell(ui, name, &m.info.name, theme::strong(14.0), color);

    widgets::focus_ring(ui, &row, rect.shrink(3.0));
    widgets::mod_toggle(ui, library, id, pos2(rect.left() + 27.0, rect.center().y));

    let mut remove = rect;
    remove.min.x = rect.right() - 62.0;
    let response = ui.interact(remove, ui.id().with(("remove", id)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tx().remove));
    let color = if response.hovered() { theme::TEXT } else { theme::MUTED };
    widgets::cell(ui, remove, tx().remove, theme::body(14.0), color);
    widgets::focus_ring(ui, &response, remove.shrink(4.0));
    if response.clicked() {
        if let Some(pack) = library.pack_mut(pack) {
            pack.mods.retain(|m| *m != id);
        }
    }
    row.clicked()
}

/// Un pack partiel s'active en entier au premier clic.
fn pack_toggle(
    ui: &mut Ui,
    library: &mut Library,
    center: egui::Pos2,
    id: PackId,
    name: &str,
    mods: &[ModId],
    state: PackState,
) {
    let toggle_id = ui.id().with(("pack-toggle", id));
    let label = format!("{} {name}", tx().enable);
    if widgets::toggle(ui, center, toggle_id, state, &label).clicked() {
        library.set_enabled(mods, state != PackState::On);
    }
}

/// Sélectionne tout le texte d'un champ, pour pouvoir taper par-dessus.
fn select_all(ctx: &egui::Context, field: egui::Id, text: &str) {
    let mut state = TextEditState::load(ctx, field).unwrap_or_default();
    let end = CCursor::new(text.chars().count());
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
    state.store(ctx, field);
}

fn summary(count: usize, state: PackState) -> String {
    let state = match state {
        PackState::Empty => return tx().state_empty.to_owned(),
        PackState::Off => tx().state_off,
        PackState::Partial => tx().state_partial,
        PackState::On => tx().state_on,
    };
    format!("{}, {state}", count_mods(count))
}
