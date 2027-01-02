//! Le store : les mods de la base, installés depuis les releases de leurs auteurs.

use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{channel, Receiver},
        Arc,
    },
    thread,
    time::Duration,
};

use eframe::egui::{
    self, vec2, Align, Button, Color32, Label, Layout, RichText, ScrollArea, Sense, Ui, WidgetInfo,
    WidgetType,
};

use crate::{
    catalog::{self, Details, Entry, State},
    fetch::{self, Downloaded},
    i18n::{fill, format_size, tx},
    images,
    library::Library,
    manifest::FORMAT,
    net, theme, widgets,
};

const ROW: f32 = 60.0;

enum Failure {
    Missing,
    Other(String),
}

#[derive(Default)]
enum Index {
    #[default]
    Idle,
    Loading(Receiver<Result<Vec<Entry>, Failure>>),
    Ready(Vec<Entry>),
    Failed(Failure),
}

enum Info {
    Loading(Receiver<Result<Details, String>>),
    Ready(Result<Details, String>),
}

struct Job {
    id: String,
    size: u64,
    done: Arc<AtomicU64>,
    result: Receiver<Result<Vec<Downloaded>, String>>,
}

#[derive(Default)]
pub struct ExplorePage {
    index: Index,
    search: String,
    /// Le mod dont la page est ouverte.
    open: Option<(Entry, Info)>,
    job: Option<Job>,
    error: Option<String>,
}

/// Fait le travail ailleurs que sur le thread de l'interface.
fn background<T: Send + 'static>(
    ctx: &egui::Context,
    work: impl FnOnce(&egui::Context) -> T + Send + 'static,
) -> Receiver<T> {
    let (sender, receiver) = channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        // L'appli a pu se fermer entre-temps.
        let _ = sender.send(work(&ctx));
        ctx.request_repaint();
    });
    receiver
}

fn load_index() -> Result<Vec<Entry>, Failure> {
    match net::download(&catalog::index_url()) {
        Ok(json) => catalog::parse(&json).map_err(Failure::Other),
        Err(ureq::Error::StatusCode(404)) => Err(Failure::Missing),
        Err(error) => Err(Failure::Other(error.to_string())),
    }
}

impl ExplorePage {
    /// Range le mod téléchargé dans la bibliothèque, même depuis une autre page. Vrai si
    /// quelque chose a changé.
    pub fn poll(&mut self, library: &mut Library) -> bool {
        let Some(job) = &self.job else { return false };
        let Ok(result) = job.result.try_recv() else { return false };
        let stored = result.and_then(|mods| fetch::store_all(mods, &job.id, library));
        self.error = stored.err();
        self.job = None;
        true
    }

    pub fn show(&mut self, ui: &mut Ui, library: &Library) {
        if let Index::Idle = self.index {
            self.index = Index::Loading(background(ui.ctx(), |_| load_index()));
        }
        if let Index::Loading(receiver) = &self.index {
            if let Ok(result) = receiver.try_recv() {
                self.index = result.map_or_else(Index::Failed, Index::Ready);
            }
        }

        let mut install = None;
        if self.open.is_some() {
            self.details(ui, library, &mut install);
        } else {
            ui.heading(tx().explore);
            ui.add_space(8.0);
            self.list(ui, library, &mut install);
        }
        if let Some(id) = install {
            self.install(ui.ctx(), id, library);
        }
    }

    /// Le mod dont la page est ouverte.
    pub fn opened(&self) -> Option<&Entry> {
        self.open.as_ref().map(|(entry, _)| entry)
    }

    /// Ouvre la page d'un mod, ou revient à la liste.
    pub fn open(&mut self, ctx: &egui::Context, entry: Option<Entry>) {
        if self.opened().map(|e| &e.id) == entry.as_ref().map(|e| &e.id) {
            return;
        }
        self.open = entry.map(|entry| {
            let wanted = entry.clone();
            let info = background(ctx, move |ctx| catalog::details(ctx, &wanted));
            (entry, Info::Loading(info))
        });
    }

    fn install(&mut self, ctx: &egui::Context, id: String, library: &Library) {
        let Index::Ready(entries) = &self.index else { return };
        let zips = catalog::downloads(entries, &id, library);
        let done = Arc::new(AtomicU64::new(0));
        let size = zips.iter().map(|zip| zip.size).sum();
        let progress = done.clone();
        let result = background(ctx, move |_| fetch::fetch("store", &zips, &progress));
        self.job = Some(Job { id, size, done, result });
        self.error = None;
    }

    fn list(&mut self, ui: &mut Ui, library: &Library, install: &mut Option<String>) {
        let entries = match &self.index {
            Index::Ready(entries) => entries,
            Index::Failed(failure) => {
                let (title, detail) = match failure {
                    Failure::Missing => {
                        (tx().db_missing, fill(tx().db_missing_help, &[("code", "404")]))
                    }
                    Failure::Other(error) => (tx().db_unreachable, error.clone()),
                };
                ui.add_space(18.0);
                ui.label(RichText::new(title).font(theme::strong(17.0)).color(theme::ERROR));
                ui.add(Label::new(detail).wrap());
                let url = RichText::new(catalog::index_url()).color(theme::MUTED);
                ui.add(Label::new(url).wrap().selectable(true));
                ui.add_space(10.0);
                if ui.button(tx().retry).clicked() {
                    self.index = Index::Idle;
                }
                return;
            }
            Index::Idle | Index::Loading(_) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tx().db_loading);
                });
                return;
            }
        };

        let mut refresh = false;
        ui.horizontal(|ui| {
            widgets::search_field(ui, &mut self.search, tx().search_mods, 320.0);
            refresh = ui.button(tx().refresh).clicked();
        });
        ui.add_space(6.0);
        error_label(ui, self.error.as_ref());

        let found: Vec<&Entry> = entries
            .iter()
            .filter(|entry| {
                let text = format!("{} {} {}", entry.name, entry.author, entry.tags.join(" "));
                widgets::matches(&text, &self.search)
            })
            .collect();
        if found.is_empty() {
            ui.add_space(14.0);
            let text = if entries.is_empty() { tx().db_empty } else { tx().no_match };
            ui.label(RichText::new(text).color(theme::MUTED));
        }
        let mut open = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, found.len(), |ui, range| {
            for entry in &found[range] {
                if row(ui, entry, library, self.job.as_ref(), install) {
                    open = Some((*entry).clone());
                }
            }
        });

        if open.is_some() {
            self.open(ui.ctx(), open);
        }
        if refresh {
            self.index = Index::Idle;
        }
    }

    fn details(&mut self, ui: &mut Ui, library: &Library, install: &mut Option<String>) {
        let back = ui.button(tx().back).clicked();
        ui.add_space(10.0);
        let Some((entry, info)) = &mut self.open else { return };
        if let Info::Loading(receiver) = info {
            if let Ok(details) = receiver.try_recv() {
                *info = Info::Ready(details);
            }
        }
        ScrollArea::vertical().id_salt(&entry.id).auto_shrink(false).show(ui, |ui| {
            if let Info::Ready(Ok(Details { banner: Some(banner), .. })) = info {
                let size = images::fit(banner, vec2(ui.available_width().min(900.0), 225.0));
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                images::paint(ui, banner, rect);
                ui.add_space(8.0);
            }
            ui.add(Label::new(RichText::new(&entry.name).font(theme::title(32.0))).wrap());
            ui.horizontal(|ui| {
                ui.label(RichText::new(summary(entry)).color(theme::MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    action(ui, entry, library, self.job.as_ref(), install);
                });
            });
            ui.add_space(8.0);
            error_label(ui, self.error.as_ref());

            let mut notes = Vec::new();
            match info {
                Info::Loading(_) => drop(ui.spinner()),
                Info::Ready(Err(error)) => error_label(ui, Some(error)),
                Info::Ready(Ok(details)) => {
                    ui.add(Label::new(&details.description).wrap());
                    if !details.tested {
                        notes.push(tx().untested);
                    }
                }
            }
            if entry.native {
                notes.push(tx().native_warning);
            }
            for note in notes {
                ui.add(Label::new(RichText::new(note).color(theme::MUTED)).wrap());
            }
            ui.add_space(8.0);
            ui.hyperlink_to(entry.page(), entry.page());
        });
        if back {
            self.open = None;
        }
    }
}

fn error_label(ui: &mut Ui, error: Option<&String>) {
    if let Some(error) = error {
        ui.add(Label::new(RichText::new(error).color(theme::ERROR)).wrap());
        ui.add_space(6.0);
    }
}

fn summary(entry: &Entry) -> String {
    let version = fill(tx().version, &[("version", &entry.version)]);
    let by = fill(tx().by, &[("authors", &entry.author)]);
    format!("{version}, {}, {by}", format_size(entry.size))
}

/// Vrai si on a cliqué sur la ligne pour ouvrir le mod.
fn row(
    ui: &mut Ui,
    entry: &Entry,
    library: &Library,
    job: Option<&Job>,
    install: &mut Option<String>,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &entry.name));
    let fill = if response.contains_pointer() { theme::HOVER } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(rect, 0, fill);
    widgets::hline(ui, rect);
    widgets::focus_ring(ui, &response, rect.shrink(3.0));

    let inner = rect.shrink2(vec2(12.0, 9.0));
    let (text, button) = inner.split_left_right_at_x(inner.right() - 190.0);
    let (top, bottom) = text.split_top_bottom_at_fraction(0.54);
    widgets::cell(ui, top, &entry.name, theme::strong(14.0), theme::TEXT);
    widgets::cell(ui, bottom, &summary(entry), theme::body(13.0), theme::MUTED);
    let layout = Layout::right_to_left(Align::Center);
    ui.scope_builder(egui::UiBuilder::new().max_rect(button).layout(layout), |ui| {
        action(ui, entry, library, job, install);
    });
    response.clicked()
}

/// Installer, mettre à jour, ou l'avancement du téléchargement.
fn action(
    ui: &mut Ui,
    entry: &Entry,
    library: &Library,
    job: Option<&Job>,
    install: &mut Option<String>,
) {
    let state = entry.state(library);
    let label = match state {
        _ if entry.format > FORMAT => tx().needs_update,
        State::Absent => tx().install_mod,
        State::Outdated => tx().update_mod,
        State::Installed => tx().installed_mod,
    };
    if let Some(job) = job.filter(|job| job.id == entry.id) {
        let percent = job.done.load(Ordering::Relaxed) * 100 / job.size.max(1);
        let text = fill(tx().downloading, &[("n", &percent.to_string())]);
        ui.add_enabled(false, Button::new(text));
        ui.ctx().request_repaint_after(Duration::from_millis(200));
    } else if state == State::Installed || entry.format > FORMAT {
        ui.label(RichText::new(label).color(theme::MUTED));
    } else {
        // Un téléchargement à la fois.
        let clicked = ui.add_enabled_ui(job.is_none(), |ui| widgets::primary_button(ui, label));
        if clicked.inner.clicked() {
            *install = Some(entry.id.clone());
        }
    }
}
