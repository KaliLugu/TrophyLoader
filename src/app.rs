use std::{fs, sync::atomic::Ordering};

use eframe::egui::{
    self, vec2, Align, Align2, CentralPanel, Color32, Event, Frame, Id, Label, LayerId, Layout,
    Margin, Order, PointerButton, Rect, Response, RichText, Sense, SidePanel, TopBottomPanel, Ui,
    WidgetInfo, WidgetType,
};

use crate::{
    catalog::Entry,
    history::History,
    i18n::{fill, set_lang, tx},
    images::{self, Banner},
    import::Importer,
    installer::Installer,
    launcher::Launcher,
    library::{ModId, Source},
    pages::{
        explore::ExplorePage,
        ghostrider,
        home::HomePage,
        mod_page::{Action, ModPage},
        saves::SavesPage,
        settings,
    },
    release::{self, Updater},
    self_update::SelfUpdater,
    storage::{self, State},
    theme, widgets,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Mod(ModId),
    Explore,
    Ghostrider,
    Saves,
    Settings,
}

/// Un endroit où les boutons de la souris peuvent ramener.
struct Place {
    page: Page,
    /// Dans Explorer, le mod dont la page est ouverte.
    entry: Option<Entry>,
}

impl PartialEq for Place {
    fn eq(&self, other: &Self) -> bool {
        let id = |place: &Self| place.entry.as_ref().map(|entry| entry.id.clone());
        self.page == other.page && id(self) == id(other)
    }
}

impl Place {
    /// La page où mène le bouton « Retour » de celle-ci.
    fn parent(&self) -> Option<Self> {
        match self.page {
            Page::Mod(_) => Some(Self { page: Page::Home, entry: None }),
            Page::Explore if self.entry.is_some() => {
                Some(Self { page: Page::Explore, entry: None })
            }
            _ => None,
        }
    }
}

pub struct App {
    page: Page,
    history: History<Place>,
    state: State,
    /// Dernier état écrit sur le disque.
    saved: String,
    banner: Banner,
    importer: Importer,
    updater: Updater,
    self_updater: SelfUpdater,
    installer: Installer,
    launcher: Launcher,
    home: HomePage,
    explore: ExplorePage,
    mod_page: ModPage,
    saves: SavesPage,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::install(ctx);
        let state = storage::load();
        set_lang(state.settings.lang);
        Self {
            page: Page::Home,
            history: History::default(),
            state,
            saved: String::new(),
            banner: Banner::load(ctx),
            importer: Importer::default(),
            updater: Updater::default(),
            self_updater: SelfUpdater::start(ctx),
            installer: Installer::default(),
            launcher: Launcher::new(),
            home: HomePage::default(),
            explore: ExplorePage::default(),
            mod_page: ModPage::default(),
            saves: SavesPage::default(),
        }
    }

    fn go(&mut self, page: Page) {
        if self.page != page {
            self.mod_page = ModPage::default();
            if page == Page::Saves {
                self.saves.reload();
            }
            self.page = page;
        }
    }

    fn place(&self) -> Place {
        let entry = match self.page {
            Page::Explore => self.explore.opened().cloned(),
            _ => None,
        };
        Place { page: self.page, entry }
    }

    /// Les boutons « précédent » et « suivant » de la souris.
    fn mouse_navigation(&mut self, ctx: &egui::Context) {
        // Une question est posée : on y répond d'abord.
        if ctx.memory(|m| m.top_modal_layer().is_some()) {
            return;
        }
        let (back, forward) = ctx.input(|i| {
            let pressed = |button| i.pointer.button_pressed(button);
            (pressed(PointerButton::Extra1), pressed(PointerButton::Extra2))
        });
        if back == forward {
            return;
        }
        let library = &self.state.library;
        let exists = |place: &Place| match place.page {
            Page::Mod(id) => library.get(id).is_some(),
            _ => true,
        };
        if let Some(place) = self.history.step(forward, self.place(), exists) {
            if place.page == Page::Explore {
                self.explore.open(ctx, place.entry);
            }
            self.go(place.page);
        }
    }

    /// Retient `from` si on a changé de page depuis.
    fn remember(&mut self, from: Place) {
        let here = self.place();
        if from.parent().as_ref() == Some(&here) {
            self.history.up(from, &here);
        } else if from != here {
            self.history.visit(from);
        }
    }

    fn uninstall(&mut self, id: ModId) {
        if self.state.library.get(id).is_some_and(|m| m.source == Source::Archive) {
            if let Err(e) = fs::remove_file(storage::archive_path(id)) {
                self.importer.messages.push(e.to_string());
            }
        }
        self.state.library.remove_mod(id);
        self.go(Page::Home);
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;

        let (logo, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
        ui.painter().text(
            logo.left_center() + vec2(18.0, 0.0),
            Align2::LEFT_CENTER,
            "Trophy Loader",
            theme::title(18.0),
            theme::TEXT,
        );
        self.nav_item(ui, Page::Home, tx().home);
        self.nav_item(ui, Page::Explore, tx().explore);
        self.nav_item(ui, Page::Saves, tx().saves);
        ui.add_space(22.0);
        self.ghostrider_item(ui);

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(14.0);
            self.nav_item(ui, Page::Settings, tx().settings);
        });
    }

    fn nav_item(&mut self, ui: &mut Ui, page: Page, label: &str) {
        let size = vec2(ui.available_width(), 36.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        self.nav_label(ui, page, label, rect, rect, &response);
    }

    /// L'entrée Ghostrider reprend la bannière en vignette, si elle est disponible.
    fn ghostrider_item(&mut self, ui: &mut Ui) {
        let Some(banner) = self.banner.get().cloned() else {
            return self.nav_item(ui, Page::Ghostrider, release::NAME);
        };
        let width = ui.available_width();
        let image = images::fit(&banner, vec2(width, 170.0));
        let (rect, response) = ui.allocate_exact_size(vec2(width, image.y + 36.0), Sense::click());
        let (picture, label) = rect.split_top_bottom_at_y(rect.bottom() - 36.0);
        self.nav_label(ui, Page::Ghostrider, release::NAME, rect, label, &response);
        images::paint(ui, &banner, picture);
    }

    fn nav_label(
        &mut self,
        ui: &Ui,
        page: Page,
        label: &str,
        rect: Rect,
        text: Rect,
        response: &Response,
    ) {
        // La page d'un mod fait partie de l'accueil.
        let selected =
            self.page == page || (page == Page::Home && matches!(self.page, Page::Mod(_)));
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label)
        });
        let fill = if selected {
            theme::SELECTED
        } else if response.hovered() {
            theme::HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 0, fill);
        let font = if selected { theme::strong(14.0) } else { theme::body(14.0) };
        let pos = text.left_center() + vec2(18.0, 0.0);
        ui.painter().text(pos, Align2::LEFT_CENTER, label, font, theme::TEXT);
        widgets::focus_ring(ui, response, rect.shrink(3.0));
        if response.clicked() {
            self.go(page);
        }
    }

    fn central(&mut self, ui: &mut Ui) {
        let State { library, settings } = &mut self.state;
        match self.page {
            Page::Home => {
                let open = self.home.show(ui, library, &mut self.importer, &mut settings.view);
                if let Some(id) = open {
                    self.go(Page::Mod(id));
                }
            }
            Page::Mod(id) => match self.mod_page.show(ui, library, id) {
                Some(Action::Back) => self.go(Page::Home),
                Some(Action::Uninstall) => self.uninstall(id),
                None => {}
            },
            Page::Explore => self.explore.show(ui, library),
            Page::Ghostrider => ghostrider::show(ui, self.banner.get(), library, &mut self.updater),
            Page::Saves => self.saves.show(ui, settings),
            Page::Settings => {
                settings::show(ui, settings, &mut self.launcher, self.installer.found)
            }
        }
    }

    /// En bas de toutes les pages, quand le jeu n'est pas à jour avec la bibliothèque.
    fn apply_bar(&mut self, ctx: &egui::Context) {
        let pending = self.installer.pending(&self.state.library);
        if !pending && self.installer.progress().is_none() && self.installer.outcome.is_none() {
            return;
        }
        let frame = Frame::new().fill(theme::POPUP).inner_margin(Margin::symmetric(28, 12));
        TopBottomPanel::bottom("apply").frame(frame).show(ctx, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut text = RichText::new(tx().pending);
                if let Some(progress) = self.installer.progress() {
                    let all = progress.total.load(Ordering::Relaxed);
                    let n = progress.done.load(Ordering::Relaxed);
                    text = RichText::new(match all {
                        0 => tx().preparing.to_owned(),
                        _ => {
                            fill(tx().applying, &[("n", &n.to_string()), ("all", &all.to_string())])
                        }
                    });
                    ui.spinner();
                } else if !self.installer.found && self.installer.outcome.is_none() {
                    text = RichText::new(tx().choose_game);
                    if self.page != Page::Settings && ui.button(tx().settings).clicked() {
                        self.go(Page::Settings);
                    }
                } else {
                    let mut close = false;
                    if pending && widgets::primary_button(ui, tx().apply).clicked() {
                        self.installer.start(ui.ctx(), &self.state.library);
                    }
                    match &self.installer.outcome {
                        Some(Err(error)) => {
                            text = RichText::new(error).color(theme::ERROR);
                            close = ui.button(tx().close).clicked();
                        }
                        Some(Ok(lines)) if !pending => {
                            text = RichText::new(lines.join("\n"));
                            close = ui.button(tx().close).clicked();
                        }
                        _ => {}
                    }
                    if close {
                        self.installer.outcome = None;
                    }
                }
                ui.add_space(12.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(text).wrap());
                });
            });
        });
    }

    /// Un .zip déposé n'importe où dans la fenêtre est importé.
    fn dropped_files(&mut self, ctx: &egui::Context) {
        let (hovering, dropped) =
            ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        for path in dropped.into_iter().filter_map(|file| file.path) {
            self.importer.start(ctx, path);
            self.go(Page::Home);
        }
        if hovering {
            let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drop")));
            let screen = ctx.content_rect();
            painter.rect_filled(screen, 0, Color32::from_black_alpha(215));
            painter.text(
                screen.center(),
                Align2::CENTER_CENTER,
                tx().drop_zip,
                theme::strong(18.0),
                Color32::WHITE,
            );
        }
    }

    fn save_if_changed(&mut self) {
        let json = serde_json::to_string(&self.state).expect("l'état est toujours sérialisable");
        if json != self.saved {
            if let Err(e) = storage::save(&json) {
                self.importer.messages = vec![fill(tx().err_save, &[("err", &e.to_string())])];
            }
            self.saved = json;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.mouse_navigation(ctx);
        let from = self.place();
        self.dropped_files(ctx);
        let mut changed = self.importer.poll(&mut self.state.library);
        changed |= self.updater.poll(&mut self.state.library);
        changed |= self.explore.poll(&mut self.state.library);
        self.installer.update(&self.state.settings.game_folder);

        SidePanel::left("sidebar")
            .exact_width(212.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::BG))
            .show(ctx, |ui| self.sidebar(ui));

        self.apply_bar(ctx);

        let margin = match self.page {
            Page::Ghostrider => Margin::ZERO,
            _ => Margin { left: 28, right: 28, top: 22, bottom: 0 },
        };
        CentralPanel::default()
            .frame(Frame::new().fill(theme::BG).inner_margin(margin))
            .show(ctx, |ui| self.central(ui));

        self.remember(from);

        self.self_updater.show(ctx);

        // Inutile de comparer l'état à chaque mouvement de souris.
        changed |= ctx.input(|i| {
            i.events.iter().any(|e| !matches!(e, Event::PointerMoved(_) | Event::MouseMoved(_)))
        });
        if changed {
            self.save_if_changed();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.installer.wait();
        self.saves.wait();
        self.save_if_changed();
    }
}
