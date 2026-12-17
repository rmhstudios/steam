//! Visual theme modelled on the Steam desktop client.

use crate::fonts::{RichWeight, Weight, font};
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Response, RichText, Sense, Stroke,
    TextStyle, Ui, Vec2,
};

pub const TITLE_BAR: Color32 = Color32::from_rgb(0x17, 0x1d, 0x25);
pub const STORE_BG: Color32 = Color32::from_rgb(0x1b, 0x28, 0x38);
pub const STORE_CARD: Color32 = Color32::from_rgb(0x16, 0x20, 0x2d);
pub const LIBRARY_BG: Color32 = Color32::from_rgb(0x1a, 0x1d, 0x23);
pub const SIDEBAR_BG: Color32 = Color32::from_rgb(0x24, 0x28, 0x2f);
pub const SIDEBAR_HOVER: Color32 = Color32::from_rgb(0x3d, 0x43, 0x50);
pub const SIDEBAR_SELECTED: Color32 = Color32::from_rgb(0x3e, 0x7f, 0xc4);
pub const PANEL: Color32 = Color32::from_rgb(0x2a, 0x2e, 0x36);
pub const INPUT_BG: Color32 = Color32::from_rgb(0x32, 0x35, 0x3c);
pub const TEXT: Color32 = Color32::from_rgb(0xc7, 0xd5, 0xe0);
pub const TEXT_BRIGHT: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8f, 0x98, 0xa0);
pub const ACCENT: Color32 = Color32::from_rgb(0x1a, 0x9f, 0xff);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0x10, 0x6e, 0xbe);
pub const PLAY_GREEN: Color32 = Color32::from_rgb(0x59, 0xbf, 0x40);
/// `.btn_green_steamui` gradient and label.
pub const BTN_GREEN_TOP: Color32 = Color32::from_rgb(0x75, 0xb0, 0x22);
pub const BTN_GREEN_BOTTOM: Color32 = Color32::from_rgb(0x58, 0x8a, 0x1b);
pub const BTN_GREEN_TEXT: Color32 = Color32::from_rgb(0xd2, 0xef, 0xa9);
/// `.btn_blue_steamui` hover gradient and label.
pub const BTN_BLUE_LEFT: Color32 = Color32::from_rgb(0x47, 0xbf, 0xff);
pub const BTN_BLUE_RIGHT: Color32 = Color32::from_rgb(0x1a, 0x44, 0xc2);
/// `body.v7 .discount_pct`: bold black on `--green`.
pub const DISCOUNT_BG: Color32 = Color32::from_rgb(0xa1, 0xcd, 0x44);
pub const DISCOUNT_TEXT: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
/// `--price-dark-bg`.
pub const PRICE_BG: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 64);
pub const PRICE_TEXT: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const ORIGINAL_PRICE: Color32 = Color32::from_rgb(0x8b, 0x92, 0x9a);
/// Global header menu items (`#global_header .menuitem`).
pub const NAV_TEXT: Color32 = Color32::from_rgb(0xdc, 0xde, 0xdf);
/// Store navigation bar gradient stops (`#store_nav_area .store_nav`).
pub const STORE_NAV_LEFT: Color32 = Color32::from_rgb(0x3e, 0x67, 0x96);
pub const STORE_NAV_MID: Color32 = Color32::from_rgb(0x3a, 0x78, 0xb1);
pub const STORE_NAV_RIGHT: Color32 = Color32::from_rgb(0x0f, 0x21, 0x6e);
pub const STORE_NAV_TEXT: Color32 = Color32::from_rgb(0xe5, 0xe5, 0xe5);
/// `--gpStoreDarkGrey`, used for separators and outlines on the store.
pub const STORE_LINE: Color32 = Color32::from_rgb(0x2a, 0x47, 0x5e);
/// Steam's chalky link blue (`--gpColor-ChalkyBlue`).
pub const CHALKY_BLUE: Color32 = Color32::from_rgb(0x66, 0xc0, 0xf4);
pub const ONLINE: Color32 = Color32::from_rgb(0x57, 0xcb, 0xde);
pub const IN_GAME: Color32 = Color32::from_rgb(0x90, 0xba, 0x3c);
pub const OFFLINE: Color32 = Color32::from_rgb(0x89, 0x89, 0x89);
pub const ERROR: Color32 = Color32::from_rgb(0xe2, 0x4b, 0x4b);

/// Applies the theme to every egui style.
pub fn apply(ctx: &egui::Context, scale: f32) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_zoom_factor(scale.clamp(0.5, 3.0));
    ctx.all_styles_mut(|style| {
        // Sizes follow Steam's stylesheets: 14px body/menu text, 11-12px
        // captions, 600-weight section titles.
        style.text_styles = [
            (TextStyle::Small, font(12.0, Weight::Regular)),
            (TextStyle::Body, font(14.0, Weight::Regular)),
            (TextStyle::Button, font(14.0, Weight::Medium)),
            (TextStyle::Heading, font(24.0, Weight::Medium)),
            (
                TextStyle::Monospace,
                FontId::new(12.5, FontFamily::Monospace),
            ),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(TEXT);
        v.panel_fill = LIBRARY_BG;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3f, 0x4a));
        v.window_corner_radius = CornerRadius::same(4);
        v.extreme_bg_color = INPUT_BG;
        v.faint_bg_color = Color32::from_rgb(0x22, 0x26, 0x2e);
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT_DARK;
        v.selection.stroke = Stroke::new(1.0, TEXT_BRIGHT);

        let radius = CornerRadius::same(2);
        v.widgets.noninteractive.bg_fill = PANEL;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x33, 0x38, 0x42));
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.bg_fill = Color32::from_rgb(0x3d, 0x44, 0x50);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x3d, 0x44, 0x50);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.corner_radius = radius;
        v.widgets.hovered.bg_fill = Color32::from_rgb(0x4f, 0x5a, 0x6b);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x4f, 0x5a, 0x6b);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_BRIGHT);
        v.widgets.hovered.corner_radius = radius;
        v.widgets.active.bg_fill = ACCENT_DARK;
        v.widgets.active.weak_bg_fill = ACCENT_DARK;
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_BRIGHT);
        v.widgets.active.corner_radius = radius;
        v.widgets.open.weak_bg_fill = Color32::from_rgb(0x3d, 0x44, 0x50);
    });
}

/// Fills `rect` with a linear gradient: `a` at the left (or top) edge and `b`
/// at the right (or bottom) edge. Steam's buttons and nav bars use these.
pub fn gradient(
    painter: &egui::Painter,
    rect: egui::Rect,
    a: Color32,
    b: Color32,
    horizontal: bool,
) {
    let mut mesh = egui::Mesh::default();
    let (tl, tr, bl, br) = if horizontal {
        (a, b, a, b)
    } else {
        (a, a, b, b)
    };
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

/// How a [`steam_button`] is painted.
#[derive(Clone, Copy)]
pub struct ButtonStyle {
    pub idle: (Color32, Color32),
    pub hover: (Color32, Color32),
    pub text: Color32,
    pub hover_text: Color32,
    pub horizontal: bool,
}

/// Steam's green "Play" / "Add to Cart" button (`.btn_green_steamui`).
pub const GREEN: ButtonStyle = ButtonStyle {
    idle: (BTN_GREEN_TOP, BTN_GREEN_BOTTOM),
    hover: (
        Color32::from_rgb(0x8e, 0xd6, 0x29),
        Color32::from_rgb(0x6a, 0xa6, 0x21),
    ),
    text: BTN_GREEN_TEXT,
    hover_text: TEXT_BRIGHT,
    horizontal: false,
};

/// The client's blue "Install" button (`.btn_blue_steamui`).
pub const BLUE: ButtonStyle = ButtonStyle {
    idle: (ACCENT, Color32::from_rgb(0x1a, 0x6f, 0xe0)),
    hover: (BTN_BLUE_LEFT, BTN_BLUE_RIGHT),
    text: TEXT_BRIGHT,
    hover_text: TEXT_BRIGHT,
    horizontal: true,
};

/// The sign-in button on Steam's login form (`#06bfff` to `#2d73ff`).
pub const SIGN_IN: ButtonStyle = ButtonStyle {
    idle: (
        Color32::from_rgb(0x06, 0xbf, 0xff),
        Color32::from_rgb(0x2d, 0x73, 0xff),
    ),
    hover: (
        Color32::from_rgb(0x38, 0xcd, 0xff),
        Color32::from_rgb(0x56, 0x8f, 0xff),
    ),
    text: TEXT_BRIGHT,
    hover_text: TEXT_BRIGHT,
    horizontal: true,
};
/// Login form label colours.
pub const LOGIN_LABEL_BLUE: Color32 = Color32::from_rgb(0x19, 0x99, 0xff);
pub const LOGIN_LABEL_GREY: Color32 = Color32::from_rgb(0xaf, 0xaf, 0xaf);

/// The muted grey-blue secondary button (`.btnv6_blue_hoverfade`).
pub const SECONDARY: ButtonStyle = ButtonStyle {
    idle: (
        Color32::from_rgb(0x21, 0x3a, 0x4f),
        Color32::from_rgb(0x21, 0x3a, 0x4f),
    ),
    hover: (CHALKY_BLUE, Color32::from_rgb(0x41, 0x7a, 0x9b)),
    text: CHALKY_BLUE,
    hover_text: TEXT_BRIGHT,
    horizontal: false,
};

/// A Steam-styled button with a gradient fill.
pub fn steam_button(ui: &mut Ui, text: &str, style: ButtonStyle, size: Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = resp.hovered() || resp.has_focus();
        let (a, b) = if hot { style.hover } else { style.idle };
        let (a, b) = if resp.is_pointer_button_down_on() {
            (a.gamma_multiply(0.85), b.gamma_multiply(0.85))
        } else {
            (a, b)
        };
        let painter = ui.painter();
        gradient(painter, rect, a, b, style.horizontal);
        let size_px = (size.y * 0.4).clamp(13.0, 22.0);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            font(size_px, Weight::Medium),
            if hot { style.hover_text } else { style.text },
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A flat button with custom colours.
pub fn filled_button(
    ui: &mut Ui,
    text: &str,
    fill: Color32,
    hover: Color32,
    size: Vec2,
) -> Response {
    let style = ButtonStyle {
        idle: (fill, fill),
        hover: (hover, hover),
        text: TEXT_BRIGHT,
        hover_text: TEXT_BRIGHT,
        horizontal: false,
    };
    steam_button(ui, text, style, size)
}

/// The big green "PLAY" button on a library game page.
pub fn play_button(ui: &mut Ui, text: &str) -> Response {
    let style = ButtonStyle {
        idle: (PLAY_GREEN, Color32::from_rgb(0x3d, 0x9a, 0x2b)),
        hover: (Color32::from_rgb(0x6c, 0xd8, 0x50), PLAY_GREEN),
        text: TEXT_BRIGHT,
        hover_text: TEXT_BRIGHT,
        horizontal: true,
    };
    steam_button(ui, text, style, Vec2::new(170.0, 48.0))
}

/// The blue "INSTALL" / "Sign in" button.
pub fn blue_button(ui: &mut Ui, text: &str, size: Vec2) -> Response {
    steam_button(ui, text, BLUE, size)
}

/// A store home section title (`.home_section_title`: weight 600, white).
pub fn section_header(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(text).size(20.0).color(TEXT_BRIGHT).medium());
    ui.add_space(6.0);
}

/// An app-page block title such as "ABOUT THIS GAME": uppercase, spaced,
/// with the fading underline from the store's game pages.
pub fn subsection_header(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(
        RichText::new(text.to_uppercase())
            .size(14.0)
            .color(TEXT_BRIGHT)
            .extra_letter_spacing(2.0),
    );
    let rect = ui.available_rect_before_wrap();
    let line = egui::Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), 1.0));
    gradient(
        ui.painter(),
        line,
        Color32::from_rgb(0x3b, 0x6e, 0x8c),
        Color32::TRANSPARENT,
        true,
    );
    ui.add_space(8.0);
}

/// The store's discount + price block (`body.v7 .discount_block`): a lime
/// percentage box next to a dark price box. `big` is the app-page variant.
pub fn discount_block(
    ui: &mut Ui,
    discount_percent: i32,
    original: Option<&str>,
    final_price: &str,
    big: bool,
) {
    let height = if big { 42.0 } else { 32.0 };
    let pad = if big { 10.0 } else { 6.0 };
    let painter = ui.painter().clone();
    let pct = (discount_percent > 0).then(|| {
        painter.layout_no_wrap(
            format!("-{discount_percent}%"),
            font(if big { 24.0 } else { 14.0 }, Weight::Bold),
            DISCOUNT_TEXT,
        )
    });
    let orig = original
        .filter(|_| discount_percent > 0)
        .map(|o| painter.layout_no_wrap(o.to_owned(), font(11.0, Weight::Regular), ORIGINAL_PRICE));
    let fin = painter.layout_no_wrap(
        final_price.to_owned(),
        font(if big { 16.0 } else { 15.0 }, Weight::Regular),
        PRICE_TEXT,
    );
    let pct_w = pct.as_ref().map_or(0.0, |g| g.size().x + pad * 2.0);
    let price_w = fin.size().x.max(orig.as_ref().map_or(0.0, |g| g.size().x)) + pad * 2.0;
    // One allocation, painted left to right, so the block reads the same in
    // any parent layout direction.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(pct_w + price_w, height), Sense::hover());
    if let Some(g) = pct {
        let r = egui::Rect::from_min_size(rect.min, Vec2::new(pct_w, height));
        painter.rect_filled(r, CornerRadius::ZERO, DISCOUNT_BG);
        painter.galley(r.center() - g.size() / 2.0, g, DISCOUNT_TEXT);
    }
    let r = egui::Rect::from_min_size(rect.min + Vec2::new(pct_w, 0.0), Vec2::new(price_w, height));
    painter.rect_filled(r, CornerRadius::ZERO, PRICE_BG);
    let right = r.right() - pad;
    match orig {
        Some(o) => {
            let total = o.size().y + fin.size().y - 2.0;
            let top = r.center().y - total / 2.0;
            let opos = egui::pos2(right - o.size().x, top);
            let strike_y = opos.y + o.size().y * 0.55;
            let ow = o.size().x;
            painter.galley(opos, o, ORIGINAL_PRICE);
            painter.hline(
                opos.x..=opos.x + ow,
                strike_y,
                Stroke::new(1.0, ORIGINAL_PRICE),
            );
            let fpos = egui::pos2(right - fin.size().x, top + total - fin.size().y);
            painter.galley(fpos, fin, PRICE_TEXT);
        }
        None => {
            let fpos = egui::pos2(right - fin.size().x, r.center().y - fin.size().y / 2.0);
            painter.galley(fpos, fin, PRICE_TEXT);
        }
    }
}

pub fn card_frame(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin::same(10))
        .corner_radius(CornerRadius::same(3))
}

/// Formats minutes of playtime like Steam ("12.3 hours", "42 minutes").
pub fn playtime(minutes: u32) -> String {
    match minutes {
        0 => "Never played".into(),
        m if m < 60 => format!("{m} minutes"),
        m => format!("{:.1} hours", f64::from(m) / 60.0),
    }
}

/// Formats bytes as "1.2 GB".
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

/// Formats a unix timestamp as a date (UTC), e.g. "Mar 4, 2024".
pub fn date(unix: u64) -> String {
    if unix == 0 {
        return "Never".into();
    }
    let days = (unix / 86_400) as i64;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{} {d}, {y}", MONTHS[(m - 1) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(playtime(0), "Never played");
        assert_eq!(playtime(30), "30 minutes");
        assert_eq!(playtime(90), "1.5 hours");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(date(1_700_000_000), "Nov 14, 2023");
        assert_eq!(date(0), "Never");
    }
}
