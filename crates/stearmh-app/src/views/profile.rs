//! Steam profiles, drawn natively with the site's layout: the header with
//! avatar and level, showcases and comments on the left, and status, badges,
//! games, groups and friends on the right.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Rect, Response, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2,
};
use std::cell::Cell;

use stearmh_steam::apps::OwnedGame;
use stearmh_steam::html::plain;
use stearmh_steam::profile::{
    Badge, BadgesPage, Block, Comments, Files, GameCard, GridKind, GroupCard, Person, Picture,
    Presence, Profile, Replay, Review, Showcase, Stat, Submission,
};
use stearmh_steam::profile_theme::{Outline, Rgba, Theme};
use stearmh_steam::{EFriendRelationship, SteamId};

use super::rich;
use crate::app::{GameSort, ProfileSection, StearmhApp, Tab};
use crate::art::{Art, Fit, paint_art, size_of};
use crate::backend::{Command, FileKind, ProfileReply, ProfileRequest};
use crate::fonts::{RichWeight, Weight, font};
use crate::icons::{self, Icon};
use crate::theme;

const COMMENTS: u32 = 6;

/// Widths of the site's layout: the column, its two parts and their margin.
const COLUMN: f32 = 976.0;
const LEFT: f32 = 652.0;
const RIGHT: f32 = 288.0;
const GAP: f32 = 12.0;
/// What fits inside a showcase; its contents are laid out for this width.
const INSIDE: f32 = LEFT - 20.0;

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
            LOOK_OF.set(theme::p().dark.then_some(profile.theme));
            let mut go = None;
            theme::page_transition(ui, "profile", egui::Id::unique((&user, section)), |ui| {
                ScrollArea::vertical()
                    .id_salt(("profile", &user, section))
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        if section == ProfileSection::Main {
                            backdrop(ui, &profile);
                        }
                        let full = ui.available_width();
                        let w = full.min(COLUMN);
                        ui.horizontal_top(|ui| {
                            ui.add_space(((full - w) / 2.0).max(0.0));
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                if section == ProfileSection::Main {
                                    front(app, ui, &user, &profile, &mut go);
                                } else {
                                    ui.add_space(12.0);
                                    subpage(app, ui, &user, &profile, section, &mut go);
                                    ui.add_space(40.0);
                                }
                            });
                        });
                    });
            });
            LOOK_OF.set(None);
            if let Some(url) = go {
                app.open_url(ui.ctx(), &url);
            }
        });
}

fn loading(ui: &mut Ui) {
    ui.add_space(80.0);
    ui.vertical_centered(|ui| ui.add(egui::Spinner::new().size(32.0)));
}

/// The profile's own background: at its own size, centred at the top of the
/// page, and black where it ends. It scrolls with the page.
fn backdrop(ui: &mut Ui, p: &Profile) {
    const FILM_WIDTH: f32 = 1920.0;
    let Some(b) = &p.background else { return };
    let view = ui.clip_rect();
    ui.painter().rect_filled(view, 0, Color32::BLACK);
    let Some(size) = size_of(ui.ctx(), &b.src) else {
        // Ask for it even so.
        Art::find(ui, std::slice::from_ref(&b.src));
        return;
    };
    let own = if b.moving { FILM_WIDTH } else { size.x };
    let w = if b.full_width {
        own.max(view.width())
    } else {
        own
    };
    let top = pos2(view.center().x - w / 2.0, ui.cursor().top());
    let rect = Rect::from_min_size(top, Vec2::new(w, w * size.y / size.x));
    paint_art(ui, std::slice::from_ref(&b.src), rect, 0, Fit::Cover);
}

/// The colour of a theme.
fn tint(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// The column behind a profile: a colour with a glow from both sides, where
/// the header (above `split`) meets the rest, and from the lower corners.
fn column_shape(rect: Rect, split: f32, t: &Theme) -> egui::Shape {
    // How strong a glow is at a point. It is an ellipse in the shape of its
    // area, `reach` wide.
    let glow = |p: egui::Pos2, from: egui::Pos2, reach: f32, height: f32| {
        let tall = (reach * height / rect.width()).max(1.0);
        let d = Vec2::new((p.x - from.x) / reach, (p.y - from.y) / tall);
        (1.0 - d.length()).max(0.0)
    };
    // `top` over `bottom`, both premultiplied.
    let over = |bottom: Color32, top: Color32| {
        let keep = 1.0 - f32::from(top.a()) / 255.0;
        let mix = |a: u8, b: u8| (f32::from(a) + f32::from(b) * keep).round().min(255.0) as u8;
        Color32::from_rgba_premultiplied(
            mix(top.r(), bottom.r()),
            mix(top.g(), bottom.g()),
            mix(top.b(), bottom.b()),
            mix(top.a(), bottom.a()),
        )
    };
    let mut mesh = egui::Mesh::default();
    let mut area = |part: Rect, corners: &[(Rgba, egui::Pos2, f32)], rows: u32| {
        const COLUMNS: u32 = 30;
        let first = mesh.vertices.len() as u32;
        for y in 0..=rows {
            for x in 0..=COLUMNS {
                let at =
                    part.lerp_inside(Vec2::new(x as f32 / COLUMNS as f32, y as f32 / rows as f32));
                let color = corners
                    .iter()
                    .fold(tint(t.page), |c, (glows, from, reach)| {
                        let s = glow(at, *from, *reach, part.height());
                        over(c, tint(*glows).gamma_multiply(s))
                    });
                mesh.colored_vertex(at, color);
                if x > 0 && y > 0 {
                    let i = first + y * (COLUMNS + 1) + x;
                    let up = i - COLUMNS - 1;
                    mesh.add_triangle(up - 1, up, i);
                    mesh.add_triangle(up - 1, i, i - 1);
                }
            }
        }
    };
    let (l, r) = (rect.left(), rect.right());
    let upper = [
        (t.left, pos2(l, split), 600.0),
        (t.right, pos2(r, split), 500.0),
    ];
    let lower = [
        (t.low_left, rect.left_bottom(), 600.0),
        (t.low_right, rect.right_bottom(), 500.0),
        upper[0],
        upper[1],
    ];
    area(rect.with_max_y(split), &upper, 12);
    area(rect.with_min_y(split), &lower, 40);
    egui::Shape::mesh(mesh)
}

// --- Boxes ------------------------------------------------------------------

/// Colours of the page's boxes. On the dark skins these are the site's
/// see-through blacks; the light ones use their own panels.
pub struct Look {
    page: Color32,
    head: Color32,
    body: Color32,
    pub slot: Color32,
    /// Titles of showcases, from left to right.
    title: (Color32, Color32),
    button: Option<Color32>,
}

thread_local! {
    /// The colours of the profile being drawn.
    static LOOK_OF: Cell<Option<Theme>> = const { Cell::new(None) };
}

pub fn look() -> Look {
    let pal = theme::p();
    if let Some(t) = LOOK_OF.get() {
        // Everything is a shade of black over the theme's column.
        Look {
            page: tint(t.page),
            head: tint(t.title),
            body: Color32::from_black_alpha(77),
            slot: Color32::from_black_alpha(77),
            title: (tint(t.title_left), tint(t.title)),
            button: Some(tint(t.button)),
        }
    } else if pal.dark {
        Look {
            page: Color32::from_rgba_unmultiplied(20, 22, 30, 205),
            head: Color32::from_black_alpha(110),
            body: Color32::from_black_alpha(70),
            slot: Color32::from_black_alpha(80),
            title: (
                Color32::from_black_alpha(110),
                Color32::from_black_alpha(110),
            ),
            button: None,
        }
    } else {
        Look {
            page: pal.faint_bg,
            head: Color32::TRANSPARENT,
            body: pal.panel,
            slot: pal.widget_inactive,
            title: (pal.panel, pal.panel),
            button: None,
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

/// `.profile_customization`: a showcase with the site's title bar and
/// margins.
fn card(ui: &mut Ui, title: &str, note: &str, add: impl FnOnce(&mut Ui)) {
    let pal = theme::p();
    let look = look();
    let r = radius();
    let top = CornerRadius {
        nw: r,
        ne: r,
        sw: 0,
        se: 0,
    };
    let bottom = CornerRadius {
        nw: 0,
        ne: 0,
        sw: r,
        se: r,
    };
    ui.spacing_mut().item_spacing.y = 0.0;
    let start = ui.cursor().min;
    if !title.is_empty() {
        let (bar, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::hover());
        // The colour is reached at 90% of the width.
        let stop = bar.left() + bar.width() * 0.9;
        ui.painter().rect_filled(bar, top, look.body);
        ui.painter().rect_filled(
            bar.with_min_x(stop),
            CornerRadius { nw: 0, ..top },
            look.title.1,
        );
        theme::gradient(
            ui.painter(),
            bar.with_max_x(stop),
            look.title.0,
            look.title.1,
            true,
        );
        let painter = ui.painter().with_clip_rect(bar);
        let mut end = bar.right() - 10.0;
        if !note.is_empty() {
            let r = painter.text(
                pos2(end, bar.center().y),
                Align2::RIGHT_CENTER,
                note,
                font(13.0, Weight::Regular),
                pal.text_dim,
            );
            end = r.left() - 10.0;
        }
        painter.with_clip_rect(bar.with_max_x(end)).text(
            pos2(bar.left() + 10.0, bar.center().y),
            Align2::LEFT_CENTER,
            title,
            font(16.0, Weight::Light),
            pal.text_bright,
        );
        if is_neon() {
            outline(ui.painter(), bar);
        }
    }
    egui::Frame::new()
        .fill(look.body)
        .corner_radius(if title.is_empty() { r.into() } else { bottom })
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: if title.is_empty() { 15 } else { 20 },
            bottom: 11,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    if !is_neon() {
        let end = pos2(start.x + ui.available_width(), ui.cursor().top());
        outline(ui.painter(), Rect::from_min_max(start, end));
    }
    ui.add_space(12.0);
}

fn is_neon() -> bool {
    LOOK_OF.get().is_some_and(|t| t.outline == Outline::Neon)
}

/// The line around a box, in the themes that have one.
fn outline(painter: &egui::Painter, rect: Rect) {
    match LOOK_OF.get().map(|t| t.outline).unwrap_or_default() {
        Outline::None => {}
        Outline::Neon => {
            let pink = rgb(0xf13292);
            for (width, strength) in [(9.0, 0.10), (6.5, 0.22), (4.5, 0.5), (2.5, 0.9)] {
                let line = Stroke::new(width, pink.gamma_multiply(strength));
                painter.rect_stroke(rect, 3, line, StrokeKind::Middle);
            }
            let line = Stroke::new(1.0, rgb(0xffd6ea));
            painter.rect_stroke(rect, 3, line, StrokeKind::Middle);
        }
        Outline::Dotted => {
            let shadow = Stroke::new(4.0, rgb(0x20d038));
            let r = rect.expand(2.0);
            painter.line_segment(
                [
                    r.left_bottom() + Vec2::new(4.0, 2.0),
                    r.right_bottom() + Vec2::new(4.0, 2.0),
                ],
                shadow,
            );
            painter.line_segment(
                [
                    r.right_top() + Vec2::new(2.0, 4.0),
                    r.right_bottom() + Vec2::new(2.0, 4.0),
                ],
                shadow,
            );
            let corners = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            painter.extend(egui::Shape::dotted_line(&corners, rgb(0xe6c333), 4.0, 1.0));
        }
    }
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
    let weight = if size >= 20.0 {
        Weight::Light
    } else {
        Weight::Regular
    };
    // A long one ends in "…" rather than widen the page.
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        font(size, weight),
        Color32::PLACEHOLDER,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(ui.available_width().max(size * 3.0));
    let galley = ui.painter().layout_job(job);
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

/// The badge pictures for levels from 100 on, one for each hundred. Each file
/// has ten versions below one another, one for every ten levels.
const LEVELS: [&str; 61] = [
    "hexagons",
    "shields",
    "books",
    "chevrons",
    "circle2",
    "angle",
    "flag",
    "wings",
    "arrows",
    "crystals",
    "space",
    "waterelement",
    "fireelement",
    "earthelement",
    "airelement_1-2",
    "airelement_3-4",
    "airelement_5-6",
    "airelement_7-8",
    "airelement_9-10",
    "geo_1-2",
    "geo_3-4",
    "geo_5-6",
    "geo_7-8",
    "geo_9-10",
    "mandala_1-2",
    "mandala_3-4",
    "mandala_5-6",
    "mandala_7-8",
    "mandala_9-10",
    "spiro_1-2",
    "spiro_3-4",
    "spiro_5-6",
    "spiro_7-8",
    "spiro_9-10",
    "patterns_1-2",
    "patterns_3-4",
    "patterns_5-6",
    "patterns_7-8",
    "patterns_9-10",
    "shapes_1",
    "shapes_2",
    "shapes_3",
    "shapes_4",
    "shapes_5",
    "grunge_1",
    "grunge_2",
    "grunge_3",
    "grunge_4",
    "grunge_5",
    "halftone_1",
    "halftone_2",
    "halftone_3",
    "5300_dashes",
    "5400_crosshatch",
    "5500_spiral",
    "5600_leaves",
    "5700_mountain",
    "5800_rain",
    "5900_tornado",
    "6000_snowflake",
    "6100_crown",
];

/// `.friendPlayerLevel`: a ring whose colour changes every ten levels, or a
/// picture from level 100 on.
fn level_ring(ui: &Ui, center: egui::Pos2, level: u32, size: f32) {
    const COLORS: [u32; 10] = [
        0x9b9b9b, 0xc02942, 0xd95b43, 0xfecc23, 0x467a3c, 0x4e8ddb, 0x7652c9, 0xc252c9, 0x542437,
        0x997c52,
    ];
    let tens = level / 10 % 10;
    let picture = (level / 100)
        .checked_sub(1)
        .map(|i| LEVELS[(i as usize).min(LEVELS.len() - 1)]);
    let art = picture.map(|name| {
        let url = format!(
            "https://community.steamstatic.com/public/shared/images/community/levels_{name}.png"
        );
        Art::find(ui, &[url])
    });
    if let Some(art) = art.filter(Art::is_some) {
        let top = tens as f32 / 10.0;
        art.paint_part(
            ui,
            Rect::from_center_size(center, Vec2::splat(size)),
            0,
            Fit::Contain(Align2::CENTER_CENTER),
            Rect::from_min_max(pos2(0.0, top), pos2(1.0, top + 0.1)),
        );
    } else {
        ui.painter().circle_stroke(
            center,
            size / 2.0 - 1.0,
            Stroke::new(2.0, rgb(COLORS[tens as usize])),
        );
    }
    let text = level.to_string();
    let f = font(size * if level < 100 { 0.5 } else { 0.44 }, Weight::Regular);
    let on_art = picture.is_some();
    if on_art {
        ui.painter().text(
            center + Vec2::splat(1.0),
            Align2::CENTER_CENTER,
            &text,
            f.clone(),
            Color32::from_rgb(0x1a, 0x1a, 0x1a),
        );
    }
    let color = if on_art {
        Color32::from_gray(0xe5)
    } else {
        theme::p().text_bright
    };
    ui.painter()
        .text(center, Align2::CENTER_CENTER, text, f, color);
}

// --- The front page ----------------------------------------------------------

fn front(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, go: &mut Option<String>) {
    let look = look();
    let behind = ui.painter().add(egui::Shape::Noop);
    let start = ui.cursor().min;
    let full = ui.available_width();
    let wide = full >= 760.0;
    if let Some(notice) = &p.notice {
        // `.profile_header_valve_employee`
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            egui::Frame::new()
                .fill(look.slot)
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(full - 36.0 - 28.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        let bright = theme::p().text_bright;
                        icons::paint(ui.painter(), r, Icon::Info, bright);
                        let text = RichText::new(notice).size(14.0).light().color(bright);
                        ui.add(egui::Label::new(text).wrap());
                    });
                });
        });
    }
    header(app, ui, user, p, wide, go);
    let split = ui.cursor().top();
    ui.add_space(16.0);
    let margin = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(GAP);
            ui.vertical(|ui| {
                ui.set_width(full - 2.0 * GAP);
                add(ui);
            });
        });
    };
    margin(ui, &mut |ui| {
        for ban in &p.bans {
            ui.label(RichText::new(ban).color(theme::p().error));
            ui.add_space(6.0);
        }
        if let Some(why) = &p.private {
            card(ui, "", "", |ui| {
                ui.label(
                    RichText::new(why)
                        .size(20.0)
                        .light()
                        .color(theme::p().text_bright),
                );
            });
            return;
        }
        if !wide {
            side(app, ui, user, p, go);
            ui.add_space(GAP);
            left(app, ui, user, p, go);
            return;
        }
        // Placed by hand, so that neither column can push the other away.
        let inner = ui.available_width();
        let at = ui.cursor().min;
        let columns = [(0.0, inner - RIGHT - GAP), (inner - RIGHT, RIGHT)];
        let mut bottom = at.y;
        for (i, (x, w)) in columns.into_iter().enumerate() {
            let area = Rect::from_min_size(pos2(at.x + x, at.y), Vec2::new(w, f32::INFINITY));
            let mut column = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(i));
            if i == 0 {
                left(app, &mut column, user, p, go);
            } else {
                side(app, &mut column, user, p, go);
            }
            bottom = bottom.max(column.min_rect().bottom());
        }
        ui.allocate_exact_size(Vec2::new(inner, bottom - at.y), Sense::hover());
    });
    ui.add_space(28.0);
    // The column reaches the end of the window.
    let left_over = ui.clip_rect().bottom() - ui.cursor().top();
    ui.add_space(left_over.max(0.0).min(ui.clip_rect().height()));
    let rect = Rect::from_min_max(start, pos2(start.x + full, ui.cursor().top()));
    let shape = match LOOK_OF.get() {
        Some(t) => column_shape(rect, split, &t),
        None => egui::Shape::rect_filled(rect, 0, look.page),
    };
    ui.painter().set(behind, shape);
}

/// `.playerAvatar`: the picture in a thin border of the presence colour, or
/// in a frame a little larger than itself.
fn avatar(ui: &mut Ui, p: &Profile, side: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let inner = rect.shrink(2.0);
    if p.avatar_frame.is_none() {
        ui.painter().rect_stroke(
            rect,
            2,
            Stroke::new(1.5, presence_color(p.presence)),
            StrokeKind::Inside,
        );
    }
    paint_art(ui, std::slice::from_ref(&p.avatar), inner, 0, Fit::Cover);
    if let Some(frame) = &p.avatar_frame {
        let around = inner.scale_from_center(1.22);
        paint_art(ui, std::slice::from_ref(frame), around, 0, Fit::Cover);
    }
    resp
}

fn header(
    app: &mut StearmhApp,
    ui: &mut Ui,
    user: &str,
    p: &Profile,
    wide: bool,
    go: &mut Option<String>,
) {
    let pal = theme::p();
    let full = ui.available_width();
    let (side_w, picture) = if wide { (RIGHT, 168.0) } else { (190.0, 120.0) };
    let start = ui.cursor().top();
    let (left, top) = (ui.cursor().left(), start + 34.0);
    ui.add_space(34.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(24.0);
        let resp = avatar(ui, p, picture);
        ui.add_space(if wide { 36.0 } else { 20.0 });
        theme::context_menu(&resp, |ui| {
            super::friends::person_menu(app, ui, p.steam_id);
        });
        ui.vertical(|ui| {
            let used = 24.0 + picture + if wide { 36.0 } else { 20.0 } + 18.0 + side_w + 12.0;
            ui.set_width((full - used).max(100.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            // `.persona_name`: a line of 40px.
            let line = Vec2::new(ui.available_width(), 40.0);
            ui.allocate_ui_with_layout(
                line,
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.set_min_height(line.y);
                    let name = RichText::new(&p.name)
                        .size(24.0)
                        .light()
                        .color(pal.text_bright);
                    ui.allocate_ui(Vec2::new(line.x - 30.0, line.y), |ui| {
                        ui.add(egui::Label::new(name).truncate());
                    });
                    aliases(app, ui, user);
                },
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 3.0);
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
            ui.add_space(18.0);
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
        // At its own place, however long the lines beside it are.
        let area = Rect::from_min_size(
            pos2(left + full - 12.0 - side_w, top),
            Vec2::new(side_w, f32::INFINITY),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.vertical(|ui| {
                ui.set_width(side_w);
                ui.spacing_mut().item_spacing.y = 13.0;
                if let Some(level) = p.level {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(110.0, 40.0), Sense::click());
                    let r = ui.painter().text(
                        rect.left_center(),
                        Align2::LEFT_CENTER,
                        "Level",
                        font(24.0, Weight::Light),
                        pal.text_bright,
                    );
                    level_ring(ui, pos2(r.right() + 23.0, rect.center().y), level, 32.0);
                    if hand(resp).clicked() {
                        app.open_profile(Some(user.to_owned()), ProfileSection::Badges);
                    }
                }
                if let Some(b) = &p.badge {
                    badge_box(ui, b, 54.0, go);
                }
                if let Some(fill) = look().button {
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = fill;
                }
                actions(app, ui, user, p, go);
            });
        });
    });
    // `.profile_header_bg`: at least 224px.
    let short = start + 224.0 - ui.cursor().top();
    ui.add_space(short.max(12.0));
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
        ui.allocate_exact_size(Vec2::new(ui.available_width(), icon + 16.0), Sense::click());
    let t = theme::hover_amount(ui, resp.id, resp.hovered());
    ui.painter().rect_filled(
        rect,
        radius().min(8),
        look().slot.lerp_to_gamma(pal.widget_hovered, t * 0.5),
    );
    // Only the one in the header has a line around it.
    if icon > 50.0 && is_neon() {
        outline(ui.painter(), rect);
    }
    let art = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(icon));
    paint_art(
        ui,
        std::slice::from_ref(&b.icon),
        art,
        0,
        Fit::Contain(Align2::CENTER_CENTER),
    );
    let painter = ui.painter().with_clip_rect(rect.shrink(6.0));
    let x = art.right() + 8.0;
    painter.text(
        pos2(x, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        &b.name,
        font(12.5, Weight::Regular),
        pal.text_bright,
    );
    painter.text(
        pos2(x, rect.center().y + 8.0),
        Align2::LEFT_CENTER,
        &b.xp,
        font(12.0, Weight::Regular),
        pal.text,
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
    let width = ui.available_width();
    for (i, s) in p.showcases.iter().enumerate() {
        // Each has the same width, even if something in one above is wider.
        let area = Rect::from_min_size(ui.cursor().min, Vec2::new(width, f32::INFINITY));
        let place = egui::UiBuilder::new().max_rect(area).id_salt(i);
        ui.scope_builder(place, |ui| showcase(ui, s, go));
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
    card(ui, &s.title, &s.note, |ui| blocks(ui, &s.blocks, go));
}

fn blocks(ui: &mut Ui, list: &[Block], go: &mut Option<String>) {
    let mut skip = false;
    for (i, b) in list.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        // The numbers of an inventory stand in the last row of its items.
        if let (Block::Grid(GridKind::Item, items), Some(Block::Stats(s))) = (b, list.get(i + 1)) {
            grid(ui, GridKind::Item, items, s, go);
            skip = true;
            continue;
        }
        ui.push_id(i, |ui| block(ui, b, i + 1 == list.len(), go));
    }
}

/// How much smaller than on the site the contents of a showcase have to be.
fn scale(ui: &Ui) -> f32 {
    (ui.available_width() / INSIDE).min(1.0)
}

fn block(ui: &mut Ui, b: &Block, last: bool, go: &mut Option<String>) {
    let pal = theme::p();
    match b {
        Block::Text(spans) => rich::show(ui, spans, 13.0, pal.text, go),
        Block::Caption(t) => {
            ui.label(RichText::new(t).size(13.0).color(pal.text_dim));
            ui.add_space(8.0);
        }
        Block::Stats(list) => stats(ui, list, go),
        Block::Gallery {
            single,
            main,
            small,
            more,
        } => gallery(ui, *single, main.as_ref(), small, more, go),
        Block::Grid(kind, list) => grid(ui, *kind, list, &[], go),
        Block::Replay(r) => replay(ui, r, go),
        Block::Guides(list) => guides(ui, list, go),
        Block::Entry(s) => entry(ui, s, go),
        Block::Game(g) => game(ui, g, go),
        Block::Boxed(inner) => {
            // `.showcase_content_bg`
            egui::Frame::new()
                .fill(look().slot)
                .corner_radius(radius().min(5))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    blocks(ui, inner, go);
                });
            let recent = matches!(inner.first(), Some(Block::Game(g)) if !g.featured);
            if !last {
                ui.add_space(if recent { 21.0 } else { 9.0 });
            }
        }
        Block::Owner { name, avatar, url } => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let pic = Picture {
                    src: avatar.clone(),
                    url: url.clone(),
                    ..Default::default()
                };
                tile(ui, &pic, Vec2::splat(38.0), Fit::Cover, go);
                if link(ui, name, 24.0) {
                    go.clone_from(url);
                }
            });
            ui.add_space(24.0);
        }
        Block::Group {
            name,
            kind,
            avatar,
            url,
            about,
            stats,
        } => {
            group(ui, (name, kind, about), avatar, url, stats, go);
            ui.add_space(22.0);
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

/// `.workshop_showcase_item`: a guide or workshop item with all about it.
fn entry(ui: &mut Ui, s: &Submission, go: &mut Option<String>) {
    let pal = theme::p();
    let side = (160.0 * scale(ui)).round();
    let start = ui.cursor().min;
    let full = ui.available_width();
    let pic = Rect::from_min_size(start, Vec2::splat(side));
    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(pic));
    tile(&mut left, &s.picture, Vec2::splat(side), Fit::Cover, go);
    let words = Rect::from_min_max(
        pos2(pic.right() + 8.0, start.y),
        pos2(start.x + full, start.y + 2000.0),
    );
    let mut ui_ = ui.new_child(egui::UiBuilder::new().max_rect(words));
    {
        let ui = &mut ui_;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(6.0);
        if link(ui, &s.picture.title, 24.0) {
            go.clone_from(&s.picture.url);
        }
        ui.add_space(3.0);
        rich::show(ui, &s.authors, 13.0, pal.text_dim, go);
        ui.add_space(8.0);
        if let Some(app) = &s.app {
            let (row, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
            let mut end = row.right();
            if !s.rating.is_empty() {
                let r = ui.painter().text(
                    pos2(end, row.center().y - 3.0),
                    Align2::RIGHT_CENTER,
                    &s.rating,
                    font(13.0, Weight::Regular),
                    pal.text_dim,
                );
                let stars = Rect::from_min_size(
                    pos2(r.left() - 85.0, r.center().y - 7.0),
                    Vec2::new(81.0, 14.0),
                );
                let whole = Fit::Contain(Align2::CENTER_CENTER);
                paint_art(ui, std::slice::from_ref(&s.stars), stars, 0, whole);
                end = stars.left() - 6.0;
            }
            let row = row.with_max_x(end);
            ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    tile(ui, app, Vec2::splat(32.0), Fit::Cover, go);
                    if link(ui, &app.title, 13.0) {
                        go.clone_from(&app.url);
                    }
                });
            });
            ui.add_space(8.0);
        }
        rich::show(ui, &s.about, 13.0, pal.text_dim, go);
    }
    let bottom = ui_.min_rect().bottom().max(pic.bottom());
    ui.allocate_exact_size(Vec2::new(full, bottom - start.y), Sense::hover());
}

/// `.myguide_showcase`
fn guides(ui: &mut Ui, list: &[Submission], go: &mut Option<String>) {
    let pal = theme::p();
    let w = (ui.available_width() - 22.0) / 2.0;
    for row in list.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            for g in row {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 90.0), Sense::click());
                let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
                let idle = look().slot;
                ui.painter()
                    .rect_filled(rect, 3, idle.lerp_to_gamma(pal.widget_hovered, t * 0.6));
                let art = Rect::from_min_size(rect.min + Vec2::splat(11.0), Vec2::splat(66.0));
                paint_art(ui, std::slice::from_ref(&g.picture.src), art, 0, Fit::Cover);
                if let Some(app) = &g.app {
                    let mini = art.with_min_x(art.right() - 18.0);
                    let mini = mini.with_min_y(art.bottom() - 18.0);
                    paint_art(ui, std::slice::from_ref(&app.src), mini, 0, Fit::Cover);
                }
                let left = art.right() + 8.0;
                let mut title = egui::text::LayoutJob::simple(
                    g.picture.title.clone(),
                    font(14.0, Weight::Regular),
                    pal.text_bright,
                    rect.right() - 11.0 - left,
                );
                title.wrap.max_rows = 2;
                let title = ui.painter().layout_job(title);
                let below = art.top() + title.size().y + 3.0;
                ui.painter()
                    .galley(pos2(left, art.top()), title, pal.text_bright);
                ui.painter().with_clip_rect(rect).text(
                    pos2(left, below),
                    Align2::LEFT_TOP,
                    plain(&g.authors).trim(),
                    font(13.0, Weight::Regular),
                    pal.text_dim,
                );
                if hand(resp).clicked() {
                    go.clone_from(&g.picture.url);
                }
            }
        });
        ui.add_space(7.0);
    }
}

/// `.replay_showcase`: a year's numbers and most played games. It fills its
/// showcase, without the usual margins.
fn replay(ui: &mut Ui, r: &Replay, go: &mut Option<String>) {
    let k = scale(ui);
    let full = ui.available_width() + 20.0;
    let start = ui.cursor().min - Vec2::new(10.0, 20.0);
    let rect = Rect::from_min_size(start, Vec2::new(full, 228.0 * k));
    let size = Vec2::new(full - 20.0, rect.height() - 31.0);
    let (_, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let edge = r.colors.first().map_or(rgb(0x193b12), |c| tint(*c));
    let middle = r.colors.get(1).map_or(edge, |c| tint(*c));
    let half = rect.center().x;
    ui.painter().rect_filled(rect, radius(), edge);
    theme::gradient(ui.painter(), rect.with_max_x(half), edge, middle, true);
    theme::gradient(ui.painter(), rect.with_min_x(half), middle, edge, true);
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * k;
    let write = |p: egui::Pos2, align: Align2, t: &str, size: f32, weight: Weight| {
        ui.painter()
            .text(p, align, t, font(size * k, weight), Color32::WHITE)
    };
    let mut numbers = r.numbers.iter();
    if let Some((n, label)) = numbers.next() {
        write(
            at(127.0, 90.0),
            Align2::CENTER_CENTER,
            n,
            78.0,
            Weight::Bold,
        );
        write(
            at(127.0, 149.0),
            Align2::CENTER_CENTER,
            label,
            22.0,
            Weight::Bold,
        );
    }
    for ((n, label), x) in numbers.zip([221.0, 361.0, 497.0]) {
        write(at(x, 38.0), Align2::LEFT_CENTER, n, 32.0, Weight::Bold);
        write(
            at(x, 68.0),
            Align2::LEFT_CENTER,
            label,
            13.0,
            Weight::Medium,
        );
    }
    for (i, g) in r.games.iter().take(5).enumerate() {
        let x = 221.0 + 77.0 * i as f32;
        let art = Rect::from_min_size(at(x, 92.0), Vec2::new(71.0, 106.0) * k);
        paint_art(ui, std::slice::from_ref(&g.src), art, 0, Fit::Cover);
        let tag = Rect::from_center_size(at(x + 35.5, 200.0), Vec2::new(38.0, 15.0) * k);
        ui.painter().rect_filled(tag, 3, rgb(0xb5a7b9));
        ui.painter().text(
            tag.center(),
            Align2::CENTER_CENTER,
            &g.title,
            font(12.0 * k, Weight::Medium),
            Color32::BLACK,
        );
    }
    if hand(resp).clicked() {
        go.clone_from(&r.url);
    }
}

/// The site's colour for a number, from its label.
fn stat_color(label: &str) -> Option<Color32> {
    match label {
        "In-Game" => Some(rgb(0x8bc53f)),
        "Online" => Some(rgb(0x62a7e3)),
        _ => None,
    }
}

/// `.showcase_stats_row`: large numbers side by side.
fn stats(ui: &mut Ui, list: &[Stat], go: &mut Option<String>) {
    let k = scale(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(42.0 * k, 4.0);
        for s in list {
            stat(ui, s, 34.0, 17.0, go);
        }
    });
}

/// A number above its label; both in their own size.
fn stat(ui: &mut Ui, s: &Stat, value: f32, label: f32, go: &mut Option<String>) {
    let pal = theme::p();
    let (number, name, url) = s;
    let color = stat_color(name);
    let lay = |t: &str, size: f32, weight, c| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), font(size, weight), c)
    };
    let bright = color.unwrap_or(pal.text_bright);
    let top = lay(number, value, Weight::Light, bright);
    let dim = pal.text_dim;
    let low = lay(name, label, Weight::Regular, dim);
    // The number of people in the group's chat is a button.
    let pad = if name == "In Chat" { 12.0 } else { 0.0 };
    let size = Vec2::new(
        top.size().x.max(low.size().x) + 2.0 * pad,
        top.size().y + low.size().y,
    );
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if pad > 0.0 {
        ui.painter()
            .rect_filled(rect.expand2(Vec2::new(0.0, 4.0)), 3, look().title.1);
    }
    let at = rect.min + Vec2::new(pad, 0.0);
    let below = top.size().y;
    ui.painter().galley(at, top, bright);
    ui.painter().galley(at + Vec2::new(0.0, below), low, dim);
    if let Some(url) = url
        && hand(resp).clicked()
    {
        *go = Some(url.to_owned());
    }
}

/// `.favoritegroup_showcase_group`
fn group(
    ui: &mut Ui,
    (name, kind, about): (&str, &str, &str),
    avatar: &str,
    url: &Option<String>,
    numbers: &[Stat],
    go: &mut Option<String>,
) {
    let pal = theme::p();
    let side = (157.0 * scale(ui)).round();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 9.0;
        let pic = Picture {
            src: avatar.to_owned(),
            url: url.clone(),
            ..Default::default()
        };
        let rect = tile(ui, &pic, Vec2::splat(side), Fit::Cover, go);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if link(ui, name, 24.0) {
                    go.clone_from(url);
                }
                if !kind.is_empty() {
                    let kind = RichText::new(format!("- {kind}"));
                    ui.add(egui::Label::new(kind.size(16.0).color(rgb(0x828282))).truncate());
                }
            });
            ui.label(RichText::new(about).size(13.0).color(pal.text_dim));
            // The numbers stand on the lower edge of the picture.
            let free = rect.bottom() - ui.cursor().top() - 54.0;
            ui.add_space(free.max(8.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(22.0, 6.0);
                for s in numbers {
                    stat(ui, s, 22.0, 17.0, go);
                }
            });
        });
    });
}

/// `.screenshot_showcase`: a large picture, alone or with up to four small
/// ones beside it. Pictures keep their own shape.
fn gallery(
    ui: &mut Ui,
    single: bool,
    main: Option<&Picture>,
    small: &[Picture],
    more: &Option<(String, Option<String>)>,
    go: &mut Option<String>,
) {
    let pal = theme::p();
    let full = ui.available_width();
    let k = scale(ui);
    let gap = 7.0;
    let (main_w, side) = if single {
        (full, 0.0)
    } else {
        ((508.0 * k).round(), (102.0 * k).round())
    };
    // `.screenshot_showcase_screenshot`: a picture with a line around it.
    let framed = |ui: &mut Ui, p: &Picture, frame: f32, picture: Vec2, go: &mut Option<String>| {
        let size = Vec2::new(frame, picture.y + 2.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        if !ui.is_rect_visible(rect) {
            // It is asked for before it scrolls into view.
            size_of(ui.ctx(), &p.src);
            return;
        }
        let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
        let art = Art::find(ui, std::slice::from_ref(&p.src));
        let at = Rect::from_center_size(rect.center(), picture);
        if !art.covers() {
            ui.painter().rect_filled(at, 0, look().slot);
        }
        art.paint(ui, at, 0, Fit::Contain(Align2::CENTER_CENTER));
        ui.painter().rect_stroke(
            rect,
            0,
            Stroke::new(1.0, Color32::BLACK.lerp_to_gamma(rgb(0x97c0e3), t)),
            StrokeKind::Inside,
        );
        if p.video {
            play_sign(ui, rect.center());
        }
        if resp.clicked() {
            go.clone_from(&p.url);
        }
        hand(resp);
    };
    let natural = |ui: &Ui, p: &Picture| size_of(ui.ctx(), &p.src);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            ui.set_width(main_w);
            let Some(m) = main else { return };
            let own = natural(ui, m).unwrap_or(Vec2::new(16.0, 9.0) * 100.0);
            let room = main_w - 2.0;
            // One alone is not made larger than it is, a tall one not taller
            // than the site shows it.
            let most = m.max_width.map_or(room, |w| f32::from(w) * k);
            let w = room.min(if single { own.x } else { most });
            framed(ui, m, main_w, Vec2::new(w, w * own.y / own.x), go);
            ui.add_space(4.0);
            if !m.title.trim().is_empty() {
                ui.label(RichText::new(&m.title).size(13.0).color(pal.text_dim));
            }
            ui.horizontal(|ui| {
                ui.set_min_height(24.0);
                ui.spacing_mut().item_spacing.x = 4.0;
                for (icon, n) in [
                    (Icon::ThumbUp, m.votes),
                    (Icon::Comment, m.comments),
                    (Icon::Star, m.favorites),
                ] {
                    if n > 0 {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        icons::paint(ui.painter(), r, icon, pal.accent);
                        ui.label(RichText::new(n.to_string()).size(13.0).color(pal.text_dim));
                        ui.add_space(8.0);
                    }
                }
            });
        });
        if side > 0.0 {
            ui.vertical(|ui| {
                ui.set_width(side);
                for p in small {
                    let own = natural(ui, p).unwrap_or(Vec2::new(100.0, 75.0));
                    let w = side - 2.0;
                    framed(ui, p, side, Vec2::new(w, w * own.y / own.x), go);
                    ui.add_space(11.0);
                }
                if let Some((label, url)) = more {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(side, 57.0), Sense::click());
                    ui.painter()
                        .rect_filled(r, 0, Color32::from_rgb(0x22, 0x22, 0x23));
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        label,
                        font(13.0, Weight::Regular),
                        Color32::WHITE,
                    );
                    if hand(resp).clicked() {
                        go.clone_from(url);
                    }
                }
            });
        }
    });
}

fn play_sign(ui: &Ui, center: egui::Pos2) {
    let back = Rect::from_center_size(center, Vec2::new(80.0, 55.0));
    ui.painter()
        .rect_filled(back, 6, Color32::from_black_alpha(170));
    icons::paint(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(24.0)),
        Icon::Play,
        Color32::WHITE,
    );
}

fn grid(ui: &mut Ui, kind: GridKind, list: &[Picture], beside: &[Stat], go: &mut Option<String>) {
    let full = ui.available_width();
    let k = (full / (INSIDE - 16.0)).min(1.0);
    // Size, space between and after, and how many fit in a row.
    let (size, gap, per_row) = match kind {
        GridKind::Item => (Vec2::splat(98.0), Vec2::splat(5.0), 6),
        GridKind::Badge => (Vec2::splat(80.0), Vec2::new(26.0, 9.0), 6),
        GridKind::Capsule => (Vec2::new(148.0, 56.0), Vec2::splat(7.0), 4),
        GridKind::Header => {
            let w = (full - 7.0) / 2.0 / k;
            (
                Vec2::new(w, w * 142.0 / 304.0 + 40.0),
                Vec2::new(7.0, 12.0),
                2,
            )
        }
        // A fifth of the width each, with a margin of two all around.
        GridKind::Square => {
            let w = full / 5.0 / k - 4.0;
            (Vec2::splat(w), Vec2::splat(4.0), 5)
        }
        GridKind::Achievement => (Vec2::splat(64.0), Vec2::new(28.0, 5.0), 7),
        GridKind::Award => (Vec2::new(110.0, 105.0), Vec2::new(11.0, 4.0), 5),
    };
    let (size, gap) = (size * k, gap * k);
    let rows = list.len().div_ceil(per_row);
    // Two places are enough for a number.
    let fits = per_row * rows - list.len() >= 2 * beside.len().max(1);
    for (i, row) in list.chunks(per_row).enumerate() {
        // Workshop pictures can be tall; people put together posters of them.
        let shapes: Vec<Vec2> = row
            .iter()
            .map(|p| {
                let own = (kind == GridKind::Square)
                    .then(|| size_of(ui.ctx(), &p.src))
                    .flatten();
                own.map_or(size, |o| Vec2::new(size.x, size.x * o.y / o.x))
            })
            .collect();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap.x;
            if kind == GridKind::Square {
                ui.add_space(2.0);
            }
            for (p, size) in row.iter().zip(shapes) {
                grid_cell(ui, kind, p, size, k, go);
            }
            if fits && i + 1 == rows {
                ui.add_space(8.0);
                for s in beside {
                    ui.vertical(|ui| {
                        ui.add_space((size.y - 62.0).max(0.0) / 2.0);
                        stat(ui, s, 34.0, 17.0, go);
                    });
                }
            }
        });
        ui.add_space(gap.y);
    }
    if !fits && !beside.is_empty() {
        stats(ui, beside, go);
    }
    if kind == GridKind::Square {
        ui.add_space(8.0);
    }
}

fn grid_cell(
    ui: &mut Ui,
    kind: GridKind,
    p: &Picture,
    size: Vec2,
    k: f32,
    go: &mut Option<String>,
) {
    let whole = Fit::Contain(Align2::CENTER_CENTER);
    match kind {
        GridKind::Header => {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            if !ui.is_rect_visible(rect) {
                return;
            }
            let bar = rect.with_min_y(rect.bottom() - 40.0 * k);
            let picture = rect.with_max_y(bar.top());
            ui.painter().rect_filled(rect, 0, look().slot);
            paint_art(ui, std::slice::from_ref(&p.src), picture, 0, Fit::Cover);
            let (count, note) = p.title.split_once('\n').unwrap_or((&p.title, ""));
            let right = bar.right() - 8.0;
            let up = if note.is_empty() { 0.0 } else { 7.0 };
            for (text, dy, f, c) in [
                (count, -up, font(14.0, Weight::Bold), Color32::WHITE),
                (
                    note,
                    8.0,
                    font(10.0, Weight::Medium),
                    Color32::from_white_alpha(128),
                ),
            ] {
                ui.painter().text(
                    pos2(right, bar.center().y + dy),
                    Align2::RIGHT_CENTER,
                    text,
                    f,
                    c,
                );
            }
            if resp.clicked() {
                go.clone_from(&p.url);
            }
            hand(resp);
        }
        GridKind::Award => {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let icon = Rect::from_center_size(
                rect.center_top() + Vec2::new(0.0, 43.0 * k),
                Vec2::splat(75.0 * k),
            );
            paint_art(ui, std::slice::from_ref(&p.src), icon, 0, whole);
            ui.painter().text(
                pos2(rect.center().x, icon.bottom() + 12.0),
                Align2::CENTER_CENTER,
                &p.title,
                font(13.0, Weight::Regular),
                theme::p().text,
            );
        }
        GridKind::Item => {
            let framed = Picture {
                border: p.border.or(Some(0x3a3a3a)),
                ..p.clone()
            };
            tile_with(ui, &framed, size, whole, CornerRadius::ZERO, go);
        }
        GridKind::Achievement if p.border.is_some() => {
            let at = Rect::from_min_size(ui.cursor().min, size);
            let gold = rgb(0xff_b84e);
            for (grow, strength) in [(5.0, 0.10), (3.5, 0.16), (2.0, 0.28)] {
                ui.painter()
                    .rect_filled(at.expand(grow), 3, gold.gamma_multiply(strength));
            }
            tile_with(ui, p, size, whole, CornerRadius::ZERO, go);
        }
        GridKind::Badge | GridKind::Achievement => {
            tile_with(ui, p, size, whole, CornerRadius::ZERO, go);
        }
        GridKind::Capsule | GridKind::Square => {
            tile_with(ui, p, size, Fit::Cover, CornerRadius::ZERO, go);
        }
    }
}

/// A game with its capsule, and below what has been achieved in it. The box
/// around it is a [`Block::Boxed`].
fn game(ui: &mut Ui, g: &GameCard, go: &mut Option<String>) {
    let pal = theme::p();
    let k = scale(ui);
    if !g.capsule.is_empty() || !g.name.is_empty() {
        let pic = Picture {
            src: g.capsule.clone(),
            url: g.url.clone(),
            ..Default::default()
        };
        let cap = Vec2::new(184.0, 69.0) * k;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = if g.featured { 16.0 } else { 8.0 };
            let rect = tile_with(ui, &pic, cap, Fit::Cover, CornerRadius::ZERO, go);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                ui.add_space(10.0);
                if link(ui, &g.name, if g.featured { 24.0 } else { 14.0 }) {
                    go.clone_from(&g.url);
                }
                if g.featured {
                    for line in &g.details {
                        ui.label(RichText::new(line).size(17.0).color(pal.text_dim));
                    }
                } else {
                    // At the lower right, one line above the other.
                    let mut y = rect.bottom();
                    for line in g.details.iter().rev() {
                        let r = ui.painter().text(
                            pos2(ui.max_rect().right(), y),
                            Align2::RIGHT_BOTTOM,
                            line,
                            font(13.0, Weight::Regular),
                            pal.text_dim,
                        );
                        y = r.top() - 1.0;
                    }
                }
            });
        });
        if g.featured {
            ui.add_space(12.0);
        }
    }
    if g.badge.is_none() && g.achievements.is_none() && g.files.is_empty() {
        return;
    }
    ui.add_space(9.0);
    // `.game_info_stats`
    egui::Frame::new()
        .fill(look().page)
        .corner_radius(radius().min(3))
        .inner_margin(Margin::symmetric(11, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                let full = ui.available_width();
                if let Some(b) = &g.badge {
                    ui.vertical(|ui| {
                        ui.set_width((full * 0.46).min(282.0));
                        badge_box(ui, b, 36.0, go);
                    });
                }
                // The pictures stand beside the bar, or below it if there is a
                // badge as well.
                let beside = g.badge.is_none();
                let count = g.icons.len() + usize::from(!g.more.is_empty());
                let taken = if beside && count > 0 {
                    count as f32 * 36.0 - 4.0 + 24.0
                } else {
                    0.0
                };
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let w = ui.available_width() - taken;
                    ui.set_width(w);
                    if let Some((label, f)) = &g.achievements {
                        let r = ui.label(RichText::new(label).size(13.0)).rect;
                        ui.painter().text(
                            pos2(r.left() + w, r.center().y),
                            Align2::RIGHT_CENTER,
                            &g.rare,
                            font(13.0, Weight::Regular),
                            rgb(0xd5_af44),
                        );
                        theme::progress_bar(ui, Some(*f), "", Vec2::new(w, 7.0));
                    }
                    if !beside {
                        achievement_icons(ui, g);
                    }
                });
                if beside {
                    achievement_icons(ui, g);
                }
            });
            if !g.files.is_empty() {
                if g.badge.is_some() || g.achievements.is_some() {
                    ui.add_space(8.0);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (label, url) in &g.files {
                        if link(ui, label, 13.0) {
                            go.clone_from(url);
                        }
                    }
                });
            }
        });
}

fn achievement_icons(ui: &mut Ui, g: &GameCard) {
    if g.icons.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for src in &g.icons {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
            paint_art(ui, std::slice::from_ref(src), r, 0, Fit::Cover);
        }
        if !g.more.is_empty() {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
            ui.painter()
                .rect_filled(r, 0, Color32::from_rgb(0x22, 0x22, 0x23));
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                &g.more,
                font(12.0, Weight::Regular),
                Color32::WHITE,
            );
        }
    });
}

// --- Right column ------------------------------------------------------------

/// `.profile_rightcol`
fn side(app: &mut StearmhApp, ui: &mut Ui, user: &str, p: &Profile, go: &mut Option<String>) {
    let panel = egui::Frame::new()
        .fill(look().body)
        .corner_radius(radius())
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let color = presence_color(p.presence);
            ui.label(RichText::new(&p.status).size(20.0).light().color(color));
            if !p.game.is_empty() {
                ui.label(RichText::new(&p.game).size(15.0).color(color));
            }
            ui.add_space(32.0);
            let mut pictured = false;
            for c in &p.counts {
                if pictured && c.previews.is_empty() {
                    ui.add_space(36.0);
                }
                pictured = !c.previews.is_empty();
                if count_link(ui, &c.label, &c.total) {
                    go.clone_from(&c.url);
                }
                if pictured {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        for pic in &c.previews {
                            tile_with(
                                ui,
                                pic,
                                Vec2::splat(54.0),
                                Fit::Contain(Align2::CENTER_CENTER),
                                CornerRadius::ZERO,
                                go,
                            );
                        }
                    });
                    ui.add_space(4.0);
                }
            }
            if !p.groups.is_empty() {
                ui.add_space(36.0);
                if count_link(ui, "Groups", &p.groups_total) {
                    app.open_profile(Some(user.to_owned()), ProfileSection::Groups);
                }
                for (i, g) in p.groups.iter().enumerate() {
                    group_row(ui, g, i == 0, go);
                }
            }
            if !p.friends.is_empty() {
                ui.add_space(40.0);
                if count_link(ui, "Friends", &p.friends_total) {
                    app.open_profile(Some(user.to_owned()), ProfileSection::Friends);
                }
                for f in &p.friends {
                    person(app, ui, f, ui.available_width(), true, go);
                    ui.add_space(4.0);
                }
            }
            ui.add_space(30.0);
        })
        .response;
    outline(ui.painter(), panel.rect);
}

/// `.profile_group`; the first is their primary group and shown larger.
fn group_row(ui: &mut Ui, g: &GroupCard, primary: bool, go: &mut Option<String>) {
    let (side, text, height) = if primary {
        (64.0, 80.0, 70.0)
    } else {
        (32.0, 42.0, 37.0)
    };
    if primary {
        ui.add_space(8.0);
    }
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let mut art = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let pic = Picture {
        src: g.avatar.clone(),
        url: g.url.clone(),
        ..Default::default()
    };
    tile(&mut art, &pic, Vec2::splat(side), Fit::Cover, go);
    let top = if primary { 11.0 } else { 0.0 };
    let words = Rect::from_min_max(rect.min + Vec2::new(text, top), rect.max);
    let mut line = ui.new_child(egui::UiBuilder::new().max_rect(words));
    line.set_clip_rect(ui.clip_rect().intersect(rect));
    line.spacing_mut().item_spacing.y = 1.0;
    if link(&mut line, &g.name, 13.0) {
        go.clone_from(&g.url);
    }
    for s in &g.stats {
        line.label(RichText::new(s).size(13.0).color(theme::p().text_dim));
    }
    if primary {
        ui.add_space(8.0);
    }
}

/// "Badges 6,506".
fn count_link(ui: &mut Ui, label: &str, total: &str) -> bool {
    let pal = theme::p();
    let a = ui.painter().layout_no_wrap(
        label.to_owned(),
        font(14.0, Weight::Regular),
        Color32::PLACEHOLDER,
    );
    let b = ui
        .painter()
        .layout_no_wrap(total.to_owned(), font(24.0, Weight::Light), pal.text_dim);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(a.size().x + b.size().x + 8.0, 39.0),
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

/// `.friendBlock`. On the front page it has no box of its own.
fn person(
    app: &mut StearmhApp,
    ui: &mut Ui,
    f: &Person,
    w: f32,
    plain: bool,
    go: &mut Option<String>,
) {
    let pal = theme::p();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &f.name));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.context_menu_opened());
    let idle = if plain {
        Color32::TRANSPARENT
    } else {
        look().slot
    };
    ui.painter().rect_filled(
        rect,
        radius().min(8),
        idle.lerp_to_gamma(pal.widget_hovered, t * 0.6),
    );
    let color = presence_color(f.presence);
    let art = Rect::from_min_size(rect.min + Vec2::splat(6.0), Vec2::splat(32.0));
    paint_art(ui, std::slice::from_ref(&f.avatar), art, 0, Fit::Cover);
    ui.painter()
        .rect_stroke(art, 1, Stroke::new(2.0, color), StrokeKind::Outside);
    let end = if f.level.is_some() {
        rect.right() - 40.0
    } else {
        rect.right() - 6.0
    };
    let painter = ui.painter().with_clip_rect(rect.with_max_x(end));
    let x = art.right() + 9.0;
    let detail = f.detail.replace('\n', " · ");
    let mut y = art.top() - 2.0;
    for (text, size, shade) in [(&f.name, 12.0, 1.0), (&detail, 11.0, 0.85)] {
        let r = painter.text(
            pos2(x, y),
            Align2::LEFT_TOP,
            text,
            font(size, Weight::Medium),
            color.gamma_multiply(shade),
        );
        y = r.bottom() - 1.0;
    }
    if let Some(level) = f.level {
        level_ring(ui, pos2(rect.right() - 20.0, rect.center().y), level, 32.0);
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
    let title = if c.total > 0 {
        format!("{} Comments", theme::count(c.total))
    } else {
        "Comments".to_owned()
    };
    let mut ask = None;
    card(ui, &title, "", |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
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
                    person(app, ui, f, w, false, go);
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
