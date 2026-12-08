//! Les quelques contrôles qu'egui n'a pas, ou pas comme on les veut.

use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Align, Align2, Button, Color32, FontId, Frame, Layout, Mesh,
    Modal, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextFormat, TextureHandle, Ui,
    WidgetInfo, WidgetType,
};

use crate::{
    i18n::tx,
    images,
    library::{Library, ModId, PackState},
    theme,
};

const TOGGLE: egui::Vec2 = vec2(34.0, 18.0);

/// Interrupteur marche/arrêt. `Partial` place le bouton au milieu.
pub fn toggle(
    ui: &mut Ui,
    center: egui::Pos2,
    id: egui::Id,
    state: PackState,
    label: &str,
) -> Response {
    let rect = Rect::from_center_size(center, TOGGLE);
    let usable = state != PackState::Empty;
    let sense = if usable { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect.expand2(vec2(6.0, 8.0)), id, sense);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, usable, state == PackState::On, label)
    });

    let target = match state {
        PackState::Empty | PackState::Off => 0.0,
        PackState::Partial => 0.5,
        PackState::On => 1.0,
    };
    let t = ui.ctx().animate_value_with_time(id.with("pos"), target, 0.1);

    let track = match state {
        PackState::Empty => theme::CONTROL,
        PackState::On if response.hovered() => theme::ACCENT_HOVER,
        PackState::On => theme::ACCENT,
        PackState::Partial => Color32::from_gray(0x60),
        _ if response.hovered() => theme::CONTROL_HOVER,
        _ => theme::CONTROL,
    };
    let knob = match state {
        PackState::Empty => theme::CONTROL_HOVER,
        PackState::Off => theme::MUTED,
        PackState::Partial => Color32::WHITE,
        PackState::On => Color32::BLACK,
    };
    let x = egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, t);
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS, track);
    painter.rect_filled(
        Rect::from_center_size(pos2(x, rect.center().y), vec2(12.0, 12.0)),
        2,
        knob,
    );
    focus_ring(ui, &response, rect);
    response
}

/// Interrupteur d'un mod.
pub fn mod_toggle(ui: &mut Ui, library: &mut Library, id: ModId, center: egui::Pos2) {
    let Some(m) = library.get(id) else { return };
    let enabled = m.enabled;
    let label = format!("{} {}", tx().enable, m.info.name);
    let toggle_id = ui.id().with(("toggle", id));
    if toggle(ui, center, toggle_id, enabled.into(), &label).clicked() {
        library.set_enabled(&[id], !enabled);
    }
}

/// Case à cocher dessinée à une position donnée. Le clic est géré par l'appelant.
pub fn paint_check(ui: &Ui, center: egui::Pos2, checked: bool, hovered: bool) {
    let rect = Rect::from_center_size(center, vec2(16.0, 16.0));
    let painter = ui.painter();
    if checked {
        painter.rect_filled(rect, 2, theme::ACCENT);
        painter.line(
            vec![center + vec2(-4.0, 0.0), center + vec2(-1.0, 3.5), center + vec2(4.5, -3.5)],
            Stroke::new(1.8, Color32::BLACK),
        );
    } else {
        let color = if hovered { theme::MUTED } else { theme::CONTROL_HOVER };
        painter.rect_stroke(rect, 2, Stroke::new(1.0, color), StrokeKind::Inside);
    }
}

pub fn focus_ring(ui: &Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            theme::RADIUS,
            Stroke::new(1.5, Color32::WHITE),
            StrokeKind::Inside,
        );
    }
}

/// Action principale d'un écran : noir sur blanc.
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    filled_button(ui, label, theme::ACCENT, theme::ACCENT_HOVER, Color32::BLACK)
}

/// Installation du Ghostrider mod et suppressions.
pub fn red_button(ui: &mut Ui, label: &str) -> Response {
    filled_button(ui, label, theme::RED, theme::RED_HOVER, Color32::WHITE)
}

fn filled_button(
    ui: &mut Ui,
    label: &str,
    fill: Color32,
    hover: Color32,
    text: Color32,
) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = fill;
        widgets.hovered.weak_bg_fill = hover;
        widgets.active.weak_bg_fill = fill;
        widgets.open.weak_bg_fill = hover;
        ui.add(Button::new(RichText::new(label).font(theme::strong(14.0)).color(text)))
    })
    .inner
}

/// Texte sur une ligne, centré verticalement et coupé par « … » s'il dépasse.
pub fn cell(ui: &Ui, rect: Rect, text: &str, font: FontId, color: Color32) {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.painter().layout_job(job);
    let pos = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), rect).min;
    ui.painter().galley(pos, galley, color);
}

pub fn hline(ui: &Ui, rect: Rect) {
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, theme::LINE));
}

pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    ui.add_sized(
        [width, 32.0],
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).color(theme::MUTED))
            .vertical_align(egui::Align::Center)
            .margin(egui::Margin::symmetric(10, 4)),
    )
}

pub fn matches(text: &str, query: &str) -> bool {
    text.to_lowercase().contains(&query.trim().to_lowercase())
}

pub fn pack_name(name: &str) -> &str {
    if name.trim().is_empty() {
        tx().unnamed
    } else {
        name
    }
}

/// Grande image en haut d'une page, entière, avec le titre en bas à gauche.
pub fn hero(ui: &mut Ui, texture: &TextureHandle, title: &str, max_height: f32) {
    let width = ui.available_width();
    let size = images::fit(texture, vec2(width, max_height.max(240.0)));
    let (rect, _) = ui.allocate_exact_size(vec2(width, size.y), Sense::hover());
    let image = images::paint(ui, texture, rect);

    // Le bas de l'image s'assombrit pour que le titre reste lisible.
    let shade = image.with_min_y(image.bottom() - (image.height() * 0.4).min(150.0));
    let mut mesh = Mesh::default();
    for (pos, alpha) in [
        (shade.left_top(), 0),
        (shade.right_top(), 0),
        (shade.right_bottom(), 220),
        (shade.left_bottom(), 220),
    ] {
        mesh.colored_vertex(pos, Color32::from_black_alpha(alpha));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);

    let bottom = image.bottom() - 18.0;
    let text = Rect::from_min_max(
        pos2(image.left() + 28.0, bottom - 42.0),
        pos2(rect.right() - 28.0, bottom),
    );
    cell(ui, text, title, theme::title(36.0), Color32::WHITE);
}

/// Demande de confirmation. `Some(true)` si confirmé, `Some(false)` si annulé.
pub fn confirm(ui: &Ui, question: &str, help: &str, action: &str) -> Option<bool> {
    let frame = Frame::window(ui.style()).inner_margin(20);
    let modal = Modal::new("confirm".into()).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        ui.label(RichText::new(question).font(theme::strong(17.0)));
        ui.label(RichText::new(help).color(theme::MUTED));
        ui.add_space(12.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if red_button(ui, action).clicked() {
                return Some(true);
            }
            ui.button(tx().cancel).clicked().then_some(false)
        })
        .inner
    });
    modal.inner.or(modal.should_close().then_some(false))
}
