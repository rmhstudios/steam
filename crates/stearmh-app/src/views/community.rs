//! The community's front page: what people shared across all games.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
};
use stearmh_steam::community::{Card, Hub};
use stearmh_steam::profile::Picture;

use super::library::{Fit, paint_art};
use super::profile::{columns, hand, link, look, panel, radius, tab, tile, tile_with, verdict};
use super::rich;
use crate::app::{CommunitySection, StearmhApp, Tab};
use crate::backend::Command;
use crate::fonts::{RichWeight, Weight, font};
use crate::icons::{self, Icon};
use crate::theme;

const SECTIONS: [(&str, CommunitySection); 8] = [
    ("All", CommunitySection::All),
    ("Screenshots", CommunitySection::Screenshots),
    ("Artwork", CommunitySection::Artwork),
    ("Broadcasts", CommunitySection::Broadcasts),
    ("Videos", CommunitySection::Videos),
    ("Workshop", CommunitySection::Workshop),
    ("Guides", CommunitySection::Guides),
    ("Reviews", CommunitySection::Reviews),
];

const NEWS: &str = "https://store.steampowered.com/news/";
/// Waits for a pause in typing before searching.
const TYPING: Duration = Duration::from_millis(350);

pub fn show(app: &mut StearmhApp, ui: &mut Ui) {
    let section = app.location.community;
    let recent = app.community.recent;
    let c = &mut app.community;
    if c.showing != Some((section, recent)) {
        c.showing = Some((section, recent));
        c.cards.clear();
        c.page = 0;
        c.ended = false;
        c.error = None;
        c.loading = true;
        app.send(Command::LoadFeed {
            section,
            recent,
            page: 1,
        });
    }
    if !app.community.hubs_asked {
        app.community.hubs_asked = true;
        app.send(Command::LoadHubs);
    }
    search_when_ready(app, ui);
    let mut go = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::p().store_bg))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(("community", section, recent))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let full = ui.available_width();
                    let w = (full - 40.0).min(1180.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(((full - w) / 2.0).max(0.0));
                        ui.vertical(|ui| {
                            ui.set_width(w);
                            page(app, ui, section, &mut go);
                        });
                    });
                });
        });
    if let Some(url) = go {
        app.open_url(ui.ctx(), &url);
    }
}

fn page(app: &mut StearmhApp, ui: &mut Ui, section: CommunitySection, go: &mut Option<String>) {
    let pal = theme::p();
    ui.add_space(20.0);
    ui.label(
        RichText::new("Community Activity")
            .size(26.0)
            .color(pal.text_bright),
    );
    ui.label(
        RichText::new("Community and official content for all games and software on Steam.")
            .size(15.0)
            .color(pal.text_dim),
    );
    ui.add_space(12.0);
    top(app, ui, go);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (label, s) in SECTIONS {
            if tab(ui, label, s == section).clicked() {
                app.open_community(s);
            }
            // The site lists news between the workshop and guides.
            if s == CommunitySection::Workshop && tab(ui, "News", false).clicked() {
                app.open_url(ui.ctx(), NEWS);
            }
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Viewing").color(pal.text_dim));
        ui.selectable_value(&mut app.community.recent, false, "Most Popular");
        ui.selectable_value(&mut app.community.recent, true, "Most Recent");
    });
    ui.add_space(10.0);

    let cards = std::mem::take(&mut app.community.cards);
    wall(ui, &cards, go);
    if app.community.cards.is_empty() {
        app.community.cards = cards;
    }

    let c = &mut app.community;
    let end = ui.allocate_response(Vec2::new(ui.available_width(), 60.0), Sense::hover());
    if c.loading {
        ui.put(end.rect, egui::Spinner::new().size(28.0));
    } else if let Some(e) = c.error.clone() {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(end.rect));
        child.horizontal(|ui| {
            ui.label(e);
            if ui.button("Try again").clicked() {
                c.error = None;
            }
        });
    } else if !c.ended && ui.clip_rect().expand(900.0).intersects(end.rect) {
        // The next page loads before the end comes into view.
        c.loading = true;
        let (page, recent) = (c.page + 1, c.recent);
        app.send(Command::LoadFeed {
            section,
            recent,
            page,
        });
    }
}

/// Friends in games, popular hubs, and the two searches.
fn top(app: &mut StearmhApp, ui: &mut Ui, go: &mut Option<String>) {
    let full = ui.available_width();
    let gap = 12.0;
    let wide = full > 820.0;
    let w = if wide { (full - gap * 2.0) / 3.0 } else { full };
    let boxes = |app: &mut StearmhApp, ui: &mut Ui, i: usize, go: &mut Option<String>| {
        ui.vertical(|ui| {
            ui.set_width(w);
            match i {
                0 => playing(app, ui),
                1 => hubs(app, ui, go),
                _ => find(app, ui, go),
            }
        });
    };
    if wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in 0..3 {
                boxes(app, ui, i, go);
            }
        });
    } else {
        for i in 0..3 {
            boxes(app, ui, i, go);
        }
    }
}

fn playing(app: &mut StearmhApp, ui: &mut Ui) {
    let pal = theme::p();
    let mut list: Vec<_> = app
        .friends
        .personas
        .values()
        .filter(|p| app.friends.relationships.contains_key(&p.steam_id))
        .filter(|p| p.game_app_id.is_some_and(|id| id != 0))
        .cloned()
        .collect();
    list.sort_by_key(|p| p.name.clone().unwrap_or_default().to_lowercase());
    panel(ui, "Friends Playing Now", "", |ui| {
        ui.set_min_height(176.0);
        if list.is_empty() {
            ui.label(
                RichText::new(if app.session.is_some() {
                    "None of your friends are in a game right now."
                } else {
                    "Sign in to see what your friends are playing."
                })
                .color(pal.text_dim),
            );
        }
        for p in list.iter().take(4) {
            let game = p.game_app_id.unwrap_or_default();
            let note = p
                .game_name
                .clone()
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| app.game_name(game));
            let resp = row(
                ui,
                &p.avatar_url(),
                &p.name.clone().unwrap_or_default(),
                &note,
                pal.in_game,
            );
            if resp.clicked() {
                app.open_store_app(game);
            }
            theme::context_menu(&resp, |ui| {
                super::friends::person_menu(app, ui, p.steam_id);
            });
        }
    });
}

fn hubs(app: &mut StearmhApp, ui: &mut Ui, go: &mut Option<String>) {
    panel(ui, "Popular Hubs", "", |ui| {
        ui.set_min_height(176.0);
        match &app.community.hubs {
            None => {
                ui.spinner();
            }
            Some(list) => {
                for h in list.iter().take(4) {
                    hub(ui, h, go);
                }
            }
        }
    });
}

fn hub(ui: &mut Ui, h: &Hub, go: &mut Option<String>) {
    if row(ui, &h.icon, &h.name, &h.note, theme::p().accent).clicked() {
        *go = Some(format!("https://steamcommunity.com/app/{}", h.app_id));
    }
}

/// A picture with a name and a coloured note.
fn row(ui: &mut Ui, picture: &str, name: &str, note: &str, color: Color32) -> egui::Response {
    let pal = theme::p();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, name));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.context_menu_opened());
    ui.painter()
        .rect_filled(rect, radius().min(8), pal.sidebar_hover.gamma_multiply(t));
    let art = Rect::from_min_size(rect.min + Vec2::splat(4.0), Vec2::splat(30.0));
    paint_art(ui, &[picture.to_owned()], art, 2, Fit::Cover);
    let painter = ui.painter().with_clip_rect(rect);
    let x = art.right() + 9.0;
    let two = !note.is_empty();
    painter.text(
        pos2(x, rect.center().y - if two { 8.0 } else { 0.0 }),
        Align2::LEFT_CENTER,
        name,
        font(13.5, Weight::Regular),
        pal.text_bright,
    );
    painter.text(
        pos2(x, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        note,
        font(12.0, Weight::Regular),
        color,
    );
    hand(resp)
}

fn search_when_ready(app: &mut StearmhApp, ui: &Ui) {
    let Some(at) = app.community.typed else {
        return;
    };
    let waited = at.elapsed();
    if waited < TYPING {
        ui.ctx().request_repaint_after(TYPING - waited);
        return;
    }
    app.community.typed = None;
    let term = app.community.hub_term.trim().to_owned();
    if term.is_empty() {
        app.community.hub_results = None;
    } else if app.community.hub_results.as_ref().map(|r| &r.0) != Some(&term) {
        app.send(Command::SearchHubs(term));
    }
    let term = app.community.people_term.trim().to_owned();
    if term.is_empty() {
        app.community.people_results = None;
    } else if app.community.people_results.as_ref().map(|r| &r.0) != Some(&term) {
        app.send(Command::SearchPeople(term));
    }
}

fn find(app: &mut StearmhApp, ui: &mut Ui, go: &mut Option<String>) {
    let pal = theme::p();
    panel(ui, "Find Hubs and People", "", |ui| {
        ui.set_min_height(176.0);
        let c = &mut app.community;
        let edit = |text: &mut String, hint: &str, ui: &mut Ui| {
            ui.add_sized(
                [ui.available_width(), 30.0],
                egui::TextEdit::singleline(text)
                    .hint_text(hint)
                    .align(Align2::LEFT_CENTER),
            )
            .changed()
        };
        if edit(&mut c.hub_term, "Search for products", ui) {
            c.typed = Some(Instant::now());
        }
        match &c.hub_results {
            Some((_, Ok(list))) if list.is_empty() => {
                ui.label(RichText::new("No products found.").color(pal.text_dim));
            }
            Some((_, Ok(list))) => {
                for h in list.iter().take(6) {
                    hub(ui, h, go);
                }
            }
            Some((_, Err(e))) => {
                ui.label(e);
            }
            None => {}
        }
        ui.add_space(6.0);
        if edit(&mut c.people_term, "Search for people", ui) {
            c.typed = Some(Instant::now());
        }
        match &c.people_results {
            Some((_, Ok(list))) if list.is_empty() => {
                ui.label(RichText::new("No people found.").color(pal.text_dim));
            }
            Some((_, Ok(list))) => {
                for f in list.iter().take(6) {
                    if row(ui, &f.avatar, &f.name, &f.about, pal.text_dim).clicked() {
                        go.clone_from(&f.url);
                    }
                }
            }
            Some((_, Err(e))) => {
                ui.label(RichText::new(e).color(pal.text_dim));
            }
            None => {}
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for (label, url) in [
                ("Discussions", "https://steamcommunity.com/discussions/"),
                ("Workshop", "https://steamcommunity.com/workshop/"),
                ("Market", "https://steamcommunity.com/market/"),
            ] {
                if link(ui, label, 12.5) {
                    app.open_web(Tab::Community, url);
                }
            }
        });
    });
}

// --- The wall of cards ----------------------------------------------------------

/// Cards in columns, each put in the shortest one.
fn wall(ui: &mut Ui, cards: &[Card], go: &mut Option<String>) {
    if cards.is_empty() {
        return;
    }
    let gap = 12.0;
    let (n, w) = columns(ui, 300.0, gap);
    let origin = ui.cursor().min;
    let mut heights = vec![0.0_f32; n];
    let clip = ui.clip_rect().expand(500.0);
    for (i, card) in cards.iter().enumerate() {
        // Heights are remembered, so cards far away need no layout.
        let id = egui::Id::unique(("feed-card", &card.url, i, w as u32));
        let known = ui.data(|d| d.get_temp::<f32>(id));
        let col = (0..n)
            .min_by(|a, b| heights[*a].total_cmp(&heights[*b]))
            .unwrap_or(0);
        let at = origin + Vec2::new(col as f32 * (w + gap), heights[col]);
        let h = match known {
            Some(h) if !clip.intersects(Rect::from_min_size(at, Vec2::new(w, h))) => h,
            _ => {
                let area = Rect::from_min_size(at, Vec2::new(w, 4000.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(id));
                draw(&mut child, card, w, go);
                let h = child.min_rect().height();
                ui.data_mut(|d| d.insert_temp(id, h));
                h
            }
        };
        heights[col] += h + gap;
    }
    let tallest = heights.iter().copied().fold(0.0, f32::max);
    ui.allocate_space(Vec2::new(ui.available_width(), tallest));
}

fn draw(ui: &mut Ui, card: &Card, w: f32, go: &mut Option<String>) {
    let pal = theme::p();
    let back = ui.painter().add(egui::Shape::Noop);
    ui.spacing_mut().item_spacing.y = 6.0;
    let pad = 12.0;
    let inner = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.set_width(w - pad * 2.0);
                add(ui);
            });
        });
    };
    if let Some(r) = &card.review {
        ui.add_space(pad);
        inner(ui, &mut |ui| {
            for line in &r.helpful {
                ui.label(RichText::new(line).size(12.0).color(pal.text_dim));
            }
            if verdict(ui, r.recommended, &r.hours).clicked() {
                go.clone_from(&card.url);
            }
            ui.add_space(4.0);
            ui.label(RichText::new(&r.posted).size(12.0).color(pal.text_dim));
            // Long reviews continue on their own page.
            let mut left = 700usize;
            let cut = r
                .text
                .iter()
                .position(|s| {
                    let n = match s {
                        stearmh_steam::html::Span::Text { text, .. } => text.chars().count(),
                        _ => 30,
                    };
                    let over = n > left;
                    left = left.saturating_sub(n);
                    over
                })
                .map_or(r.text.len(), |i| i.max(1));
            rich::show(ui, &r.text[..cut], 14.0, pal.text, go);
            if cut < r.text.len() && link(ui, "Read more", 12.5) {
                go.clone_from(&card.url);
            }
        });
    } else if card.kind == "Guide" {
        ui.add_space(pad);
        inner(ui, &mut |ui| {
            kind(ui, card);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let pic = Picture {
                    src: card.image.clone().unwrap_or_default(),
                    url: card.url.clone(),
                    ..Default::default()
                };
                tile(ui, &pic, Vec2::splat(74.0), Fit::Cover, go);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    let title = egui::Label::new(
                        RichText::new(&card.title).size(16.0).color(pal.text_bright),
                    )
                    .sense(Sense::click());
                    if hand(ui.add(title)).clicked() {
                        go.clone_from(&card.url);
                    }
                });
            });
            ui.label(RichText::new(&card.about).size(13.0).color(pal.text_dim));
        });
    } else if let Some(src) = &card.image {
        let ratio = match egui::Image::new(src.as_str()).load_for_size(ui.ctx(), Vec2::ZERO) {
            Ok(egui::load::TexturePoll::Ready { texture }) if texture.size.x > 0.0 => {
                texture.size.y / texture.size.x
            }
            _ => 0.5625,
        };
        let pic = Picture {
            src: src.clone(),
            url: card.url.clone(),
            video: card.video,
            ..Default::default()
        };
        // The picture fills the top of the card.
        let corners = egui::CornerRadius {
            nw: radius(),
            ne: radius(),
            sw: 0,
            se: 0,
        };
        tile_with(
            ui,
            &pic,
            Vec2::new(w, w * ratio.clamp(0.3, 1.5)),
            Fit::Cover,
            corners,
            go,
        );
        inner(ui, &mut |ui| {
            kind(ui, card);
            if !card.title.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(&card.title).size(14.0).color(pal.text_bright))
                        .wrap(),
                );
            }
            if !card.viewers.is_empty() {
                ui.label(RichText::new(&card.viewers).size(12.0).color(pal.in_game));
            }
        });
    }
    inner(ui, &mut |ui| {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if !card.avatar.is_empty() {
                let pic = Picture {
                    src: card.avatar.clone(),
                    url: card.author_url.clone(),
                    ..Default::default()
                };
                tile(ui, &pic, Vec2::splat(30.0), Fit::Cover, go);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if !card.author.is_empty() && link(ui, &card.author, 12.5) {
                    go.clone_from(&card.author_url);
                }
                if !card.app.is_empty() {
                    let app =
                        egui::Label::new(RichText::new(&card.app).size(12.0).color(pal.text_dim))
                            .truncate()
                            .sense(Sense::click());
                    if hand(ui.add(app)).clicked() {
                        go.clone_from(&card.app_url);
                    }
                }
            });
        });
        if card.votes.is_empty() && card.comments == 0 {
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 14.0;
            ui.spacing_mut().item_spacing.x = 5.0;
            let comments = if card.comments > 0 {
                theme::count(card.comments)
            } else {
                String::new()
            };
            for (icon, n) in [(Icon::ThumbUp, &card.votes), (Icon::Comment, &comments)] {
                if n.is_empty() {
                    continue;
                }
                let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                icons::paint(ui.painter(), r, icon, pal.text_dim);
                ui.label(RichText::new(n).size(12.0).color(pal.text_dim));
                ui.add_space(8.0);
            }
        });
    });
    ui.add_space(8.0);
    let rect = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, ui.min_rect().height()));
    let r = radius();
    let mut shapes = Vec::new();
    if pal.shadow {
        shapes.push(theme::shadow_shape(rect, r, 0.7));
    }
    shapes.push(
        egui::epaint::RectShape::new(
            rect,
            r,
            if pal.dark { look().slot } else { pal.panel },
            Stroke::new(1.0, pal.card_stroke),
            StrokeKind::Inside,
        )
        .into(),
    );
    ui.painter().set(back, egui::Shape::Vec(shapes));
}

/// "Screenshot", over the title.
fn kind(ui: &mut Ui, card: &Card) {
    if card.kind.is_empty() {
        return;
    }
    ui.label(
        RichText::new(theme::caps(&card.kind))
            .size(11.0)
            .medium()
            .color(theme::p().text_dim),
    );
}
