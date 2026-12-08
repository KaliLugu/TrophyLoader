//! La liste des mods installés, en lignes ou en grille.

use std::{cmp::Ordering, collections::HashSet};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Frame, Layout, Margin, Popup, Rect, RichText,
    ScrollArea, Sense, Stroke, TopBottomPanel, Ui, WidgetInfo, WidgetType,
};

use crate::{
    i18n::{fill, format_size, tx},
    library::{Library, Mod, ModId},
    storage::View,
    theme, widgets,
};

const ROW: f32 = 46.0;
const CARD_MIN_WIDTH: f32 = 220.0;
const CARD_HEIGHT: f32 = 100.0;
const GAP: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Filter {
    #[default]
    All,
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Column {
    #[default]
    Name,
    Packs,
    Size,
}

#[derive(Default)]
pub struct ModsPage {
    search: String,
    filter: Filter,
    sort: Column,
    descending: bool,
    selection: HashSet<ModId>,
}

/// Position des colonnes pour une largeur donnée.
struct Columns {
    check: f32,
    name: Rect,
    packs: Rect,
    size: Rect,
    toggle: f32,
}

impl Columns {
    fn new(row: Rect) -> Self {
        let toggle = row.right() - 25.0;
        let flexible = (row.width() - 36.0 - 80.0 - 60.0).max(0.0);
        let mut x = row.left() + 36.0;
        let mut next = |width: f32| {
            let rect = Rect::from_min_max(pos2(x, row.top()), pos2(x + width - 12.0, row.bottom()));
            x += width;
            rect
        };
        Self {
            check: row.left() + 16.0,
            name: next(flexible * 0.6),
            packs: next(flexible * 0.4),
            size: next(80.0),
            toggle,
        }
    }
}

impl ModsPage {
    /// Renvoie le mod à ouvrir si on a cliqué dessus.
    pub fn show(&mut self, ui: &mut Ui, library: &mut Library, view: &mut View) -> Option<ModId> {
        // Un mod désinstallé ailleurs ne doit pas rester sélectionné.
        self.selection.retain(|id| library.get(*id).is_some());
        if library.mods.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new(tx().no_mods).color(theme::MUTED));
            return None;
        }

        if !self.selection.is_empty() {
            self.selection_bar(ui, library);
        }
        self.toolbar(ui, view);
        ui.add_space(10.0);

        let rows = self.visible_rows(library);
        if rows.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new(tx().no_match).color(theme::MUTED));
            if ui.button(tx().show_all).clicked() {
                self.search.clear();
                self.filter = Filter::All;
            }
            return None;
        }
        match view {
            View::List => self.list(ui, library, &rows),
            View::Grid => self.grid(ui, library, &rows),
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, view: &mut View) {
        ui.horizontal(|ui| {
            widgets::search_field(ui, &mut self.search, tx().search_mods, 270.0);
            ui.add_space(6.0);
            for (filter, label) in [
                (Filter::All, tx().all),
                (Filter::Enabled, tx().enabled),
                (Filter::Disabled, tx().disabled),
            ] {
                ui.selectable_value(&mut self.filter, filter, label);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.selectable_value(view, View::Grid, tx().view_grid);
                ui.selectable_value(view, View::List, tx().view_list);
            });
        });
    }

    fn visible_rows(&self, library: &Library) -> Vec<ModId> {
        let mut rows: Vec<&Mod> = library
            .mods
            .iter()
            .filter(|m| match self.filter {
                Filter::All => true,
                Filter::Enabled => m.enabled,
                Filter::Disabled => !m.enabled,
            })
            .filter(|m| widgets::matches(&m.info.name, &self.search))
            .collect();

        rows.sort_by(|a, b| {
            let order = match self.sort {
                Column::Name => Ordering::Equal,
                Column::Packs => {
                    // Les mods sans pack passent après les autres.
                    let key = |m: &Mod| {
                        let packs = library.packs_of(m.id);
                        (packs.is_empty(), packs)
                    };
                    key(a).cmp(&key(b))
                }
                Column::Size => a.info.size.cmp(&b.info.size),
            };
            let order =
                order.then_with(|| a.info.name.to_lowercase().cmp(&b.info.name.to_lowercase()));
            if self.descending {
                order.reverse()
            } else {
                order
            }
        });
        rows.iter().map(|m| m.id).collect()
    }

    fn list(&mut self, ui: &mut Ui, library: &mut Library, rows: &[ModId]) -> Option<ModId> {
        self.header(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut open = None;
        ScrollArea::vertical().id_salt("list").auto_shrink(false).show_rows(
            ui,
            ROW,
            rows.len(),
            |ui, range| {
                for id in &rows[range] {
                    if self.row(ui, library, *id) {
                        open = Some(*id);
                    }
                }
            },
        );
        open
    }

    fn header(&mut self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
        let columns = Columns::new(rect);
        for (column, rect, label) in [
            (Column::Name, columns.name, tx().col_name),
            (Column::Packs, columns.packs, tx().modpacks),
            (Column::Size, columns.size, tx().col_size),
        ] {
            let response = ui.interact(rect, ui.id().with(("sort", column as u8)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
            let sorted = self.sort == column;
            let color = if sorted || response.hovered() { theme::TEXT } else { theme::MUTED };
            let text = ui.painter().text(
                rect.left_center(),
                Align2::LEFT_CENTER,
                label,
                theme::body(13.0),
                color,
            );
            if sorted {
                let tip = if self.descending { 2.0 } else { -2.0 };
                let center = text.right_center() + vec2(9.0, 1.0);
                ui.painter().line(
                    vec![
                        center + vec2(-3.5, -tip),
                        center + vec2(0.0, tip),
                        center + vec2(3.5, -tip),
                    ],
                    Stroke::new(1.3, color),
                );
            }
            widgets::focus_ring(ui, &response, rect.shrink(2.0));
            if response.clicked() {
                self.descending = sorted && !self.descending;
                self.sort = column;
            }
        }
        widgets::hline(ui, rect);
    }

    /// Vrai si on a cliqué sur la ligne pour ouvrir le mod.
    fn row(&mut self, ui: &mut Ui, library: &mut Library, id: ModId) -> bool {
        let Some(m) = library.get(id) else { return false };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let response = ui.interact(rect, ui.id().with(("row", id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &m.info.name));

        let fill = if self.selection.contains(&id) {
            theme::SELECTED
        } else if response.contains_pointer() {
            theme::HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 0, fill);
        widgets::hline(ui, rect);

        let columns = Columns::new(rect);
        let color = if m.enabled { theme::TEXT } else { theme::MUTED };
        widgets::cell(ui, columns.name, &m.info.name, theme::strong(14.0), color);
        for (rect, text) in
            [(columns.packs, library.packs_of(id)), (columns.size, format_size(m.info.size))]
        {
            widgets::cell(ui, rect, &text, theme::body(13.0), theme::MUTED);
        }
        widgets::focus_ring(ui, &response, rect.shrink(3.0));

        let y = rect.center().y;
        self.check(ui, library, id, pos2(columns.check, y), response.contains_pointer());
        widgets::mod_toggle(ui, library, id, pos2(columns.toggle, y));
        response.clicked()
    }

    fn grid(&mut self, ui: &mut Ui, library: &mut Library, mods: &[ModId]) -> Option<ModId> {
        let mut open = None;
        // La place de la barre de défilement, qui flotte par-dessus.
        let total = ui.available_width() - 10.0;
        let per_row = (((total + GAP) / (CARD_MIN_WIDTH + GAP)) as usize).max(1);
        let width = (total + GAP) / per_row as f32 - GAP;
        let size = vec2(width, CARD_HEIGHT);

        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        ScrollArea::vertical().id_salt("grid").auto_shrink(false).show_rows(
            ui,
            size.y,
            mods.len().div_ceil(per_row),
            |ui, range| {
                for line in mods.chunks(per_row).skip(range.start).take(range.len()) {
                    ui.horizontal(|ui| {
                        for id in line {
                            if self.card(ui, library, *id, size) {
                                open = Some(*id);
                            }
                        }
                    });
                }
            },
        );
        open
    }

    fn card(&mut self, ui: &mut Ui, library: &mut Library, id: ModId, size: egui::Vec2) -> bool {
        let Some(m) = library.get(id) else { return false };
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let response = ui.interact(rect, ui.id().with(("card", id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &m.info.name));

        let selected = self.selection.contains(&id);
        let fill =
            if selected || response.contains_pointer() { theme::SELECTED } else { theme::POPUP };
        ui.painter().rect_filled(rect, theme::RADIUS, fill);

        let mut label = rect.shrink2(vec2(14.0, 14.0));
        label.min.y = rect.bottom() - 56.0;
        label.max.x -= 44.0;
        let color = if m.enabled { theme::TEXT } else { theme::MUTED };
        let (top, bottom) = label.split_top_bottom_at_fraction(0.54);
        widgets::cell(ui, top, &m.info.name, theme::strong(14.0), color);
        widgets::cell(ui, bottom, &format_size(m.info.size), theme::body(12.0), theme::MUTED);
        widgets::focus_ring(ui, &response, rect.shrink(2.0));

        self.check(
            ui,
            library,
            id,
            rect.left_top() + vec2(22.0, 22.0),
            response.contains_pointer(),
        );
        widgets::mod_toggle(ui, library, id, pos2(rect.right() - 31.0, label.center().y));
        response.clicked()
    }

    fn check(&mut self, ui: &Ui, library: &Library, id: ModId, center: egui::Pos2, hovered: bool) {
        let Some(m) = library.get(id) else { return };
        let selected = self.selection.contains(&id);
        let area = Rect::from_center_size(center, vec2(34.0, 34.0));
        let response = ui.interact(area, ui.id().with(("check", id)), Sense::click());
        response.widget_info(|| {
            let label = format!("{} {}", tx().select, m.info.name);
            WidgetInfo::selected(WidgetType::Checkbox, true, selected, label)
        });
        widgets::paint_check(ui, center, selected, hovered);
        widgets::focus_ring(ui, &response, area.shrink(7.0));
        if response.clicked() && !self.selection.remove(&id) {
            self.selection.insert(id);
        }
    }

    fn selection_bar(&mut self, ui: &mut Ui, library: &mut Library) {
        let frame = Frame::new().inner_margin(Margin::symmetric(0, 12));
        TopBottomPanel::bottom("selection").frame(frame).show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                let ids: Vec<ModId> = self.selection.iter().copied().collect();
                ui.label(match ids.len() {
                    1 => tx().one_selected.to_owned(),
                    n => fill(tx().n_selected, &[("n", &n.to_string())]),
                });
                ui.add_space(8.0);

                let add = widgets::primary_button(ui, tx().add_to_pack);
                Popup::menu(&add).show(|ui| {
                    ui.set_min_width(190.0);
                    let packs: Vec<_> =
                        library.packs.iter().map(|p| (p.id, p.name.clone())).collect();
                    for (pack, name) in packs {
                        if ui.button(widgets::pack_name(&name)).clicked() {
                            library.add_to_pack(pack, &ids);
                            self.selection.clear();
                        }
                    }
                    ui.separator();
                    if ui.button(tx().new_pack).clicked() {
                        library.add_pack(tx().new_pack, ids.clone());
                        self.selection.clear();
                    }
                });

                if ui.button(tx().enable).clicked() {
                    library.set_enabled(&ids, true);
                }
                if ui.button(tx().disable).clicked() {
                    library.set_enabled(&ids, false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tx().clear_selection).clicked() {
                        self.selection.clear();
                    }
                });
            });
        });
    }
}
