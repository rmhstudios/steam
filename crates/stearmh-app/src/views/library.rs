//! The Library tab: game list sidebar, home shelves and game pages.

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Margin, RichText, ScrollArea, Sense, Vec2,
};
use stearmh_steam::apps::art;

use crate::app::{LibraryPage, StearmhApp, Tab, fraction};
use crate::backend::Command;
use crate::fonts::RichWeight;
use crate::theme;

/// One row in the library list (owned and/or installed).
#[derive(Clone)]
struct Entry {
    app_id: u32,
    name: String,
    installed: bool,
    last_played: u32,
    icon: Option<String>,
}

fn entries(app: &StearmhApp) -> Vec<Entry> {
    let mut out: Vec<Entry> = app
        .library
        .owned
        .iter()
        .map(|g| Entry {
            app_id: g.app_id,
            name: g.name.clone(),
            installed: app
                .library
                .installed
                .get(&g.app_id)
                .is_some_and(|i| i.is_fully_installed()),
            last_played: g.last_played,
            icon: g.icon_url(),
        })
        .collect();
    // Installed apps not in the owned list (offline mode, tools, other accounts' installs).
    for inst in app.library.installed.values() {
        if !out.iter().any(|e| e.app_id == inst.app_id) {
            out.push(Entry {
                app_id: inst.app_id,
                name: inst.name.clone(),
                installed: inst.is_fully_installed(),
                last_played: 0,
                icon: None,
            });
        }
    }
    out.sort_by_cached_key(|e| e.name.to_lowercase());
    out
}

pub fn show(app: &mut StearmhApp, ui: &mut egui::Ui) {
    let all = entries(app);
    egui::Panel::left("library-sidebar")
        .resizable(true)
        .show_separator_line(theme::p().side_inset == 0)
        .default_size(280.0)
        .size_range(200.0..=420.0)
        .frame(theme::side_frame(theme::p().sidebar_bg))
        .show(ui, |ui| sidebar(app, ui, &all));

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::p().library_bg))
        .show(ui, |ui| match app.location.library.clone() {
            LibraryPage::Home => home(app, ui, &all),
            LibraryPage::Game(id) => game_page(app, ui, id),
        });
}

fn sidebar(app: &mut StearmhApp, ui: &mut egui::Ui, all: &[Entry]) {
    let home_selected = app.location.library == LibraryPage::Home;
    let home = egui::Button::new(RichText::new("Home").color(theme::p().text_bright))
        .fill(if home_selected {
            theme::p().sidebar_selected
        } else {
            theme::p().panel
        })
        .min_size(Vec2::new(ui.available_width(), 30.0));
    if ui.add(home).clicked() {
        let mut loc = app.location.clone();
        loc.library = LibraryPage::Home;
        app.navigate(loc);
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.library.filter)
                .hint_text("Search")
                .desired_width(ui.available_width() - 78.0),
        );
        if ui
            .selectable_label(app.library.installed_only, "Installed")
            .on_hover_text("Show only installed games")
            .clicked()
        {
            app.library.installed_only = !app.library.installed_only;
        }
    });
    ui.add_space(6.0);

    let filter = app.library.filter.to_lowercase();
    let visible: Vec<&Entry> = all
        .iter()
        .filter(|e| !app.library.installed_only || e.installed)
        .filter(|e| filter.is_empty() || e.name.to_lowercase().contains(&filter))
        .collect();
    ui.label(
        RichText::new(format!("ALL ({})", visible.len()))
            .size(11.0)
            .color(theme::p().text_dim),
    );
    if !app.library.owned_loaded && app.session.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Loading your games…");
        });
    }

    let row_h = 26.0;
    let mut clicked = None;
    ScrollArea::vertical()
        .auto_shrink(false)
        .show_rows(ui, row_h, visible.len(), |ui, range| {
            for e in &visible[range] {
                let selected = app.location.library == LibraryPage::Game(e.app_id);
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
                let bg = if selected {
                    theme::p().sidebar_selected
                } else if resp.hovered() {
                    theme::p().sidebar_hover
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, 2, bg);
                let icon_rect =
                    egui::Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0), Vec2::splat(18.0));
                if !e
                    .icon
                    .clone()
                    .is_some_and(|icon| paint_art(ui, icon, icon_rect, 2))
                {
                    ui.painter().rect_filled(icon_rect, 2, theme::p().panel);
                }
                let color = if app.library.running.contains(&e.app_id) {
                    theme::p().in_game
                } else if e.installed {
                    theme::p().text_bright
                } else {
                    theme::p().text_dim
                };
                let mut name = e.name.clone();
                if app.library.updates.contains(&e.app_id) {
                    name.push_str(" - Update Queued");
                } else if app.downloads.get(&e.app_id).is_some_and(|d| !d.finished) {
                    name.push_str(" - Downloading");
                } else if app.library.running.contains(&e.app_id) {
                    name.push_str(" - Running");
                }
                ui.painter().with_clip_rect(rect).text(
                    rect.left_center() + Vec2::new(30.0, 0.0),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(13.0),
                    color,
                );
                if resp.clicked() {
                    clicked = Some(e.app_id);
                }
                if resp.double_clicked() && e.installed && !app.library.running.contains(&e.app_id)
                {
                    app.send(Command::Launch(e.app_id));
                }
            }
        });
    if let Some(id) = clicked {
        app.open_library_game(id);
    }
}

/// Paints remote artwork if (and once) it loads; returns whether it was drawn.
/// Missing artwork is common for tools and old games, so failures are silent.
fn paint_art(ui: &egui::Ui, url: String, rect: egui::Rect, radius: u8) -> bool {
    let image = egui::Image::new(url).corner_radius(radius);
    match image.load_for_size(ui.ctx(), rect.size()) {
        Ok(egui::load::TexturePoll::Ready { .. }) => {
            image.paint_at(ui, rect);
            true
        }
        _ => false,
    }
}

fn capsule(ui: &mut egui::Ui, app_id: u32, name: &str, w: f32) -> egui::Response {
    let h = w * 1.5;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    ui.painter().rect_filled(rect, 3, theme::p().panel);
    // Fallback title shows until (or if) the artwork loads.
    // Steam's placeholder capsule: a dark gradient with the title wrapped
    // in the middle.
    theme::gradient(
        ui.painter(),
        rect,
        theme::p().placeholder.0,
        theme::p().placeholder.1,
        false,
    );
    let galley = ui.painter().layout(
        name.to_owned(),
        crate::fonts::font(14.0, crate::fonts::Weight::Medium),
        theme::p().text,
        rect.width() - 16.0,
    );
    let pos = rect.center() - galley.size() / 2.0;
    ui.painter()
        .with_clip_rect(rect.shrink(4.0))
        .galley(pos, galley, theme::p().text);
    paint_art(ui, art::capsule_portrait(app_id), rect, 3);
    if resp.hovered() {
        ui.painter().rect_stroke(
            rect,
            3,
            egui::Stroke::new(2.0, theme::p().accent),
            egui::StrokeKind::Inside,
        );
    }
    resp.on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn home(app: &mut StearmhApp, ui: &mut egui::Ui, all: &[Entry]) {
    let mut open = None;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                if all.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Your library is empty").size(20.0));
                        ui.add_space(8.0);
                        if theme::blue_button(ui, "Browse the Store", Vec2::new(200.0, 36.0))
                            .clicked()
                        {
                            app.go_tab(Tab::Store);
                        }
                    });
                    return;
                }
                let mut recent: Vec<&Entry> = all.iter().filter(|e| e.last_played > 0).collect();
                recent.sort_by_key(|e| std::cmp::Reverse(e.last_played));
                if !recent.is_empty() {
                    ui.label(
                        RichText::new("Recent Games")
                            .size(16.0)
                            .color(theme::p().text_bright),
                    );
                    ui.add_space(6.0);
                    ScrollArea::horizontal().id_salt("recent").show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for e in recent.iter().take(12) {
                                if capsule(ui, e.app_id, &e.name, 150.0).clicked() {
                                    open = Some(e.app_id);
                                }
                            }
                        });
                    });
                    ui.add_space(18.0);
                }
                ui.label(
                    RichText::new(format!("All Games ({})", all.len()))
                        .size(16.0)
                        .color(theme::p().text_bright),
                );
                ui.add_space(6.0);
                let w = 150.0;
                let gap = ui.spacing().item_spacing.x;
                let per_row = ((ui.available_width() + gap) / (w + gap)).floor().max(1.0) as usize;
                for row in all.chunks(per_row) {
                    ui.horizontal(|ui| {
                        for e in row {
                            if capsule(ui, e.app_id, &e.name, w).clicked() {
                                open = Some(e.app_id);
                            }
                        }
                    });
                    ui.add_space(gap);
                }
            });
    });
    if let Some(id) = open {
        app.open_library_game(id);
    }
}

fn game_page(app: &mut StearmhApp, ui: &mut egui::Ui, app_id: u32) {
    let owned = app
        .library
        .owned
        .iter()
        .find(|g| g.app_id == app_id)
        .cloned();
    let installed = app.library.installed.get(&app_id).cloned();
    let name = app.game_name(app_id);
    let download = app
        .downloads
        .get(&app_id)
        .filter(|d| !d.finished)
        .map(|d| (d.progress.clone(), d.rate));
    let running = app.library.running.contains(&app_id);
    let update = app.library.updates.contains(&app_id);

    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        // Hero
        let w = ui.available_width();
        let hero_h = (w * 620.0 / 1920.0).clamp(180.0, 420.0);
        let (hero, _) = ui.allocate_exact_size(Vec2::new(w, hero_h), Sense::hover());
        let painter = ui.painter();
        // Gradient backdrop shown until (or instead of) the hero artwork.
        let top = theme::p().hero_top;
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(hero.left_top(), top);
        mesh.colored_vertex(hero.right_top(), top);
        mesh.colored_vertex(hero.right_bottom(), theme::p().library_bg);
        mesh.colored_vertex(hero.left_bottom(), theme::p().library_bg);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(mesh);
        paint_art(ui, art::hero(app_id), hero, 0);
        let logo_rect = egui::Rect::from_min_size(
            hero.left_bottom() + Vec2::new(40.0, -hero_h * 0.55),
            Vec2::new(w * 0.35, hero_h * 0.45),
        );
        if !paint_art(ui, art::logo(app_id), logo_rect, 0) {
            ui.painter().text(
                logo_rect.left_center(),
                Align2::LEFT_CENTER,
                &name,
                FontId::proportional(34.0),
                theme::p().on_art,
            );
        }

        // Action bar
        egui::Frame::new()
            .fill(theme::p().game_bar)
            .inner_margin(Margin::symmetric(24, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if let Some((progress, rate)) = &download {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("DOWNLOADING").bold().color(theme::p().accent));
                            ui.add(
                                egui::ProgressBar::new(fraction(progress))
                                    .desired_width(260.0)
                                    .show_percentage(),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}  •  {}/s",
                                    theme::bytes(progress.done_bytes),
                                    theme::bytes(progress.total_bytes),
                                    theme::bytes(*rate as u64)
                                ))
                                .size(11.0),
                            );
                        });
                        if ui.button("Pause").clicked() {
                            app.send(Command::CancelDownload(app_id));
                        }
                    } else if running {
                        theme::filled_button(
                            ui,
                            "RUNNING",
                            theme::p().panel,
                            theme::p().panel,
                            Vec2::new(170.0, 48.0),
                        );
                    } else if installed.as_ref().is_some_and(|i| i.is_fully_installed()) && !update
                    {
                        if theme::play_button(ui, "PLAY").clicked() {
                            app.send(Command::Launch(app_id));
                        }
                    } else if installed.is_some() {
                        let label = if update { "UPDATE" } else { "RESUME" };
                        if theme::blue_button(ui, label, Vec2::new(170.0, 48.0)).clicked() {
                            app.send(Command::Install {
                                app_id,
                                library: None,
                            });
                        }
                        if update && ui.button("Play anyway").clicked() {
                            app.send(Command::Launch(app_id));
                        }
                    } else if theme::blue_button(ui, "INSTALL", Vec2::new(170.0, 48.0)).clicked() {
                        app.send(Command::Install {
                            app_id,
                            library: None,
                        });
                    }
                    ui.add_space(24.0);
                    if let Some(g) = &owned {
                        stat(ui, "LAST PLAYED", &theme::date(u64::from(g.last_played)));
                        stat(ui, "PLAY TIME", &theme::playtime(g.playtime_forever));
                    }
                    if let Some(i) = &installed {
                        stat(ui, "SIZE ON DISK", &theme::bytes(i.size_on_disk));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button("Properties")
                            .on_hover_text("Properties")
                            .clicked()
                        {
                            app.library.properties_for = Some(app_id);
                        }
                    });
                });
            });

        egui::Frame::new()
            .inner_margin(Margin::symmetric(24, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Store Page").clicked() {
                        app.open_store_app(app_id);
                    }
                    if owned.as_ref().is_some_and(|g| g.has_community_stats)
                        && ui.button("Achievements").clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                            "https://steamcommunity.com/stats/{app_id}/achievements"
                        )));
                    }
                    if ui.button("Community Hub").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                            "https://steamcommunity.com/app/{app_id}"
                        )));
                    }
                    if owned.as_ref().is_some_and(|g| g.has_workshop)
                        && ui.button("Workshop").clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                            "https://steamcommunity.com/app/{app_id}/workshop/"
                        )));
                    }
                    if owned.as_ref().is_some_and(|g| g.has_market) && ui.button("Market").clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                            "https://steamcommunity.com/market/search?appid={app_id}"
                        )));
                    }
                    if ui.button("Support").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                            "https://help.steampowered.com/en/wizard/HelpWithGame/?appid={app_id}"
                        )));
                    }
                });
                ui.add_space(16.0);
                ui.label(
                    RichText::new(&name)
                        .size(22.0)
                        .color(theme::p().text_bright),
                );
                if let Some(i) = &installed {
                    ui.label(
                        RichText::new(format!("Installed at {}", i.path().display()))
                            .size(11.0)
                            .color(theme::p().text_dim),
                    );
                }
                if owned.as_ref().is_some_and(|g| g.family_shared) {
                    ui.label(
                        RichText::new("Shared with you by your Steam Family")
                            .color(theme::p().text_dim),
                    );
                }
                // Friends who play this
                let friends_playing: Vec<String> = app
                    .friends
                    .personas
                    .values()
                    .filter(|p| {
                        p.game_app_id == Some(app_id)
                            && app.friends.relationships.contains_key(&p.steam_id)
                    })
                    .filter_map(|p| p.name.clone())
                    .collect();
                if !friends_playing.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("FRIENDS PLAYING")
                            .size(12.0)
                            .color(theme::p().text_dim),
                    );
                    ui.label(friends_playing.join(", "));
                }
            });
    });
}

fn stat(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(10.5).color(theme::p().text_dim));
        ui.label(RichText::new(value).size(13.0));
    });
    ui.add_space(18.0);
}

/// Properties and confirmation dialogs.
pub fn dialogs(app: &mut StearmhApp, ctx: &egui::Context) {
    if let Some(app_id) = app.library.properties_for {
        let mut open = true;
        let name = app.game_name(app_id);
        let installed = app.library.installed.get(&app_id).cloned();
        egui::Window::new(format!("{name} — Properties"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("LAUNCH OPTIONS")
                        .size(12.0)
                        .color(theme::p().text_dim),
                );
                ui.label(
                    RichText::new(
                        "Advanced users may choose to enter modifications to their launch options.",
                    )
                    .size(11.0),
                );
                let entry = app.settings.launch_options.entry(app_id).or_default();
                let resp = ui.add(egui::TextEdit::singleline(entry).desired_width(f32::INFINITY));
                if resp.lost_focus() {
                    if entry.trim().is_empty() {
                        app.settings.launch_options.remove(&app_id);
                    }
                    app.send(Command::SaveSettings(Box::new(app.settings.clone())));
                }
                ui.separator();
                if let Some(i) = &installed {
                    ui.label(
                        RichText::new("INSTALLED FILES")
                            .size(12.0)
                            .color(theme::p().text_dim),
                    );
                    ui.label(format!(
                        "Size of installation: {}",
                        theme::bytes(i.size_on_disk)
                    ));
                    ui.label(format!("Build ID: {}", i.build_id));
                    ui.horizontal(|ui| {
                        if ui.button("Browse…").clicked() {
                            let _ = open::that_detached(i.path());
                        }
                        if ui.button("Verify integrity of game files").clicked() {
                            app.send(Command::Install {
                                app_id,
                                library: None,
                            });
                        }
                    });
                    ui.add_space(6.0);
                    if ui
                        .button(RichText::new("Uninstall").color(theme::p().error))
                        .clicked()
                    {
                        app.library.confirm_uninstall = Some(app_id);
                    }
                } else {
                    ui.label("Not installed.");
                }
            });
        if !open {
            app.library.properties_for = None;
        }
    }
    if let Some(app_id) = app.library.confirm_uninstall {
        let name = app.game_name(app_id);
        egui::Modal::new(egui::Id::unique("confirm-uninstall")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Uninstall");
            ui.label(format!(
                "Are you sure you want to uninstall {name}? Its local files will be deleted."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if theme::blue_button(ui, "Uninstall", Vec2::new(120.0, 32.0)).clicked() {
                    app.send(Command::Uninstall(app_id));
                    app.library.confirm_uninstall = None;
                    app.library.properties_for = None;
                }
                if ui.button("Cancel").clicked() {
                    app.library.confirm_uninstall = None;
                }
            });
        });
    }
}
