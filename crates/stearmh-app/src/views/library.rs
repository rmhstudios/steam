//! The Library tab: game list sidebar, home shelves, collections and the
//! right-click menu. Game pages are in [`super::game`].

use std::collections::BTreeSet;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Rect, Response, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
};
use stearmh_steam::apps::art;

use crate::app::{GameSort, LibraryPage, StearmhApp, Tab, fraction};
use crate::backend::Command;
use crate::fonts::{RichWeight, Weight, font};
use crate::icons::{self, Icon};
use crate::theme;

/// The two built-in collections, named as in Steam.
pub const FAVORITES: &str = "Favorites";
pub const HIDDEN: &str = "Hidden";

/// One row in the library list (owned and/or installed).
#[derive(Clone)]
pub struct Entry {
    pub app_id: u32,
    pub name: String,
    /// On disk, or being downloaded.
    pub installed: bool,
    pub last_played: u32,
    pub playtime: u32,
    pub icon: Option<String>,
}

fn entries(app: &StearmhApp) -> Vec<Entry> {
    let mut out: Vec<Entry> = app
        .library
        .owned
        .iter()
        .map(|g| Entry {
            app_id: g.app_id,
            name: g.name.clone(),
            installed: app.is_installed(g.app_id),
            last_played: g.last_played,
            playtime: g.playtime_forever,
            icon: g.icon_url(),
        })
        .collect();
    let mut known: BTreeSet<u32> = out.iter().map(|e| e.app_id).collect();
    // Installed or downloading apps not in the owned list (offline mode,
    // tools, other accounts' installs).
    let extra = app
        .library
        .installed
        .values()
        .map(|i| (i.app_id, i.name.clone()))
        .chain(
            app.downloads
                .iter()
                .filter(|(_, d)| !d.finished)
                .map(|(id, d)| (*id, d.name.clone())),
        );
    for (app_id, name) in extra {
        if known.insert(app_id) {
            out.push(Entry {
                app_id,
                name,
                installed: true,
                last_played: 0,
                playtime: 0,
                icon: None,
            });
        }
    }
    out.sort_by_cached_key(|e| e.name.to_lowercase());
    out
}

pub fn show(app: &mut StearmhApp, ui: &mut Ui) {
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
        .show(ui, |ui| {
            let page = app.location.library.clone();
            let key = egui::Id::unique(&page);
            theme::page_transition(ui, "library", key, |ui| match page {
                LibraryPage::Home => home(app, ui, &all),
                LibraryPage::Game(id) => super::game::show(app, ui, id),
                LibraryPage::Collections => collections(app, ui, &all),
                LibraryPage::Collection(name) => collection(app, ui, &all, &name),
            });
        });
}

/// The games in a collection, built in or the user's own.
fn members(app: &StearmhApp, name: &str) -> BTreeSet<u32> {
    match name {
        FAVORITES => app.settings.favorites.clone(),
        HIDDEN => app.settings.hidden.clone(),
        _ => app
            .settings
            .collections
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.apps.clone())
            .unwrap_or_default(),
    }
}

// --- Sidebar -------------------------------------------------------------------

/// A line of the game list: a group heading or a game.
enum Row<'a> {
    Group {
        name: String,
        count: usize,
        open: bool,
    },
    Game(&'a Entry),
}

fn sidebar(app: &mut StearmhApp, ui: &mut Ui, all: &[Entry]) {
    let pal = theme::p();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = ui.available_width() - 34.0;
        let home = app.location.library == LibraryPage::Home;
        if side_button(ui, Some("Home"), None, w, home).clicked() {
            app.open_library_page(LibraryPage::Home);
        }
        let grid = matches!(
            app.location.library,
            LibraryPage::Collections | LibraryPage::Collection(_)
        );
        if side_button(ui, None, Some(Icon::Grid), 30.0, grid)
            .on_hover_text("View your collections")
            .clicked()
        {
            app.open_library_page(LibraryPage::Collections);
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_sized(
            [ui.available_width() - 34.0, 28.0],
            egui::TextEdit::singleline(&mut app.library.filter)
                .hint_text("Search")
                .align(Align2::LEFT_CENTER),
        );
        let on = app.library.installed_only;
        if side_button(ui, None, Some(Icon::Play), 30.0, on)
            .on_hover_text(if on {
                "Showing installed games only"
            } else {
                "Show installed games only"
            })
            .clicked()
        {
            app.library.installed_only = !on;
        }
    });
    ui.add_space(6.0);
    if !app.library.owned_loaded && app.session.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Loading your games…");
        });
    }

    let filter = app.library.filter.trim().to_lowercase();
    let visible: Vec<&Entry> = all
        .iter()
        .filter(|e| !app.library.installed_only || e.installed)
        .filter(|e| filter.is_empty() || e.name.to_lowercase().contains(&filter))
        .filter(|e| !app.settings.hidden.contains(&e.app_id))
        .collect();
    let rows = group_rows(app, &visible, !filter.is_empty());

    let row_h = 26.0;
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut toggle = None;
    ScrollArea::vertical()
        .auto_shrink(false)
        .show_rows(ui, row_h, rows.len(), |ui, range| {
            for row in &rows[range] {
                let size = Vec2::new(ui.available_width(), row_h);
                match row {
                    Row::Group { name, count, open } => {
                        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                        let t = theme::hover_amount(ui, resp.id, resp.hovered());
                        let color = pal.text_dim.lerp_to_gamma(pal.text_bright, t);
                        let turn = Rect::from_center_size(
                            rect.left_center() + Vec2::new(9.0, 0.0),
                            Vec2::splat(9.0),
                        );
                        let icon = if *open {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        };
                        icons::paint(ui.painter(), turn, icon, color);
                        ui.painter().with_clip_rect(rect).text(
                            rect.left_center() + Vec2::new(20.0, 0.0),
                            Align2::LEFT_CENTER,
                            format!("{} ({count})", theme::caps(name)),
                            font(12.0, Weight::Medium),
                            color,
                        );
                        if resp.clicked() {
                            toggle = Some(name.clone());
                        }
                        if members_editable(app, name) {
                            theme::context_menu(&resp, |ui| collection_menu(app, ui, name));
                        }
                    }
                    Row::Game(e) => game_row(app, ui, e, size),
                }
            }
        });
    if let Some(name) = toggle {
        if !app.settings.collapsed_groups.remove(&name) {
            app.settings.collapsed_groups.insert(name);
        }
        app.save_settings();
    }
}

fn members_editable(app: &StearmhApp, name: &str) -> bool {
    app.settings.collections.iter().any(|c| c.name == name)
}

/// Sorts games into Steam's groups: favourites, each collection, then the
/// games in none of them.
fn group_rows<'a>(app: &StearmhApp, visible: &[&'a Entry], searching: bool) -> Vec<Row<'a>> {
    let s = &app.settings;
    let mut groups: Vec<(String, Vec<&'a Entry>)> = Vec::new();
    let pick = |set: &BTreeSet<u32>| -> Vec<&'a Entry> {
        visible
            .iter()
            .copied()
            .filter(|e| set.contains(&e.app_id))
            .collect()
    };
    if !s.favorites.is_empty() {
        groups.push((FAVORITES.into(), pick(&s.favorites)));
    }
    for c in &s.collections {
        groups.push((c.name.clone(), pick(&c.apps)));
    }
    let rest: Vec<&Entry> = visible
        .iter()
        .copied()
        .filter(|e| {
            !s.favorites.contains(&e.app_id)
                && !s.collections.iter().any(|c| c.apps.contains(&e.app_id))
        })
        .collect();
    let rest_name = if groups.is_empty() {
        "All"
    } else {
        "Uncategorized"
    };
    groups.push((rest_name.into(), rest));
    let mut rows = Vec::new();
    for (name, games) in groups {
        if searching && games.is_empty() {
            continue;
        }
        // Every group with a match is open while searching.
        let open = searching || !s.collapsed_groups.contains(&name);
        rows.push(Row::Group {
            name,
            count: games.len(),
            open,
        });
        if open {
            rows.extend(games.into_iter().map(Row::Game));
        }
    }
    rows
}

/// A flat sidebar button with a label or an icon.
fn side_button(
    ui: &mut Ui,
    text: Option<&str>,
    icon: Option<Icon>,
    width: f32,
    on: bool,
) -> Response {
    let pal = theme::p();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, on, text.unwrap_or("Filter"))
    });
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let idle = if on {
        pal.sidebar_selected
    } else {
        pal.widget_inactive
    };
    let hover = if on {
        pal.sidebar_selected
    } else {
        pal.widget_hovered
    };
    let radius = pal.widget_radius.min(8);
    ui.painter()
        .rect_filled(rect, radius, idle.lerp_to_gamma(hover, t));
    if pal.widget_stroke.a() > 0 && !pal.dark {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, pal.widget_stroke),
            StrokeKind::Inside,
        );
    }
    let color = if on || t > 0.5 {
        pal.text_bright
    } else {
        pal.text
    };
    if let Some(text) = text {
        ui.painter().text(
            rect.left_center() + Vec2::new(10.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            font(14.0, Weight::Medium),
            color,
        );
    }
    if let Some(icon) = icon {
        let r = Rect::from_center_size(rect.center(), Vec2::splat(13.0));
        icons::paint(ui.painter(), r, icon, color);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn game_row(app: &mut StearmhApp, ui: &mut Ui, e: &Entry, size: Vec2) {
    let pal = theme::p();
    let selected = app.location.library == LibraryPage::Game(e.app_id);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &e.name));
    let menu_open = resp.context_menu_opened();
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || menu_open);
    let radius = pal.widget_radius.min(8);
    if selected {
        ui.painter().rect_filled(rect, radius, pal.sidebar_selected);
    } else if t > 0.0 {
        ui.painter()
            .rect_filled(rect, radius, pal.sidebar_hover.gamma_multiply(t));
    }
    if menu_open {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, pal.accent.gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
    }
    // `.GameIcon`: 20px, 2px corners.
    let icon = Rect::from_min_size(rect.min + Vec2::new(6.0, 3.0), Vec2::splat(20.0));
    let urls: Vec<String> = e
        .icon
        .clone()
        .or_else(|| app.library.assets.get(&e.app_id)?.small.clone())
        .into_iter()
        .collect();
    let painted = paint_art(ui, &urls, icon, 2, Fit::Cover);
    if !painted {
        ui.painter().rect_filled(icon, 2, pal.widget_inactive);
    }
    let download = app.downloads.get(&e.app_id).filter(|d| !d.finished);
    let downloading = download.is_some();
    let running = app.library.running.contains(&e.app_id);
    let blue = if pal.dark {
        Color32::from_rgb(0x26, 0xb7, 0xff)
    } else {
        pal.accent
    };
    let update = app.library.updates.contains(&e.app_id);
    let (color, note) = if running {
        (pal.in_game, Some("Running".to_owned()))
    } else if let Some(d) = download {
        (blue, Some(format!("{:.0}%", fraction(&d.progress) * 100.0)))
    } else if update && e.installed {
        (blue, Some("Update".to_owned()))
    } else if e.installed {
        (pal.text_bright, None)
    } else {
        (pal.text_dim, None)
    };
    let painter = ui.painter().with_clip_rect(rect);
    let mut right = rect.right() - 6.0;
    if let Some(note) = note {
        let r = painter.text(
            pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            note,
            font(12.0, Weight::Regular),
            color,
        );
        right = r.left() - 6.0;
    }
    let weight = if e.installed {
        Weight::Medium
    } else {
        Weight::Regular
    };
    painter.with_clip_rect(rect.with_max_x(right)).text(
        pos2(icon.right() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        &e.name,
        font(13.0, weight),
        color,
    );
    if resp.clicked() {
        app.open_library_game(e.app_id);
    }
    if resp.double_clicked() && e.installed && !downloading {
        app.send(Command::Launch(e.app_id));
    }
    theme::context_menu(&resp, |ui| game_menu(app, ui, e.app_id));
}

// --- Right-click menus ---------------------------------------------------------

/// The right-click menu of a game, with the client's items and order.
pub fn game_menu(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let on_disk = app.library.installed.get(&app_id).cloned();
    let downloading = app.downloads.get(&app_id).is_some_and(|d| !d.finished);
    let running = app.library.running.contains(&app_id);
    let update = needs_update(app, app_id);
    let owned = app.library.owned.iter().any(|g| g.app_id == app_id);

    if downloading {
        if ui.button("Pause download").clicked() {
            app.send(Command::CancelDownload(app_id));
        }
    } else if running {
        ui.add_enabled(false, egui::Button::new("Running"));
    } else if on_disk.is_some() {
        let ready = !update;
        if ready && ui.button("Play").clicked() {
            app.send(Command::Launch(app_id));
        }
        if update && ui.button("Update").clicked() {
            app.send(Command::Install {
                app_id,
                library: None,
            });
        }
    } else if owned && ui.button("Install").clicked() {
        app.send(Command::Install {
            app_id,
            library: None,
        });
    }
    ui.separator();

    let favorite = app.settings.favorites.contains(&app_id);
    let label = if favorite {
        "Remove from Favorites"
    } else {
        "Add to Favorites"
    };
    if ui.button(label).clicked() {
        toggle_favorite(app, app_id);
    }
    let (inside, outside): (Vec<String>, Vec<String>) = {
        let (a, b): (Vec<_>, Vec<_>) = app
            .settings
            .collections
            .iter()
            .partition(|c| c.apps.contains(&app_id));
        (
            a.into_iter().map(|c| c.name.clone()).collect(),
            b.into_iter().map(|c| c.name.clone()).collect(),
        )
    };
    ui.menu_button("Add to", |ui| {
        for name in &outside {
            if ui.button(name).clicked() {
                app.settings.collection_mut(name).apps.insert(app_id);
                app.save_settings();
            }
        }
        if !outside.is_empty() {
            ui.separator();
        }
        if ui.button("New collection…").clicked() {
            app.library.new_collection = Some((String::new(), Some(app_id)));
        }
    });
    if !inside.is_empty() {
        ui.menu_button("Remove from", |ui| {
            for name in &inside {
                if ui.button(name).clicked() {
                    app.settings.collection_mut(name).apps.remove(&app_id);
                    app.save_settings();
                }
            }
        });
    }
    ui.menu_button("Manage", |ui| {
        if let Some(i) = &on_disk
            && ui.button("Browse local files").clicked()
        {
            let _ = open::that_detached(i.path());
        }
        let hidden = app.settings.hidden.contains(&app_id);
        let label = if hidden {
            "Remove from Hidden"
        } else {
            "Hide this game"
        };
        if ui.button(label).clicked() {
            if !app.settings.hidden.remove(&app_id) {
                app.settings.hidden.insert(app_id);
            }
            app.save_settings();
        }
        if on_disk.is_some() && !downloading {
            if ui.button("Verify integrity of game files").clicked() {
                app.send(Command::Install {
                    app_id,
                    library: None,
                });
            }
            ui.separator();
            if ui.button("Uninstall").clicked() {
                app.library.confirm_uninstall = Some(app_id);
            }
        }
    });
    ui.separator();
    if ui.button("View Store Page").clicked() {
        app.open_store_app(app_id);
    }
    if ui.button("Properties…").clicked() {
        app.library.properties_for = Some(app_id);
    }
}

pub fn needs_update(app: &StearmhApp, app_id: u32) -> bool {
    app.library.updates.contains(&app_id)
        || app
            .library
            .installed
            .get(&app_id)
            .is_some_and(|i| i.needs_update() || !i.is_fully_installed())
}

pub fn toggle_favorite(app: &mut StearmhApp, app_id: u32) {
    if !app.settings.favorites.remove(&app_id) {
        app.settings.favorites.insert(app_id);
    }
    app.save_settings();
}

fn collection_menu(app: &mut StearmhApp, ui: &mut Ui, name: &str) {
    if ui.button("View collection").clicked() {
        app.open_library_page(LibraryPage::Collection(name.to_owned()));
    }
    if ui.button("Rename collection…").clicked() {
        app.library.rename_collection = Some((name.to_owned(), name.to_owned()));
    }
    ui.separator();
    if ui.button("Delete collection…").clicked() {
        app.library.confirm_delete_collection = Some(name.to_owned());
    }
}

// --- Artwork -------------------------------------------------------------------

/// How a picture fills its frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Fill it, cutting off what does not fit.
    Cover,
    /// Show all of it, aligned within the frame.
    Contain(Align2),
}

/// Paints the first of `urls` that exists; returns whether anything was
/// drawn. A picture fades in when it arrives, and the next address is only
/// tried once the one before it has failed.
pub fn paint_art(
    ui: &Ui,
    urls: &[String],
    rect: Rect,
    radius: impl Into<egui::CornerRadius>,
    fit: Fit,
) -> bool {
    let radius = radius.into();
    for url in urls {
        let image = egui::Image::new(url.as_str());
        let fade = egui::Id::unique(("art", url));
        match image.load_for_size(ui.ctx(), rect.size()) {
            Ok(egui::load::TexturePoll::Ready { texture }) => {
                crate::images::touch(ui.ctx(), url);
                let t = ui
                    .ctx()
                    .animate_bool_with_time(fade, true, theme::motion().menu);
                let size = texture.size;
                if size.x <= 0.0 || size.y <= 0.0 {
                    return false;
                }
                let (target, uv) = match fit {
                    Fit::Cover => {
                        let scale = (rect.width() / size.x).max(rect.height() / size.y);
                        let part = rect.size() / (size * scale);
                        (
                            rect,
                            Rect::from_center_size(pos2(0.5, 0.5), part.min(Vec2::splat(1.0))),
                        )
                    }
                    Fit::Contain(align) => {
                        let scale = (rect.width() / size.x).min(rect.height() / size.y);
                        (
                            align.align_size_within_rect(size * scale, rect),
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        )
                    }
                };
                image
                    .uv(uv)
                    .corner_radius(radius)
                    .tint(Color32::from_white_alpha((255.0 * t) as u8))
                    .paint_at(ui, target);
                return true;
            }
            Ok(egui::load::TexturePoll::Pending { .. }) => {
                ui.ctx()
                    .animate_bool_with_time(fade, false, theme::motion().menu);
                return false;
            }
            Err(_) => {}
        }
    }
    false
}

/// The addresses to try for a game's portrait capsule.
fn portrait_urls(app: &StearmhApp, app_id: u32) -> Vec<String> {
    let known = app.library.assets.get(&app_id);
    known
        .and_then(|a| a.portrait.clone())
        .into_iter()
        .chain([art::capsule_portrait(app_id)])
        .collect()
}

/// The addresses to try for a game's wide capsule.
pub fn header_urls(app: &StearmhApp, app_id: u32) -> Vec<String> {
    let known = app.library.assets.get(&app_id);
    known
        .and_then(|a| a.header.clone())
        .into_iter()
        .chain([art::header(app_id)])
        .collect()
}

/// Paints a game's small square icon; returns false if it has none.
pub fn paint_icon(app: &StearmhApp, ui: &Ui, app_id: u32, rect: Rect) -> bool {
    app.library
        .owned
        .iter()
        .find(|g| g.app_id == app_id)
        .and_then(|g| g.icon_url())
        .is_some_and(|url| paint_art(ui, &[url], rect, 2, Fit::Cover))
}

/// A portrait game capsule: click to open, right-click for the menu.
fn capsule(app: &mut StearmhApp, ui: &mut Ui, e: &Entry, w: f32) {
    let pal = theme::p();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, w * 1.5), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &e.name));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let radius = pal.card_radius.min(10);
    // The capsule under the pointer comes forward a little.
    let rect = rect.expand(2.0 * t);
    if t > 0.0 {
        ui.painter()
            .add(theme::shadow_shape(rect, radius, 1.0 + 2.0 * t));
    }
    let portrait = portrait_urls(app, e.app_id);
    if !paint_art(ui, &portrait, rect, radius, Fit::Cover) {
        // Steam's placeholder: a gradient with the wide artwork, if there is
        // any, and the title.
        theme::rounded_gradient(
            ui.painter(),
            rect,
            radius,
            pal.placeholder.0,
            pal.placeholder.1,
        );
        let banner = Rect::from_min_size(
            rect.min + Vec2::new(0.0, rect.height() * 0.22),
            Vec2::new(rect.width(), rect.width() * 215.0 / 460.0),
        );
        let has_banner = failed(ui, &portrait)
            && paint_art(ui, &header_urls(app, e.app_id), banner, 0, Fit::Cover);
        let title = ui.painter().layout(
            e.name.clone(),
            font(14.0, Weight::Medium),
            pal.text,
            rect.width() - 20.0,
        );
        let y = if has_banner {
            banner.bottom() + 12.0
        } else {
            rect.center().y - title.size().y / 2.0
        };
        ui.painter().with_clip_rect(rect.shrink(6.0)).galley(
            pos2(rect.center().x - title.size().x / 2.0, y),
            title,
            pal.text,
        );
    }
    if let Some(d) = app.downloads.get(&e.app_id).filter(|d| !d.finished) {
        let strip = rect.with_min_y(rect.bottom() - 26.0);
        ui.painter().rect_filled(
            strip,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: radius,
                se: radius,
            },
            Color32::from_black_alpha(190),
        );
        let f = fraction(&d.progress);
        ui.painter().text(
            strip.center() - Vec2::new(0.0, 2.0),
            Align2::CENTER_CENTER,
            format!("Downloading {:.0}%", f * 100.0),
            font(11.5, Weight::Medium),
            Color32::WHITE,
        );
        let line = strip.with_min_y(strip.bottom() - 3.0);
        ui.painter().rect_filled(
            line.with_max_x(line.left() + line.width() * f),
            0,
            pal.progress.fill.0,
        );
    }
    if t > 0.0 {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, Color32::from_white_alpha((110.0 * t) as u8)),
            StrokeKind::Inside,
        );
    }
    if resp.clicked() {
        app.open_library_game(e.app_id);
    }
    theme::context_menu(&resp, |ui| game_menu(app, ui, e.app_id));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&e.name);
}

/// Whether every address has been tried without success.
fn failed(ui: &Ui, urls: &[String]) -> bool {
    urls.iter().all(|u| {
        egui::Image::new(u.as_str())
            .load_for_size(ui.ctx(), Vec2::splat(100.0))
            .is_err()
    })
}

// --- Pages ---------------------------------------------------------------------

fn page_frame<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) {
    ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::same(20))
                .show(ui, |ui| add(ui));
        });
}

fn heading(ui: &mut Ui, text: String) {
    ui.label(
        RichText::new(text)
            .size(16.0)
            .medium()
            .color(theme::p().text_bright),
    );
}

/// A grid of capsules. Only the rows on screen are laid out in full.
fn grid(app: &mut StearmhApp, ui: &mut Ui, games: &[&Entry]) {
    let gap = 14.0;
    let min = 150.0;
    let width = ui.available_width();
    let per_row = ((width + gap) / (min + gap)).floor().max(1.0);
    // Capsules stretch a little so each row fills the width.
    let w = ((width - gap * (per_row - 1.0)) / per_row).min(190.0);
    ui.spacing_mut().item_spacing = Vec2::splat(gap);
    for row in games.chunks(per_row as usize) {
        let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, w * 1.5));
        if ui.is_rect_visible(rect) {
            ui.horizontal(|ui| {
                for e in row {
                    capsule(app, ui, e, w);
                }
            });
        } else {
            ui.allocate_space(rect.size());
        }
    }
}

fn home(app: &mut StearmhApp, ui: &mut Ui, all: &[Entry]) {
    let shown: Vec<&Entry> = all
        .iter()
        .filter(|e| !app.settings.hidden.contains(&e.app_id))
        .collect();
    page_frame(ui, "library-home", |ui| {
        if shown.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Your library is empty").size(20.0));
                ui.add_space(8.0);
                if theme::blue_button(ui, "Browse the Store", Vec2::new(200.0, 36.0)).clicked() {
                    app.go_tab(Tab::Store);
                }
            });
            return;
        }
        let mut recent: Vec<&Entry> = shown
            .iter()
            .copied()
            .filter(|e| {
                e.last_played > 0 || app.downloads.get(&e.app_id).is_some_and(|d| !d.finished)
            })
            .collect();
        recent.sort_by_key(|e| {
            let downloading = app.downloads.get(&e.app_id).is_some_and(|d| !d.finished);
            (!downloading, std::cmp::Reverse(e.last_played))
        });
        if !recent.is_empty() {
            heading(ui, "Recent Games".into());
            ui.add_space(4.0);
            ScrollArea::horizontal().id_salt("recent").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for e in recent.iter().take(14) {
                        capsule(app, ui, e, 150.0);
                    }
                });
                ui.add_space(12.0);
            });
            ui.add_space(12.0);
        }
        ui.horizontal(|ui| {
            heading(ui, format!("All Games ({})", shown.len()));
            ui.add_space(12.0);
            ui.label(
                RichText::new(theme::caps("SORT BY"))
                    .size(12.0)
                    .color(theme::p().text_dim),
            );
            egui::ComboBox::from_id_salt("sort")
                .selected_text(app.library.sort.label())
                .show_ui(ui, |ui| {
                    for s in GameSort::ALL {
                        ui.selectable_value(&mut app.library.sort, s, s.label());
                    }
                });
        });
        ui.add_space(4.0);
        let mut games = shown.clone();
        match app.library.sort {
            GameSort::Name => {}
            GameSort::Playtime => games.sort_by_key(|e| std::cmp::Reverse(e.playtime)),
            GameSort::LastPlayed => games.sort_by_key(|e| std::cmp::Reverse(e.last_played)),
        }
        grid(app, ui, &games);
    });
}

fn collections(app: &mut StearmhApp, ui: &mut Ui, all: &[Entry]) {
    let names: Vec<String> = [FAVORITES.to_owned()]
        .into_iter()
        .chain(app.settings.collections.iter().map(|c| c.name.clone()))
        .chain((!app.settings.hidden.is_empty()).then(|| HIDDEN.to_owned()))
        .collect();
    page_frame(ui, "collections", |ui| {
        heading(ui, format!("Your Collections ({})", names.len()));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(16.0);
            if new_collection_tile(ui).clicked() {
                app.library.new_collection = Some((String::new(), None));
            }
            for name in &names {
                collection_tile(app, ui, all, name);
            }
        });
    });
}

const TILE: Vec2 = Vec2::new(200.0, 200.0);

fn tile_base(ui: &mut Ui, name: &str) -> (Rect, Response, f32) {
    let pal = theme::p();
    let (rect, resp) = ui.allocate_exact_size(TILE, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let radius = pal.card_radius.min(18);
    if t > 0.0 || pal.shadow {
        ui.painter()
            .add(theme::shadow_shape(rect, radius, 0.7 + 1.5 * t));
    }
    ui.painter().rect_filled(rect, radius, pal.panel);
    if pal.card_stroke.a() > 0 {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, pal.card_stroke),
            StrokeKind::Inside,
        );
    }
    (
        rect,
        resp.on_hover_cursor(egui::CursorIcon::PointingHand),
        t,
    )
}

fn new_collection_tile(ui: &mut Ui) -> Response {
    let pal = theme::p();
    let (rect, resp, t) = tile_base(ui, "Create a new collection");
    let color = pal.text_dim.lerp_to_gamma(pal.text_bright, t);
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center() - Vec2::new(0.0, 14.0), Vec2::splat(40.0)),
        Icon::Plus,
        color,
    );
    ui.painter().text(
        rect.center() + Vec2::new(0.0, 34.0),
        Align2::CENTER_CENTER,
        "Create a new collection",
        font(13.0, Weight::Medium),
        color,
    );
    resp
}

/// A collection: a strip of its first games over its name and size.
fn collection_tile(app: &mut StearmhApp, ui: &mut Ui, all: &[Entry], name: &str) {
    let pal = theme::p();
    let set = members(app, name);
    let games: Vec<&Entry> = all.iter().filter(|e| set.contains(&e.app_id)).collect();
    let (rect, resp, _) = tile_base(ui, name);
    let radius = pal.card_radius.min(18);
    let art_h = 146.0;
    let slot = rect.width() / 2.0;
    // Up to four capsules, two by two, inside the tile's rounded top.
    let art = Rect::from_min_size(rect.min, Vec2::new(rect.width(), art_h));
    if games.is_empty() {
        let icon = if name == FAVORITES {
            Icon::Heart
        } else {
            Icon::Grid
        };
        icons::paint(
            ui.painter(),
            Rect::from_center_size(art.center(), Vec2::splat(44.0)),
            icon,
            pal.text_dim.gamma_multiply(0.6),
        );
    }
    for (i, e) in games.iter().take(4).enumerate() {
        let r = Rect::from_min_size(
            rect.min + Vec2::new(slot * (i % 2) as f32, art_h / 2.0 * (i / 2) as f32),
            Vec2::new(slot, art_h / 2.0),
        );
        let corner = if i < 2 { radius } else { 0 };
        paint_art(
            ui,
            &header_urls(app, e.app_id),
            r.shrink(1.0),
            corner.min(6),
            Fit::Cover,
        );
    }
    let painter = ui.painter().with_clip_rect(rect.shrink(8.0));
    painter.text(
        pos2(rect.left() + 14.0, art.bottom() + 18.0),
        Align2::LEFT_CENTER,
        name,
        font(15.0, Weight::Medium),
        pal.text_bright,
    );
    painter.text(
        pos2(rect.left() + 14.0, art.bottom() + 37.0),
        Align2::LEFT_CENTER,
        match games.len() {
            1 => "1 game".to_owned(),
            n => format!("{n} games"),
        },
        font(12.0, Weight::Regular),
        pal.text_dim,
    );
    if resp.clicked() {
        app.open_library_page(LibraryPage::Collection(name.to_owned()));
    }
    if members_editable(app, name) {
        theme::context_menu(&resp, |ui| collection_menu(app, ui, name));
    }
}

fn collection(app: &mut StearmhApp, ui: &mut Ui, all: &[Entry], name: &str) {
    let set = members(app, name);
    let games: Vec<&Entry> = all.iter().filter(|e| set.contains(&e.app_id)).collect();
    page_frame(ui, "collection", |ui| {
        ui.horizontal(|ui| {
            heading(ui, format!("{name} ({})", games.len()));
            if members_editable(app, name) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Delete").clicked() {
                        app.library.confirm_delete_collection = Some(name.to_owned());
                    }
                    if ui.button("Rename").clicked() {
                        app.library.rename_collection = Some((name.to_owned(), name.to_owned()));
                    }
                });
            }
        });
        ui.add_space(8.0);
        if games.is_empty() {
            ui.label(
                RichText::new(
                    "Right-click a game and choose \u{201c}Add to\u{201d} to put it here.",
                )
                .color(theme::p().text_dim),
            );
        }
        grid(app, ui, &games);
    });
}

/// Why `name` cannot be used for a collection, if it cannot.
fn name_problem(app: &StearmhApp, name: &str, old: Option<&str>) -> Option<&'static str> {
    let name = name.trim();
    let taken = |n: &str| n.eq_ignore_ascii_case(name);
    if name.is_empty() {
        Some("Enter a name.")
    } else if taken(FAVORITES) || taken(HIDDEN) {
        Some("Steam already uses this name.")
    } else if old != Some(name) && app.settings.collections.iter().any(|c| taken(&c.name)) {
        Some("You already have a collection with this name.")
    } else {
        None
    }
}

/// A dialog that asks for a name. Returns the answer once given.
fn name_dialog(
    ctx: &egui::Context,
    title: &str,
    accept: &str,
    text: &mut String,
    problem: impl Fn(&str) -> Option<&'static str>,
) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique(title)).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.heading(title);
        ui.add_space(6.0);
        ui.label("Collection name:");
        let edit = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
        if text.is_empty() && !edit.has_focus() {
            edit.request_focus();
        }
        let issue = problem(text);
        ui.label(
            RichText::new(issue.filter(|_| !text.is_empty()).unwrap_or(" "))
                .size(12.0)
                .color(theme::p().error),
        );
        ui.horizontal(|ui| {
            let go = ui
                .add_enabled_ui(issue.is_none(), |ui| {
                    theme::blue_button(ui, accept, Vec2::new(110.0, 32.0)).clicked()
                })
                .inner;
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if issue.is_none() && (go || enter) {
                answer = Some(true);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(false);
            }
        });
    });
    if modal.should_close() {
        answer = Some(false);
    }
    answer
}

fn collection_dialogs(app: &mut StearmhApp, ctx: &egui::Context) {
    if let Some((mut name, game)) = app.library.new_collection.take() {
        let r = name_dialog(ctx, "New Collection", "Create", &mut name, |n| {
            name_problem(app, n, None)
        });
        match r {
            Some(true) => {
                app.settings.collections.push(stearmh_library::Collection {
                    name: name.trim().to_owned(),
                    apps: game.into_iter().collect(),
                });
                app.settings
                    .collections
                    .sort_by_cached_key(|c| c.name.to_lowercase());
                app.save_settings();
            }
            Some(false) => {}
            None => app.library.new_collection = Some((name, game)),
        }
    }
    if let Some((old, mut name)) = app.library.rename_collection.take() {
        let r = name_dialog(ctx, "Rename Collection", "Rename", &mut name, |n| {
            name_problem(app, n, Some(&old))
        });
        match r {
            Some(true) => {
                let name = name.trim().to_owned();
                app.settings.collection_mut(&old).name.clone_from(&name);
                if app.settings.collapsed_groups.remove(&old) {
                    app.settings.collapsed_groups.insert(name.clone());
                }
                if app.location.library == LibraryPage::Collection(old) {
                    app.location.library = LibraryPage::Collection(name);
                }
                app.save_settings();
            }
            Some(false) => {}
            None => app.library.rename_collection = Some((old, name)),
        }
    }
    if let Some(name) = app.library.confirm_delete_collection.take() {
        let mut keep = true;
        let modal = egui::Modal::new(egui::Id::unique("delete-collection")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Delete Collection");
            ui.label(format!(
                "Delete the collection \u{201c}{name}\u{201d}? Its games stay in your library."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if theme::blue_button(ui, "Delete", Vec2::new(110.0, 32.0)).clicked() {
                    app.settings.collections.retain(|c| c.name != name);
                    app.settings.collapsed_groups.remove(&name);
                    if app.location.library == LibraryPage::Collection(name.clone()) {
                        app.location.library = LibraryPage::Collections;
                    }
                    app.save_settings();
                    keep = false;
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });
        if keep && !modal.should_close() {
            app.library.confirm_delete_collection = Some(name);
        }
    }
}

/// Properties and confirmation dialogs.
pub fn dialogs(app: &mut StearmhApp, ctx: &egui::Context) {
    collection_dialogs(app, ctx);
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
                    RichText::new(theme::caps("LAUNCH OPTIONS"))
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
                        RichText::new(theme::caps("INSTALLED FILES"))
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
