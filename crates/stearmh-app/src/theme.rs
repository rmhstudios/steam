//! Skins and the widgets they paint.
//!
//! STEArMh ships four skins, switchable at run time from Settings:
//!
//! * **Steam**: the current Steam client and store ("v7") design. Colours,
//!   sizes and weights come from Steam's public stylesheets.
//! * **RMH Studios**: the warm paper, white cards and burnt-orange accent of
//!   rmhstudios.com.
//! * **Frutiger Aero**: Windows 7-era glass: a sky backdrop with bubbles,
//!   translucent panels and glossy buttons.
//! * **Apple Style**: the light, airy look of apple.com: a translucent bar,
//!   white rounded tiles on pale grey, and blue pill buttons.
//!
//! Views never hard-code colours: they read the active [`Palette`] through
//! [`p`], and use the painters here for buttons, bars and backdrops.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::fonts::{RichWeight, Weight, font};
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, Response, RichText, Sense,
    Shape, Stroke, TextStyle, Ui, Vec2, epaint, pos2,
};

/// A complete look for the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Steam,
    Rmh,
    Aero,
    Apple,
}

impl Skin {
    pub const ALL: [Skin; 4] = [Skin::Steam, Skin::Rmh, Skin::Aero, Skin::Apple];

    /// The id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            Skin::Steam => "steam",
            Skin::Rmh => "rmh",
            Skin::Aero => "aero",
            Skin::Apple => "apple",
        }
    }

    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|s| s.id() == id)
            .unwrap_or(Skin::Steam)
    }

    pub fn label(self) -> &'static str {
        match self {
            Skin::Steam => "Steam",
            Skin::Rmh => "RMH Studios",
            Skin::Aero => "Frutiger Aero",
            Skin::Apple => "Apple Style",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Skin::Steam => "The current Steam client and store design.",
            Skin::Rmh => "Warm paper, white cards and burnt orange, after rmhstudios.com.",
            Skin::Aero => "Windows 7-era glass, sky and glossy buttons.",
            Skin::Apple => "Pale grey, white tiles and blue pills, after apple.com.",
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Skin::Steam => &STEAM,
            Skin::Rmh => &RMH,
            Skin::Aero => &AERO,
            Skin::Apple => &APPLE,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The active skin.
pub fn skin() -> Skin {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Skin::Rmh,
        2 => Skin::Aero,
        3 => Skin::Apple,
        _ => Skin::Steam,
    }
}

/// The active skin's palette.
pub fn p() -> &'static Palette {
    skin().palette()
}

/// What sits behind the panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// Panels paint their own solid fills.
    Flat,
    /// Warm paper with a dotted grid.
    Paper,
    /// A Frutiger Aero sky with light swooshes, a hill and bubbles.
    Sky,
}

/// How the main navigation tabs look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavStyle {
    /// Steam's large uppercase text tabs, with the active one in blue.
    Text,
    /// Rounded pills, the active one filled.
    Pills,
    /// Glossy glass tabs.
    Glass,
    /// apple.com's slim global navigation: small, quiet labels.
    Global,
}

/// How the menus under the navigation tabs open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flyout {
    /// A small menu under the tab.
    Menu,
    /// apple.com's full-width sheet with large links.
    Sheet,
}

/// The CSS timing functions the skins use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    /// Plain `ease-out`.
    Out,
    /// apple.com's `cubic-bezier(.4, 0, .6, 1)`.
    InOut,
}

impl Ease {
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Out => 1.0 - (1.0 - t).powi(3),
            Ease::InOut => t * t * (3.0 - 2.0 * t),
        }
    }
}

/// A skin's transitions: short, and all of the same few kinds.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    /// Hover fades, in seconds.
    pub hover: f32,
    /// Menus and dialogs opening, in seconds.
    pub menu: f32,
    /// How far menus slide while they open, in points.
    pub menu_slide: f32,
    /// Changing page, in seconds.
    pub page: f32,
    /// How far a new page slides while it appears, in points.
    pub page_slide: f32,
    pub ease: Ease,
}

impl Motion {
    const OFF: Motion = Motion {
        hover: 0.0,
        menu: 0.0,
        menu_slide: 0.0,
        page: 0.0,
        page_slide: 0.0,
        ease: Ease::Out,
    };
}

static ANIMATIONS: AtomicBool = AtomicBool::new(true);

/// Turns every transition on or off (Settings > Interface).
pub fn set_animations(on: bool) {
    ANIMATIONS.store(on, Ordering::Relaxed);
}

/// The active skin's transitions, or none when they are turned off.
pub fn motion() -> Motion {
    if ANIMATIONS.load(Ordering::Relaxed) {
        p().motion
    } else {
        Motion::OFF
    }
}

/// Colours and sizes of context menus and dropdowns.
#[derive(Clone, Copy, Debug)]
pub struct MenuStyle {
    pub bg: Color32,
    pub text: Color32,
    pub hover: Color32,
    pub hover_text: Color32,
    pub line: Color32,
    pub radius: u8,
    pub item_radius: u8,
    /// Height of one item.
    pub item_height: f32,
    /// Padding between the menu's edge and its items.
    pub margin: i8,
}

/// Colours of progress bars.
#[derive(Clone, Copy, Debug)]
pub struct ProgressStyle {
    pub track: Color32,
    pub fill: (Color32, Color32),
    pub border: Color32,
    pub radius: u8,
    pub gloss: bool,
    /// Text over the track and over the filled part.
    pub text: Color32,
    pub fill_text: Color32,
}

/// A horizontal bar (menu bar, navigation bar, status bar).
#[derive(Clone, Copy, Debug)]
pub struct BarStyle {
    pub top: Color32,
    pub bottom: Color32,
    /// A one-pixel highlight along the top edge.
    pub highlight: Color32,
    /// A one-pixel line along the edge that faces the content.
    pub edge: Color32,
    pub text: Color32,
}

impl BarStyle {
    const fn flat(fill: Color32, text: Color32) -> Self {
        Self {
            top: fill,
            bottom: fill,
            highlight: Color32::TRANSPARENT,
            edge: Color32::TRANSPARENT,
            text,
        }
    }
}

/// How a [`steam_button`] is painted.
#[derive(Clone, Copy, Debug)]
pub struct ButtonStyle {
    pub idle: (Color32, Color32),
    pub hover: (Color32, Color32),
    pub text: Color32,
    pub hover_text: Color32,
    pub horizontal: bool,
    /// Corner radius; 255 makes a pill.
    pub radius: u8,
    /// A glassy highlight over the top half.
    pub gloss: bool,
    pub border: Color32,
    pub shadow: bool,
}

impl ButtonStyle {
    const fn steam(
        idle: (Color32, Color32),
        hover: (Color32, Color32),
        text: Color32,
        hover_text: Color32,
        horizontal: bool,
    ) -> Self {
        Self {
            idle,
            hover,
            text,
            hover_text,
            horizontal,
            radius: 2,
            gloss: false,
            border: Color32::TRANSPARENT,
            shadow: false,
        }
    }
}

/// Every colour and shape a skin defines.
#[derive(Debug)]
pub struct Palette {
    pub dark: bool,
    pub backdrop: Backdrop,
    pub nav_style: NavStyle,
    pub flyout: Flyout,
    pub motion: Motion,
    pub menu: MenuStyle,
    pub progress: ProgressStyle,
    pub menu_bar: BarStyle,
    pub nav_bar: BarStyle,
    pub status_bar: BarStyle,

    // Surfaces.
    pub title_bar: Color32,
    pub store_bg: Color32,
    pub store_card: Color32,
    pub library_bg: Color32,
    pub sidebar_bg: Color32,
    pub sidebar_hover: Color32,
    pub sidebar_selected: Color32,
    pub panel: Color32,
    pub input_bg: Color32,
    pub login_card: Color32,
    pub friends_bg: Color32,
    pub hero_top: Color32,
    pub game_bar: Color32,
    pub placeholder: (Color32, Color32),
    pub toast: Color32,
    pub toast_error: Color32,
    pub purchase: (Color32, Color32),
    /// Outline of cards and floating panels.
    pub card_stroke: Color32,
    pub card_radius: u8,
    /// Floating panels get a soft drop shadow.
    pub shadow: bool,
    /// Side panels float as cards with this outer margin.
    pub side_inset: i8,

    // Text.
    pub text: Color32,
    pub text_bright: Color32,
    pub text_dim: Color32,
    /// Text drawn over game artwork.
    pub on_art: Color32,
    pub accent: Color32,

    // Store.
    pub discount_bg: Color32,
    pub discount_text: Color32,
    pub price_bg: Color32,
    pub price_text: Color32,
    pub original_price: Color32,
    pub nav_text: Color32,
    pub store_nav: [Color32; 3],
    pub store_nav_text: Color32,
    pub store_nav_hover: Color32,
    pub search_bg: Color32,
    pub search_hint: Color32,
    pub store_line: Color32,

    // Presence and status.
    pub online: Color32,
    pub in_game: Color32,
    pub offline: Color32,
    pub error: Color32,
    pub login_label_blue: Color32,
    pub login_label_grey: Color32,

    // Buttons.
    pub green: ButtonStyle,
    pub blue: ButtonStyle,
    pub sign_in: ButtonStyle,
    pub secondary: ButtonStyle,
    pub play: ButtonStyle,

    // egui widgets.
    pub widget_radius: u8,
    pub widget_inactive: Color32,
    pub widget_hovered: Color32,
    pub widget_active: Color32,
    pub widget_stroke: Color32,
    pub widget_hover_stroke: Color32,
    pub window_fill: Color32,
    pub window_stroke: Color32,
    pub window_radius: u8,
    pub faint_bg: Color32,
    pub selection: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// An unmultiplied colour with alpha (`Color32` stores premultiplied).
const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(pm(r, a), pm(g, a), pm(b, a), a)
}

const fn pm(c: u8, a: u8) -> u8 {
    ((c as u16 * a as u16 + 127) / 255) as u8
}

const WHITE: Color32 = Color32::WHITE;

// --- Steam -----------------------------------------------------------------

const STEAM_TEXT_BRIGHT: Color32 = rgb(0xff, 0xff, 0xff);
const STEAM_TITLE: Color32 = rgb(0x17, 0x1d, 0x25);
const STEAM_NAV_TEXT: Color32 = rgb(0xdc, 0xde, 0xdf);
const STEAM_ACCENT: Color32 = rgb(0x1a, 0x9f, 0xff);
const STEAM_CHALKY: Color32 = rgb(0x66, 0xc0, 0xf4);
const STEAM_PANEL: Color32 = rgb(0x2a, 0x2e, 0x36);

pub static STEAM: Palette = Palette {
    dark: true,
    backdrop: Backdrop::Flat,
    nav_style: NavStyle::Text,
    flyout: Flyout::Menu,
    // The client's stylesheet: menus fade over 200ms, tab colours change over
    // 150ms `ease-out` and pages swap over 160ms.
    motion: Motion {
        hover: 0.15,
        menu: 0.2,
        menu_slide: 0.0,
        page: 0.16,
        page_slide: 0.0,
        ease: Ease::Out,
    },
    // `.DesktopUI .contextMenu` and `.contextMenuItem`.
    menu: MenuStyle {
        bg: rgb(0x3d, 0x44, 0x50),
        text: rgb(0xdc, 0xde, 0xdf),
        hover: rgb(0xdc, 0xde, 0xdf),
        hover_text: rgb(0x3d, 0x44, 0x50),
        line: rgb(0x67, 0x70, 0x7b),
        radius: 0,
        item_radius: 0,
        item_height: 27.0,
        margin: 0,
    },
    // `--color-progress-bar-*`.
    progress: ProgressStyle {
        track: rgb(0x0e, 0x14, 0x1b),
        fill: (STEAM_ACCENT, STEAM_ACCENT),
        border: Color32::TRANSPARENT,
        radius: 2,
        gloss: false,
        text: WHITE,
        fill_text: WHITE,
    },
    menu_bar: BarStyle::flat(STEAM_TITLE, STEAM_NAV_TEXT),
    nav_bar: BarStyle::flat(STEAM_TITLE, STEAM_NAV_TEXT),
    status_bar: BarStyle {
        edge: rgb(0x23, 0x28, 0x31),
        ..BarStyle::flat(STEAM_TITLE, STEAM_NAV_TEXT)
    },

    title_bar: STEAM_TITLE,
    store_bg: rgb(0x1b, 0x28, 0x38),
    store_card: rgb(0x16, 0x20, 0x2d),
    library_bg: rgb(0x1a, 0x1d, 0x23),
    sidebar_bg: rgb(0x24, 0x28, 0x2f),
    sidebar_hover: rgb(0x3d, 0x43, 0x50),
    sidebar_selected: rgb(0x3e, 0x7f, 0xc4),
    panel: STEAM_PANEL,
    input_bg: rgb(0x32, 0x35, 0x3c),
    login_card: rgb(0x18, 0x1a, 0x21),
    friends_bg: rgb(0x1e, 0x20, 0x25),
    hero_top: rgb(0x2b, 0x3a, 0x4f),
    game_bar: rgb(0x20, 0x26, 0x2f),
    placeholder: (rgb(0x32, 0x3a, 0x46), rgb(0x1e, 0x23, 0x2b)),
    toast: rgb(0x23, 0x3c, 0x51),
    toast_error: rgb(0x5a, 0x22, 0x22),
    purchase: (rgb(0x57, 0x65, 0x74), rgb(0x2c, 0x3c, 0x4a)),
    card_stroke: Color32::TRANSPARENT,
    card_radius: 3,
    shadow: false,
    side_inset: 0,

    text: rgb(0xc7, 0xd5, 0xe0),
    text_bright: STEAM_TEXT_BRIGHT,
    text_dim: rgb(0x8f, 0x98, 0xa0),
    on_art: WHITE,
    accent: STEAM_ACCENT,

    // `body.v7 .discount_pct`: bold black on `--green`.
    discount_bg: rgb(0xa1, 0xcd, 0x44),
    discount_text: rgb(0x00, 0x00, 0x00),
    // `--price-dark-bg`.
    price_bg: Color32::from_rgba_premultiplied(0, 0, 0, 64),
    price_text: WHITE,
    original_price: rgb(0x8b, 0x92, 0x9a),
    // `#global_header .menuitem`.
    nav_text: STEAM_NAV_TEXT,
    // `#store_nav_area .store_nav`.
    store_nav: [
        rgb(0x3e, 0x67, 0x96),
        rgb(0x3a, 0x78, 0xb1),
        rgb(0x0f, 0x21, 0x6e),
    ],
    store_nav_text: rgb(0xe5, 0xe5, 0xe5),
    store_nav_hover: rgba(103, 193, 245, 60),
    search_bg: rgb(0x31, 0x62, 0x82),
    search_hint: rgb(0x0e, 0x1c, 0x25),
    // `--gpStoreDarkGrey`.
    store_line: rgb(0x2a, 0x47, 0x5e),

    online: rgb(0x57, 0xcb, 0xde),
    in_game: rgb(0x90, 0xba, 0x3c),
    offline: rgb(0x89, 0x89, 0x89),
    error: rgb(0xe2, 0x4b, 0x4b),
    login_label_blue: rgb(0x19, 0x99, 0xff),
    login_label_grey: rgb(0xaf, 0xaf, 0xaf),

    // `.btn_green_steamui`.
    green: ButtonStyle::steam(
        (rgb(0x75, 0xb0, 0x22), rgb(0x58, 0x8a, 0x1b)),
        (rgb(0x8e, 0xd6, 0x29), rgb(0x6a, 0xa6, 0x21)),
        rgb(0xd2, 0xef, 0xa9),
        STEAM_TEXT_BRIGHT,
        false,
    ),
    // `.btn_blue_steamui`.
    blue: ButtonStyle::steam(
        (STEAM_ACCENT, rgb(0x1a, 0x6f, 0xe0)),
        (rgb(0x47, 0xbf, 0xff), rgb(0x1a, 0x44, 0xc2)),
        STEAM_TEXT_BRIGHT,
        STEAM_TEXT_BRIGHT,
        true,
    ),
    // The login form's `#06bfff` to `#2d73ff` button.
    sign_in: ButtonStyle::steam(
        (rgb(0x06, 0xbf, 0xff), rgb(0x2d, 0x73, 0xff)),
        (rgb(0x38, 0xcd, 0xff), rgb(0x56, 0x8f, 0xff)),
        STEAM_TEXT_BRIGHT,
        STEAM_TEXT_BRIGHT,
        true,
    ),
    // `.btnv6_blue_hoverfade`.
    secondary: ButtonStyle::steam(
        (rgb(0x21, 0x3a, 0x4f), rgb(0x21, 0x3a, 0x4f)),
        (STEAM_CHALKY, rgb(0x41, 0x7a, 0x9b)),
        STEAM_CHALKY,
        STEAM_TEXT_BRIGHT,
        false,
    ),
    play: ButtonStyle::steam(
        // The client's `#70d61d` to `#01a75b`.
        (rgb(0x6c, 0xcb, 0x23), rgb(0x01, 0xa7, 0x5b)),
        (rgb(0x70, 0xd6, 0x1d), rgb(0x1f, 0xb8, 0x52)),
        STEAM_TEXT_BRIGHT,
        STEAM_TEXT_BRIGHT,
        true,
    ),

    widget_radius: 2,
    widget_inactive: rgb(0x3d, 0x44, 0x50),
    widget_hovered: rgb(0x4f, 0x5a, 0x6b),
    widget_active: rgb(0x10, 0x6e, 0xbe),
    widget_stroke: rgb(0x33, 0x38, 0x42),
    widget_hover_stroke: Color32::TRANSPARENT,
    window_fill: STEAM_PANEL,
    window_stroke: rgb(0x3a, 0x3f, 0x4a),
    window_radius: 4,
    faint_bg: rgb(0x22, 0x26, 0x2e),
    selection: rgb(0x10, 0x6e, 0xbe),
};

// --- RMH Studios -------------------------------------------------------------
// From rmhstudios.com: `--background: #efeeea`, `--foreground: #0f1012`,
// `--site-accent: #b33507`, `--site-border: #d9d6cf`, white surfaces with
// 20-28px corners and a soft two-layer shadow, pill buttons.

const RMH_INK: Color32 = rgb(0x0f, 0x10, 0x12);
const RMH_MUTED: Color32 = rgb(0x5b, 0x5e, 0x64);
const RMH_PAPER: Color32 = rgb(0xef, 0xee, 0xea);
const RMH_BORDER: Color32 = rgb(0xd9, 0xd6, 0xcf);
const RMH_ACCENT: Color32 = rgb(0xb3, 0x35, 0x07);
const RMH_ACCENT_HOVER: Color32 = rgb(0xc9, 0x40, 0x0c);
const RMH_ACTIVE: Color32 = rgb(0xe6, 0xe4, 0xdf);
const RMH_HOVER: Color32 = rgb(0xf4, 0xf3, 0xef);

const RMH_PILL: ButtonStyle = ButtonStyle {
    idle: (RMH_ACCENT, RMH_ACCENT),
    hover: (RMH_ACCENT_HOVER, RMH_ACCENT_HOVER),
    text: WHITE,
    hover_text: WHITE,
    horizontal: false,
    radius: 255,
    gloss: false,
    border: Color32::TRANSPARENT,
    shadow: true,
};

pub static RMH: Palette = Palette {
    dark: false,
    backdrop: Backdrop::Paper,
    nav_style: NavStyle::Pills,
    flyout: Flyout::Menu,
    motion: Motion {
        hover: 0.15,
        menu: 0.18,
        menu_slide: 8.0,
        page: 0.22,
        page_slide: 10.0,
        ease: Ease::Out,
    },
    menu: MenuStyle {
        bg: WHITE,
        text: RMH_INK,
        hover: RMH_ACTIVE,
        hover_text: RMH_INK,
        line: RMH_BORDER,
        radius: 16,
        item_radius: 10,
        item_height: 32.0,
        margin: 6,
    },
    progress: ProgressStyle {
        track: RMH_ACTIVE,
        fill: (RMH_ACCENT, RMH_ACCENT),
        border: Color32::TRANSPARENT,
        radius: 255,
        gloss: false,
        text: RMH_INK,
        fill_text: WHITE,
    },
    menu_bar: BarStyle::flat(Color32::TRANSPARENT, RMH_INK),
    nav_bar: BarStyle::flat(Color32::TRANSPARENT, RMH_INK),
    status_bar: BarStyle {
        edge: RMH_BORDER,
        ..BarStyle::flat(rgba(255, 255, 255, 235), RMH_INK)
    },

    title_bar: RMH_PAPER,
    store_bg: Color32::TRANSPARENT,
    store_card: WHITE,
    library_bg: Color32::TRANSPARENT,
    sidebar_bg: WHITE,
    sidebar_hover: RMH_HOVER,
    sidebar_selected: RMH_ACTIVE,
    panel: WHITE,
    input_bg: WHITE,
    login_card: WHITE,
    friends_bg: WHITE,
    hero_top: RMH_BORDER,
    game_bar: WHITE,
    placeholder: (RMH_HOVER, RMH_ACTIVE),
    toast: WHITE,
    toast_error: rgb(0xfd, 0xec, 0xe8),
    purchase: (WHITE, RMH_HOVER),
    card_stroke: RMH_BORDER,
    card_radius: 20,
    shadow: true,
    side_inset: 10,

    text: RMH_INK,
    text_bright: RMH_INK,
    text_dim: RMH_MUTED,
    on_art: WHITE,
    accent: RMH_ACCENT,

    discount_bg: RMH_ACCENT,
    discount_text: WHITE,
    price_bg: RMH_HOVER,
    price_text: RMH_INK,
    original_price: rgb(0x7d, 0x80, 0x88),
    nav_text: RMH_INK,
    store_nav: [WHITE, WHITE, WHITE],
    store_nav_text: RMH_INK,
    store_nav_hover: RMH_HOVER,
    search_bg: RMH_HOVER,
    search_hint: RMH_MUTED,
    store_line: RMH_BORDER,

    online: rgb(0x2f, 0x7d, 0x32),
    in_game: rgb(0x3c, 0x7a, 0x3a),
    offline: rgb(0x9a, 0x9d, 0xa3),
    error: rgb(0xc6, 0x28, 0x28),
    login_label_blue: RMH_ACCENT,
    login_label_grey: RMH_MUTED,

    green: RMH_PILL,
    blue: RMH_PILL,
    sign_in: ButtonStyle {
        idle: (RMH_INK, RMH_INK),
        hover: (rgb(0x2a, 0x2c, 0x30), rgb(0x2a, 0x2c, 0x30)),
        ..RMH_PILL
    },
    secondary: ButtonStyle {
        idle: (WHITE, WHITE),
        hover: (RMH_HOVER, RMH_HOVER),
        text: RMH_INK,
        hover_text: RMH_INK,
        border: rgb(0x7d, 0x80, 0x88),
        ..RMH_PILL
    },
    play: RMH_PILL,

    widget_radius: 255,
    widget_inactive: WHITE,
    widget_hovered: RMH_HOVER,
    widget_active: RMH_ACTIVE,
    widget_stroke: RMH_BORDER,
    widget_hover_stroke: rgb(0x7d, 0x80, 0x88),
    window_fill: WHITE,
    window_stroke: RMH_BORDER,
    window_radius: 20,
    faint_bg: RMH_HOVER,
    selection: rgb(0xf3, 0xd9, 0xcc),
};

// --- Frutiger Aero -----------------------------------------------------------
// Windows 7 glass: sky-blue backdrop, translucent white panels, glossy
// buttons, Explorer's light-blue selection, navy instruction text.

const AERO_TEXT: Color32 = rgb(0x1b, 0x2b, 0x40);
const AERO_NAVY: Color32 = rgb(0x0b, 0x2e, 0x59);
const AERO_DIM: Color32 = rgb(0x4f, 0x63, 0x7c);
const AERO_LINK: Color32 = rgb(0x00, 0x66, 0xcc);
const AERO_GLASS: Color32 = rgba(255, 255, 255, 200);
const AERO_SELECT: Color32 = rgb(0xcc, 0xe8, 0xff);
const AERO_HOVER: Color32 = rgb(0xe5, 0xf3, 0xfb);

const AERO_GREEN: ButtonStyle = ButtonStyle {
    idle: (rgb(0x86, 0xd6, 0x4e), rgb(0x3b, 0x9a, 0x1c)),
    hover: (rgb(0x9f, 0xea, 0x6a), rgb(0x4c, 0xb4, 0x28)),
    text: WHITE,
    hover_text: WHITE,
    horizontal: false,
    radius: 5,
    gloss: true,
    border: rgb(0x2c, 0x74, 0x14),
    shadow: true,
};

const AERO_BLUE: ButtonStyle = ButtonStyle {
    idle: (rgb(0x62, 0xb8, 0xf5), rgb(0x1c, 0x6e, 0xc6)),
    hover: (rgb(0x83, 0xca, 0xfb), rgb(0x2a, 0x84, 0xdc)),
    border: rgb(0x16, 0x56, 0x9e),
    ..AERO_GREEN
};

pub static AERO: Palette = Palette {
    dark: false,
    backdrop: Backdrop::Sky,
    nav_style: NavStyle::Glass,
    flyout: Flyout::Menu,
    // Windows 7 menus fade in and pop up a little.
    motion: Motion {
        hover: 0.25,
        menu: 0.2,
        menu_slide: 4.0,
        page: 0.25,
        page_slide: 0.0,
        ease: Ease::Out,
    },
    menu: MenuStyle {
        bg: rgba(0xf5, 0xf9, 0xfd, 245),
        text: AERO_TEXT,
        hover: AERO_SELECT,
        hover_text: AERO_NAVY,
        line: rgb(0xd7, 0xe2, 0xee),
        radius: 5,
        item_radius: 3,
        item_height: 26.0,
        margin: 3,
    },
    // The Windows 7 progress bar.
    progress: ProgressStyle {
        track: rgb(0xe0, 0xe8, 0xf0),
        fill: (rgb(0x8f, 0xe3, 0x6b), rgb(0x1f, 0xa8, 0x2c)),
        border: rgb(0x9b, 0xac, 0xc0),
        radius: 3,
        gloss: true,
        text: AERO_NAVY,
        fill_text: rgb(0x0a, 0x33, 0x10),
    },
    menu_bar: BarStyle {
        top: rgba(255, 255, 255, 215),
        bottom: rgba(226, 239, 252, 205),
        highlight: rgba(255, 255, 255, 255),
        edge: Color32::TRANSPARENT,
        text: AERO_TEXT,
    },
    nav_bar: BarStyle {
        top: rgba(226, 239, 252, 205),
        bottom: rgba(198, 222, 247, 200),
        highlight: Color32::TRANSPARENT,
        edge: rgba(120, 160, 205, 200),
        text: AERO_TEXT,
    },
    // The Windows 7 taskbar: dark smoked glass.
    status_bar: BarStyle {
        top: rgba(54, 86, 122, 225),
        bottom: rgba(16, 36, 60, 235),
        highlight: rgba(255, 255, 255, 110),
        edge: rgba(8, 20, 36, 255),
        text: WHITE,
    },

    title_bar: rgb(0xd6, 0xe8, 0xfa),
    store_bg: Color32::TRANSPARENT,
    store_card: AERO_GLASS,
    library_bg: Color32::TRANSPARENT,
    sidebar_bg: rgba(255, 255, 255, 175),
    sidebar_hover: AERO_HOVER,
    sidebar_selected: AERO_SELECT,
    panel: rgba(255, 255, 255, 215),
    input_bg: WHITE,
    login_card: rgba(255, 255, 255, 215),
    friends_bg: rgba(255, 255, 255, 205),
    hero_top: rgb(0x6a, 0xa9, 0xe0),
    game_bar: rgba(255, 255, 255, 200),
    placeholder: (rgb(0xc4, 0xe3, 0xf8), rgb(0x7f, 0xb5, 0xe3)),
    toast: rgb(0xf2, 0xf9, 0xfe),
    toast_error: rgb(0xfd, 0xe9, 0xe7),
    purchase: (rgba(255, 255, 255, 230), rgba(214, 234, 252, 230)),
    card_stroke: rgba(255, 255, 255, 230),
    card_radius: 6,
    shadow: true,
    side_inset: 8,

    text: AERO_TEXT,
    text_bright: AERO_NAVY,
    text_dim: AERO_DIM,
    on_art: WHITE,
    accent: AERO_LINK,

    discount_bg: rgb(0x4c, 0xb0, 0x26),
    discount_text: WHITE,
    price_bg: rgba(255, 255, 255, 190),
    price_text: AERO_NAVY,
    original_price: rgb(0x7b, 0x8a, 0x9c),
    nav_text: AERO_TEXT,
    store_nav: [
        rgb(0x5a, 0xa8, 0xea),
        rgb(0x2f, 0x82, 0xd4),
        rgb(0x1c, 0x5f, 0xae),
    ],
    store_nav_text: WHITE,
    store_nav_hover: rgba(255, 255, 255, 60),
    search_bg: WHITE,
    search_hint: AERO_DIM,
    store_line: rgb(0xb7, 0xcd, 0xe6),

    online: rgb(0x1c, 0x8f, 0xd0),
    in_game: rgb(0x3f, 0x9b, 0x1f),
    offline: rgb(0x8a, 0x96, 0xa3),
    error: rgb(0xd0, 0x31, 0x2d),
    login_label_blue: AERO_LINK,
    login_label_grey: AERO_DIM,

    green: AERO_GREEN,
    blue: AERO_BLUE,
    sign_in: AERO_BLUE,
    // A Windows 7 push button.
    secondary: ButtonStyle {
        idle: (rgb(0xf6, 0xf6, 0xf6), rgb(0xdc, 0xdc, 0xdc)),
        hover: (rgb(0xea, 0xf6, 0xfd), rgb(0xbe, 0xe6, 0xfd)),
        text: AERO_TEXT,
        hover_text: AERO_TEXT,
        border: rgb(0x70, 0x70, 0x70),
        radius: 3,
        shadow: false,
        ..AERO_GREEN
    },
    play: AERO_GREEN,

    widget_radius: 3,
    widget_inactive: rgb(0xf0, 0xf4, 0xf9),
    widget_hovered: AERO_HOVER,
    widget_active: AERO_SELECT,
    widget_stroke: rgb(0xa5, 0xb6, 0xcb),
    widget_hover_stroke: rgb(0x3c, 0x7f, 0xb1),
    window_fill: rgb(0xf3, 0xf8, 0xfd),
    window_stroke: rgb(0x7f, 0x9d, 0xb9),
    window_radius: 7,
    faint_bg: rgb(0xee, 0xf4, 0xfa),
    selection: AERO_SELECT,
};

// --- Apple style ---------------------------------------------------------------
// From apple.com's public stylesheets: page `#f5f5f7`, tiles `#ffffff`, text
// `#1d1d1f`, secondary `#6e6e73`, links `#0066cc`, blue pills `#0071e3`, a
// 44px `rgba(250, 250, 252, .8)` global navigation bar with 12px labels.

const APPLE_INK: Color32 = rgb(0x1d, 0x1d, 0x1f);
const APPLE_DIM: Color32 = rgb(0x6e, 0x6e, 0x73);
const APPLE_PAGE: Color32 = rgb(0xf5, 0xf5, 0xf7);
const APPLE_FILL: Color32 = rgb(0xe8, 0xe8, 0xed);
const APPLE_LINE: Color32 = rgb(0xd2, 0xd2, 0xd7);
const APPLE_BLUE: Color32 = rgb(0x00, 0x71, 0xe3);
const APPLE_BLUE_HOVER: Color32 = rgb(0x00, 0x77, 0xed);
const APPLE_LINK: Color32 = rgb(0x00, 0x66, 0xcc);
const APPLE_BAR: Color32 = rgb(0xfa, 0xfa, 0xfc);

const APPLE_PILL: ButtonStyle = ButtonStyle {
    idle: (APPLE_BLUE, APPLE_BLUE),
    hover: (APPLE_BLUE_HOVER, APPLE_BLUE_HOVER),
    text: WHITE,
    hover_text: WHITE,
    horizontal: false,
    radius: 255,
    gloss: false,
    border: Color32::TRANSPARENT,
    shadow: false,
};

pub static APPLE: Palette = Palette {
    dark: false,
    backdrop: Backdrop::Flat,
    nav_style: NavStyle::Global,
    flyout: Flyout::Sheet,
    motion: Motion {
        hover: 0.2,
        menu: 0.24,
        menu_slide: 6.0,
        page: 0.32,
        page_slide: 14.0,
        ease: Ease::InOut,
    },
    menu: MenuStyle {
        bg: rgb(0xfa, 0xfa, 0xfc),
        text: APPLE_INK,
        hover: APPLE_BLUE,
        hover_text: WHITE,
        line: APPLE_LINE,
        radius: 12,
        item_radius: 6,
        item_height: 28.0,
        margin: 6,
    },
    progress: ProgressStyle {
        track: APPLE_FILL,
        fill: (APPLE_BLUE, APPLE_BLUE),
        border: Color32::TRANSPARENT,
        radius: 255,
        gloss: false,
        text: APPLE_INK,
        fill_text: WHITE,
    },
    menu_bar: BarStyle::flat(APPLE_BAR, APPLE_INK),
    nav_bar: BarStyle {
        edge: rgba(0, 0, 0, 20),
        ..BarStyle::flat(APPLE_BAR, APPLE_INK)
    },
    status_bar: BarStyle {
        edge: rgba(0, 0, 0, 20),
        ..BarStyle::flat(APPLE_BAR, APPLE_INK)
    },

    title_bar: APPLE_PAGE,
    store_bg: APPLE_PAGE,
    store_card: WHITE,
    library_bg: APPLE_PAGE,
    sidebar_bg: WHITE,
    sidebar_hover: APPLE_PAGE,
    sidebar_selected: APPLE_FILL,
    panel: WHITE,
    input_bg: WHITE,
    login_card: WHITE,
    friends_bg: WHITE,
    hero_top: rgb(0xd2, 0xd2, 0xd7),
    game_bar: WHITE,
    placeholder: (WHITE, APPLE_FILL),
    toast: WHITE,
    toast_error: rgb(0xff, 0xf2, 0xf4),
    purchase: (WHITE, WHITE),
    card_stroke: Color32::TRANSPARENT,
    card_radius: 18,
    shadow: false,
    side_inset: 12,

    text: APPLE_INK,
    text_bright: APPLE_INK,
    text_dim: APPLE_DIM,
    on_art: WHITE,
    accent: APPLE_LINK,

    // apple.com's orange "New" badge colour marks sales.
    discount_bg: rgb(0xb6, 0x44, 0x00),
    discount_text: WHITE,
    price_bg: APPLE_PAGE,
    price_text: APPLE_INK,
    original_price: rgb(0x86, 0x86, 0x8b),
    nav_text: rgb(0x33, 0x33, 0x36),
    store_nav: [WHITE, WHITE, WHITE],
    store_nav_text: APPLE_INK,
    store_nav_hover: APPLE_FILL,
    search_bg: APPLE_FILL,
    search_hint: APPLE_DIM,
    store_line: APPLE_LINE,

    online: APPLE_LINK,
    in_game: rgb(0x00, 0x80, 0x09),
    offline: rgb(0x86, 0x86, 0x8b),
    error: rgb(0xe3, 0x00, 0x00),
    login_label_blue: APPLE_LINK,
    login_label_grey: APPLE_DIM,

    green: APPLE_PILL,
    blue: APPLE_PILL,
    sign_in: APPLE_PILL,
    secondary: ButtonStyle {
        idle: (APPLE_FILL, APPLE_FILL),
        hover: (rgb(0xde, 0xde, 0xe4), rgb(0xde, 0xde, 0xe4)),
        text: APPLE_INK,
        hover_text: APPLE_INK,
        ..APPLE_PILL
    },
    play: APPLE_PILL,

    widget_radius: 8,
    widget_inactive: APPLE_FILL,
    widget_hovered: rgb(0xde, 0xde, 0xe4),
    widget_active: APPLE_LINE,
    widget_stroke: APPLE_LINE,
    widget_hover_stroke: rgb(0x86, 0x86, 0x8b),
    window_fill: WHITE,
    window_stroke: rgba(0, 0, 0, 26),
    window_radius: 18,
    faint_bg: APPLE_PAGE,
    selection: rgb(0xb3, 0xd7, 0xff),
};

/// Makes `skin` the active skin, without restyling anything yet.
pub fn select(skin: Skin) {
    CURRENT.store(
        match skin {
            Skin::Steam => 0,
            Skin::Rmh => 1,
            Skin::Aero => 2,
            Skin::Apple => 3,
        },
        Ordering::Relaxed,
    );
}

/// Switches the active skin and restyles egui. Fonts follow the skin.
pub fn set_skin(ctx: &egui::Context, skin: Skin, scale: f32) {
    select(skin);
    crate::fonts::apply(ctx, skin);
    apply(ctx, scale);
}

/// Applies the active skin to every egui style.
pub fn apply(ctx: &egui::Context, scale: f32) {
    let pal = p();
    ctx.set_theme(if pal.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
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
        style.animation_time = motion().menu.min(0.2);

        style.visuals = if pal.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let v = &mut style.visuals;
        v.override_text_color = Some(pal.text);
        v.panel_fill = if pal.library_bg.a() == 0 {
            pal.title_bar
        } else {
            pal.library_bg
        };
        v.window_fill = pal.window_fill;
        v.window_stroke = Stroke::new(1.0, pal.window_stroke);
        v.window_corner_radius = CornerRadius::same(pal.window_radius);
        v.menu_corner_radius = CornerRadius::same(pal.window_radius.min(10));
        if !pal.dark {
            v.window_shadow = epaint::Shadow {
                offset: [0, 12],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(46),
            };
            v.popup_shadow = epaint::Shadow {
                offset: [0, 6],
                blur: 16,
                spread: 0,
                color: Color32::from_black_alpha(36),
            };
        }
        v.extreme_bg_color = pal.input_bg;
        v.text_edit_bg_color = Some(pal.input_bg);
        v.faint_bg_color = pal.faint_bg;
        v.hyperlink_color = pal.accent;
        v.selection.bg_fill = pal.selection;
        v.selection.stroke = Stroke::new(1.0, pal.text_bright);

        let radius = CornerRadius::same(pal.widget_radius);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = pal.window_fill;
        w.noninteractive.weak_bg_fill = pal.window_fill;
        w.noninteractive.bg_stroke = Stroke::new(1.0, pal.widget_stroke);
        w.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
        for (state, fill, stroke) in [
            (&mut w.inactive, pal.widget_inactive, pal.widget_stroke),
            (&mut w.hovered, pal.widget_hovered, pal.widget_hover_stroke),
            (&mut w.active, pal.widget_active, pal.widget_hover_stroke),
            (&mut w.open, pal.widget_inactive, pal.widget_stroke),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.corner_radius = radius;
            state.bg_stroke = if pal.dark || pal.nav_style == NavStyle::Global {
                Stroke::new(if stroke.a() == 0 { 0.0 } else { 1.0 }, stroke)
            } else {
                Stroke::new(1.0, stroke)
            };
        }
        w.inactive.fg_stroke = Stroke::new(1.0, pal.text);
        w.open.fg_stroke = Stroke::new(1.0, pal.text);
        w.hovered.fg_stroke = Stroke::new(1.0, pal.text_bright);
        w.active.fg_stroke = Stroke::new(1.0, if pal.dark { WHITE } else { pal.text_bright });
        if pal.dark || pal.nav_style == NavStyle::Global {
            // Steam's and Apple's widgets have no outlines.
            w.inactive.bg_stroke = Stroke::NONE;
            w.hovered.bg_stroke = Stroke::NONE;
            w.active.bg_stroke = Stroke::NONE;
            w.open.bg_stroke = Stroke::NONE;
        }
    });
}

/// Fills `rect` with a linear gradient: `a` at the left (or top) edge and `b`
/// at the right (or bottom) edge. Steam's buttons and nav bars use these.
pub fn gradient(painter: &egui::Painter, rect: Rect, a: Color32, b: Color32, horizontal: bool) {
    painter.add(gradient_shape(rect, a, b, horizontal));
}

fn gradient_shape(rect: Rect, a: Color32, b: Color32, horizontal: bool) -> Shape {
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
    Shape::mesh(mesh)
}

/// A gradient-filled, anti-aliased rounded rectangle.
fn rounded_gradient_shape(
    ppp: f32,
    rect: Rect,
    radius: CornerRadius,
    a: Color32,
    b: Color32,
    horizontal: bool,
) -> Shape {
    if radius == CornerRadius::ZERO {
        return gradient_shape(rect, a, b, horizontal);
    }
    // Tessellate a white rounded rectangle (which gives anti-aliased edges as
    // alpha), then recolour each vertex along the gradient.
    let mut tess = epaint::Tessellator::new(ppp, Default::default(), [1, 1], Vec::new());
    let mut mesh = egui::Mesh::default();
    tess.tessellate_rect(
        &epaint::RectShape::filled(rect, radius, Color32::WHITE),
        &mut mesh,
    );
    for v in &mut mesh.vertices {
        let t = if horizontal {
            (v.pos.x - rect.left()) / rect.width().max(1.0)
        } else {
            (v.pos.y - rect.top()) / rect.height().max(1.0)
        };
        let coverage = f32::from(v.color.a()) / 255.0;
        v.color = a
            .lerp_to_gamma(b, t.clamp(0.0, 1.0))
            .gamma_multiply(coverage);
    }
    Shape::mesh(mesh)
}

/// Space around embedded pages: skins with a picture behind them frame the
/// page, the others let it reach the edges.
pub fn page_inset() -> f32 {
    match p().backdrop {
        Backdrop::Flat => 0.0,
        _ => f32::from(p().side_inset),
    }
}

/// A label in the skin's lettering: capitals, except in the Apple skin, which
/// like apple.com never shouts.
pub fn caps(text: &str) -> String {
    if skin() != Skin::Apple {
        return text.to_uppercase();
    }
    if text.chars().any(char::is_lowercase) {
        return text.to_owned();
    }
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_string() + &chars.as_str().to_lowercase())
        .unwrap_or_default()
}

/// Fills a rounded rectangle with a top-to-bottom gradient.
pub fn rounded_gradient(painter: &egui::Painter, rect: Rect, radius: u8, a: Color32, b: Color32) {
    painter.add(rounded_gradient_shape(
        painter.pixels_per_point(),
        rect,
        CornerRadius::same(radius),
        a,
        b,
        false,
    ));
}

/// A soft drop shadow under a floating surface.
pub fn shadow_shape(rect: Rect, radius: impl Into<CornerRadius>, strength: f32) -> Shape {
    let alpha = (36.0 * strength) as u8;
    Shape::Rect(
        epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(alpha),
        }
        .as_shape(rect, radius),
    )
}

/// The glassy highlight over the top half of a glossy surface.
fn gloss_shape(ppp: f32, rect: Rect, radius: u8) -> Shape {
    let top = Rect::from_min_max(
        rect.min + Vec2::splat(1.0),
        pos2(rect.max.x - 1.0, rect.center().y),
    );
    let r = radius.saturating_sub(1);
    rounded_gradient_shape(
        ppp,
        top,
        CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        },
        rgba(255, 255, 255, 150),
        rgba(255, 255, 255, 40),
        false,
    )
}

/// Paints a button's background (shadow, fill, gloss and border).
pub fn paint_button_body(
    painter: &egui::Painter,
    rect: Rect,
    style: &ButtonStyle,
    hovered: bool,
    raised: bool,
) {
    let (a, b) = if hovered { style.hover } else { style.idle };
    let ppp = painter.pixels_per_point();
    let radius = CornerRadius::same(style.radius);
    if style.shadow {
        painter.add(shadow_shape(rect, radius, if raised { 1.3 } else { 1.0 }));
    }
    painter.add(rounded_gradient_shape(
        ppp,
        rect,
        radius,
        a,
        b,
        style.horizontal,
    ));
    if style.gloss {
        painter.add(gloss_shape(
            ppp,
            rect,
            style.radius.min((rect.height() / 2.0) as u8),
        ));
    }
    if style.border.a() > 0 {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, style.border),
            egui::StrokeKind::Inside,
        );
    }
}

/// How far (0 to 1) a hover effect on `id` has faded in.
pub fn hover_amount(ui: &Ui, id: egui::Id, hovered: bool) -> f32 {
    ui.ctx()
        .animate_bool_with_time(id.with("hover"), hovered, motion().hover)
}

/// Restyles a menu's egui style with the skin's menu colours. Submenus
/// inherit it.
pub fn menu_style(style: &mut egui::Style) {
    let m = p().menu;
    egui::containers::menu::menu_style(style);
    style.spacing.button_padding = Vec2::new(10.0, 4.0);
    style.spacing.interact_size = Vec2::new(40.0, m.item_height);
    style.spacing.item_spacing = Vec2::ZERO;
    style.spacing.menu_margin = Margin::same(m.margin);
    let v = &mut style.visuals;
    v.override_text_color = None;
    v.window_fill = m.bg;
    v.menu_corner_radius = CornerRadius::same(m.radius);
    if p().dark {
        // The client's `0 10px 32px rgba(0, 0, 0, .67)`.
        v.window_stroke = Stroke::NONE;
        v.popup_shadow = epaint::Shadow {
            offset: [0, 10],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(171),
        };
    }
    let radius = CornerRadius::same(m.item_radius);
    let w = &mut v.widgets;
    w.noninteractive.fg_stroke.color = m.text;
    w.noninteractive.bg_stroke = Stroke::new(1.0, m.line);
    w.inactive.fg_stroke.color = m.text;
    w.inactive.corner_radius = radius;
    for state in [&mut w.hovered, &mut w.active, &mut w.open] {
        state.weak_bg_fill = m.hover;
        state.bg_fill = m.hover;
        state.fg_stroke.color = m.hover_text;
        state.bg_stroke = Stroke::NONE;
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
}

/// Opens a right-click menu on `resp`, styled for the skin.
pub fn context_menu(resp: &Response, add: impl FnOnce(&mut Ui)) {
    egui::Popup::context_menu(resp)
        .style(menu_style as fn(&mut egui::Style))
        .show(|ui| {
            ui.set_min_width(180.0);
            add(ui);
        });
}

/// A progress bar with `text` centred across the whole bar. The text changes
/// colour where the filled part passes under it, so it stays readable.
/// `None` means the amount is not known yet.
pub fn progress_bar(ui: &mut Ui, fraction: Option<f32>, text: &str, size: Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let s = p().progress;
    let radius = CornerRadius::same(s.radius.min((rect.height() / 2.0) as u8));
    let ppp = ui.ctx().pixels_per_point();
    let painter = ui.painter_at(rect.expand(1.0));
    painter.rect_filled(rect, radius, s.track);
    let filled = match fraction {
        Some(f) => {
            let t = ui.ctx().animate_value_with_time(
                resp.id.with("fill"),
                f.clamp(0.0, 1.0),
                motion().menu,
            );
            Rect::from_min_max(
                rect.min,
                pos2(rect.left() + rect.width() * t, rect.bottom()),
            )
        }
        None if motion().menu > 0.0 => {
            // A band that sweeps along while the size is being worked out.
            ui.ctx().request_repaint();
            let t = (ui.input(|i| i.time) * 0.7).fract() as f32;
            let x = rect.left() + rect.width() * (t * 1.3 - 0.3);
            Rect::from_min_max(
                pos2(x, rect.top()),
                pos2(x + rect.width() * 0.3, rect.bottom()),
            )
            .intersect(rect)
        }
        None => Rect::from_min_max(rect.min, rect.left_bottom()),
    };
    // The fill keeps the bar's own rounded shape and is cut off at its end.
    let fill_painter = painter.with_clip_rect(filled);
    fill_painter.add(rounded_gradient_shape(
        ppp, rect, radius, s.fill.0, s.fill.1, false,
    ));
    if s.gloss {
        fill_painter.add(gloss_shape(ppp, rect, s.radius));
    }
    if s.border.a() > 0 {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, s.border),
            egui::StrokeKind::Inside,
        );
    }
    if !text.is_empty() {
        let font_id = font((rect.height() * 0.55).clamp(10.0, 14.0), Weight::Medium);
        for (clip, color) in [(rect, s.text), (filled, s.fill_text)] {
            painter.with_clip_rect(clip).text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                font_id.clone(),
                color,
            );
        }
    }
    resp
}

/// A skinned button with a gradient fill.
pub fn steam_button(ui: &mut Ui, text: &str, style: ButtonStyle, size: Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = resp.hovered() || resp.has_focus();
        let t = hover_amount(ui, resp.id, hot);
        let (a, b) = (
            style.idle.0.lerp_to_gamma(style.hover.0, t),
            style.idle.1.lerp_to_gamma(style.hover.1, t),
        );
        let (a, b) = if resp.is_pointer_button_down_on() {
            (a.gamma_multiply(0.85), b.gamma_multiply(0.85))
        } else {
            (a, b)
        };
        let painter = ui.painter();
        paint_button_body(
            painter,
            rect,
            &ButtonStyle {
                idle: (a, b),
                ..style
            },
            false,
            hot,
        );
        let size_px = (size.y * 0.4).clamp(13.0, 22.0);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            font(size_px, Weight::Medium),
            style.text.lerp_to_gamma(style.hover_text, t),
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A flat button with custom colours, shaped like the skin's buttons.
pub fn filled_button(
    ui: &mut Ui,
    text: &str,
    fill: Color32,
    hover: Color32,
    size: Vec2,
) -> Response {
    let base = p().secondary;
    let style = ButtonStyle {
        idle: (fill, fill),
        hover: (hover, hover),
        text: p().text_bright,
        hover_text: p().text_bright,
        horizontal: false,
        gloss: false,
        shadow: false,
        ..base
    };
    steam_button(ui, text, style, size)
}

/// The blue "INSTALL" / "Sign in" button.
pub fn blue_button(ui: &mut Ui, text: &str, size: Vec2) -> Response {
    steam_button(ui, text, p().blue, size)
}

/// A store home section title (`.home_section_title`: weight 600, white).
pub fn section_header(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(
        RichText::new(text)
            .size(20.0)
            .color(p().text_bright)
            .medium(),
    );
    ui.add_space(6.0);
}

/// An app-page block title such as "ABOUT THIS GAME": uppercase, spaced,
/// with the fading underline from the store's game pages.
pub fn subsection_header(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(
        RichText::new(text.to_uppercase())
            .size(14.0)
            .color(p().text_bright)
            .extra_letter_spacing(2.0),
    );
    let rect = ui.available_rect_before_wrap();
    let line = Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), 1.0));
    let start = if p().dark {
        rgb(0x3b, 0x6e, 0x8c)
    } else {
        p().accent
    };
    gradient(ui.painter(), line, start, Color32::TRANSPARENT, true);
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
    let pal = p();
    let height = if big { 42.0 } else { 32.0 };
    let pad = if big { 10.0 } else { 6.0 };
    let painter = ui.painter().clone();
    let pct = (discount_percent > 0).then(|| {
        painter.layout_no_wrap(
            format!("-{discount_percent}%"),
            font(if big { 24.0 } else { 14.0 }, Weight::Bold),
            pal.discount_text,
        )
    });
    let orig = original.filter(|_| discount_percent > 0).map(|o| {
        painter.layout_no_wrap(
            o.to_owned(),
            font(11.0, Weight::Regular),
            pal.original_price,
        )
    });
    let fin = painter.layout_no_wrap(
        final_price.to_owned(),
        font(if big { 16.0 } else { 15.0 }, Weight::Regular),
        pal.price_text,
    );
    let pct_w = pct.as_ref().map_or(0.0, |g| g.size().x + pad * 2.0);
    let price_w = fin.size().x.max(orig.as_ref().map_or(0.0, |g| g.size().x)) + pad * 2.0;
    // One allocation, painted left to right, so the block reads the same in
    // any parent layout direction.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(pct_w + price_w, height), Sense::hover());
    // Light skins round the whole block like a tag.
    let r = if pal.dark {
        0
    } else {
        pal.widget_radius.min(6)
    };
    if let Some(g) = pct {
        let rr = Rect::from_min_size(rect.min, Vec2::new(pct_w, height));
        painter.rect_filled(
            rr,
            CornerRadius {
                nw: r,
                sw: r,
                ne: 0,
                se: 0,
            },
            pal.discount_bg,
        );
        painter.galley(rr.center() - g.size() / 2.0, g, pal.discount_text);
    }
    let rr = Rect::from_min_size(rect.min + Vec2::new(pct_w, 0.0), Vec2::new(price_w, height));
    let left = if pct_w > 0.0 { 0 } else { r };
    painter.rect_filled(
        rr,
        CornerRadius {
            nw: left,
            sw: left,
            ne: r,
            se: r,
        },
        pal.price_bg,
    );
    let right = rr.right() - pad;
    match orig {
        Some(o) => {
            let total = o.size().y + fin.size().y - 2.0;
            let top = rr.center().y - total / 2.0;
            let opos = pos2(right - o.size().x, top);
            let strike_y = opos.y + o.size().y * 0.55;
            let ow = o.size().x;
            painter.galley(opos, o, pal.original_price);
            painter.hline(
                opos.x..=opos.x + ow,
                strike_y,
                Stroke::new(1.0, pal.original_price),
            );
            let fpos = pos2(right - fin.size().x, top + total - fin.size().y);
            painter.galley(fpos, fin, pal.price_text);
        }
        None => {
            let fpos = pos2(right - fin.size().x, rr.center().y - fin.size().y / 2.0);
            painter.galley(fpos, fin, pal.price_text);
        }
    }
}

/// A card: the skin's surface, corners, outline and shadow.
pub fn card_frame(fill: Color32) -> egui::Frame {
    let pal = p();
    let mut frame = egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin::same(10))
        .corner_radius(CornerRadius::same(pal.card_radius));
    if pal.card_stroke.a() > 0 {
        frame = frame.stroke(Stroke::new(1.0, pal.card_stroke));
    }
    if pal.shadow {
        frame = frame.shadow(epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(26),
        });
    }
    frame
}

/// The frame of a side panel (library list, friends): flush in the Steam
/// skin, a floating card in the others.
pub fn side_frame(fill: Color32) -> egui::Frame {
    let pal = p();
    if pal.side_inset == 0 {
        return egui::Frame::new().fill(fill).inner_margin(Margin::same(8));
    }
    card_frame(fill)
        .inner_margin(Margin::same(10))
        .outer_margin(Margin::same(pal.side_inset))
}

/// Shows `panel` as a skinned bar: the frame carries only the margin, and
/// the bar's gradient, highlight and edge are painted underneath afterwards.
pub fn bar<R>(
    ui: &mut Ui,
    panel: egui::Panel,
    style: BarStyle,
    margin: Margin,
    edge_at_top: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let painter = ui.painter().clone();
    let slot = painter.add(Shape::Noop);
    let resp = panel
        .frame(egui::Frame::new().inner_margin(margin))
        .show(ui, add);
    let rect = resp.response.rect;
    let mut shapes = vec![gradient_shape(rect, style.top, style.bottom, false)];
    if style.highlight.a() > 0 {
        shapes.push(Shape::hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0, style.highlight),
        ));
    }
    if style.edge.a() > 0 {
        let y = if edge_at_top {
            rect.top() + 0.5
        } else {
            rect.bottom() - 0.5
        };
        shapes.push(Shape::hline(
            rect.x_range(),
            y,
            Stroke::new(1.0, style.edge),
        ));
    }
    painter.set(slot, Shape::Vec(shapes));
    resp.inner
}

/// Paints the skin's backdrop behind everything in `rect`.
pub fn paint_backdrop(painter: &egui::Painter, rect: Rect, time: f64) {
    match p().backdrop {
        Backdrop::Flat => {}
        Backdrop::Paper => paper(painter, rect),
        Backdrop::Sky => sky(painter, rect, time),
    }
}

fn paper(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0, RMH_PAPER);
    // rmhstudios.com's dotted grid.
    let step = 22.0;
    let dot = rgba(0x0f, 0x10, 0x12, 34);
    let mut y = rect.top() + step / 2.0;
    let mut shapes = Vec::new();
    while y < rect.bottom() {
        let mut x = rect.left() + step / 2.0;
        while x < rect.right() {
            shapes.push(Shape::circle_filled(pos2(x, y), 0.9, dot));
            x += step;
        }
        y += step;
    }
    painter.extend(shapes);
}

/// A band between two wavy edges, `y = base + amp * sin(freq * x + phase)`.
fn wave_band(
    rect: Rect,
    top: (f32, f32, f32, f32),
    bottom: (f32, f32, f32, f32),
    top_color: Color32,
    bottom_color: Color32,
) -> Shape {
    let mut mesh = egui::Mesh::default();
    let steps = 48;
    let edge = |(base, amp, freq, phase): (f32, f32, f32, f32), x: f32| {
        rect.top() + rect.height() * base + amp * (freq * x / rect.width() + phase).sin()
    };
    for i in 0..=steps {
        let x = rect.left() + rect.width() * i as f32 / steps as f32;
        let xr = x - rect.left();
        mesh.colored_vertex(pos2(x, edge(top, xr)), top_color);
        mesh.colored_vertex(pos2(x, edge(bottom, xr)), bottom_color);
        if i > 0 {
            let k = (i * 2) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    Shape::mesh(mesh)
}

fn sky(painter: &egui::Painter, rect: Rect, time: f64) {
    let mid = rect.top() + rect.height() * 0.55;
    let upper = Rect::from_min_max(rect.min, pos2(rect.right(), mid));
    let lower = Rect::from_min_max(pos2(rect.left(), mid), rect.max);
    let mut shapes = vec![
        gradient_shape(upper, rgb(0x1f, 0x7f, 0xd0), rgb(0x8c, 0xcf, 0xf6), false),
        gradient_shape(lower, rgb(0x8c, 0xcf, 0xf6), rgb(0xe6, 0xf7, 0xff), false),
    ];
    // Light swooshes across the sky.
    let t = (time * 0.05) as f32;
    shapes.push(wave_band(
        rect,
        (0.30, 40.0, 3.0, t),
        (0.42, 50.0, 2.6, t + 0.6),
        rgba(255, 255, 255, 0),
        rgba(255, 255, 255, 70),
    ));
    shapes.push(wave_band(
        rect,
        (0.42, 50.0, 2.6, t + 0.6),
        (0.47, 46.0, 2.4, t + 0.9),
        rgba(255, 255, 255, 70),
        rgba(255, 255, 255, 0),
    ));
    // A green hill along the bottom.
    shapes.push(wave_band(
        rect,
        (0.86, 28.0, 2.2, 0.4),
        (1.02, 0.0, 1.0, 0.0),
        rgba(0x8c, 0xd8, 0x4a, 230),
        rgba(0x2f, 0x8a, 0x1c, 255),
    ));
    shapes.push(wave_band(
        rect,
        (0.86, 28.0, 2.2, 0.4),
        (0.875, 28.0, 2.2, 0.4),
        rgba(255, 255, 255, 120),
        rgba(255, 255, 255, 0),
    ));
    // Bubbles, placed by a fixed pseudo-random sequence so they stay put.
    let mut seed: u32 = 0x9e37_79b9;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 10_000) as f32 / 10_000.0
    };
    for _ in 0..18 {
        let x = rect.left() + rect.width() * next();
        let y = rect.top() + rect.height() * (0.08 + 0.8 * next());
        let r = 8.0 + 34.0 * next() * next();
        let drift = (t * 6.0 + x * 0.01).sin() * 4.0;
        let c = pos2(x, y + drift);
        shapes.push(Shape::circle_filled(c, r, rgba(255, 255, 255, 26)));
        shapes.push(Shape::circle_stroke(
            c,
            r,
            Stroke::new(1.2, rgba(255, 255, 255, 120)),
        ));
        shapes.push(Shape::circle_filled(
            c + Vec2::new(-r * 0.38, -r * 0.42),
            r * 0.22,
            rgba(255, 255, 255, 150),
        ));
    }
    painter.extend(shapes);
}

/// Runs `add` with the page's entrance transition: a fade and, in some skins,
/// a small upward slide. `key` identifies the page and `area` the part of
/// the window whose pages change.
pub fn page_transition<R>(
    ui: &mut Ui,
    area: &str,
    key: egui::Id,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let m = motion();
    if m.page <= 0.0 {
        return add(ui);
    }
    let now = ui.input(|i| i.time);
    let state = egui::Id::unique(("page-transition", area));
    let start = ui.data_mut(|d| {
        let last = d.get_temp_mut_or_insert_with(state, || (key, now - 10.0));
        if last.0 != key {
            *last = (key, now);
        }
        last.1
    });
    let t = m.ease.at(((now - start) as f32) / m.page);
    if t >= 1.0 {
        return add(ui);
    }
    ui.ctx().request_repaint();
    let area = ui.available_rect_before_wrap();
    let rect = area.translate(Vec2::new(0.0, (1.0 - t) * m.page_slide));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(area.intersect(ui.clip_rect()));
        ui.set_opacity(t);
        add(ui)
    })
    .inner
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

/// A day as Steam writes it: "Today", "Yesterday", "Mar 4", or with the year
/// when it was not this one.
pub fn day(unix: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    day_at(unix, now)
}

fn day_at(unix: u64, now: u64) -> String {
    if unix == 0 {
        return "Never".into();
    }
    match (now / 86_400).checked_sub(unix / 86_400) {
        Some(0) => return "Today".into(),
        Some(1) => return "Yesterday".into(),
        _ => {}
    }
    let full = date(unix);
    let year = |s: &str| s.rsplit(", ").next().map(str::to_owned);
    match full.split_once(", ") {
        Some((day, _)) if year(&full) == year(&date(now)) => day.to_owned(),
        _ => full,
    }
}

/// Formats a number with thousands separators.
pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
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
        let now = 1_700_000_000;
        assert_eq!(day_at(now - 60, now), "Today");
        assert_eq!(day_at(now - 86_400, now), "Yesterday");
        assert_eq!(day_at(now - 86_400 * 10, now), "Nov 4");
        assert_eq!(day_at(now - 86_400 * 400, now), "Oct 10, 2022");
        assert_eq!(count(7), "7");
        assert_eq!(count(1_234_567), "1,234,567");
    }

    #[test]
    fn skin_ids_round_trip() {
        for s in Skin::ALL {
            assert_eq!(Skin::from_id(s.id()), s);
        }
        assert_eq!(Skin::from_id("unknown"), Skin::Steam);
    }

    #[test]
    fn rgba_premultiplies() {
        assert_eq!(rgba(255, 255, 255, 128), Color32::from_white_alpha(128));
        assert_eq!(rgba(10, 20, 30, 255), rgb(10, 20, 30));
    }

    #[test]
    fn easing_runs_from_zero_to_one() {
        for e in [Ease::Out, Ease::InOut] {
            assert_eq!(e.at(-1.0), 0.0);
            assert_eq!(e.at(0.0), 0.0);
            assert_eq!(e.at(1.0), 1.0);
            assert_eq!(e.at(9.0), 1.0);
            assert!(e.at(0.25) < e.at(0.5));
        }
    }
}
