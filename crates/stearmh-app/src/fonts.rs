//! UI typefaces.
//!
//! Steam's client and website are set in Motiva Sans, a commercial typeface
//! licensed to Valve, so it cannot be redistributed with STEArMh. Instead:
//!
//! 1. At start-up the UI uses the bundled Lato (SIL Open Font License), which
//!    has very similar proportions.
//! 2. A background thread looks for Motiva Sans files that are already on the
//!    machine: a local Steam install ships them, or the user may have them
//!    installed as system fonts, or point `STEARMH_FONT_DIR` at a folder. When
//!    found, they replace Lato on the fly. Nothing is downloaded.
//!
//! Each weight is its own egui font family; use [`font`] or [`RichWeight`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, RichText};

const LATO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Lato-Regular.ttf");
const LATO_BOLD: &[u8] = include_bytes!("../assets/fonts/Lato-Bold.ttf");
const LATO_LIGHT: &[u8] = include_bytes!("../assets/fonts/Lato-Light.ttf");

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
struct FontSet {
    name: &'static str,
    light: FontData,
    regular: FontData,
    medium: FontData,
    bold: FontData,
}

impl FontSet {
    fn bundled() -> Self {
        // Lato's x-height is a little smaller than Motiva Sans', so it is
        // nudged up to occupy the same space at the same pixel size.
        let tweak = |d: FontData| {
            d.tweak(egui::FontTweak {
                scale: 1.04,
                ..Default::default()
            })
        };
        Self {
            name: "Lato",
            light: tweak(FontData::from_static(LATO_LIGHT)),
            regular: tweak(FontData::from_static(LATO_REGULAR)),
            medium: tweak(FontData::from_static(LATO_BOLD)),
            bold: tweak(FontData::from_static(LATO_BOLD)),
        }
    }

    fn get(&self, w: Weight) -> &FontData {
        match w {
            Weight::Light => &self.light,
            Weight::Regular => &self.regular,
            Weight::Medium => &self.medium,
            Weight::Bold => &self.bold,
        }
    }

    fn definitions(&self) -> FontDefinitions {
        let mut defs = FontDefinitions::default();
        // egui's built-in proportional fonts stay behind ours as fallbacks
        // for symbols and emoji.
        let fallbacks = defs
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        for w in Weight::ALL {
            let key = format!("ui-{}", w.key());
            defs.font_data
                .insert(key.clone(), Arc::new(self.get(w).clone()));
            let mut chain = vec![key];
            chain.extend(fallbacks.iter().cloned());
            defs.families.insert(w.family(), chain);
        }
        defs
    }
}

/// Installs the bundled fonts now and starts looking for Motiva Sans.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(FontSet::bundled().definitions());
    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("font-scan".into())
        .spawn(move || {
            if let Some(set) = find_motiva() {
                tracing::info!("using {} from the local Steam install", set.name);
                ctx.set_fonts(set.definitions());
                ctx.request_repaint();
            } else {
                tracing::info!("Motiva Sans not found locally; using bundled Lato");
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("could not start font scan: {e}");
    }
}

/// Folders that may hold Motiva Sans.
fn search_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = std::env::var_os("STEARMH_FONT_DIR") {
        roots.push(PathBuf::from(dir));
    }
    roots.extend(stearmh_library::steam_install_candidates());
    if let Some(base) = directories::BaseDirs::new() {
        let home = base.home_dir();
        if cfg!(target_os = "macos") {
            roots.push(home.join("Library/Fonts"));
            roots.push("/Applications/Steam.app".into());
            roots.push("/Library/Fonts".into());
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

fn find_motiva() -> Option<FontSet> {
    let mut found: [Option<PathBuf>; 4] = Default::default();
    let mut budget = MAX_ENTRIES;
    for root in search_roots() {
        if root.is_dir() {
            walk(&root, 0, &mut budget, &mut found);
        }
        if found[1].is_some() && found[3].is_some() {
            break;
        }
    }
    let load = |p: &Option<PathBuf>| p.as_deref().and_then(load_font);
    let regular = load(&found[1])?;
    let bold = load(&found[3]).unwrap_or_else(|| regular.clone());
    let medium = load(&found[2]).unwrap_or_else(|| bold.clone());
    let light = load(&found[0]).unwrap_or_else(|| regular.clone());
    Some(FontSet {
        name: "Motiva Sans",
        light,
        regular,
        medium,
        bold,
    })
}

fn walk(dir: &Path, depth: usize, budget: &mut usize, found: &mut [Option<PathBuf>; 4]) {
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
            && let Some(w) = classify(&name)
        {
            let slot = &mut found[Weight::ALL.iter().position(|x| *x == w).unwrap_or(1)];
            if slot.is_none() {
                *slot = Some(entry.path());
            }
        }
    }
}

/// Maps a Motiva Sans file name to the weight it holds.
fn classify(lower_name: &str) -> Option<Weight> {
    let stem = lower_name
        .strip_suffix(".ttf")
        .or_else(|| lower_name.strip_suffix(".otf"))?;
    let rest = stem
        .strip_prefix("motivasans")
        .or_else(|| stem.strip_prefix("motiva_sans"))
        .or_else(|| stem.strip_prefix("motiva sans"))?;
    let rest = rest.trim_start_matches(['-', '_', ' ']);
    if rest.contains("italic") || rest.contains("oblique") {
        return None;
    }
    match rest {
        "" | "regular" | "book" => Some(Weight::Regular),
        "light" => Some(Weight::Light),
        "medium" => Some(Weight::Medium),
        "bold" => Some(Weight::Bold),
        _ => None,
    }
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
    fn classifies_motiva_files() {
        assert_eq!(classify("motivasans-regular.ttf"), Some(Weight::Regular));
        assert_eq!(classify("motivasans-bold.ttf"), Some(Weight::Bold));
        assert_eq!(classify("motivasans-medium.otf"), Some(Weight::Medium));
        assert_eq!(classify("motivasanslight.ttf"), Some(Weight::Light));
        assert_eq!(classify("motivasans-bolditalic.ttf"), None);
        assert_eq!(classify("lato-regular.ttf"), None);
        assert_eq!(classify("motivasans-regular.woff"), None);
    }

    #[test]
    fn bundled_fonts_parse() {
        for bytes in [LATO_REGULAR, LATO_BOLD, LATO_LIGHT] {
            assert!(skrifa::FontRef::from_index(bytes, 0).is_ok());
        }
        let defs = FontSet::bundled().definitions();
        for w in Weight::ALL {
            assert!(defs.families[&w.family()][0].starts_with("ui-"));
        }
    }
}
