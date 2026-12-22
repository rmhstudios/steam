//! Steam profiles, drawn natively with the site's layout: the header with
//! avatar and level, showcases and comments on the left, and status, badges,
//! games, groups and friends on the right.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Rect, Response, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2,
};
use stearmh_steam::apps::OwnedGame;
use stearmh_steam::profile::{
    Badge, BadgesPage, Block, Comments, Files, GameCard, GridKind, GroupCard, Person, Picture,
    Presence, Profile, Review, Showcase,
};
use stearmh_steam::{EFriendRelationship, SteamId};

use super::library::{Fit, paint_art};
use super::rich;
use crate::app::{GameSort, ProfileSection, StearmhApp, Tab};
use crate::backend::{Command, FileKind, ProfileReply, ProfileRequest};
use crate::fonts::{RichWeight, Weight, font};
use crate::icons::{self, Icon};
use crate::theme;

const COMMENTS: u32 = 6;

/// Whose profile to show: the one asked for, or the signed-in user's.
fn whose(app: &StearmhApp) -> Option<String> {
    app.location.profile.user.clone().or_else(|| {
        app.session
            .as_ref()
            .map(|s| format!("profiles/{}", s.steam_id.0))
    })
}

pub fn show(app: &mut StearmhApp, ui: &mut Ui) {
    let section = app.location.profile.section;
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::p().store_bg))
        .show(ui, |ui| {
            let Some(user) = whose(app) else {
                ui.add_space(60.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("You are offline").size(22.0).medium());
                    ui.label("Sign in to Steam to see your profile.");
                });
                return;
            };
            app.want_profile(&user, ProfileRequest::Main);
            let main = app
                .profiles
                .visited
                .get(&user)
                .and_then(|p| p.main.as_ref())
                .map(|m| m.as_ref().map(|p| (**p).clone()).map_err(String::clone));
            let profile = match main {
                None => {
                    loading(ui);
                    return;
                }
                Some(Err(e)) => {
                    ui.add_space(60.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Sorry!").size(24.0).medium());
                        ui.label(e);
                        ui.add_space(10.0);
                        if ui.button("Try again").clicked() {
                            app.forget_profile(&user);
                        }
                    });
                    return;
                }
                Some(Ok(p)) => p,
            };
            backdrop(ui, &profile);
            let mut go = None;
            theme::page_transition(ui, "profile", egui::Id::unique((&user, section)), |ui| {
                ScrollArea::vertical()
                    .id_salt(("profile", &user, section))
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let full = ui.available_width();
                        let w = (full - 32.0).min(1010.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space(((full - w) / 2.0).max(0.0));
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                if section == ProfileSection::Main {
                                    front(app, ui, &user, &profile, &mut go);
                                } else {
                                    subpage(app, ui, &user, &profile, section, &mut go);
                                }
                                ui.add_space(40.0);
                            });
                        });
                    });
            });
            if let Some(url) = go {
                app.open_url(ui.ctx(), &url);
            }
        });
}

fn loading(ui: &mut Ui) {
    ui.add_space(80.0);
    ui.vertical_centered(|ui| ui.add(egui::Spinner::new().size(32.0)));
}

/// The profile's own background, at the top of the page behind everything.
fn backdrop(ui: &mut Ui, p: &Profile) {
    let Some(url) = &p.background else { return };
    let area = ui.max_rect();
    let w = area.width().max(1280.0);
    let rect = Rect::from_center_size(
        pos2(area.center().x, area.top() + w * 0.3125),
        Vec2::new(w, w * 0.625),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area);
    paint_art(&child, std::slice::from_ref(url), rect, 0, Fit::Cover);
}

// --- Boxes ------------------------------------------------------------------

/// Colours of the page's boxes. On the dark skins these are the site's
/// see-through blacks; the light ones use their own panels.
pub struct Look {
    page: Color32,
    head: Color32,
    body: Color32,
    pub slot: Color32,
}

pub fn look() -> Look {
    let pal = theme::p();
    if pal.dark {
        Look {
            page: Color32::from_rgba_unmultiplied(20, 22, 30, 205),
            head: Color32::from_black_alpha(110),
            body: Color32::from_black_alpha(70),
            slot: Color32::from_black_alpha(80),
        }
    } else {
        Look {
            page: pal.faint_bg,
            head: Color32::TRANSPARENT,
            body: pal.panel,
            slot: pal.widget_inactive,
        }
    }
}

pub fn radius() -> u8 {
    theme::p().card_radius.min(18)
}

/// A titled box, like a showcase.
pub fn panel(ui: &mut Ui, title: &str, note: &str, add: impl FnOnce(&mut Ui)) {
    let pal = theme::p();
    let look = look();
    let r = radius();
    let fill = |top: bool, bottom: bool| CornerRadius {
        nw: if top { r } else { 0 },
        ne: if top { r } else { 0 },
        sw: if bottom { r } else { 0 },
        se: if bottom { r } else { 0 },
    };
    let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
    let has_title = !title.is_empty();
    if has_title {
        egui::Frame::new()
            .fill(if pal.dark { look.head } else { look.body })
            .corner_radius(fill(true, false))
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(if pal.dark { 14.0 } else { 16.0 })
                            .medium()
                            .color(pal.text_bright),
                    );
                    if !note.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(note).size(13.0).color(pal.text_dim));
                        });
                    }
                });
            });
    }
    egui::Frame::new()
        .fill(look.body)
        .corner_radius(fill(!has_title, true))
        .inner_margin(Margin::symmetric(12, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            add(ui);
        });
    ui.add_space(12.0);
    ui.spacing_mut().item_spacing.y = gap;
}

fn presence_color(p: Presence) -> Color32 {
    let pal = theme::p();
    match p {
        Presence::InGame => pal.in_game,
        Presence::Online => pal.online,
        Presence::Offline => pal.offline,
    }
}

pub fn hand(resp: Response) -> Response {
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A clickable text, brighter under the pointer.
pub fn link(ui: &mut Ui, text: &str, size: f32) -> bool {
    let pal = theme::p();
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(size, Weight::Regular),
        Color32::PLACEHOLDER,
    );
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, text));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let idle = if pal.dark { pal.text_bright } else { pal.text };
    ui.painter()
        .galley(rect.min, galley, idle.lerp_to_gamma(pal.accent, t));
    hand(resp).clicked()
}

/// A picture that opens its page.
pub fn tile(ui: &mut Ui, p: &Picture, size: Vec2, fit: Fit, go: &mut Option<String>) -> Rect {
    tile_with(ui, p, size, fit, radius().min(6).into(), go)
}

/// A picture with its own corners.
pub fn tile_with(
    ui: &mut Ui,
    p: &Picture,
    size: Vec2,
    fit: Fit,
    rounding: CornerRadius,
    go: &mut Option<String>,
) -> Rect {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return rect;
    }
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let r = rounding;
    if p.border.is_some() || matches!(fit, Fit::Cover) {
        ui.painter().rect_filled(rect, r, look().slot);
    }
    paint_art(ui, std::slice::from_ref(&p.src), rect, r, fit);
    if p.video {
        let c = rect.center();
        ui.painter()
            .circle_filled(c, 22.0, Color32::from_black_alpha(170));
        icons::paint(
            ui.painter(),
            Rect::from_center_size(c, Vec2::splat(20.0)),
            Icon::Play,
            Color32::WHITE,
        );
    }
    let line = p
        .border
        .map(rgb)
        .unwrap_or(Color32::TRANSPARENT)
        .lerp_to_gamma(Color32::from_white_alpha(140), t * 0.8);
    ui.painter()
        .rect_stroke(rect, r, Stroke::new(1.0, line), StrokeKind::Inside);
    if resp.clicked()
        && let Some(url) = &p.url
    {
        *go = Some(url.clone());
    }
    let resp = if p.url.is_some() { hand(resp) } else { resp };
    if !p.title.trim().is_empty() {
        resp.on_hover_text(&p.title);
    }
    rect
}

pub fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// `.friendPlayerLevel`: a ring whose colour changes every ten levels.
fn level_ring(ui: &Ui, center: egui::Pos2, level: u32, size: f32) {
    const COLORS: [u32; 10] = [
        0x9b9b9b, 0xc02942, 0xd95b43, 0xfecc23, 0x467a3c, 0x4e8ddb, 0x7652c9, 0xc252c9, 0x542437,
        0x997c52,
    ];
    let color = rgb(COLORS[(level as usize / 10) % 10]);
    ui.painter()
        .circle_stroke(center, size / 2.0, Stroke::new(2.0, color));
    if level >= 100 {
        // The site gives every hundred levels its own shape; one more ring
        // stands for them.
        ui.painter().circle_stroke(
            center,
            size / 2.0 + 3.0,
            Stroke::new(1.0, color.gamma_multiply(0.5)),
        );
    }
    let text = level.to_string();
    let f = if text.len() > 3 {
        size * 0.34
    } else {
        size * 0.44
    };
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        text,
        font(f, Weight::Medium),
        theme::p().text_bright,
    );
}

// --- The front page ----------------------------------------------------------

fn front(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, go: &mut Option<String>) {
    egui::Frame::new()
        .fill(look().page)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            header(app, ui, user, p, go);
            ui.add_space(18.0);
            for ban in &p.bans {
                ui.label(RichText::new(ban).color(theme::p().error));
                ui.add_space(6.0);
            }
            if let Some(why) = &p.private {
                panel(ui, "", "", |ui| {
                    ui.label(RichText::new(why).size(20.0).color(theme::p().text_dim));
                });
                return;
            }
            let full = ui.available_width();
            let side_w = 268.0;
            if full < 700.0 {
                side(app, ui, user, p, go);
                left(app, ui, user, p, go);
                return;
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.vertical(|ui| {
                    ui.set_width(full - side_w - 16.0);
                    left(app, ui, user, p, go);
                });
                ui.vertical(|ui| {
                    ui.set_width(side_w);
                    side(app, ui, user, p, go);
                });
            });
        });
}

fn avatar(ui: &mut Ui, p: &Profile, side: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let framed = p.avatar_frame.is_some();
    let inner = rect.shrink(if framed { side * 0.09 } else { 3.0 });
    if !framed {
        ui.painter().rect_stroke(
            rect,
            2,
            Stroke::new(2.0, presence_color(p.presence)),
            StrokeKind::Inside,
        );
    }
    paint_art(ui, std::slice::from_ref(&p.avatar), inner, 0, Fit::Cover);
    if let Some(frame) = &p.avatar_frame {
        paint_art(ui, std::slice::from_ref(frame), rect, 0, Fit::Cover);
    }
    resp
}

fn header(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, go: &mut Option<String>) {
    let pal = theme::p();
    let full = ui.available_width();
    let side_w = if full < 700.0 { 200.0 } else { 268.0 };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        let resp = avatar(ui, p, 170.0);
        theme::context_menu(&resp, |ui| {
            super::friends::person_menu(app, ui, p.steam_id);
        });
        ui.vertical(|ui| {
            ui.set_width((full - 170.0 - side_w - 40.0).max(120.0));
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new(&p.name).size(24.0).color(pal.text_bright));
                aliases(app, ui, user);
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if !p.real_name.is_empty() {
                    ui.label(RichText::new(&p.real_name).size(13.0));
                }
                if let Some(flag) = &p.flag {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 11.0), Sense::hover());
                    paint_art(ui, std::slice::from_ref(flag), r, 0, Fit::Cover);
                }
                if !p.location.is_empty() {
                    ui.label(RichText::new(&p.location).size(13.0));
                }
            });
            if p.valve_employee {
                ui.label(RichText::new("Valve Employee").size(13.0).color(pal.accent));
            }
            if !p.summary.is_empty() {
                let id = ui.scope_id().with("more-info");
                let open = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
                let shown = if open { usize::MAX } else { 3 };
                // The site shows a few lines and hides the rest.
                let mut lines = 0;
                let cut = p
                    .summary
                    .iter()
                    .position(|s| {
                        lines += usize::from(matches!(s, stearmh_steam::html::Span::Break));
                        lines >= shown
                    })
                    .unwrap_or(p.summary.len());
                rich::show(ui, &p.summary[..cut], 13.0, pal.text, go);
                if cut < p.summary.len() || open {
                    let label = if open {
                        "View less info"
                    } else {
                        "View more info"
                    };
                    if link(ui, label, 12.0) {
                        ui.data_mut(|d| d.insert_temp(id, !open));
                    }
                }
            }
        });
        ui.vertical(|ui| {
            ui.set_width(side_w);
            ui.spacing_mut().item_spacing.y = 10.0;
            if let Some(level) = p.level {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(150.0, 40.0), Sense::click());
                let r = ui.painter().text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    "Level",
                    font(24.0, Weight::Regular),
                    pal.text_bright,
                );
                level_ring(ui, pos2(r.right() + 28.0, rect.center().y), level, 32.0);
                if hand(resp).clicked() {
                    app.open_profile(Some(user.to_owned()), ProfileSection::Badges);
                }
            }
            if let Some(b) = &p.badge {
                badge_box(ui, b, 54.0, go);
            }
            actions(app, ui, user, p, go);
        });
    });
}

/// The arrow next to the name, which lists earlier names.
fn aliases(app: &mut StearmhApp, ui: &mut Ui, user: &str) {
    let resp = icons::button(ui, Icon::ChevronDown, 18.0, "Earlier names");
    egui::Popup::menu(&resp)
        .style(theme::menu_style as fn(&mut egui::Style))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            egui::Frame::new()
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(20.0, 6.0);
                    app.want_profile(user, ProfileRequest::Aliases);
                    ui.label("This user has also played as:");
                    let list = app
                        .profiles
                        .visited
                        .get(user)
                        .and_then(|p| p.parts.get(&ProfileRequest::Aliases));
                    match list {
                        None => {
                            ui.spinner();
                        }
                        Some(Ok(ProfileReply::Aliases(list))) if !list.is_empty() => {
                            egui::Grid::new("aliases").show(ui, |ui| {
                                for (name, when) in list {
                                    ui.label(name);
                                    ui.label(RichText::new(when).weak());
                                    ui.end_row();
                                }
                            });
                        }
                        Some(Err(e)) => {
                            ui.label(e);
                        }
                        Some(Ok(_)) => {
                            ui.label("No other names.");
                        }
                    }
                });
        });
}

fn badge_box(ui: &mut Ui, b: &Badge, icon: f32, go: &mut Option<String>) {
    let pal = theme::p();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), icon + 14.0), Sense::click());
    let t = theme::hover_amount(ui, resp.id, resp.hovered());
    ui.painter().rect_filled(
        rect,
        radius().min(8),
        look().slot.lerp_to_gamma(pal.widget_hovered, t * 0.5),
    );
    let art = Rect::from_min_size(rect.min + Vec2::splat(7.0), Vec2::splat(icon));
    paint_art(
        ui,
        std::slice::from_ref(&b.icon),
        art,
        0,
        Fit::Contain(Align2::CENTER_CENTER),
    );
    let painter = ui.painter().with_clip_rect(rect.shrink(6.0));
    let x = art.right() + 10.0;
    painter.text(
        pos2(x, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        &b.name,
        font(13.0, Weight::Regular),
        pal.text_bright,
    );
    painter.text(
        pos2(x, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        &b.xp,
        font(12.0, Weight::Regular),
        pal.text_dim,
    );
    if resp.clicked() {
        go.clone_from(&b.url);
    }
    let resp = hand(resp);
    if !b.about.is_empty() {
        resp.on_hover_text(&b.about);
    }
}

fn web(p: &Profile, path: &str) -> String {
    format!(
        "https://steamcommunity.com/profiles/{}/{path}",
        p.steam_id.0
    )
}

fn actions(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, go: &mut Option<String>) {
    let me = app.session.as_ref().map(|s| s.steam_id);
    let mut more = Vec::new();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if me == Some(p.steam_id) {
            if ui.button("Edit Profile").clicked() {
                *go = Some(web(p, "edit/info"));
            }
        } else if me.is_some() {
            match app.friends.relationships.get(&p.steam_id) {
                Some(EFriendRelationship::Friend) => {
                    if ui.button("Message").clicked() {
                        app.open_chat(p.steam_id);
                    }
                    more.push((
                        "Offer a Trade…",
                        format!(
                            "https://steamcommunity.com/tradeoffer/new/?partner={}",
                            p.steam_id.account_id()
                        ),
                    ));
                }
                Some(EFriendRelationship::RequestInitiator) => {
                    ui.add_enabled(false, egui::Button::new("Invite sent"));
                }
                Some(EFriendRelationship::RequestRecipient) => {
                    if ui.button("Accept Friend Request").clicked() {
                        app.send(Command::AddFriend(p.steam_id));
                    }
                }
                _ => {
                    if ui.button("Add Friend").clicked() {
                        app.send(Command::AddFriend(p.steam_id));
                        app.toast("Friend invite sent.", false);
                    }
                }
            }
        }
        let button = ui.button("More…");
        let menu = egui::Popup::menu(&button).style(theme::menu_style as fn(&mut egui::Style));
        menu.show(|ui| {
            for (label, url) in more {
                if ui.button(label).clicked() {
                    *go = Some(url);
                }
            }
            if ui.button("Copy Page URL").clicked() {
                ui.ctx().copy_text(web(p, ""));
            }
            if ui.button("Copy Steam ID").clicked() {
                ui.ctx().copy_text(p.steam_id.0.to_string());
            }
            if ui.button("Reload").clicked() {
                app.forget_profile(user);
            }
            if ui.button("Open on the web").clicked() {
                app.open_web(Tab::Profile, &web(p, ""));
            }
        });
    });
}

fn left(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, go: &mut Option<String>) {
    for (i, s) in p.showcases.iter().enumerate() {
        ui.push_id(i, |ui| showcase(ui, s, go));
    }
    if let Some(c) = app
        .profiles
        .visited
        .get(user)
        .and_then(|s| s.comments.clone())
    {
        comments(app, ui, user, p, &c, COMMENTS, go);
    }
}

// --- Showcases -----------------------------------------------------------------

fn showcase(ui: &mut Ui, s: &Showcase, go: &mut Option<String>) {
    panel(ui, &s.title, &s.note, |ui| {
        for (i, b) in s.blocks.iter().enumerate() {
            ui.push_id(i, |ui| block(ui, b, go));
        }
    });
}

fn block(ui: &mut Ui, b: &Block, go: &mut Option<String>) {
    let pal = theme::p();
    match b {
        Block::Text(spans) => rich::show(ui, spans, 13.0, pal.text, go),
        Block::Caption(t) => {
            ui.label(RichText::new(t).size(13.0).color(pal.text_dim));
        }
        Block::Stats(list) => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 34.0;
                for (value, label, url) in list {
                    stat(ui, value, label, url.as_deref(), go);
                }
            });
        }
        Block::Gallery { main, small, more } => gallery(ui, main.as_ref(), small, more, go),
        Block::Grid(kind, list) => grid(ui, *kind, list, go),
        Block::Game(g) => game(ui, g, go),
        Block::Group {
            name,
            avatar,
            url,
            about,
        } => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let pic = Picture {
                    src: avatar.clone(),
                    url: url.clone(),
                    ..Default::default()
                };
                tile(ui, &pic, Vec2::splat(92.0), Fit::Cover, go);
                ui.vertical(|ui| {
                    if link(ui, name, 20.0) {
                        go.clone_from(url);
                    }
                    ui.label(RichText::new(about).size(13.0).color(pal.text_dim));
                });
            });
        }
        Block::Entry { picture, about } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                tile(ui, picture, Vec2::splat(120.0), Fit::Cover, go);
                ui.vertical(|ui| {
                    if link(ui, &picture.title, 18.0) {
                        go.clone_from(&picture.url);
                    }
                    rich::show(ui, about, 13.0, pal.text_dim, go);
                });
            });
        }
        Block::Layers(list) => {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(190.0), Sense::hover());
            for src in list {
                paint_art(
                    ui,
                    std::slice::from_ref(src),
                    rect,
                    0,
                    Fit::Contain(Align2::CENTER_CENTER),
                );
            }
        }
    }
}

fn stat(ui: &mut Ui, value: &str, label: &str, url: Option<&str>, go: &mut Option<String>) {
    let pal = theme::p();
    let color = match label {
        "In-Game" => pal.in_game,
        "Online" => pal.online,
        _ => pal.text_bright,
    };
    let lay = |t: &str, s: f32, c: Color32| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), font(s, Weight::Regular), c)
    };
    let top = lay(value, 26.0, color);
    let low = lay(
        label,
        13.0,
        if color == pal.text_bright {
            pal.text_dim
        } else {
            color
        },
    );
    let size = Vec2::new(
        top.size().x.max(low.size().x),
        top.size().y + low.size().y + 2.0,
    );
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let y = rect.top() + top.size().y + 2.0;
    ui.painter().galley(rect.min, top, color);
    ui.painter().galley(pos2(rect.left(), y), low, color);
    if let Some(url) = url
        && hand(resp).clicked()
    {
        *go = Some(url.to_owned());
    }
}

/// `.screenshot_showcase`: a large picture and up to four small ones.
fn gallery(
    ui: &mut Ui,
    main: Option<&Picture>,
    small: &[Picture],
    more: &Option<(String, Option<String>)>,
    go: &mut Option<String>,
) {
    let pal = theme::p();
    let full = ui.available_width();
    let side = if small.is_empty() && more.is_none() {
        0.0
    } else {
        (full * 0.16).clamp(80.0, 120.0)
    };
    let gap = if side > 0.0 { 8.0 } else { 0.0 };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            let w = full - side - gap;
            let Some(m) = main else { return };
            // The picture keeps its own shape once it is known.
            let ratio = match egui::Image::new(m.src.as_str()).load_for_size(ui.ctx(), Vec2::ZERO) {
                Ok(egui::load::TexturePoll::Ready { texture }) if texture.size.x > 0.0 => {
                    texture.size.y / texture.size.x
                }
                _ => 0.56,
            };
            let h = (w * ratio).min(w * 1.8);
            // The title is written below, so it needs no tooltip.
            let untitled = Picture {
                title: String::new(),
                ..m.clone()
            };
            tile(
                ui,
                &untitled,
                Vec2::new(w, h),
                Fit::Contain(Align2::CENTER_CENTER),
                go,
            );
            if !m.title.trim().is_empty() {
                ui.label(RichText::new(&m.title).size(13.0));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (icon, n) in [(Icon::ThumbUp, m.votes), (Icon::Comment, m.comments)] {
                    if n > 0 {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                        icons::paint(ui.painter(), r, icon, pal.accent);
                        ui.label(
                            RichText::new(theme::count(n))
                                .size(12.0)
                                .color(pal.text_dim),
                        );
                        ui.add_space(6.0);
                    }
                }
            });
        });
        if side > 0.0 {
            ui.vertical(|ui| {
                ui.set_width(side);
                for p in small {
                    tile(ui, p, Vec2::new(side, side * 0.7), Fit::Cover, go);
                }
                if let Some((label, url)) = more {
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(side, side * 0.7), Sense::click());
                    ui.painter().rect_filled(r, radius().min(6), look().slot);
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        label,
                        font(14.0, Weight::Regular),
                        pal.text_bright,
                    );
                    if hand(resp).clicked() {
                        go.clone_from(url);
                    }
                }
            });
        }
    });
}

fn grid(ui: &mut Ui, kind: GridKind, list: &[Picture], go: &mut Option<String>) {
    let full = ui.available_width();
    let gap = 6.0;
    // Columns as on the site's 652px column.
    let (per_row, ratio, fit) = match kind {
        GridKind::Item => (6, 1.0, Fit::Contain(Align2::CENTER_CENTER)),
        GridKind::Badge => (6, 1.0, Fit::Contain(Align2::CENTER_CENTER)),
        GridKind::Capsule => (4, 69.0 / 184.0, Fit::Cover),
        GridKind::Header => (3, 215.0 / 460.0, Fit::Cover),
        GridKind::Square => (5, 1.0, Fit::Cover),
        GridKind::Achievement => (9, 1.0, Fit::Contain(Align2::CENTER_CENTER)),
    };
    let w = ((full - gap * (per_row - 1) as f32) / per_row as f32).floor();
    ui.spacing_mut().item_spacing = Vec2::splat(gap);
    for row in list.chunks(per_row) {
        ui.horizontal(|ui| {
            for p in row {
                let rect = tile(ui, p, Vec2::new(w, (w * ratio).round()), fit, go);
                if kind == GridKind::Header && !p.title.is_empty() {
                    let strip = rect.with_min_y(rect.bottom() - 24.0);
                    ui.painter()
                        .rect_filled(strip, 0, Color32::from_black_alpha(190));
                    ui.painter().with_clip_rect(strip).text(
                        strip.left_center() + Vec2::new(8.0, 0.0),
                        Align2::LEFT_CENTER,
                        p.title.replace('\n', "  ·  "),
                        font(11.5, Weight::Regular),
                        Color32::WHITE,
                    );
                }
            }
        });
    }
}

/// `.recent_game`: capsule, name and time, then badge and achievements.
fn game(ui: &mut Ui, g: &GameCard, go: &mut Option<String>) {
    let pal = theme::p();
    egui::Frame::new()
        .fill(look().slot)
        .corner_radius(radius().min(12))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let pic = Picture {
                    src: g.capsule.clone(),
                    url: g.url.clone(),
                    ..Default::default()
                };
                tile(ui, &pic, Vec2::new(184.0, 69.0), Fit::Cover, go);
                if link(ui, &g.name, 15.0) {
                    go.clone_from(&g.url);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        for line in &g.details {
                            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                                ui.label(RichText::new(line).size(12.0).color(pal.text_dim));
                            });
                        }
                    });
                });
            });
            if g.badge.is_none() && g.achievements.is_none() && g.files.is_empty() {
                return;
            }
            egui::Frame::new()
                .fill(look().body)
                .corner_radius(radius().min(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        let full = ui.available_width();
                        if let Some(b) = &g.badge {
                            ui.vertical(|ui| {
                                ui.set_width((full * 0.38).min(240.0));
                                badge_box(ui, b, 36.0, go);
                            });
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            if let Some((label, f)) = &g.achievements {
                                ui.label(RichText::new(label).size(12.5));
                                theme::progress_bar(
                                    ui,
                                    Some(*f),
                                    "",
                                    Vec2::new(ui.available_width(), 7.0),
                                );
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for src in &g.icons {
                                    let (r, _) =
                                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                    paint_art(ui, std::slice::from_ref(src), r, 2, Fit::Cover);
                                }
                                if !g.more.is_empty() {
                                    ui.label(RichText::new(&g.more).size(12.0).color(pal.text_dim));
                                }
                            });
                            if !g.files.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 14.0;
                                    for (label, url) in &g.files {
                                        if link(ui, label, 12.0) {
                                            go.clone_from(url);
                                        }
                                    }
                                });
                            }
                        });
                    });
                });
        });
}

// --- Right column ------------------------------------------------------------

fn side(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, go: &mut Option<String>) {
    let pal = theme::p();
    panel(ui, "", "", |ui| {
        let color = presence_color(p.presence);
        ui.label(RichText::new(&p.status).size(20.0).color(color));
        if !p.game.is_empty() {
            ui.label(RichText::new(&p.game).size(15.0).color(color));
        }
        ui.add_space(12.0);
        for c in &p.counts {
            if count_link(ui, &c.label, &c.total) {
                go.clone_from(&c.url);
            }
            if !c.previews.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for pic in &c.previews {
                        tile(
                            ui,
                            pic,
                            Vec2::splat(54.0),
                            Fit::Contain(Align2::CENTER_CENTER),
                            go,
                        );
                    }
                });
                ui.add_space(14.0);
            }
        }
        if !p.groups.is_empty() {
            ui.add_space(14.0);
            if count_link(ui, "Groups", &p.groups_total) {
                app.open_profile(Some(user.to_owned()), ProfileSection::Groups);
            }
            for (i, g) in p.groups.iter().enumerate() {
                // The first is their primary group.
                let side = if i == 0 { 64.0 } else { 34.0 };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let pic = Picture {
                        src: g.avatar.clone(),
                        url: g.url.clone(),
                        ..Default::default()
                    };
                    tile(ui, &pic, Vec2::splat(side), Fit::Cover, go);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if link(ui, &g.name, 13.0) {
                            go.clone_from(&g.url);
                        }
                        for s in &g.stats {
                            ui.label(RichText::new(s).size(12.0).color(pal.text_dim));
                        }
                    });
                });
            }
        }
        if !p.friends.is_empty() {
            ui.add_space(14.0);
            if count_link(ui, "Friends", &p.friends_total) {
                app.open_profile(Some(user.to_owned()), ProfileSection::Friends);
            }
            for f in &p.friends {
                person(app, ui, f, ui.available_width(), go);
            }
        }
    });
}

/// "Badges 6,506".
fn count_link(ui: &mut Ui, label: &str, total: &str) -> bool {
    let pal = theme::p();
    let a = ui.painter().layout_no_wrap(
        label.to_owned(),
        font(14.0, Weight::Regular),
        Color32::PLACEHOLDER,
    );
    let b =
        ui.painter()
            .layout_no_wrap(total.to_owned(), font(22.0, Weight::Regular), pal.text_dim);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(a.size().x + b.size().x + 8.0, 28.0),
        Sense::click(),
    );
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, label));
    let (ah, aw) = (a.size().y, a.size().x);
    let bh = b.size().y;
    ui.painter().galley(
        pos2(rect.left(), rect.center().y - ah / 2.0 + 2.0),
        a,
        pal.text_bright.lerp_to_gamma(pal.accent, t),
    );
    ui.painter().galley(
        pos2(rect.left() + aw + 8.0, rect.center().y - bh / 2.0),
        b,
        pal.text_dim,
    );
    hand(resp).clicked()
}

fn person(app: &mut StearmhApp, ui: &mut Ui, f: &Person, w: f32, go: &mut Option<String>) {
    let pal = theme::p();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &f.name));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.context_menu_opened());
    ui.painter().rect_filled(
        rect,
        radius().min(8),
        look().slot.lerp_to_gamma(pal.widget_hovered, t * 0.6),
    );
    let color = presence_color(f.presence);
    let art = Rect::from_min_size(rect.min + Vec2::splat(5.0), Vec2::splat(36.0));
    paint_art(ui, std::slice::from_ref(&f.avatar), art, 1, Fit::Cover);
    ui.painter()
        .rect_stroke(art, 1, Stroke::new(1.5, color), StrokeKind::Outside);
    let end = if f.level.is_some() {
        rect.right() - 38.0
    } else {
        rect.right() - 6.0
    };
    let painter = ui.painter().with_clip_rect(rect.with_max_x(end));
    let x = art.right() + 9.0;
    let detail = f.detail.replace('\n', " · ");
    let y = if detail.is_empty() {
        rect.center().y
    } else {
        rect.center().y - 8.0
    };
    painter.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        &f.name,
        font(13.0, Weight::Medium),
        color,
    );
    painter.text(
        pos2(x, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        detail,
        font(11.5, Weight::Regular),
        color.gamma_multiply(0.85),
    );
    if let Some(level) = f.level {
        level_ring(ui, pos2(rect.right() - 21.0, rect.center().y), level, 26.0);
    }
    if resp.clicked() {
        go.clone_from(&f.url);
    }
    if f.steam_id != SteamId::default() {
        theme::context_menu(&resp, |ui| super::friends::person_menu(app, ui, f.steam_id));
    }
    hand(resp);
}

// --- Comments ------------------------------------------------------------------

fn comments(
    app: &mut StearmhApp,
    ui: &mut Ui,
    user: &str,
    p: &Profile,
    c: &Comments,
    per_page: u32,
    go: &mut Option<String>,
) {
    let pal = theme::p();
    let note = if c.total > 0 && per_page == COMMENTS {
        format!("{} comments", theme::count(c.total))
    } else {
        String::new()
    };
    let mut ask = None;
    panel(ui, "Comments", &note, |ui| {
        if c.total > 0 && per_page == COMMENTS && link(ui, "View all comments", 12.5) {
            app.open_profile(Some(user.to_owned()), ProfileSection::Comments);
        }
        if p.can_comment
            && let Some(state) = app.profiles.visited.get_mut(user)
        {
            ui.add_enabled(
                !state.sending,
                egui::TextEdit::multiline(&mut state.draft)
                    .hint_text("Add a comment")
                    .desired_rows(2)
                    .char_limit(999)
                    .desired_width(f32::INFINITY),
            );
            let text = state.draft.trim().to_owned();
            if !text.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!state.sending, |ui| {
                        if theme::blue_button(ui, "Post Comment", Vec2::new(130.0, 30.0)).clicked()
                        {
                            state.sending = true;
                            ask = Some(ProfileRequest::PostComment(text));
                        }
                    });
                    if state.sending {
                        ui.spinner();
                    }
                });
            }
        }
        if c.list.is_empty() {
            ui.label(RichText::new("No comments yet.").color(pal.text_dim));
        }
        for m in &c.list {
            ui.push_id(&m.id, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let pic = Picture {
                        src: m.avatar.clone(),
                        url: m.author_url.clone(),
                        ..Default::default()
                    };
                    let r = tile(ui, &pic, Vec2::splat(38.0), Fit::Cover, go);
                    ui.painter().rect_stroke(
                        r,
                        1,
                        Stroke::new(1.5, presence_color(m.presence)),
                        StrokeKind::Outside,
                    );
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            if link(ui, &m.author, 13.0) {
                                go.clone_from(&m.author_url);
                            }
                            ui.label(
                                RichText::new(theme::day(m.time))
                                    .size(12.0)
                                    .color(pal.text_dim),
                            )
                            .on_hover_text(theme::date(m.time));
                            if m.deletable
                                && icons::button(ui, Icon::Close, 16.0, "Delete").clicked()
                            {
                                ask = Some(ProfileRequest::DeleteComment(m.id.clone()));
                            }
                        });
                        rich::show(ui, &m.text, 13.0, pal.text, go);
                    });
                });
                ui.add_space(8.0);
            });
        }
        let pages = c.total.div_ceil(u64::from(per_page)).max(1) as u32;
        let page = (c.start / u64::from(per_page)) as u32 + 1;
        if let Some(n) = pager(ui, page, pages) {
            ask = Some(ProfileRequest::Comments {
                start: u64::from(n - 1) * u64::from(per_page),
                count: per_page,
            });
        }
    });
    if let Some(req) = ask {
        app.want_profile(user, req);
    }
}

/// `< 1 2 3 … 9 >`; returns the page chosen.
fn pager(ui: &mut Ui, page: u32, pages: u32) -> Option<u32> {
    if pages <= 1 {
        return None;
    }
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_enabled_ui(page > 1, |ui| {
            if icons::button(ui, Icon::Back, 24.0, "Previous page").clicked() {
                chosen = Some(page - 1);
            }
        });
        // The first, the last, and those around this one.
        let mut shown: Vec<u32> = (page.saturating_sub(2).max(1)..=page.saturating_add(2))
            .chain([1, pages])
            .filter(|n| *n <= pages)
            .collect();
        shown.sort_unstable();
        shown.dedup();
        let mut last = 0;
        for n in shown {
            if n > last + 1 {
                ui.label("…");
            }
            last = n;
            if ui
                .selectable_label(n == page, theme::count(u64::from(n)))
                .clicked()
            {
                chosen = Some(n);
            }
        }
        ui.add_enabled_ui(page < pages, |ui| {
            if icons::button(ui, Icon::Forward, 24.0, "Next page").clicked() {
                chosen = Some(page + 1);
            }
        });
    });
    chosen
}

// --- Other sections --------------------------------------------------------------

const SECTIONS: [(&str, ProfileSection); 12] = [
    ("Games", ProfileSection::Games),
    ("Friends", ProfileSection::Friends),
    ("Groups", ProfileSection::Groups),
    ("Badges", ProfileSection::Badges),
    ("Inventory", ProfileSection::Inventory),
    ("Screenshots", ProfileSection::Screenshots),
    ("Artwork", ProfileSection::Artwork),
    ("Videos", ProfileSection::Videos),
    ("Workshop", ProfileSection::Workshop),
    ("Guides", ProfileSection::Guides),
    ("Reviews", ProfileSection::Reviews),
    ("Comments", ProfileSection::Comments),
];

fn subpage(
    app: &mut StearmhApp,
    ui: &mut Ui,
    user: &str,
    p: &Profile,
    section: ProfileSection,
    go: &mut Option<String>,
) {
    let pal = theme::p();
    egui::Frame::new()
        .fill(look().page)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if hand(avatar(ui, p, 56.0)).clicked() {
                    app.open_profile(Some(user.to_owned()), ProfileSection::Main);
                }
                if link(ui, &p.name, 22.0) {
                    app.open_profile(Some(user.to_owned()), ProfileSection::Main);
                }
                let title = SECTIONS
                    .iter()
                    .find(|(_, s)| *s == section)
                    .map_or("", |(l, _)| *l);
                ui.label(
                    RichText::new(format!("»  {title}"))
                        .size(22.0)
                        .color(pal.text_dim),
                );
            });
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                for (label, s) in SECTIONS {
                    if tab(ui, label, s == section).clicked() {
                        app.open_profile(Some(user.to_owned()), s);
                    }
                }
            });
            ui.add_space(14.0);
            let page = app
                .profiles
                .visited
                .get(user)
                .and_then(|v| v.pages.get(&section).copied())
                .unwrap_or(1);
            let req = match section {
                ProfileSection::Main | ProfileSection::Activity => return,
                ProfileSection::Games => ProfileRequest::Games,
                ProfileSection::Friends => ProfileRequest::Friends,
                ProfileSection::Groups => ProfileRequest::Groups,
                ProfileSection::Badges => ProfileRequest::Badges(page),
                ProfileSection::Inventory => ProfileRequest::Inventory,
                ProfileSection::Screenshots => ProfileRequest::Files(FileKind::Screenshots, page),
                ProfileSection::Artwork => ProfileRequest::Files(FileKind::Artwork, page),
                ProfileSection::Videos => ProfileRequest::Files(FileKind::Videos, page),
                ProfileSection::Workshop => ProfileRequest::Files(FileKind::Workshop, page),
                ProfileSection::Guides => ProfileRequest::Files(FileKind::Guides, page),
                ProfileSection::Reviews => ProfileRequest::Reviews(page),
                ProfileSection::Comments => {
                    all_comments(app, ui, user, p, go);
                    return;
                }
            };
            // Picture walls have no page numbers: they go on while scrolling.
            if let ProfileRequest::Files(
                kind @ (FileKind::Screenshots | FileKind::Artwork),
                pages,
            ) = req
            {
                picture_wall(app, ui, user, p, section, kind, pages, go);
                return;
            }
            app.want_profile(user, req.clone());
            // Taken out while it is drawn, so the drawing may change the app.
            let reply = app
                .profiles
                .visited
                .get_mut(user)
                .and_then(|v| v.parts.remove(&req));
            let Some(reply) = reply else {
                loading(ui);
                return;
            };
            let mut pages = 1;
            match &reply {
                Err(e) => failed(app, ui, p, section, e),
                Ok(ProfileReply::Games(list)) => games(app, ui, user, p, list),
                Ok(ProfileReply::Friends(list)) => friends(app, ui, user, list, go),
                Ok(ProfileReply::Groups(list)) => groups(ui, list, go),
                Ok(ProfileReply::Badges(b)) => {
                    pages = b.pages;
                    badges(ui, b, go);
                }
                Ok(ProfileReply::Files(f)) => {
                    pages = f.pages;
                    files(ui, section, f, go);
                }
                Ok(ProfileReply::Reviews(list, n)) => {
                    pages = *n;
                    for (i, r) in list.iter().enumerate() {
                        ui.push_id(i, |ui| review(ui, r, go));
                    }
                    if list.is_empty() {
                        nothing(ui, "No reviews yet.");
                    }
                }
                Ok(ProfileReply::Inventory(apps)) => {
                    super::inventory::show(app, ui, user, p, apps, go);
                }
                Ok(_) => {}
            }
            if let Some(state) = app.profiles.visited.get_mut(user) {
                state.parts.insert(req, reply);
                if let Some(n) = pager(ui, page, pages) {
                    state.pages.insert(section, n);
                }
            }
        });
}

fn failed(app: &mut StearmhApp, ui: &mut Ui, p: &Profile, section: ProfileSection, why: &str) {
    panel(ui, "", "", |ui| {
        ui.label(RichText::new(why).size(15.0));
        if ui.button("Open on the web").clicked() {
            app.open_web(Tab::Profile, &web(p, web_path(section)));
        }
    });
}

/// Screenshots and artwork: every page loaded so far, and the next one when
/// the end comes near.
#[allow(clippy::too_many_arguments)]
fn picture_wall(
    app: &mut StearmhApp,
    ui: &mut Ui,
    user: &str,
    p: &Profile,
    section: ProfileSection,
    kind: FileKind,
    pages: u32,
    go: &mut Option<String>,
) {
    app.want_profile(user, ProfileRequest::Files(kind, pages));
    let Some(state) = app.profiles.visited.get(user) else {
        return;
    };
    let mut all = Files::default();
    let mut error = None;
    let mut more = false;
    let mut waiting = false;
    for n in 1..=pages {
        match state.parts.get(&ProfileRequest::Files(kind, n)) {
            Some(Ok(ProfileReply::Files(f))) => {
                all.items.extend(f.items.iter().cloned());
                more = !f.items.is_empty();
            }
            Some(Err(e)) => error = Some(e.clone()),
            _ => waiting = true,
        }
    }
    if all.items.is_empty() && waiting {
        loading(ui);
        return;
    }
    if !all.items.is_empty() || error.is_none() {
        files(ui, section, &all, go);
    }
    let end = ui.allocate_response(Vec2::new(ui.available_width(), 40.0), Sense::hover());
    if let Some(e) = error {
        failed(app, ui, p, section, &e);
    } else if waiting {
        ui.put(end.rect, egui::Spinner::new().size(26.0));
    } else if more
        && ui.clip_rect().expand(500.0).intersects(end.rect)
        && let Some(state) = app.profiles.visited.get_mut(user)
    {
        state.pages.insert(section, pages + 1);
        ui.ctx().request_repaint();
    }
}

/// The site's path for a section.
pub fn web_path(section: ProfileSection) -> &'static str {
    match section {
        ProfileSection::Main => "",
        ProfileSection::Activity => "home/",
        ProfileSection::Games => "games/?tab=all",
        ProfileSection::Friends => "friends/",
        ProfileSection::Groups => "groups/",
        ProfileSection::Screenshots => "screenshots/",
        ProfileSection::Artwork => "images/",
        ProfileSection::Videos => "videos/",
        ProfileSection::Workshop => "myworkshopfiles/",
        ProfileSection::Reviews => "recommended/",
        ProfileSection::Guides => "myworkshopfiles/?section=guides",
        ProfileSection::Badges => "badges/",
        ProfileSection::Inventory => "inventory/",
        ProfileSection::Comments => "allcomments/",
    }
}

pub fn nothing(ui: &mut Ui, text: &str) {
    ui.add_space(30.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(text).size(16.0).color(theme::p().text_dim));
    });
    ui.add_space(30.0);
}

/// A flat tab with a line under the chosen one.
pub fn tab(ui: &mut Ui, label: &str, on: bool) -> Response {
    let pal = theme::p();
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        font(14.0, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    let (rect, resp) =
        ui.allocate_exact_size(galley.size() + Vec2::new(20.0, 14.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, label));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let sel = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("on"), on, theme::motion().hover);
    let color = pal.text_dim.lerp_to_gamma(pal.text_bright, t.max(sel));
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    if sel > 0.0 {
        let w = (rect.width() - 20.0) * sel;
        let line = Rect::from_center_size(
            pos2(rect.center().x, rect.bottom() - 2.5),
            Vec2::new(w, 3.0),
        );
        ui.painter().rect_filled(line, 1, pal.accent);
    }
    hand(resp)
}

fn all_comments(
    app: &mut StearmhApp,
    ui: &mut Ui,
    user: &str,
    p: &Profile,
    go: &mut Option<String>,
) {
    const PER_PAGE: u32 = 50;
    let key = ui.scope_id().with("all-comments");
    let asked = ui.data(|d| d.get_temp::<String>(key));
    // The front page only has the first few.
    if asked.as_deref() != Some(user) {
        ui.data_mut(|d| d.insert_temp(key, user.to_owned()));
        app.want_profile(
            user,
            ProfileRequest::Comments {
                start: 0,
                count: PER_PAGE,
            },
        );
    }
    let list = app
        .profiles
        .visited
        .get(user)
        .and_then(|s| s.comments.clone());
    match list {
        Some(c) => comments(app, ui, user, p, &c, PER_PAGE, go),
        None => nothing(ui, "This profile does not show comments."),
    }
}

fn filter_box(app: &mut StearmhApp, ui: &mut Ui, user: &str, hint: &str) -> String {
    let Some(state) = app.profiles.visited.get_mut(user) else {
        return String::new();
    };
    ui.add_sized(
        [220.0, 28.0],
        egui::TextEdit::singleline(&mut state.filter)
            .hint_text(hint)
            .align(Align2::LEFT_CENTER),
    );
    state.filter.trim().to_lowercase()
}

fn games(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, list: &[OwnedGame]) {
    let pal = theme::p();
    if list.is_empty() {
        nothing(ui, "This profile does not show its games.");
        return;
    }
    let mut filter = String::new();
    ui.horizontal(|ui| {
        filter = filter_box(app, ui, user, "Search games");
        if let Some(state) = app.profiles.visited.get_mut(user) {
            ui.selectable_value(&mut state.recent_only, false, "All Games");
            ui.selectable_value(&mut state.recent_only, true, "Recently Played");
            egui::ComboBox::from_id_salt("profile-games")
                .selected_text(state.games.label())
                .show_ui(ui, |ui| {
                    for s in GameSort::ALL {
                        ui.selectable_value(&mut state.games, s, s.label());
                    }
                });
        }
    });
    ui.add_space(10.0);
    let (sort, recent) = app
        .profiles
        .visited
        .get(user)
        .map(|s| (s.games, s.recent_only))
        .unwrap_or_default();
    let mut shown: Vec<&OwnedGame> = list
        .iter()
        .filter(|g| !recent || g.playtime_2weeks > 0)
        .filter(|g| filter.is_empty() || g.name.to_lowercase().contains(&filter))
        .collect();
    match sort {
        GameSort::Name => {}
        GameSort::Playtime => shown.sort_by_key(|g| std::cmp::Reverse(g.playtime_forever)),
        GameSort::LastPlayed => shown.sort_by_key(|g| std::cmp::Reverse(g.last_played)),
    }
    let mine = app
        .session
        .as_ref()
        .is_some_and(|s| s.steam_id == p.steam_id);
    ui.label(
        RichText::new(format!("{} games", theme::count(shown.len() as u64))).color(pal.text_dim),
    );
    ui.add_space(6.0);
    let mut open = None;
    let mut seen = Vec::new();
    for g in shown {
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 84.0), Sense::click());
        ui.add_space(4.0);
        // Long lists: only rows on screen are drawn, and only they ask for art.
        if !ui.is_rect_visible(rect) {
            continue;
        }
        seen.push(g.app_id);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &g.name));
        let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.context_menu_opened());
        ui.painter().rect_filled(
            rect,
            radius().min(10),
            look().slot.lerp_to_gamma(pal.widget_hovered, t * 0.5),
        );
        let art = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::new(146.0, 68.0));
        paint_art(
            ui,
            &super::library::header_urls(app, g.app_id),
            art,
            radius().min(6),
            Fit::Cover,
        );
        let x = art.right() + 14.0;
        let painter = ui.painter().with_clip_rect(rect);
        painter.text(
            pos2(x, rect.top() + 26.0),
            Align2::LEFT_CENTER,
            &g.name,
            font(16.0, Weight::Medium),
            pal.text_bright,
        );
        let mut details = vec![("TOTAL PLAYED", theme::playtime(g.playtime_forever))];
        if g.playtime_2weeks > 0 {
            details.push(("LAST TWO WEEKS", theme::playtime(g.playtime_2weeks)));
        }
        if g.last_played > 0 {
            details.push(("LAST PLAYED", theme::day(u64::from(g.last_played))));
        }
        let mut x = x;
        for (label, value) in details {
            let a = painter.text(
                pos2(x, rect.top() + 50.0),
                Align2::LEFT_CENTER,
                theme::caps(label),
                font(11.0, Weight::Regular),
                pal.text_dim,
            );
            let b = painter.text(
                pos2(x, rect.top() + 66.0),
                Align2::LEFT_CENTER,
                value,
                font(13.0, Weight::Regular),
                pal.text,
            );
            x = a.right().max(b.right()) + 28.0;
        }
        if resp.clicked() {
            open = Some(g.app_id);
        }
        if mine {
            theme::context_menu(&resp, |ui| super::library::game_menu(app, ui, g.app_id));
        }
        hand(resp);
    }
    app.want_assets(seen);
    match open {
        Some(id) if mine => app.open_library_game(id),
        Some(id) => app.open_store_app(id),
        None => {}
    }
}

pub fn columns(ui: &Ui, min: f32, gap: f32) -> (usize, f32) {
    let full = ui.available_width();
    let n = ((full + gap) / (min + gap)).floor().max(1.0);
    (n as usize, (full - gap * (n - 1.0)) / n)
}

fn friends(
    app: &mut StearmhApp,
    ui: &mut Ui,
    user: &str,
    list: &[Person],
    go: &mut Option<String>,
) {
    let filter = filter_box(app, ui, user, "Search by friend name or game");
    ui.add_space(10.0);
    if list.is_empty() {
        nothing(ui, "This profile does not show its friends.");
    }
    for (presence, title) in [
        (Presence::InGame, "In-Game"),
        (Presence::Online, "Online"),
        (Presence::Offline, "Offline"),
    ] {
        let group: Vec<&Person> = list
            .iter()
            .filter(|f| f.presence == presence)
            .filter(|f| {
                filter.is_empty()
                    || f.name.to_lowercase().contains(&filter)
                    || f.detail.to_lowercase().contains(&filter)
            })
            .collect();
        if group.is_empty() {
            continue;
        }
        ui.label(
            RichText::new(format!("{title} ({})", group.len()))
                .size(14.0)
                .color(presence_color(presence)),
        );
        ui.add_space(6.0);
        let (n, w) = columns(ui, 230.0, 8.0);
        for row in group.chunks(n) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for f in row {
                    person(app, ui, f, w, go);
                }
            });
            ui.add_space(8.0);
        }
        ui.add_space(8.0);
    }
}

fn groups(ui: &mut Ui, list: &[GroupCard], go: &mut Option<String>) {
    let pal = theme::p();
    if list.is_empty() {
        nothing(ui, "No groups to show.");
    }
    for g in list {
        egui::Frame::new()
            .fill(look().slot)
            .corner_radius(radius().min(10))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let pic = Picture {
                        src: g.avatar.clone(),
                        url: g.url.clone(),
                        ..Default::default()
                    };
                    tile(ui, &pic, Vec2::splat(56.0), Fit::Cover, go);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;
                        if link(ui, &g.name, 15.0) {
                            go.clone_from(&g.url);
                        }
                        ui.label(
                            RichText::new(g.stats.join("   |   "))
                                .size(12.0)
                                .color(pal.text_dim),
                        );
                    });
                });
            });
        ui.add_space(6.0);
    }
}

fn badges(ui: &mut Ui, b: &BadgesPage, go: &mut Option<String>) {
    let pal = theme::p();
    if let Some(level) = b.level {
        panel(ui, "", "", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(130.0, 44.0), Sense::hover());
                let r = ui.painter().text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    "Level",
                    font(24.0, Weight::Regular),
                    pal.text_bright,
                );
                level_ring(ui, pos2(r.right() + 28.0, rect.center().y), level, 34.0);
                ui.label(RichText::new(&b.xp).size(16.0));
                ui.vertical(|ui| {
                    ui.label(RichText::new(&b.remaining).size(12.5).color(pal.text_dim));
                    theme::progress_bar(
                        ui,
                        Some(b.progress),
                        "",
                        Vec2::new(ui.available_width(), 9.0),
                    );
                });
            });
        });
    }
    if b.badges.is_empty() {
        nothing(ui, "No badges to show.");
    }
    let (n, w) = columns(ui, 300.0, 10.0);
    for row in b.badges.chunks(n) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for badge in row {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 118.0), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Link, true, &badge.title)
                });
                let t = theme::hover_amount(ui, resp.id, resp.hovered());
                ui.painter().rect_filled(
                    rect,
                    radius().min(12),
                    look().slot.lerp_to_gamma(pal.widget_hovered, t * 0.5),
                );
                let painter = ui.painter().with_clip_rect(rect.shrink(8.0));
                painter.text(
                    rect.min + Vec2::new(12.0, 18.0),
                    Align2::LEFT_CENTER,
                    &badge.title,
                    font(14.0, Weight::Medium),
                    pal.text_bright,
                );
                painter.hline(
                    rect.x_range().shrink(12.0),
                    rect.top() + 32.0,
                    Stroke::new(1.0, pal.store_line),
                );
                let art = Rect::from_min_size(rect.min + Vec2::new(12.0, 40.0), Vec2::splat(68.0));
                paint_art(
                    ui,
                    std::slice::from_ref(&badge.badge.icon),
                    art,
                    0,
                    Fit::Contain(Align2::CENTER_CENTER),
                );
                let x = art.right() + 12.0;
                for (i, (line, color)) in [
                    (&badge.badge.name, pal.text),
                    (&badge.badge.xp, pal.text_dim),
                    (&badge.unlocked, pal.text_dim),
                    (&badge.progress, pal.accent),
                ]
                .into_iter()
                .filter(|(l, _)| !l.is_empty())
                .take(4)
                .enumerate()
                {
                    painter.text(
                        pos2(x, rect.top() + 48.0 + i as f32 * 17.0),
                        Align2::LEFT_CENTER,
                        line,
                        font(12.0, Weight::Regular),
                        color,
                    );
                }
                if hand(resp).clicked() {
                    go.clone_from(&badge.badge.url);
                }
            }
        });
        ui.add_space(10.0);
    }
}

fn files(ui: &mut Ui, section: ProfileSection, f: &Files, go: &mut Option<String>) {
    let pal = theme::p();
    if f.items.is_empty() {
        nothing(ui, "Nothing has been shared here.");
        return;
    }
    if section == ProfileSection::Guides {
        for (p, about) in &f.items {
            egui::Frame::new()
                .fill(look().slot)
                .corner_radius(radius().min(10))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        tile(ui, p, Vec2::splat(84.0), Fit::Cover, go);
                        ui.vertical(|ui| {
                            if link(ui, &p.title, 16.0) {
                                go.clone_from(&p.url);
                            }
                            ui.label(RichText::new(about).size(13.0).color(pal.text_dim));
                        });
                    });
                });
            ui.add_space(8.0);
        }
        return;
    }
    let named = section == ProfileSection::Workshop;
    let (n, w) = columns(ui, if named { 150.0 } else { 220.0 }, 8.0);
    let h = if named { w } else { w * 0.5625 };
    for row in f.items.chunks(n) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (p, _) in row {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    tile(ui, p, Vec2::new(w, h), Fit::Cover, go);
                    if named {
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(RichText::new(&p.title).size(12.5)).truncate());
                    }
                });
            }
        });
        ui.add_space(8.0);
    }
}

/// A review, on a profile or in the community feed.
fn review(ui: &mut Ui, r: &Review, go: &mut Option<String>) {
    let pal = theme::p();
    panel(ui, "", "", |ui| {
        for line in &r.helpful {
            ui.label(RichText::new(line).size(12.0).color(pal.text_dim));
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let pic = Picture {
                src: r.capsule.clone(),
                url: r.app_url.clone(),
                ..Default::default()
            };
            tile(ui, &pic, Vec2::new(184.0, 69.0), Fit::Cover, go);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                if verdict(ui, r.recommended, &r.hours).clicked() {
                    go.clone_from(&r.url);
                }
                ui.add_space(6.0);
                rich::show(ui, &r.text, 13.5, pal.text, go);
                ui.add_space(6.0);
                ui.label(RichText::new(&r.posted).size(12.0).color(pal.text_dim));
            });
        });
    });
}

/// The blue or red thumb with "Recommended" and the hours played.
pub fn verdict(ui: &mut Ui, recommended: bool, hours: &str) -> Response {
    let pal = theme::p();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(240.0, 40.0), Sense::click());
    let (icon, color, back, text) = if recommended {
        (
            Icon::ThumbUp,
            Color32::from_rgb(0x66, 0xc0, 0xf4),
            Color32::from_rgb(0x1f, 0x3d, 0x54),
            "Recommended",
        )
    } else {
        (
            Icon::ThumbDown,
            Color32::from_rgb(0xe0, 0x7a, 0x5f),
            Color32::from_rgb(0x4c, 0x25, 0x20),
            "Not Recommended",
        )
    };
    let thumb = Rect::from_min_size(rect.min, Vec2::splat(40.0));
    ui.painter().rect_filled(thumb, radius().min(8), back);
    icons::paint(ui.painter(), thumb.shrink(10.0), icon, color);
    let x = thumb.right() + 10.0;
    ui.painter().text(
        pos2(x, rect.top() + 12.0),
        Align2::LEFT_CENTER,
        text,
        font(16.0, Weight::Regular),
        pal.text_bright,
    );
    ui.painter().text(
        pos2(x, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        hours,
        font(12.0, Weight::Regular),
        pal.text_dim,
    );
    hand(resp)
}
