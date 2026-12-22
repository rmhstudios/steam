//! UI typefaces, one family per skin.
//!
//! | Skin | Preferred (if installed) | Bundled fallback (SIL OFL) |
//! | --- | --- | --- |
//! | Steam | Motiva Sans | Lato |
//! | RMH Studios | PP Neue Montreal | Inter |
//! | Frutiger Aero | Segoe UI | Selawik |
//! | Apple Style | SF Pro | Inter |
//!
//! The preferred faces are commercial or system fonts, so they cannot be
//! redistributed with STEArMh. At start-up the UI uses the bundled font for
//! the skin, while a background thread looks for licensed copies the user
//! has installed as system fonts, or in a folder named by
//! `STEARMH_FONT_DIR`. When one is found it replaces the bundled font on the
//! fly. Nothing is downloaded. (The Steam client keeps its copy of Motiva
//! Sans inside an encrypted container, which STEArMh deliberately does not
//! unpack.)
//!
//! Each weight is its own egui font family; use [`font`] or [`RichWeight`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, RichText};

use crate::theme::Skin;

const LATO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Lato-Regular.ttf");
const LATO_BOLD: &[u8] = include_bytes!("../assets/fonts/Lato-Bold.ttf");
const LATO_LIGHT: &[u8] = include_bytes!("../assets/fonts/Lato-Light.ttf");
// Inter, subset to Latin, Greek and Cyrillic.
const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const SELAWIK_REGULAR: &[u8] = include_bytes!("../assets/fonts/Selawik-Regular.ttf");
const SELAWIK_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Selawik-Semibold.ttf");
const SELAWIK_BOLD: &[u8] = include_bytes!("../assets/fonts/Selawik-Bold.ttf");
const SELAWIK_SEMILIGHT: &[u8] = include_bytes!("../assets/fonts/Selawik-Semilight.ttf");

/// A typeface a skin prefers when the user has it installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    Motiva,
    NeueMontreal,
    Segoe,
    SanFrancisco,
}

impl Face {
    const ALL: [Face; 4] = [
        Face::Motiva,
        Face::NeueMontreal,
        Face::Segoe,
        Face::SanFrancisco,
    ];

    fn for_skin(skin: Skin) -> Self {
        match skin {
            Skin::Steam => Face::Motiva,
            Skin::Rmh => Face::NeueMontreal,
            Skin::Aero => Face::Segoe,
            Skin::Apple => Face::SanFrancisco,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Face::Motiva => "Motiva Sans",
            Face::NeueMontreal => "PP Neue Montreal",
            Face::Segoe => "Segoe UI",
            Face::SanFrancisco => "SF Pro",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Locally installed faces found by the background scan.
static LOCAL: Mutex<Vec<(Face, FontSet)>> = Mutex::new(Vec::new());

/// Font weights used by the Steam UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Light,
    Regular,
    Medium,
    Bold,
}

impl Weight {
    const ALL: [Weight; 4] = [Weight::Light, Weight::Regular, Weight::Medium, Weight::Bold];

    fn key(self) -> &'static str {
        match self {
            Weight::Light => "light",
            Weight::Regular => "regular",
            Weight::Medium => "medium",
            Weight::Bold => "bold",
        }
    }

    pub fn family(self) -> FontFamily {
        match self {
            Weight::Regular => FontFamily::Proportional,
            w => FontFamily::Name(w.key().into()),
        }
    }
}

/// A font id for `size` at `weight`.
pub fn font(size: f32, weight: Weight) -> FontId {
    FontId::new(size, weight.family())
}

/// Weight helpers for [`RichText`] (egui's `strong()` only changes colour).
pub trait RichWeight {
    fn weight(self, weight: Weight) -> Self;
    fn medium(self) -> Self;
    fn bold(self) -> Self;
    #[allow(dead_code)]
    fn light(self) -> Self;
}

impl RichWeight for RichText {
    fn weight(self, weight: Weight) -> Self {
        self.family(weight.family())
    }
    fn medium(self) -> Self {
        self.weight(Weight::Medium)
    }
    fn bold(self) -> Self {
        self.weight(Weight::Bold)
    }
    fn light(self) -> Self {
        self.weight(Weight::Light)
    }
}

/// One file per weight.
#[derive(Clone)]
struct FontSet {
    light: Arc<FontData>,
    regular: Arc<FontData>,
    medium: Arc<FontData>,
    bold: Arc<FontData>,
}

impl FontSet {
    fn from_static(
        light: &'static [u8],
        regular: &'static [u8],
        medium: &'static [u8],
        bold: &'static [u8],
        scale: f32,
    ) -> Self {
        let load = |bytes: &'static [u8]| {
            Arc::new(FontData::from_static(bytes).tweak(egui::FontTweak {
                scale,
                ..Default::default()
            }))
        };
        Self {
            light: load(light),
            regular: load(regular),
            medium: load(medium),
            bold: load(bold),
        }
    }

    /// The font bundled for `skin`.
    fn bundled(skin: Skin) -> Self {
        match skin {
            // Lato's x-height is a little smaller than Motiva Sans', so it is
            // nudged up to occupy the same space at the same pixel size.
            Skin::Steam => Self::from_static(LATO_LIGHT, LATO_REGULAR, LATO_BOLD, LATO_BOLD, 1.04),
            Skin::Rmh | Skin::Apple => Self::from_static(
                INTER_REGULAR,
                INTER_REGULAR,
                INTER_SEMIBOLD,
                INTER_SEMIBOLD,
                1.0,
            ),
            Skin::Aero => Self::from_static(
                SELAWIK_SEMILIGHT,
                SELAWIK_REGULAR,
                SELAWIK_SEMIBOLD,
                SELAWIK_BOLD,
                1.0,
            ),
        }
    }

    fn get(&self, w: Weight) -> &Arc<FontData> {
        match w {
            Weight::Light => &self.light,
            Weight::Regular => &self.regular,
            Weight::Medium => &self.medium,
            Weight::Bold => &self.bold,
        }
    }

    fn definitions(&self) -> FontDefinitions {
        let mut defs = FontDefinitions::default();
        // Lato, then egui's built-in fonts, stay behind ours as fallbacks for
        // scripts and symbols the skin's font lacks.
        let mut fallbacks = vec!["lato".to_owned()];
        fallbacks.extend(
            defs.families
                .get(&FontFamily::Proportional)
                .cloned()
                .unwrap_or_default(),
        );
        defs.font_data
            .insert("lato".into(), Arc::new(FontData::from_static(LATO_REGULAR)));
        for w in Weight::ALL {
            let key = format!("ui-{}", w.key());
            defs.font_data.insert(key.clone(), self.get(w).clone());
            let mut chain = vec![key];
            chain.extend(fallbacks.iter().cloned());
            defs.families.insert(w.family(), chain);
        }
        defs
    }
}

/// Sets the fonts for `skin`: a locally installed preferred face if the scan
/// found one, otherwise the bundled font.
pub fn apply(ctx: &egui::Context, skin: Skin) {
    let face = Face::for_skin(skin);
    let local = LOCAL
        .lock()
        .ok()
        .and_then(|l| l.iter().find(|(f, _)| *f == face).map(|(_, s)| s.clone()));
    let set = local.unwrap_or_else(|| FontSet::bundled(skin));
    ctx.set_fonts(set.definitions());
}

/// Installs the skin's bundled fonts now and starts looking for installed
/// copies of the preferred faces.
pub fn install(ctx: &egui::Context, skin: Skin) {
    apply(ctx, skin);
    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("font-scan".into())
        .spawn(move || {
            let found = find_local();
            if found.is_empty() {
                tracing::info!("no preferred skin fonts installed; using bundled fonts");
                return;
            }
            for (face, _) in &found {
                tracing::info!("using locally installed {}", face.name());
            }
            if let Ok(mut local) = LOCAL.lock() {
                *local = found;
            }
            apply(&ctx, crate::theme::skin());
            ctx.request_repaint();
        });
    if let Err(e) = spawned {
        tracing::warn!("could not start font scan: {e}");
    }
}

/// Folders that may hold the preferred faces.
fn search_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = std::env::var_os("STEARMH_FONT_DIR") {
        roots.push(PathBuf::from(dir));
    }
    if let Some(base) = directories::BaseDirs::new() {
        let home = base.home_dir();
        if cfg!(target_os = "macos") {
            roots.push(home.join("Library/Fonts"));
            roots.push("/Applications/Steam.app".into());
            roots.push("/Library/Fonts".into());
            roots.push("/System/Library/Fonts".into());
        } else if cfg!(target_os = "windows") {
            roots.push(base.data_local_dir().join("Microsoft/Windows/Fonts"));
            if let Some(win) = std::env::var_os("WINDIR") {
                roots.push(PathBuf::from(win).join("Fonts"));
            }
        } else {
            roots.push(base.data_dir().join("fonts"));
            roots.push(home.join(".fonts"));
            roots.push("/usr/share/fonts".into());
            roots.push("/usr/local/share/fonts".into());
        }
    }
    roots
}

/// Directories never worth descending into: game installs, caches, user data.
const SKIP_DIRS: &[&str] = &[
    "steamapps",
    "userdata",
    "appcache",
    "depotcache",
    "logs",
    "dumps",
    "htmlcache",
    "config",
    "music",
    "compatibilitytools.d",
    "shadercache",
    "steamrt64",
    "ubuntu12_32",
    "ubuntu12_64",
];
const MAX_DEPTH: usize = 7;
const MAX_ENTRIES: usize = 60_000;
const MAX_FONT_BYTES: u64 = 16 * 1024 * 1024;

type Found = [[Option<PathBuf>; 4]; 4];

fn find_local() -> Vec<(Face, FontSet)> {
    let mut found: Found = Default::default();
    let mut budget = MAX_ENTRIES;
    for root in search_roots() {
        if root.is_dir() {
            walk(&root, 0, &mut budget, &mut found);
        }
    }
    let load = |p: &Option<PathBuf>| p.as_deref().and_then(load_font).map(Arc::new);
    Face::ALL
        .into_iter()
        .filter_map(|face| {
            let paths = &found[face.index()];
            // macOS ships San Francisco as one variable font file.
            if face == Face::SanFrancisco
                && let Some(set) = variable_set(paths[1].as_deref())
            {
                return Some((face, set));
            }
            let regular = load(&paths[1])?;
            let bold = load(&paths[3]);
            let medium = load(&paths[2]).or_else(|| bold.clone());
            let bold = bold
                .or_else(|| medium.clone())
                .unwrap_or_else(|| regular.clone());
            let medium = medium.unwrap_or_else(|| bold.clone());
            let light = load(&paths[0]).unwrap_or_else(|| regular.clone());
            Some((
                face,
                FontSet {
                    light,
                    regular,
                    medium,
                    bold,
                },
            ))
        })
        .collect()
}

/// Builds every weight from one variable font, using its `wght` axis.
fn variable_set(path: Option<&Path>) -> Option<FontSet> {
    use skrifa::MetadataProvider;
    let data = load_font(path?)?;
    skrifa::FontRef::from_index((*data.font).as_ref(), 0)
        .ok()?
        .axes()
        .get_by_tag(skrifa::Tag::new(b"wght"))?;
    let at = |wght: f32| {
        let mut tweak = egui::FontTweak::default();
        tweak.coords.push(b"wght", wght);
        Arc::new(data.clone().tweak(tweak))
    };
    Some(FontSet {
        light: at(300.0),
        regular: at(400.0),
        medium: at(600.0),
        bold: at(700.0),
    })
}

fn walk(dir: &Path, depth: usize, budget: &mut usize, found: &mut Found) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        // `file_type` does not follow symlinks, so links cannot cause loops.
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name();
        let name = name.to_string_lossy().to_ascii_lowercase();
        if ft.is_dir() {
            if depth < MAX_DEPTH && !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                walk(&entry.path(), depth + 1, budget, found);
            }
        } else if ft.is_file()
            && let Some((face, w)) = classify(&name)
        {
            let slot =
                &mut found[face.index()][Weight::ALL.iter().position(|x| *x == w).unwrap_or(1)];
            if slot.is_none() {
                *slot = Some(entry.path());
            }
        }
    }
}

/// Maps a font file name to the preferred face and weight it holds.
fn classify(lower_name: &str) -> Option<(Face, Weight)> {
    let stem = lower_name
        .strip_suffix(".ttf")
        .or_else(|| lower_name.strip_suffix(".otf"))?;
    if stem.contains("italic") || stem.contains("oblique") {
        return None;
    }
    // Windows names Segoe UI's files by abbreviation.
    let segoe = match stem {
        "segoeui" => Some(Weight::Regular),
        "segoeuil" => Some(Weight::Light),
        "seguisb" => Some(Weight::Medium),
        "segoeuib" => Some(Weight::Bold),
        _ => None,
    };
    if let Some(w) = segoe {
        return Some((Face::Segoe, w));
    }
    let (face, rest) = [
        ("motivasans", Face::Motiva),
        ("motiva_sans", Face::Motiva),
        ("motiva sans", Face::Motiva),
        ("ppneuemontreal", Face::NeueMontreal),
        ("pp neue montreal", Face::NeueMontreal),
        ("pp-neue-montreal", Face::NeueMontreal),
        ("neuemontreal", Face::NeueMontreal),
        ("segoe ui", Face::Segoe),
        ("segoeui", Face::Segoe),
        ("sf-pro-text", Face::SanFrancisco),
        ("sf-pro", Face::SanFrancisco),
        ("sfns", Face::SanFrancisco),
    ]
    .into_iter()
    .find_map(|(prefix, face)| stem.strip_prefix(prefix).map(|rest| (face, rest)))?;
    let rest = rest.trim_start_matches(['-', '_', ' ']);
    let weight = match rest {
        "" | "regular" | "book" => Weight::Regular,
        "light" => Weight::Light,
        "medium" | "semibold" => Weight::Medium,
        "bold" => Weight::Bold,
        _ => return None,
    };
    Some((face, weight))
}

/// Reads a font file and checks that it parses and covers Latin text, so a
/// damaged file is skipped instead of rendering tofu.
fn load_font(path: &Path) -> Option<FontData> {
    use skrifa::MetadataProvider;
    let len = std::fs::metadata(path).ok()?.len();
    if len > MAX_FONT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let font = skrifa::FontRef::from_index(&bytes, 0).ok()?;
    let charmap = font.charmap();
    if "AaZz09".chars().any(|c| charmap.map(c).is_none()) {
        return None;
    }
    Some(FontData::from_owned(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_font_files() {
        let m = |w| Some((Face::Motiva, w));
        assert_eq!(classify("motivasans-regular.ttf"), m(Weight::Regular));
        assert_eq!(classify("motivasans-bold.ttf"), m(Weight::Bold));
        assert_eq!(classify("motivasans-medium.otf"), m(Weight::Medium));
        assert_eq!(classify("motivasanslight.ttf"), m(Weight::Light));
        assert_eq!(classify("motivasans-bolditalic.ttf"), None);
        assert_eq!(classify("lato-regular.ttf"), None);
        assert_eq!(classify("motivasans-regular.woff"), None);
        assert_eq!(
            classify("segoeui.ttf"),
            Some((Face::Segoe, Weight::Regular))
        );
        assert_eq!(classify("seguisb.ttf"), Some((Face::Segoe, Weight::Medium)));
        assert_eq!(classify("segoeuiz.ttf"), None);
        assert_eq!(
            classify("ppneuemontreal-medium.otf"),
            Some((Face::NeueMontreal, Weight::Medium))
        );
        let sf = |w| Some((Face::SanFrancisco, w));
        assert_eq!(classify("sfns.ttf"), sf(Weight::Regular));
        assert_eq!(classify("sf-pro.ttf"), sf(Weight::Regular));
        assert_eq!(classify("sf-pro-text-semibold.otf"), sf(Weight::Medium));
        assert_eq!(classify("sfnsmono.ttf"), None);
        assert_eq!(classify("sfnsitalic.ttf"), None);
    }

    #[test]
    fn bundled_fonts_parse() {
        for bytes in [
            LATO_REGULAR,
            LATO_BOLD,
            LATO_LIGHT,
            INTER_REGULAR,
            INTER_SEMIBOLD,
            SELAWIK_REGULAR,
            SELAWIK_SEMIBOLD,
            SELAWIK_BOLD,
            SELAWIK_SEMILIGHT,
        ] {
            assert!(skrifa::FontRef::from_index(bytes, 0).is_ok());
        }
        for skin in Skin::ALL {
            let defs = FontSet::bundled(skin).definitions();
            for w in Weight::ALL {
                assert!(defs.families[&w.family()][0].starts_with("ui-"));
            }
        }
    }
}
