//! Page dédiée au Ghostrider mod.
//!
//! À faire : installer la dernière release de
//! <https://github.com/KaliLugu/ghostrider-tt3mods> (dépôt encore vide).

use eframe::egui::{
    vec2, Align, Button, Frame, Layout, Margin, RichText, ScrollArea, TextureHandle, Ui,
};

use crate::{i18n::tx, theme, widgets};

pub const NAME: &str = "Ghostrider mod";

pub fn show(ui: &mut Ui, banner: Option<&TextureHandle>) {
    let viewport = ui.available_height();
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        if let Some(banner) = banner {
            widgets::hero(ui, banner, NAME, viewport - 110.0);
        }
        Frame::new().inner_margin(Margin::symmetric(28, 18)).show(ui, |ui| {
            if banner.is_none() {
                ui.label(RichText::new(NAME).font(theme::title(32.0)));
                ui.add_space(6.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.spacing_mut().button_padding = vec2(18.0, 11.0);
                ui.add_enabled(false, Button::new(tx().coming_soon));
                ui.add_space(20.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_max_width(ui.available_width().min(500.0));
                    ui.label(RichText::new(tx().ghost_text).size(15.0).line_height(Some(23.0)));
                });
            });
        });
    });
}
