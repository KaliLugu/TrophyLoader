//! Couleurs, polices et réglages généraux d'egui.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

/// Noir pur : sur un écran OLED, ces pixels sont éteints.
pub const BG: Color32 = Color32::BLACK;
pub const FIELD: Color32 = Color32::from_gray(0x14);
pub const HOVER: Color32 = Color32::from_gray(0x12);
pub const SELECTED: Color32 = Color32::from_gray(0x1e);
pub const POPUP: Color32 = Color32::from_gray(0x10);
pub const CONTROL: Color32 = Color32::from_gray(0x2a);
pub const CONTROL_HOVER: Color32 = Color32::from_gray(0x3a);
pub const LINE: Color32 = Color32::from_gray(0x20);

pub const TEXT: Color32 = Color32::from_gray(0xe8);
pub const MUTED: Color32 = Color32::from_gray(0x96);

/// Ce qui est actif est blanc, avec du noir dessus.
pub const ACCENT: Color32 = Color32::from_gray(0xe0);
pub const ACCENT_HOVER: Color32 = Color32::WHITE;

/// Rouge feu arrière, réservé à la page Ghostrider et aux suppressions.
pub const RED: Color32 = Color32::from_rgb(0xb8, 0x2a, 0x22);
pub const RED_HOVER: Color32 = Color32::from_rgb(0xcd, 0x36, 0x2c);

pub const ERROR: Color32 = Color32::from_rgb(0xf0, 0x8a, 0x80);

pub const RADIUS: u8 = 3;

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

pub fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}

pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, body(13.0)),
            (TextStyle::Body, body(14.0)),
            (TextStyle::Button, body(14.0)),
            (TextStyle::Heading, title(25.0)),
            (TextStyle::Monospace, FontId::monospace(14.0)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.interaction.selectable_labels = false;

        let v = &mut style.visuals;
        v.panel_fill = BG;
        v.window_fill = POPUP;
        v.window_stroke = Stroke::new(1.0, CONTROL_HOVER);
        v.window_corner_radius = CornerRadius::same(4);
        v.menu_corner_radius = CornerRadius::same(4);
        v.text_edit_bg_color = Some(FIELD);
        v.hyperlink_color = TEXT;
        v.selection.bg_fill = CONTROL_HOVER;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);

        for (w, fill) in [
            (&mut v.widgets.inactive, CONTROL),
            (&mut v.widgets.hovered, CONTROL_HOVER),
            (&mut v.widgets.active, CONTROL_HOVER),
            (&mut v.widgets.open, CONTROL_HOVER),
        ] {
            w.weak_bg_fill = fill;
            w.bg_fill = fill;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.0, TEXT);
            w.corner_radius = CornerRadius::same(RADIUS);
            w.expansion = 0.0;
        }
    });
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // Les polices d'egui restent en secours pour les glyphes absents d'Archivo.
    let fallback = fonts.families[&FontFamily::Proportional].clone();

    let files: [(&str, FontFamily, &'static [u8]); 3] = [
        (
            "Archivo",
            FontFamily::Proportional,
            include_bytes!("../assets/fonts/Archivo-Regular.ttf"),
        ),
        (
            "Archivo SemiBold",
            FontFamily::Name("strong".into()),
            include_bytes!("../assets/fonts/Archivo-SemiBold.ttf"),
        ),
        (
            "Archivo Title",
            FontFamily::Name("title".into()),
            include_bytes!("../assets/fonts/Archivo-Title.ttf"),
        ),
    ];
    for (name, family, bytes) in files {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut chain = vec![name.to_owned()];
        chain.extend(fallback.iter().cloned());
        fonts.families.insert(family, chain);
    }
    ctx.set_fonts(fonts);
}
