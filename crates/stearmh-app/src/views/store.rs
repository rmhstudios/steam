//! The Store tab: front page, search and app pages.

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, ScrollArea, Vec2};
use stearmh_steam::store::{self, AppDetails, StoreItem};

use crate::app::{StearmhApp, StorePage};
use crate::backend::Command;
use crate::fonts::{Weight, font};
use crate::theme;

const CONTENT_WIDTH: f32 = 940.0;

pub fn show(app: &mut StearmhApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::p().store_bg)
                .inner_margin(Margin::same(0)),
        )
        .show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let side = ((ui.available_width() - CONTENT_WIDTH) / 2.0).max(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_max_width(CONTENT_WIDTH.min(ui.available_width() - 12.0));
                        ui.add_space(12.0);
                        store_nav(app, ui);
                        ui.add_space(8.0);
                        match app.location.store.clone() {
                            // Other store pages only exist on the website.
                            StorePage::Home | StorePage::Url(_) => home(app, ui),
                            StorePage::Search(term) => search(app, ui, &term),
                            StorePage::App(id) => app_page(app, ui, id),
                        }
                        ui.add_space(40.0);
                    });
                });
            });
        });
}

fn store_nav(app: &mut StearmhApp, ui: &mut egui::Ui) {
    // `#store_nav_area .store_nav`: 35px tall, blue gradient, 13px bold tabs.
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 35.0), egui::Sense::hover());
    let painter = ui.painter();
    let split = rect.left() + rect.width() * 0.25;
    let left = egui::Rect::from_min_max(rect.min, egui::pos2(split, rect.max.y));
    let right = egui::Rect::from_min_max(egui::pos2(split, rect.min.y), rect.max);
    theme::gradient(
        painter,
        left,
        theme::p().store_nav[0],
        theme::p().store_nav[1],
        true,
    );
    theme::gradient(
        painter,
        right,
        theme::p().store_nav[1],
        theme::p().store_nav[2],
        true,
    );
    painter.rect_stroke(
        rect,
        0,
        egui::Stroke::new(
            1.0,
            if theme::p().dark {
                Color32::from_black_alpha(80)
            } else {
                theme::p().store_line
            },
        ),
        egui::StrokeKind::Inside,
    );

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(4.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let ui = &mut child;
    ui.spacing_mut().item_spacing.x = 0.0;
    let tab = |ui: &mut egui::Ui, label: &str| -> bool {
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            font(13.0, Weight::Bold),
            theme::p().store_nav_text,
        );
        let (r, resp) = ui.allocate_exact_size(
            Vec2::new(galley.size().x + 30.0, 35.0),
            egui::Sense::click(),
        );
        if resp.hovered() {
            // Hovered tabs get the light-blue wash from `.store_nav .tab:hover`.
            ui.painter().rect_filled(r, 0, theme::p().store_nav_hover);
        }
        let color = if resp.hovered() && theme::p().dark {
            theme::p().text_bright
        } else {
            theme::p().store_nav_text
        };
        ui.painter()
            .galley(r.center() - galley.size() / 2.0, galley, color);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    };
    if tab(ui, "Your Store") {
        let mut loc = app.location.clone();
        loc.store = StorePage::Home;
        app.navigate(loc);
    }
    for (label, url) in [
        (
            "New & Noteworthy",
            "https://store.steampowered.com/explore/new/",
        ),
        ("Categories", "https://store.steampowered.com/category/"),
        ("Points Shop", "https://store.steampowered.com/points/shop"),
        ("News", "https://store.steampowered.com/news/"),
        ("Labs", "https://store.steampowered.com/labs"),
    ] {
        if tab(ui, label) {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(4.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.store.search_input)
                .hint_text(RichText::new("search").color(theme::p().search_hint))
                .text_color(theme::p().text_bright)
                .background_color(theme::p().search_bg)
                .margin(Margin::symmetric(8, 4))
                .desired_width(220.0),
        );
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let term = app.store.search_input.trim().to_owned();
            if !term.is_empty() {
                app.store.results = None;
                app.send(Command::StoreSearch(term.clone()));
                let mut loc = app.location.clone();
                loc.store = StorePage::Search(term);
                app.navigate(loc);
            }
        }
    });
}

fn price_tag(ui: &mut egui::Ui, item: &StoreItem) {
    let currency = item.currency.clone().unwrap_or_else(|| "USD".into());
    let Some(price) = item.final_price else {
        return;
    };
    let original = item
        .original_price
        .map(|o| store::format_price(o, &currency));
    let pct = if item.discounted {
        item.discount_percent
    } else {
        0
    };
    theme::discount_block(
        ui,
        pct,
        original.as_deref(),
        &store::format_price(price, &currency),
        false,
    );
}

fn home(app: &mut StearmhApp, ui: &mut egui::Ui) {
    let front = match &app.store.front {
        None => {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| ui.spinner());
            return;
        }
        Some(Err(e)) => {
            ui.label(
                RichText::new(format!("The store could not be loaded: {e}"))
                    .color(theme::p().error),
            );
            if ui.button("Retry").clicked() {
                app.store.front = None;
                app.send(Command::LoadStoreFront);
            }
            return;
        }
        Some(Ok(front)) => front.clone(),
    };

    // Featured & Recommended carousel.
    if !front.featured.is_empty() {
        theme::section_header(ui, "Featured & Recommended");
        let idx = app.store.featured_index % front.featured.len();
        let item = &front.featured[idx];
        let mut open = None;
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new(RichText::new("<").size(24.0)).frame(false))
                .clicked()
            {
                app.store.featured_index = (idx + front.featured.len() - 1) % front.featured.len();
            }
            let w = ui.available_width() - 40.0;
            egui::Frame::new()
                .fill(theme::p().store_card)
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.horizontal(|ui| {
                        let img_w = w * 0.65;
                        let url = item
                            .large_capsule_image
                            .clone()
                            .or_else(|| item.header_image.clone())
                            .unwrap_or_default();
                        let resp = ui.add(
                            egui::Image::new(url)
                                .fit_to_exact_size(Vec2::new(img_w, img_w * 353.0 / 616.0))
                                .sense(egui::Sense::click()),
                        );
                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            open = Some(item.id);
                        }
                        ui.vertical(|ui| {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(&item.name)
                                    .size(20.0)
                                    .color(theme::p().text_bright),
                            );
                            ui.add_space(8.0);
                            platforms(
                                ui,
                                item.windows_available,
                                item.mac_available,
                                item.linux_available,
                            );
                            ui.add_space(8.0);
                            price_tag(ui, item);
                        });
                    });
                });
            if ui
                .add(egui::Button::new(RichText::new(">").size(24.0)).frame(false))
                .clicked()
            {
                app.store.featured_index = (idx + 1) % front.featured.len();
            }
        });
        if let Some(id) = open {
            app.open_store_app(id);
        }
    }

    for section in &front.sections {
        theme::section_header(ui, &section.title);
        let mut open = None;
        let cols = 4usize;
        let gap = 8.0;
        let w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        for row in section.items.chunks(cols).take(3) {
            ui.horizontal(|ui| {
                for item in row {
                    egui::Frame::new()
                        .fill(theme::p().store_card)
                        .show(ui, |ui| {
                            ui.set_width(w);
                            ui.vertical(|ui| {
                                let url = item
                                    .header_image
                                    .clone()
                                    .or_else(|| item.large_capsule_image.clone())
                                    .unwrap_or_default();
                                let resp = ui
                                    .add(
                                        egui::Image::new(url)
                                            .fit_to_exact_size(Vec2::new(w, w * 215.0 / 460.0))
                                            .sense(egui::Sense::click()),
                                    )
                                    .on_hover_text(&item.name)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                if resp.clicked() {
                                    open = Some(item.id);
                                }
                                ui.add_space(2.0);
                                egui::Frame::new()
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(RichText::new(&item.name).size(12.0))
                                                .truncate(),
                                        );
                                        price_tag(ui, item);
                                    });
                            });
                        });
                    ui.add_space(gap - ui.spacing().item_spacing.x);
                }
            });
            ui.add_space(gap);
        }
        if let Some(id) = open {
            app.open_store_app(id);
        }
    }
}

fn platforms(ui: &mut egui::Ui, win: bool, mac: bool, linux: bool) {
    ui.horizontal(|ui| {
        for (on, label) in [(win, "Windows"), (mac, "macOS"), (linux, "Linux")] {
            if on {
                egui::Frame::new()
                    .fill(theme::p().store_line)
                    .inner_margin(Margin::symmetric(4, 1))
                    .corner_radius(2)
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).size(10.5).color(theme::p().text));
                    });
            }
        }
    });
}

fn search(app: &mut StearmhApp, ui: &mut egui::Ui, term: &str) {
    theme::section_header(ui, &format!("Search results for \"{term}\""));
    let Some((t, items)) = &app.store.results else {
        ui.spinner();
        return;
    };
    if t != term {
        ui.spinner();
        return;
    }
    if items.is_empty() {
        ui.label("No results were returned for that query.");
        return;
    }
    let mut open = None;
    for item in items.clone() {
        let resp = egui::Frame::new()
            .fill(theme::p().store_card)
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Image::new(item.tiny_image.clone().unwrap_or_default())
                            .fit_to_exact_size(Vec2::new(120.0, 45.0)),
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&item.name).color(theme::p().text_bright));
                        platforms(
                            ui,
                            item.platforms.windows,
                            item.platforms.mac,
                            item.platforms.linux,
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(p) = &item.price {
                            ui.label(
                                RichText::new(store::format_price(p.final_, &p.currency))
                                    .color(theme::p().price_text),
                            );
                        } else {
                            ui.label(RichText::new("Free").color(theme::p().price_text));
                        }
                        if let Some(score) = item.metascore.as_ref().filter(|s| !s.is_empty()) {
                            ui.label(
                                RichText::new(format!("Metascore {score}"))
                                    .size(11.0)
                                    .color(theme::p().text_dim),
                            );
                        }
                    });
                });
            })
            .response
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            open = Some(item.id);
        }
        ui.add_space(4.0);
    }
    if let Some(id) = open {
        app.open_store_app(id);
    }
}

fn app_page(app: &mut StearmhApp, ui: &mut egui::Ui, app_id: u32) {
    let details = match app.store.details.get(&app_id) {
        None => {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| ui.spinner());
            return;
        }
        Some(Err(e)) => {
            ui.label(RichText::new(e).color(theme::p().error));
            return;
        }
        Some(Ok(d)) => d.clone(),
    };
    let d: &AppDetails = &details;
    let owned = app.library.owned.iter().any(|g| g.app_id == app_id);

    ui.label(
        RichText::new(&d.name)
            .size(26.0)
            .color(theme::p().text_bright),
    );
    ui.add_space(8.0);
    let total = ui.available_width();
    ui.horizontal_top(|ui| {
        // Screenshots
        let left_w = (total * 0.64).floor();
        ui.vertical(|ui| {
            ui.set_width(left_w);
            let idx = *app.store.screenshot_index.get(&app_id).unwrap_or(&0);
            if let Some(shot) = d.screenshots.get(idx).or(d.screenshots.first()) {
                ui.add(
                    egui::Image::new(shot.path_full.clone())
                        .fit_to_exact_size(Vec2::new(left_w, left_w * 9.0 / 16.0)),
                );
            } else {
                ui.add(
                    egui::Image::new(d.header_image.clone())
                        .fit_to_exact_size(Vec2::new(left_w, left_w * 215.0 / 460.0)),
                );
            }
            ScrollArea::horizontal().id_salt("shots").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, shot) in d.screenshots.iter().enumerate() {
                        let resp = ui.add(
                            egui::Image::new(shot.path_thumbnail.clone())
                                .fit_to_exact_size(Vec2::new(116.0, 65.0))
                                .sense(egui::Sense::click()),
                        );
                        if resp.clicked() {
                            app.store.screenshot_index.insert(app_id, i);
                        }
                    }
                });
            });
        });
        // Summary
        ui.vertical(|ui| {
            ui.add(
                egui::Image::new(d.header_image.clone()).fit_to_exact_size(Vec2::new(
                    ui.available_width(),
                    ui.available_width() * 215.0 / 460.0,
                )),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(&d.short_description).size(12.5));
            ui.add_space(8.0);
            if let Some(r) = &d.recommendations {
                kv(ui, "ALL REVIEWS:", &format!("{} reviews", r.total));
            }
            if let Some(rd) = &d.release_date {
                kv(
                    ui,
                    "RELEASE DATE:",
                    if rd.coming_soon {
                        "Coming soon"
                    } else {
                        &rd.date
                    },
                );
            }
            kv(ui, "DEVELOPER:", &d.developers.join(", "));
            kv(ui, "PUBLISHER:", &d.publishers.join(", "));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for g in d.genres.iter().take(6) {
                    egui::Frame::new()
                        .fill(theme::p().store_line)
                        .inner_margin(Margin::symmetric(6, 2))
                        .corner_radius(2)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&g.description)
                                    .size(11.0)
                                    .color(theme::p().price_text),
                            );
                        });
                }
            });
        });
    });

    ui.add_space(16.0);
    // Purchase box (`.game_area_purchase_game`): a translucent blue-grey
    // gradient behind a 21px title.
    let bg = ui.painter().add(egui::Shape::Noop);
    let frame = egui::Frame::new()
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let verb = if d.is_free { "Play" } else { "Buy" };
                ui.label(
                    RichText::new(format!("{verb} {}", d.name))
                        .size(21.0)
                        .color(theme::p().text_bright),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if owned {
                        if theme::steam_button(
                            ui,
                            "In Library",
                            theme::p().green,
                            Vec2::new(120.0, 32.0),
                        )
                        .clicked()
                        {
                            app.open_library_game(app_id);
                        }
                    } else if d.is_free {
                        if theme::steam_button(
                            ui,
                            "Play Game",
                            theme::p().green,
                            Vec2::new(120.0, 32.0),
                        )
                        .clicked()
                        {
                            app.send(Command::RequestFreeLicense(app_id));
                        }
                    } else {
                        if theme::steam_button(
                            ui,
                            "Add to Cart",
                            theme::p().green,
                            Vec2::new(120.0, 32.0),
                        )
                        .on_hover_text("Checkout opens on the Steam website")
                        .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                                "https://store.steampowered.com/app/{app_id}/"
                            )));
                        }
                        if let Some(p) = &d.price_overview {
                            ui.add_space(6.0);
                            theme::discount_block(
                                ui,
                                p.discount_percent,
                                Some(&p.initial_formatted),
                                &p.final_formatted,
                                true,
                            );
                        }
                    }
                });
            });
        });

    {
        let r = frame.response.rect;
        let mut mesh = egui::Mesh::default();
        let (light, dark) = theme::p().purchase;
        mesh.colored_vertex(r.left_top(), dark);
        mesh.colored_vertex(r.right_top(), light);
        mesh.colored_vertex(r.left_bottom(), dark);
        mesh.colored_vertex(r.right_bottom(), dark);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        ui.painter().set(bg, egui::Shape::mesh(mesh));
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if theme::steam_button(
            ui,
            "Visit the website",
            theme::p().secondary,
            Vec2::new(140.0, 30.0),
        )
        .clicked()
            && let Some(w) = d
                .website
                .clone()
                .filter(|w| w.starts_with("https://") || w.starts_with("http://"))
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(w));
        }
        if theme::steam_button(
            ui,
            "Community Hub",
            theme::p().secondary,
            Vec2::new(130.0, 30.0),
        )
        .clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                "https://steamcommunity.com/app/{app_id}"
            )));
        }
        if let Some(m) = &d.metacritic {
            ui.label(
                RichText::new(format!("Metacritic: {}", m.score)).color(theme::p().price_text),
            );
        }
        if let Some(a) = &d.achievements {
            ui.label(format!("{} Steam Achievements", a.total));
        }
    });

    theme::subsection_header(ui, "About this game");
    ui.label(store::html_to_text(&d.about_the_game));

    if let Some(min) = d.pc_requirements.get("minimum").and_then(|v| v.as_str()) {
        theme::subsection_header(ui, "System requirements");
        ui.label(store::html_to_text(min));
    }
}

fn kv(ui: &mut egui::Ui, k: &str, v: &str) {
    if v.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(k).size(11.0).color(theme::p().text_dim));
        ui.label(RichText::new(v).size(11.5).color(theme::p().accent));
    });
}
