//! The colours of profile themes.
//!
//! A profile page names its theme in the class of its body. Themes that come
//! with a game bring their colours along in the page itself.

/// A colour as `[red, green, blue, opacity]`, not multiplied.
pub type Rgba = [u8; 4];

/// The colours of a profile page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// The line some themes draw around every box.
    pub outline: Outline,
    /// Glow from the sides, where the header meets the page.
    pub right: Rgba,
    pub left: Rgba,
    /// Glow from the lower corners.
    pub low_right: Rgba,
    pub low_left: Rgba,
    /// The column behind everything.
    pub page: Rgba,
    /// Titles of showcases, from left to right.
    pub title_left: Rgba,
    pub title: Rgba,
    pub button: Rgba,
}

/// Colours as `0xRRGGBBAA`, in the order of [`Theme`]'s fields.
type Row = [u32; 8];

/// Steam's own themes. The first is the one a page has by default.
#[rustfmt::skip]
const THEMES: [(&str, Row); 29] = [
    ("Default", [0x6d262c4d, 0x32ffc11a, 0x6d262c00, 0x32ffc11a, 0x222330ed, 0x73adb83f, 0x2b2d44ed, 0x2b3444ff]),
    ("Cosmic", [0xf846b44d, 0x09f3633f, 0x46e3f800, 0xeff30921, 0x2e0d24ed, 0x143c44ed, 0x39183ded, 0x5a285cff]),
    ("Summer", [0xfcc5104d, 0x09f3993f, 0xfcc51000, 0x30f30921, 0x331b10ed, 0x214e4ced, 0x46351fed, 0x5f4c27ff]),
    ("Midnight", [0x3336fd3b, 0x0c55f15e, 0x3336fd00, 0x0c55f121, 0x0a0e20ed, 0x142144ed, 0x22203ded, 0x262444ff]),
    ("DarkMode", [0x3131313b, 0x3333335e, 0x22222200, 0x20202021, 0x181818ed, 0x00000080, 0x00000080, 0x00000080]),
    ("Steel", [0x466a803b, 0x5678865e, 0x11181d00, 0x131b1f00, 0x292e33ed, 0x44535ded, 0x373e4ced, 0x424c5cff]),
    ("PinkTeal", [0x8b1d44ff, 0x891e43ff, 0x00000000, 0x00000000, 0x00ffff26, 0x2a757aff, 0x2a757aff, 0x2a757aff]),
    ("MutedRed", [0x8e28283b, 0xa335355e, 0xfd333300, 0xf10c0c21, 0x6011024c, 0xb61b1759, 0x310909cf, 0x3a0d0aff]),
    ("SteamGreen", [0x393e2bff, 0x474e34ff, 0xc2fd3300, 0xcef10c00, 0x353a27ff, 0x535c3cff, 0x3e452cff, 0x495235ff]),
    ("BlueRed", [0xfd38333b, 0x0ce6f15e, 0xfd333326, 0x0cf1f121, 0x0a19204c, 0x1b7184ed, 0x40171780, 0x2d5d6fff]),
    ("GoldBurgundy", [0xfddb333b, 0x614b25ff, 0x00000059, 0x00000059, 0x271b1080, 0x785c14b0, 0x351c16c2, 0x392619ff]),
    ("VibrantBlue", [0x008ada8a, 0x2f89bcff, 0xfd333300, 0x0c8cf12b, 0x0203048a, 0x276a8dff, 0x13395fff, 0x19466bff]),
    ("GoldenProfileDebut", [0x9c42112e, 0xd5ac519e, 0x00000000, 0xf3c80921, 0x3d2f1499, 0x9b7a36e6, 0x5f4821d1, 0x7d622cff]),
    ("WinterProfile2020", [0x7770a988, 0x34526f88, 0x19144155, 0x03070c55, 0x34526f88, 0x34526fff, 0x07817fff, 0x34526fff]),
    ("GoldenWeekProfile2021", [0x389bb0aa, 0x2c5e83aa, 0x389bb066, 0x2c5e8333, 0x134061aa, 0x2c5e83ff, 0x389bb0ff, 0x2c5e83ff]),
    ("Summer2021", [0x344f68ff, 0xee3b57b8, 0xc1ad4c52, 0x2e6ea2a3, 0x000000cc, 0x2e6986ff, 0xb03849a1, 0x309186ff]),
    ("MutedBlue", [0x737d96ff, 0x737c93ff, 0xfd333300, 0x141a3121, 0x2127338c, 0x454f6cbf, 0x1e2c428a, 0x2c374aff]),
    ("Gold", [0xc5a44fba, 0x805e24ff, 0x00000059, 0x00000059, 0x745d2ca3, 0x785f1fb0, 0xb9914cc2, 0x917442ff]),
    ("BurntOrange", [0x884208a8, 0xfbfafb7a, 0x130802ff, 0x08020500, 0x2f1806a6, 0xa86305ab, 0x300c05e0, 0x320f07ff]),
    ("FlatGrey", [0x3b3e4100, 0x3b3e4100, 0x3b3e4100, 0x3b3e4100, 0x3b3e41ff, 0x696e71ff, 0x696e71ff, 0x696e71ff]),
    ("Purple", [0x3c2c4cff, 0x52298094, 0x0f021fff, 0x150329ff, 0x20024380, 0x29113fff, 0x4c2f69ff, 0x40245cff]),
    ("GreenSlime", [0xfef99c4c, 0x62919857, 0x000000ff, 0x000000ff, 0x233a1a94, 0x718d2eff, 0x1b2612ff, 0x212d14ff]),
    ("Ghost", [0x52405385, 0x03030475, 0x481f2eff, 0x000000ff, 0x5d7b8952, 0x5d7b88ff, 0x45202eff, 0x5d7a87ff]),
    ("ColorNightmare", [0x3ab7b482, 0xf36a0940, 0x000000ff, 0x09f3d954, 0x00000080, 0xc66032ff, 0x3990989c, 0x2d727bff]),
    ("Murugiah", [0x544b9eff, 0x544b9eff, 0x544b9eff, 0x544b9eff, 0x544b9eff, 0x0ba0e8ff, 0x0ba0e8ff, 0xe14528ff]),
    ("Winter2021", [0x57888924, 0x9dccc759, 0x5fa59b26, 0x09f3d954, 0x164d51e0, 0xcf8424ff, 0xb86345ff, 0xb86345ff]),
    ("Lunar2022", [0xe83f0cc7, 0xef410cff, 0x871902a6, 0xd3481f99, 0x3a2c7ad4, 0xea6545ff, 0x563eadff, 0x563eadff]),
    ("SteamDeck", [0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x57597b00, 0x9501a930, 0x1d0a191a]),
    ("Steam3000", [0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0xef00ffff, 0xe7c434ff, 0x00000000]),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Outline {
    #[default]
    None,
    /// White with a pink glow.
    Neon,
    /// Yellow dots with a green shadow.
    Dotted,
}

/// The style variables of a page, in the order of [`Theme`]'s fields.
const VARIABLES: [&str; 8] = [
    "--gradient-right",
    "--gradient-left",
    "--gradient-background-right",
    "--gradient-background-left",
    "--gradient-background",
    "--gradient-showcase-header-left",
    "--color-showcase-header",
    "--btn-background",
];

impl Default for Theme {
    fn default() -> Self {
        Self::from_row(THEMES[0].1)
    }
}

impl Theme {
    fn from_row(row: Row) -> Self {
        let [
            right,
            left,
            low_right,
            low_left,
            page,
            title_left,
            title,
            button,
        ] = row.map(u32::to_be_bytes);
        Self {
            outline: Outline::None,
            right,
            left,
            low_right,
            low_left,
            page,
            title_left,
            title,
            button,
        }
    }

    /// The theme of a page, from the class of its body and its style sheets.
    pub fn of(class: &str, styles: &str) -> Self {
        let mut row = class
            .split_whitespace()
            .filter_map(|c| c.strip_suffix("Theme"))
            .find_map(|name| THEMES.iter().find(|(n, _)| *n == name))
            .unwrap_or(&THEMES[0])
            .1;
        for (slot, name) in row.iter_mut().zip(VARIABLES) {
            let value = styles.split(name).skip(1).find_map(|rest| {
                let value = rest.trim_start().strip_prefix(':')?;
                color(value.split([';', '}']).next()?)
            });
            if let Some(c) = value {
                *slot = c;
            }
        }
        let mut theme = Self::from_row(row);
        theme.outline = match () {
            () if class.contains("SteamDeckTheme") => Outline::Neon,
            () if class.contains("Steam3000Theme") => Outline::Dotted,
            () => Outline::None,
        };
        theme
    }
}

/// `rgba(9, 243, 99, .2)`, `rgb(0 255 255 / 15%)`, `#rrggbb` or `transparent`.
pub(crate) fn color(value: &str) -> Option<u32> {
    let value = value.trim();
    if value == "transparent" {
        return Some(0);
    }
    if let Some(hex) = value.strip_prefix('#') {
        let c = u32::from_str_radix(hex, 16).ok()?;
        return match hex.len() {
            6 => Some((c << 8) | 0xff),
            8 => Some(c),
            _ => None,
        };
    }
    let list = value.strip_prefix("rgb")?.split_once('(')?.1;
    let list = list.split_once(')')?.0;
    let parts: Vec<&str> = list
        .split([',', '/', ' '])
        .filter(|p| !p.is_empty())
        .collect();
    let channel = |i: usize| {
        let v: f32 = parts.get(i)?.parse().ok()?;
        Some(v.clamp(0.0, 255.0) as u32)
    };
    let alpha: f32 = match parts.get(3) {
        None => 1.0,
        Some(p) => match p.strip_suffix('%') {
            Some(p) => p.parse::<f32>().ok()? / 100.0,
            None => p.parse().ok()?,
        },
    };
    let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    Some((channel(0)? << 24) | (channel(1)? << 16) | (channel(2)? << 8) | alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colours() {
        assert_eq!(color(" rgba(255, 220, 139, 1)"), Some(0xffdc_8bff));
        assert_eq!(color("rgb(0 255 255 / 20%)"), Some(0x00ff_ff33));
        assert_eq!(color("rgba(0, 0, 0, .2)"), Some(0x0000_0033));
        assert_eq!(color("#102030"), Some(0x1020_30ff));
        assert_eq!(color("transparent"), Some(0));
        assert_eq!(color("var(--x)"), None);
    }

    #[test]
    fn a_page_can_bring_its_own_colours() {
        assert_ne!(Theme::of("flat_page CosmicTheme", ""), Theme::default());
        let own = Theme::of(
            "profile_page GameProfileTheme",
            "body.GameProfileTheme { --gradient-right: rgba(1, 2, 3, 1); \
             --gradient-background: rgba(187, 140, 70, 1); \
             --gradient-background-right: rgba(9, 9, 9, 1); }",
        );
        assert_eq!(own.right, [1, 2, 3, 255]);
        assert_eq!(own.page, [187, 140, 70, 255]);
        assert_eq!(own.low_right, [9, 9, 9, 255]);
        assert_eq!(own.title, Theme::default().title);
    }
}
