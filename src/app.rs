use std::fs;

use eframe::egui::{
    self, vec2, Align, Align2, CentralPanel, Color32, Event, Frame, Id, LayerId, Layout, Margin,
    Order, Rect, Response, Sense, SidePanel, Ui, WidgetInfo, WidgetType,
};

use crate::{
    i18n::{fill, set_lang, tx},
    images::{self, Banner},
    import::Importer,
    library::{ModId, Source},
    pages::{
        explore::ExplorePage,
        ghostrider,
        home::HomePage,
        mod_page::{Action, ModPage},
        settings,
    },
    storage::{self, State},
    theme, widgets,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Mod(ModId),
    Explore,
    Ghostrider,
    Settings,
}

pub struct App {
    page: Page,
    state: State,
    /// Dernier état écrit sur le disque.
    saved: String,
    banner: Banner,
    importer: Importer,
    home: HomePage,
    explore: ExplorePage,
    mod_page: ModPage,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::install(ctx);
        let state = storage::load();
        set_lang(state.settings.lang);
        Self {
            page: Page::Home,
            state,
            saved: String::new(),
            banner: Banner::load(ctx),
            importer: Importer::default(),
            home: HomePage::default(),
            explore: ExplorePage::default(),
            mod_page: ModPage::default(),
        }
    }

    fn go(&mut self, page: Page) {
        if self.page != page {
            self.mod_page = ModPage::default();
            self.page = page;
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
            return self.nav_item(ui, Page::Ghostrider, ghostrider::NAME);
        };
        let width = ui.available_width();
        let image = images::fit(&banner, vec2(width, 170.0));
        let (rect, response) = ui.allocate_exact_size(vec2(width, image.y + 36.0), Sense::click());
        let (picture, label) = rect.split_top_bottom_at_y(rect.bottom() - 36.0);
        self.nav_label(ui, Page::Ghostrider, ghostrider::NAME, rect, label, &response);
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
            Page::Explore => self.explore.show(ui),
            Page::Ghostrider => ghostrider::show(ui, self.banner.get()),
            Page::Settings => settings::show(ui, settings),
        }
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
        self.dropped_files(ctx);
        let mut changed = self.importer.poll(&mut self.state.library);

        SidePanel::left("sidebar")
            .exact_width(212.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::BG))
            .show(ctx, |ui| self.sidebar(ui));

        let margin = match self.page {
            Page::Ghostrider => Margin::ZERO,
            _ => Margin { left: 28, right: 28, top: 22, bottom: 0 },
        };
        CentralPanel::default()
            .frame(Frame::new().fill(theme::BG).inner_margin(margin))
            .show(ctx, |ui| self.central(ui));

        // Inutile de comparer l'état à chaque mouvement de souris.
        changed |= ctx.input(|i| {
            i.events.iter().any(|e| !matches!(e, Event::PointerMoved(_) | Event::MouseMoved(_)))
        });
        if changed {
            self.save_if_changed();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_if_changed();
    }
}
