//! La page d'un mod : ce qu'il annonce, ses options et ses fichiers.

use eframe::egui::{
    vec2, Align, ComboBox, DragValue, Label, Layout, Margin, RichText, ScrollArea, Sense, TextEdit,
    TextureHandle, Ui,
};

use crate::{
    i18n::{fill, format_size, tx},
    images,
    library::{Library, ModId},
    manifest::{Kind, Manifest, ModOption, OptionValue, OptionValues},
    theme, widgets,
};

#[derive(Default)]
pub struct ModPage {
    confirm: bool,
    /// Chargée à la première image ; `Some(None)` si le mod n'en a pas.
    banner: Option<Option<TextureHandle>>,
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
        ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
            let banner = self.banner.get_or_insert_with(|| images::mod_banner(ui.ctx(), id));
            if let Some(banner) = banner {
                let size = images::fit(banner, vec2(ui.available_width().min(900.0), 225.0));
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                images::paint(ui, banner, rect);
                ui.add_space(8.0);
            }
            ui.add(Label::new(RichText::new(&info.name).font(theme::title(32.0))).wrap());
            ui.horizontal(|ui| {
                let mut line = format_size(info.size);
                if let Some(manifest) = &info.manifest {
                    let version = fill(tx().version, &[("version", &manifest.version)]);
                    line = format!("{version}, {line}");
                    if !manifest.authors.is_empty() {
                        let by = fill(tx().by, &[("authors", &manifest.authors.join(", "))]);
                        line = format!("{line}, {by}");
                    }
                }
                ui.label(RichText::new(line).color(theme::MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tx().uninstall).clicked() {
                        self.confirm = true;
                    }
                    let (rect, _) = ui.allocate_exact_size(vec2(50.0, 32.0), Sense::hover());
                    widgets::mod_toggle(ui, library, id, rect.center());
                });
            });
            ui.add_space(8.0);

            match (&info.manifest, library.get_mut(id)) {
                (Some(manifest), Some(m)) => {
                    about(ui, manifest);
                    if !manifest.options.is_empty() {
                        options(ui, manifest, &mut m.options);
                    }
                }
                _ => drop(ui.label(RichText::new(tx().not_a_mod).color(theme::ERROR))),
            }
            ui.add_space(16.0);

            let title = format!("{} ({})", tx().files, info.file_count);
            ui.label(RichText::new(title).font(theme::strong(15.0)));
            ui.add_space(4.0);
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

fn about(ui: &mut Ui, manifest: &Manifest) {
    if !manifest.description.is_empty() {
        ui.add(Label::new(&manifest.description).wrap());
    }
    let mut notes = Vec::new();
    if !manifest.tested {
        notes.push(tx().untested.to_owned());
    }
    if let Some(dll) = &manifest.dll {
        let added: Vec<&str> = dll.added.iter().map(|dll| dll.file.as_str()).collect();
        if !added.is_empty() {
            notes.push(fill(tx().has_native, &[("dll", &added.join(", "))]));
        }
        if !dll.patched.is_empty() {
            notes.push(fill(tx().patches, &[("dll", &dll.patched.join(", "))]));
        }
    }
    for note in notes {
        ui.add(Label::new(RichText::new(note).color(theme::MUTED)).wrap());
    }
}

fn options(ui: &mut Ui, manifest: &Manifest, chosen: &mut OptionValues) {
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tx().options).font(theme::strong(15.0)));
        if !chosen.is_empty() && ui.button(tx().defaults).clicked() {
            chosen.clear();
        }
    });
    ui.add_space(4.0);
    for (name, option) in &manifest.options {
        let label = if option.description.is_empty() { name } else { &option.description };
        // Une touche en cours de frappe n'est pas encore valide : on montre ce qui est tapé.
        let mut value = chosen.get(name).unwrap_or(&option.default).clone();
        let before = value.clone();
        ui.horizontal(|ui| {
            option_field(ui, name, option, &mut value);
            let valid = option.accept(&value).is_some();
            let color = if valid { theme::TEXT } else { theme::ERROR };
            ui.add(Label::new(RichText::new(label).color(color)).wrap());
        });
        if value == option.default {
            chosen.remove(name);
        } else if value != before {
            chosen.insert(name.clone(), value);
        }
    }
}

fn option_field(ui: &mut Ui, name: &str, option: &ModOption, value: &mut OptionValue) {
    const WIDTH: f32 = 130.0;
    // Une mise à jour du mod a pu changer le type de l'option.
    if std::mem::discriminant(value) != std::mem::discriminant(&option.default) {
        *value = option.default.clone();
    }
    let (min, max) = (option.min.unwrap_or(f64::MIN), option.max.unwrap_or(f64::MAX));
    match value {
        OptionValue::Bool(on) => {
            ui.allocate_ui_with_layout(
                vec2(WIDTH, 28.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(WIDTH);
                    ui.checkbox(on, "");
                },
            );
        }
        OptionValue::Int(n) => {
            let range = min.ceil() as i64..=max.floor() as i64;
            ui.add_sized([WIDTH, 28.0], DragValue::new(n).range(range));
        }
        OptionValue::Real(n) => {
            ui.add_sized([WIDTH, 28.0], DragValue::new(n).range(min..=max).speed(0.5));
        }
        OptionValue::Text(text) if option.kind == Kind::Choice => {
            ComboBox::from_id_salt(name).width(WIDTH).selected_text(text.as_str()).show_ui(
                ui,
                |ui| {
                    for choice in &option.choices {
                        ui.selectable_value(text, choice.clone(), choice);
                    }
                },
            );
        }
        OptionValue::Text(text) => {
            let field = TextEdit::singleline(text).vertical_align(Align::Center);
            ui.add_sized([WIDTH, 28.0], field.margin(Margin::symmetric(10, 4)));
        }
    }
}
