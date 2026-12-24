//! A game's page in the library, laid out like the Steam client's: hero and
//! logo, the play bar, a row of links, the activity feed, and friends and
//! achievements down the side.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Rect, Response, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2,
};
use stearmh_steam::apps::art;
use stearmh_steam::content::Phase;
use stearmh_steam::game::{Achievement, NewsItem, Pin, Playtime};

use super::library;
use crate::app::{ProfileSection, StearmhApp, fraction};
use crate::art::{Art, Fit, paint_art, preload};
use crate::backend::Command;
use crate::fonts::{RichWeight, Weight, font};
use crate::icons::{self, Icon};
use crate::theme;

const PLAY: Vec2 = Vec2::new(190.0, 48.0);

pub fn show(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    app.want_game_page(app_id);
    ScrollArea::vertical()
        .id_salt(("game", app_id))
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            hero(app, ui, app_id);
            play_bar(app, ui, app_id);
            links(app, ui, app_id);
            ui.add_space(12.0);
            egui::Frame::new()
                .inner_margin(Margin::symmetric(20, 4))
                .show(ui, |ui| columns(app, ui, app_id));
            ui.add_space(24.0);
        });
}

// --- Hero ------------------------------------------------------------------------

/// The addresses to try for a game's hero image.
fn hero_urls(app: &StearmhApp, app_id: u32) -> Vec<String> {
    let branding = app.library.branding.get(&app_id);
    let known = app.library.assets.get(&app_id);
    branding
        .and_then(|b| b.hero.clone())
        .into_iter()
        .chain(known.and_then(|a| a.hero.clone()))
        .chain([art::hero(app_id)])
        .collect()
}

/// The addresses to try for a game's logo.
fn logo_urls(app: &StearmhApp, app_id: u32) -> Vec<String> {
    let branding = app.library.branding.get(&app_id);
    branding
        .and_then(|b| b.logo.clone())
        .into_iter()
        .chain([art::logo(app_id)])
        .collect()
}

/// Loads what the pages of the games the user is about to open need.
pub fn prepare(app: &mut StearmhApp, ctx: &egui::Context) {
    for app_id in app.intent.wanted() {
        app.want_game_page(app_id);
        if !app.branding_settled(ctx, app_id) {
            continue;
        }
        let hero = preload(ctx, &hero_urls(app, app_id));
        let logo = preload(ctx, &logo_urls(app, app_id));
        if hero && logo {
            app.intent.done(app_id);
        }
    }
}

fn hero(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let pal = theme::p();
    let w = ui.available_width();
    // `--header-height: 24vw`, within sensible limits.
    let h = (w * 0.32).clamp(200.0, 380.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let settled = app.branding_settled(ui.ctx(), app_id);
    let art = Art::find(ui, &hero_urls(app, app_id));
    if !art.covers() {
        // Shown until (or instead of) the artwork.
        theme::gradient(ui.painter(), rect, pal.hero_top, pal.game_bar, false);
    }
    art.paint(ui, rect, 0, Fit::Cover);
    // The artwork fades into the bar below it.
    theme::gradient(
        ui.painter(),
        rect.with_min_y(rect.bottom() - 60.0),
        Color32::TRANSPARENT,
        pal.game_bar
            .gamma_multiply(if pal.dark { 0.85 } else { 0.0 }),
        false,
    );

    // `.BoxSizerContainer`: the logo's area is inset by 16px and 26px.
    let area = rect.shrink2(Vec2::new(26.0, 16.0));
    let branding = app.library.branding.get(&app_id);
    let place = branding.map(|b| b.placement).unwrap_or_default();
    let align = |pin| match pin {
        Pin::Start => egui::Align::Min,
        Pin::Center => egui::Align::Center,
        Pin::End => egui::Align::Max,
    };
    let anchor = Align2([align(place.x), align(place.y)]);
    let frame = anchor.align_size_within_rect(
        Vec2::new(area.width() * place.width, area.height() * place.height),
        area,
    );
    if !settled {
        // Where the logo goes is not known yet; do not make it jump.
        return;
    }
    let logo = Art::find(ui, &logo_urls(app, app_id));
    logo.paint(ui, frame, 0, Fit::Contain(anchor));
    // The name stands in for a logo that does not exist, not for one that is
    // on its way.
    if logo.missing() {
        let name = app.game_name(app_id);
        let painter = ui.painter().with_clip_rect(area);
        let at = area.left_bottom() - Vec2::new(0.0, 8.0);
        let f = font(36.0, Weight::Bold);
        painter.text(
            at + Vec2::splat(1.5),
            Align2::LEFT_BOTTOM,
            &name,
            f.clone(),
            Color32::from_black_alpha(150),
        );
        painter.text(at, Align2::LEFT_BOTTOM, &name, f, pal.on_art);
    }
}

// --- Play bar ----------------------------------------------------------------------

fn play_bar(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let pal = theme::p();
    egui::Frame::new()
        .fill(pal.game_bar)
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(18.0, 2.0);
                let download = app
                    .downloads
                    .get(&app_id)
                    .filter(|d| !d.finished)
                    .map(|d| (d.progress.clone(), d.rate));
                if let Some((progress, rate)) = download {
                    if theme::steam_button(
                        ui,
                        &theme::caps("PAUSE"),
                        pal.secondary,
                        Vec2::new(120.0, 48.0),
                    )
                    .clicked()
                    {
                        app.send(Command::CancelDownload(app_id));
                    }
                    let w = (ui.available_width() - 130.0).clamp(160.0, 520.0);
                    let status = app.library.status.get(&app_id).map(String::as_str);
                    download_status(ui, &progress, rate, status, w);
                } else {
                    main_button(app, ui, app_id);
                    match app.library.status.get(&app_id) {
                        Some(text) => {
                            ui.label(RichText::new(text).size(14.0).color(pal.text_bright));
                        }
                        None => stats(app, ui, app_id),
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    bar_buttons(app, ui, app_id);
                });
            });
        });
}

fn main_button(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let pal = theme::p();
    let on_disk = app.library.installed.contains_key(&app_id);
    let started = app
        .library
        .installed
        .get(&app_id)
        .is_some_and(|i| i.build_id == 0);
    let resp = if app.library.running.contains(&app_id) {
        theme::filled_button(ui, &theme::caps("RUNNING"), pal.panel, pal.panel, PLAY)
    } else if on_disk && !library::needs_update(app, app_id) {
        let r = theme::steam_button(ui, &theme::caps("PLAY"), pal.play, PLAY);
        if r.clicked() {
            app.send(Command::Launch(app_id));
        }
        r
    } else {
        let label = match (on_disk, started) {
            (false, _) => "INSTALL",
            (true, true) => "RESUME",
            (true, false) => "UPDATE",
        };
        let r = theme::blue_button(ui, &theme::caps(label), PLAY);
        if r.clicked() {
            app.send(Command::Install {
                app_id,
                library: None,
            });
        }
        r
    };
    theme::context_menu(&resp, |ui| library::game_menu(app, ui, app_id));
}

/// Phase, size and speed above a bar with the percentage in its middle.
/// `status` says more than the phase about what is done before downloading.
pub fn download_status(
    ui: &mut Ui,
    progress: &stearmh_steam::content::Progress,
    rate: f64,
    status: Option<&str>,
    width: f32,
) {
    let pal = theme::p();
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 4.0;
        let (name, amount) = match progress.phase {
            Phase::Preparing => ("PREPARING", None),
            Phase::Verifying => ("VERIFYING", Some(fraction(progress))),
            _ => ("DOWNLOADING", Some(fraction(progress))),
        };
        ui.horizontal(|ui| {
            let name = status.map_or_else(|| name.to_owned(), theme::caps);
            ui.label(RichText::new(name).size(12.0).medium().color(pal.accent));
            if progress.total_bytes > 0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut text = format!(
                        "{} / {}",
                        theme::bytes(progress.done_bytes),
                        theme::bytes(progress.total_bytes)
                    );
                    if progress.phase == Phase::Downloading && rate > 0.0 {
                        text.push_str(&format!("  •  {}/s", theme::bytes(rate as u64)));
                    }
                    ui.label(RichText::new(text).size(12.0).color(pal.text_dim));
                });
            }
        });
        let text = match amount {
            Some(f) => format!("{:.0}%", f * 100.0),
            None => String::new(),
        };
        theme::progress_bar(ui, amount, &text, Vec2::new(width, 20.0));
    });
}

fn stats(app: &StearmhApp, ui: &mut Ui, app_id: u32) {
    let owned = app.library.owned.iter().find(|g| g.app_id == app_id);
    let page = app.library.pages.get(&app_id);
    ui.spacing_mut().item_spacing.x = 26.0;
    if let Some(g) = owned {
        stat(
            ui,
            Icon::Calendar,
            "LAST PLAYED",
            &theme::day(u64::from(g.last_played)),
        );
        stat(
            ui,
            Icon::Clock,
            "PLAY TIME",
            &theme::playtime(g.playtime_forever),
        );
    }
    if let Some(list) = page
        .and_then(|p| p.achievements.as_ref())
        .filter(|l| !l.is_empty())
    {
        let done = list.iter().filter(|a| a.unlocked).count();
        if ui.available_width() > 260.0 {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(150.0, 40.0), Sense::hover());
            stat_at(
                ui,
                rect,
                Icon::Trophy,
                "ACHIEVEMENTS",
                &format!("{done}/{}", list.len()),
            );
            // A thin bar beside the count, as in the client.
            let line = Rect::from_min_max(
                pos2(rect.left() + 82.0, rect.top() + 28.0),
                pos2(rect.right(), rect.top() + 32.0),
            );
            let p = theme::p().progress;
            ui.painter().rect_filled(line, 2, p.track);
            let mut fill = line;
            fill.set_width(line.width() * done as f32 / list.len() as f32);
            ui.painter().rect_filled(fill, 2, p.fill.0);
        }
    } else if let Some(i) = app.library.installed.get(&app_id)
        && i.size_on_disk > 0
        && ui.available_width() > 240.0
    {
        stat(
            ui,
            Icon::Folder,
            "SIZE ON DISK",
            &theme::bytes(i.size_on_disk),
        );
    }
}

fn stat(ui: &mut Ui, icon: Icon, label: &str, value: &str) {
    let w = {
        let measure = |t: &str, s| {
            ui.painter()
                .layout_no_wrap(t.into(), font(s, Weight::Regular), Color32::WHITE)
                .size()
                .x
        };
        measure(&theme::caps(label), 12.5).max(measure(value, 13.0)) + 38.0
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
    stat_at(ui, rect, icon, label, value);
}

fn stat_at(ui: &Ui, rect: Rect, icon: Icon, label: &str, value: &str) {
    let pal = theme::p();
    // `.PlayBarLabel` is white at 52%, `.PlayBarDetailLabel` at 32%.
    let (strong, weak) = if pal.dark {
        (
            Color32::from_white_alpha(170),
            Color32::from_white_alpha(120),
        )
    } else {
        (pal.text, pal.text_dim)
    };
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 11.0, rect.center().y), Vec2::splat(20.0));
    icons::paint(ui.painter(), icon_rect, icon, weak);
    let x = rect.left() + 32.0;
    ui.painter().text(
        pos2(x, rect.top() + 11.0),
        Align2::LEFT_CENTER,
        theme::caps(label),
        font(12.5, Weight::Medium),
        strong,
    );
    ui.painter().text(
        pos2(x, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        value,
        font(13.0, Weight::Regular),
        weak,
    );
}

fn bar_buttons(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let favorite = app.settings.favorites.contains(&app_id);
    let (icon, hint, color) = if favorite {
        (
            Icon::HeartFilled,
            "Remove from Favorites",
            theme::p().accent,
        )
    } else {
        (Icon::Heart, "Add to Favorites", theme::p().text_dim)
    };
    if icons::colored_button(ui, icon, 36.0, hint, color).clicked() {
        library::toggle_favorite(app, app_id);
    }
    if icons::button(ui, Icon::Info, 36.0, "Properties").clicked() {
        app.library.properties_for = Some(app_id);
    }
    let gear = icons::button(ui, Icon::Gear, 36.0, "Manage");
    egui::Popup::menu(&gear)
        .style(theme::menu_style as fn(&mut egui::Style))
        .show(|ui| {
            ui.set_min_width(180.0);
            library::game_menu(app, ui, app_id);
        });
}

// --- Links -------------------------------------------------------------------------

fn links(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let pal = theme::p();
    let owned = app
        .library
        .owned
        .iter()
        .find(|g| g.app_id == app_id)
        .cloned()
        .unwrap_or_default();
    let has_dlc = owned.has_dlc
        || app
            .library
            .pages
            .get(&app_id)
            .is_some_and(|p| !p.dlc.is_empty());
    let community = format!("https://steamcommunity.com/app/{app_id}");
    let mut items = vec![(
        "Store Page",
        format!("https://store.steampowered.com/app/{app_id}/"),
    )];
    if has_dlc {
        items.push((
            "DLC",
            format!("https://store.steampowered.com/dlc/{app_id}"),
        ));
    }
    items.push(("Community Hub", community.clone()));
    items.push((
        "Points Shop",
        format!("https://store.steampowered.com/points/shop/app/{app_id}"),
    ));
    items.push(("Discussions", format!("{community}/discussions/")));
    items.push(("Guides", format!("{community}/guides/")));
    if owned.has_workshop {
        items.push(("Workshop", format!("{community}/workshop/")));
    }
    if owned.has_market {
        items.push((
            "Market",
            format!("https://steamcommunity.com/market/search?appid={app_id}"),
        ));
    }
    items.push((
        "Support",
        format!("https://help.steampowered.com/en/wizard/HelpWithGame/?appid={app_id}"),
    ));
    egui::Frame::new()
        .fill(if pal.dark {
            pal.library_bg
        } else {
            Color32::TRANSPARENT
        })
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                for (label, url) in items {
                    if text_link(ui, label).clicked() {
                        app.open_url(ui.ctx(), &url);
                    }
                }
            });
        });
}

/// A quiet 13px link with a soft background under the pointer.
fn text_link(ui: &mut Ui, label: &str) -> Response {
    let pal = theme::p();
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        font(13.0, Weight::Regular),
        Color32::PLACEHOLDER,
    );
    let (rect, resp) =
        ui.allocate_exact_size(galley.size() + Vec2::new(24.0, 10.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, label));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    ui.painter().rect_filled(
        rect,
        pal.widget_radius.min(14),
        pal.sidebar_hover.gamma_multiply(t),
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        pal.text_dim.lerp_to_gamma(pal.text_bright, 0.25 + 0.75 * t),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// --- Columns -----------------------------------------------------------------------

fn columns(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let full = ui.available_width();
    if full < 760.0 {
        side(app, ui, app_id);
        ui.add_space(16.0);
        main(app, ui, app_id);
        return;
    }
    let gap = 24.0;
    let side_w = (full * 0.32).clamp(260.0, 380.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            ui.set_width(full - side_w - gap);
            main(app, ui, app_id);
        });
        ui.vertical(|ui| {
            ui.set_width(side_w);
            side(app, ui, app_id);
        });
    });
}

/// `.SectionHeader`: 14px, spaced capitals.
fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(if theme::skin() == theme::Skin::Apple {
        RichText::new(title)
            .size(21.0)
            .medium()
            .color(theme::p().text_bright)
    } else {
        RichText::new(title.to_uppercase())
            .size(14.0)
            .extra_letter_spacing(1.0)
            .color(theme::p().text_dim)
    });
    ui.add_space(8.0);
}

fn main(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let Some(page) = app.library.pages.get(&app_id) else {
        return;
    };
    if page.show_all_achievements {
        let list = page.achievements.clone().unwrap_or_default();
        all_achievements(app, ui, app_id, &list);
        return;
    }
    section(ui, "Activity");
    let news = page.news.clone();
    let mut open = None;
    match &news {
        None => {
            ui.spinner();
        }
        Some(Err(e)) => {
            ui.label(RichText::new(e).color(theme::p().text_dim));
        }
        Some(Ok(list)) if list.is_empty() => {
            ui.label(
                RichText::new("There is no recent news for this game.").color(theme::p().text_dim),
            );
        }
        Some(Ok(list)) => {
            let mut day = String::new();
            for item in list {
                let d = theme::day(item.time);
                if d != day {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(theme::caps(&d))
                            .size(14.0)
                            .extra_letter_spacing(1.0)
                            .color(theme::p().text_dim),
                    );
                    ui.add_space(6.0);
                    day = d;
                }
                if news_card(ui, item).clicked() {
                    open = Some(item.url.clone());
                }
                ui.add_space(14.0);
            }
        }
    }
    if let Some(url) = open {
        app.open_url(ui.ctx(), &url);
    }
}

fn news_card(ui: &mut Ui, item: &NewsItem) -> Response {
    let pal = theme::p();
    let w = ui.available_width();
    let banner_h = if item.major { 26.0 } else { 0.0 };
    let image_w = if item.image.is_some() && w > 420.0 {
        (w * 0.38).min(275.0)
    } else {
        0.0
    };
    let image_h = image_w * 9.0 / 16.0;
    let pad = 14.0;
    let text_w = w - pad * 2.0 - if image_w > 0.0 { image_w + pad } else { 0.0 };
    let kind = ui.painter().layout_no_wrap(
        theme::caps(item.kind),
        font(12.0, Weight::Regular),
        pal.text_dim,
    );
    let title = ui.painter().layout(
        item.title.clone(),
        font(18.0, Weight::Regular),
        Color32::PLACEHOLDER,
        text_w,
    );
    let summary = ui.painter().layout(
        item.summary.clone(),
        font(13.0, Weight::Regular),
        pal.text_dim,
        text_w,
    );
    let text_h = kind.size().y + 6.0 + title.size().y + 8.0 + summary.size().y + 26.0;
    let h = banner_h + pad * 2.0 + text_h.max(image_h);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &item.title));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let radius = pal.card_radius.min(18);
    if pal.dark {
        // `.PartnerEvent`: a faint light rising from below, brighter on hover.
        let base = Color32::from_rgb(0x2a, 0x2f, 0x37);
        let lit = Color32::from_rgb(0x39, 0x40, 0x4a);
        theme::rounded_gradient(
            ui.painter(),
            rect,
            radius,
            base,
            base.lerp_to_gamma(lit, 0.55 + 0.45 * t),
        );
    } else {
        ui.painter().add(theme::shadow_shape(rect, radius, 0.6 + t));
        ui.painter().rect_filled(rect, radius, pal.panel);
        if pal.card_stroke.a() > 0 {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, pal.card_stroke),
                StrokeKind::Inside,
            );
        }
    }
    if item.major {
        // `.PartnerEventFeaturedHeader`.
        let strip = rect.with_max_y(rect.top() + banner_h);
        ui.painter().rect_filled(
            strip,
            CornerRadius {
                nw: radius,
                ne: radius,
                sw: 0,
                se: 0,
            },
            pal.accent.gamma_multiply(if pal.dark { 0.7 } else { 1.0 }),
        );
        ui.painter().text(
            strip.left_center() + Vec2::new(pad, 0.0),
            Align2::LEFT_CENTER,
            theme::caps("MAJOR UPDATE"),
            font(13.0, Weight::Medium),
            Color32::WHITE,
        );
        if pal.dark {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, pal.accent.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
        }
    }
    let mut at = rect.min + Vec2::new(pad, banner_h + pad);
    if let (Some(url), true) = (&item.image, image_w > 0.0) {
        let frame = Rect::from_min_size(at, Vec2::new(image_w, image_h));
        ui.painter()
            .rect_filled(frame, radius.min(8), pal.placeholder.1);
        paint_art(
            ui,
            std::slice::from_ref(url),
            frame,
            radius.min(8),
            Fit::Cover,
        );
        at.x += image_w + pad;
    }
    let kind_h = kind.size().y;
    let title_h = title.size().y;
    let summary_h = summary.size().y;
    ui.painter().galley(at, kind, pal.text_dim);
    at.y += kind_h + 6.0;
    let title_color = pal.text.lerp_to_gamma(pal.text_bright, t);
    ui.painter().galley(at, title, title_color);
    at.y += title_h + 8.0;
    ui.painter().galley(at, summary, pal.text_dim);
    at.y += summary_h + 10.0;
    let mut x = at.x;
    for (icon, n) in [
        (Icon::ThumbUp, item.votes_up),
        (Icon::Comment, item.comments),
    ] {
        if n == 0 {
            continue;
        }
        icons::paint(
            ui.painter(),
            Rect::from_min_size(pos2(x, at.y), Vec2::splat(12.0)),
            icon,
            pal.text_dim,
        );
        let r = ui.painter().text(
            pos2(x + 18.0, at.y + 6.0),
            Align2::LEFT_CENTER,
            theme::count(u64::from(n)),
            font(12.0, Weight::Regular),
            pal.text_dim,
        );
        x = r.right() + 16.0;
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn side(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    friends(app, ui, app_id);
    achievements(app, ui, app_id);
    screenshots(app, ui, app_id);
    if let Some(i) = app.library.installed.get(&app_id).cloned() {
        section(ui, "Installed at");
        let path = i.path().display().to_string();
        let resp = ui
            .add(
                egui::Label::new(RichText::new(&path).size(12.0).color(theme::p().text_dim))
                    .truncate()
                    .sense(Sense::click()),
            )
            .on_hover_text(&path)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            let _ = open::that_detached(i.path());
        }
        ui.add_space(12.0);
    }
    if app
        .library
        .owned
        .iter()
        .any(|g| g.app_id == app_id && g.family_shared)
    {
        ui.label(
            RichText::new("Shared with you by your Steam Family")
                .size(12.0)
                .color(theme::p().text_dim),
        );
    }
}

fn friends(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let Some(f) = app
        .library
        .pages
        .get(&app_id)
        .and_then(|p| p.friends.clone())
    else {
        return;
    };
    let groups = [
        (
            &f.in_game,
            "friend is playing right now",
            "friends are playing right now",
        ),
        (
            &f.recently,
            "friend has played recently",
            "friends have played recently",
        ),
        (
            &f.ever,
            "friend has played previously",
            "friends have played previously",
        ),
        (
            &f.wishlist,
            "friend has this on their wishlist",
            "friends have this on their wishlist",
        ),
    ];
    if groups.iter().all(|(l, ..)| l.is_empty()) {
        return;
    }
    section(ui, "Friends who play");
    theme::card_frame(theme::p().panel).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (list, one, many) in groups {
            if list.is_empty() {
                continue;
            }
            let word = if list.len() == 1 { one } else { many };
            ui.label(
                RichText::new(format!("{} {word}", list.len()))
                    .size(13.0)
                    .color(theme::p().text_dim),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                for p in list.iter().take(24) {
                    friend(app, ui, p);
                }
            });
            ui.add_space(10.0);
        }
    });
    ui.add_space(16.0);
}

fn friend(app: &mut StearmhApp, ui: &mut Ui, p: &Playtime) {
    let pal = theme::p();
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    let persona = app.friends.personas.get(&p.friend);
    ui.painter().rect_filled(rect, 3, pal.widget_inactive);
    if let Some(url) = persona.map(|p| p.avatar_url()) {
        paint_art(ui, &[url], rect, 3, Fit::Cover);
    }
    let playing = persona.is_some_and(|p| p.game_app_id.is_some());
    if playing {
        ui.painter()
            .rect_stroke(rect, 3, Stroke::new(2.0, pal.in_game), StrokeKind::Inside);
    }
    let name = app.friends.name(p.friend);
    if resp.clicked() {
        app.open_profile(
            Some(format!("profiles/{}", p.friend.0)),
            ProfileSection::Main,
        );
    }
    theme::context_menu(&resp, |ui| {
        super::friends::person_menu(app, ui, p.friend);
    });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            ui.label(RichText::new(name).medium());
            if p.forever > 0 {
                ui.label(format!("{} on record", theme::playtime(p.forever)));
            }
            if p.recent > 0 {
                ui.label(format!("{} last two weeks", theme::playtime(p.recent)));
            }
        });
}

fn achievements(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let Some(list) = app
        .library
        .pages
        .get(&app_id)
        .and_then(|p| p.achievements.as_ref())
        .filter(|l| !l.is_empty())
        .cloned()
    else {
        return;
    };
    let pal = theme::p();
    let done = list.iter().filter(|a| a.unlocked).count();
    section(ui, "Achievements");
    theme::card_frame(pal.panel).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.label(
            RichText::new(format!(
                "You\u{2019}ve unlocked {done}/{} ({:.0}%)",
                list.len(),
                done as f32 * 100.0 / list.len() as f32
            ))
            .size(13.0),
        );
        theme::progress_bar(
            ui,
            Some(done as f32 / list.len() as f32),
            "",
            Vec2::new(ui.available_width(), 6.0),
        );
        for (title, items) in [
            (None, list.iter().filter(|a| a.unlocked).collect::<Vec<_>>()),
            (
                Some("Locked Achievements"),
                list.iter().filter(|a| !a.unlocked).collect(),
            ),
        ] {
            if items.is_empty() {
                continue;
            }
            if let Some(title) = title {
                ui.label(RichText::new(title).size(12.0).color(pal.text_dim));
            }
            let size = 44.0;
            let gap = 6.0;
            let fit = ((ui.available_width() + gap) / (size + gap))
                .floor()
                .max(1.0) as usize;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for a in items.into_iter().take(fit) {
                    achievement_icon(ui, a, size);
                }
            });
        }
        let page = app.library.pages.entry(app_id).or_default();
        let label = if page.show_all_achievements {
            "Back to activity"
        } else {
            "View all my achievements"
        };
        if ui
            .add_sized([ui.available_width(), 30.0], egui::Button::new(label))
            .clicked()
        {
            page.show_all_achievements = !page.show_all_achievements;
        }
    });
    ui.add_space(16.0);
}

fn achievement_icon(ui: &mut Ui, a: &Achievement, size: f32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter()
        .rect_filled(rect, 3, theme::p().widget_inactive);
    paint_art(ui, std::slice::from_ref(&a.icon), rect, 3, Fit::Cover);
    resp.on_hover_ui(|ui| {
        ui.label(RichText::new(&a.name).medium());
        ui.label(if a.hidden && !a.unlocked {
            "Details will be revealed once unlocked"
        } else {
            &a.description
        });
        if a.unlocked && a.unlock_time > 0 {
            ui.label(format!(
                "Unlocked on {}",
                theme::date(u64::from(a.unlock_time))
            ));
        }
    });
}

fn all_achievements(app: &mut StearmhApp, ui: &mut Ui, app_id: u32, list: &[Achievement]) {
    let pal = theme::p();
    ui.horizontal(|ui| {
        section(ui, "My Achievements");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Global achievements").clicked() {
                app.open_url(
                    ui.ctx(),
                    &format!("https://steamcommunity.com/stats/{app_id}/achievements"),
                );
            }
        });
    });
    for a in list {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 72.0), Sense::hover());
        ui.add_space(6.0);
        if !ui.is_rect_visible(rect) {
            continue;
        }
        ui.painter()
            .rect_filled(rect, pal.card_radius.min(12), pal.panel);
        let icon = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(56.0));
        ui.painter().rect_filled(icon, 3, pal.widget_inactive);
        paint_art(ui, std::slice::from_ref(&a.icon), icon, 3, Fit::Cover);
        let text = rect
            .shrink2(Vec2::new(0.0, 8.0))
            .with_min_x(icon.right() + 12.0);
        let right = if a.unlocked && a.unlock_time > 0 {
            format!("Unlocked {}", theme::date(u64::from(a.unlock_time)))
        } else {
            format!("{:.1}% of players have this", a.global_percent)
        };
        let r = ui.painter().text(
            pos2(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            right,
            font(12.0, Weight::Regular),
            pal.text_dim,
        );
        let painter = ui
            .painter()
            .with_clip_rect(text.with_max_x(r.left() - 10.0));
        let bright = if a.unlocked {
            pal.text_bright
        } else {
            pal.text_dim
        };
        painter.text(
            text.min + Vec2::new(0.0, 14.0),
            Align2::LEFT_CENTER,
            &a.name,
            font(15.0, Weight::Medium),
            bright,
        );
        let about = if a.hidden && !a.unlocked {
            "Details will be revealed once unlocked"
        } else {
            &a.description
        };
        painter.text(
            text.min + Vec2::new(0.0, 38.0),
            Align2::LEFT_CENTER,
            about,
            font(13.0, Weight::Regular),
            pal.text_dim,
        );
    }
}

fn screenshots(app: &mut StearmhApp, ui: &mut Ui, app_id: u32) {
    let Some(me) = app.session.as_ref().map(|s| s.steam_id.0) else {
        return;
    };
    section(ui, "Screenshots");
    theme::card_frame(theme::p().panel).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if ui
            .add_sized(
                [ui.available_width(), 30.0],
                egui::Button::new("View my screenshots"),
            )
            .clicked()
        {
            app.open_url(
                ui.ctx(),
                &format!("https://steamcommunity.com/profiles/{me}/screenshots/?appid={app_id}"),
            );
        }
    });
    ui.add_space(16.0);
}
