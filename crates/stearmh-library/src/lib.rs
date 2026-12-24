//! Local game libraries: discovery, install records, launching and uninstalling.
//!
//! STEArMh stores games in the same on-disk layout as Steam
//! (`steamapps/common/<installdir>` plus `steamapps/appmanifest_<appid>.acf`),
//! so libraries can be shared with an existing Steam installation in both directions.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use serde::{Deserialize, Serialize};
use stearmh_vdf::{KeyValues, Value};

pub mod arak;
pub mod steam_client;

/// Errors from library operations.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not parse {path}: {source}")]
    Vdf {
        path: PathBuf,
        source: stearmh_vdf::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

/// `StateFlags` bits used in app manifests.
pub mod state {
    pub const INVALID: u32 = 0;
    pub const UNINSTALLED: u32 = 1;
    pub const UPDATE_REQUIRED: u32 = 2;
    pub const FULLY_INSTALLED: u32 = 4;
    pub const UPDATE_QUEUED: u32 = 256;
    pub const UPDATE_RUNNING: u32 = 1024;
    pub const UPDATE_PAUSED: u32 = 2048;
}

/// A folder holding a `steamapps` directory.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LibraryFolder {
    pub path: PathBuf,
}

impl LibraryFolder {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
    pub fn steamapps(&self) -> PathBuf {
        self.path.join("steamapps")
    }
    pub fn common(&self) -> PathBuf {
        self.steamapps().join("common")
    }
    pub fn manifest_path(&self, app_id: u32) -> PathBuf {
        self.steamapps().join(format!("appmanifest_{app_id}.acf"))
    }
}

/// An installed app, read from an app manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledApp {
    pub app_id: u32,
    pub name: String,
    pub install_dir: String,
    pub library: LibraryFolder,
    pub size_on_disk: u64,
    pub build_id: u64,
    pub state_flags: u32,
    pub last_updated: u64,
    /// depot id -> manifest id
    pub installed_depots: BTreeMap<u32, u64>,
}

impl InstalledApp {
    pub fn path(&self) -> PathBuf {
        self.library.common().join(&self.install_dir)
    }
    pub fn is_fully_installed(&self) -> bool {
        self.state_flags & state::FULLY_INSTALLED != 0
    }
    pub fn needs_update(&self) -> bool {
        self.state_flags & state::UPDATE_REQUIRED != 0
    }

    /// Serializes to Steam's `appmanifest_<id>.acf` format.
    pub fn to_manifest(&self) -> String {
        let mut depots = KeyValues::new();
        for (depot, manifest) in &self.installed_depots {
            let mut d = KeyValues::new();
            d.push("manifest", Value::String(manifest.to_string()));
            depots.push(depot.to_string(), Value::Object(d));
        }
        let mut app = KeyValues::new();
        let s = |v: &dyn ToString| Value::String(v.to_string());
        app.push("appid", s(&self.app_id));
        app.push("universe", s(&1));
        app.push("name", Value::String(self.name.clone()));
        app.push("StateFlags", s(&self.state_flags));
        app.push("installdir", Value::String(self.install_dir.clone()));
        app.push("LastUpdated", s(&self.last_updated));
        app.push("SizeOnDisk", s(&self.size_on_disk));
        app.push("buildid", s(&self.build_id));
        app.push("InstalledDepots", Value::Object(depots));
        let mut root = KeyValues::new();
        root.push("AppState", Value::Object(app));
        root.to_text()
    }

    fn from_manifest(kv: &KeyValues, library: &LibraryFolder) -> Option<Self> {
        let app = kv.obj("AppState")?;
        let installed_depots = app
            .obj("InstalledDepots")
            .map(|d| {
                d.iter()
                    .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_object()?.u64("manifest")?)))
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            app_id: app.u64("appid")? as u32,
            name: app.str("name").unwrap_or_default().to_owned(),
            install_dir: app.str("installdir")?.to_owned(),
            library: library.clone(),
            size_on_disk: app.u64("SizeOnDisk").unwrap_or_default(),
            build_id: app.u64("buildid").unwrap_or_default(),
            state_flags: app.u64("StateFlags").unwrap_or_default() as u32,
            last_updated: app.u64("LastUpdated").unwrap_or_default(),
            installed_depots,
        })
    }
}

/// Per-user directories used by STEArMh.
#[derive(Debug, Clone)]
pub struct Dirs {
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    pub fn new() -> Option<Self> {
        let p = directories::ProjectDirs::from("io.github", "rmhstudios", "STEArMh")?;
        Some(Self {
            config: p.config_dir().to_owned(),
            data: p.data_dir().to_owned(),
            cache: p.cache_dir().to_owned(),
        })
    }

    /// The library early versions of STEArMh installed into. Still scanned
    /// when it exists, so games installed there keep working.
    pub fn legacy_library(&self) -> LibraryFolder {
        LibraryFolder::new(self.data.join("library"))
    }

    /// Where new games are installed unless the user picks another folder:
    /// the official client's own library, so both clients share one set of
    /// games.
    pub fn default_library(&self) -> LibraryFolder {
        self.pick_default(&steam_install_candidates())
    }

    fn pick_default(&self, candidates: &[PathBuf]) -> LibraryFolder {
        // An existing Steam install wins, wherever it is. Otherwise use the
        // place Steam would install to, if we may write there (a standard
        // Windows user cannot create folders under Program Files).
        candidates
            .iter()
            .find(|c| c.join("steamapps").is_dir())
            .or_else(|| {
                candidates
                    .iter()
                    .find(|c| std::fs::create_dir_all(c.join("steamapps")).is_ok())
            })
            .map(LibraryFolder::new)
            .unwrap_or_else(|| self.legacy_library())
    }
}

/// Locations where an existing Steam installation is usually found.
pub fn steam_install_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let home = directories::BaseDirs::new().map(|b| b.home_dir().to_owned());
    if cfg!(target_os = "windows") {
        out.extend(registry_steam_path());
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Ok(pf) = std::env::var(var) {
                out.push(PathBuf::from(pf).join("Steam"));
            }
        }
    } else if cfg!(target_os = "macos") {
        if let Some(h) = &home {
            out.push(h.join("Library/Application Support/Steam"));
        }
    } else if let Some(h) = &home {
        out.push(h.join(".local/share/Steam"));
        out.push(h.join(".steam/steam"));
        out.push(h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        out.push(h.join("snap/steam/common/.local/share/Steam"));
    }
    out
}

/// The install path the Windows Steam client records in the registry, which
/// covers installs outside Program Files.
#[cfg(target_os = "windows")]
fn registry_steam_path() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let path = text.split_once("REG_SZ")?.1.lines().next()?.trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

#[cfg(not(target_os = "windows"))]
fn registry_steam_path() -> Option<PathBuf> {
    None
}

/// Reads `steamapps/libraryfolders.vdf` from a Steam install.
pub fn read_library_folders(steam_root: &Path) -> Result<Vec<LibraryFolder>, Error> {
    let path = steam_root.join("steamapps").join("libraryfolders.vdf");
    let text = std::fs::read_to_string(&path)?;
    let kv = stearmh_vdf::parse_text(&text).map_err(|source| Error::Vdf {
        path: path.clone(),
        source,
    })?;
    let root = kv
        .obj("libraryfolders")
        .or_else(|| kv.obj("LibraryFolders"))
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for (key, value) in root.iter() {
        if key.parse::<u32>().is_err() {
            continue;
        }
        let p = match value {
            Value::Object(o) => o.str("path").map(PathBuf::from),
            Value::String(s) => Some(PathBuf::from(s)),
            _ => None,
        };
        if let Some(p) = p {
            out.push(LibraryFolder::new(p));
        }
    }
    Ok(out)
}

/// Every library folder STEArMh should look at: its own plus any Steam libraries found.
pub fn discover_libraries(dirs: &Dirs, extra: &[PathBuf]) -> Vec<LibraryFolder> {
    // The default comes first: it is where new games go.
    let mut libs = vec![dirs.default_library()];
    let legacy = dirs.legacy_library();
    if legacy.steamapps().is_dir() {
        libs.push(legacy);
    }
    libs.extend(extra.iter().cloned().map(LibraryFolder::new));
    for root in steam_install_candidates() {
        if root.join("steamapps").is_dir() {
            libs.push(LibraryFolder::new(&root));
            if let Ok(more) = read_library_folders(&root) {
                libs.extend(more);
            }
        }
    }
    // De-duplicate by canonical path.
    let mut seen = std::collections::HashSet::new();
    libs.retain(|l| seen.insert(std::fs::canonicalize(&l.path).unwrap_or_else(|_| l.path.clone())));
    libs
}

/// "Steamworks Common Redistributables", which the official client lists as if
/// it were a game.
const REDISTRIBUTABLES: u32 = 228_980;

/// Scans libraries for installed apps. The first library that has an app wins.
pub fn scan(libraries: &[LibraryFolder]) -> BTreeMap<u32, InstalledApp> {
    let mut apps = BTreeMap::new();
    for lib in libraries {
        let Ok(entries) = std::fs::read_dir(lib.steamapps()) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(kv) = stearmh_vdf::parse_text(&text) else {
                tracing::warn!(path = %entry.path().display(), "unreadable app manifest");
                continue;
            };
            if let Some(app) = InstalledApp::from_manifest(&kv, lib)
                && app.app_id != REDISTRIBUTABLES
            {
                apps.entry(app.app_id).or_insert(app);
            }
        }
    }
    apps
}

/// Writes (atomically) the app manifest for an installed app.
pub fn write_manifest(app: &InstalledApp) -> Result<(), Error> {
    let dir = app.library.steamapps();
    std::fs::create_dir_all(&dir)?;
    let path = app.library.manifest_path(app.app_id);
    let tmp = path.with_extension("acf.tmp");
    std::fs::write(&tmp, app.to_manifest())?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

/// Sums file sizes under `path` (not following symlinks).
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![path.to_owned()];
    while let Some(p) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&p) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                total += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    total
}

/// Removes an installed app's files and manifest.
///
/// Refuses to delete anything that is not a direct child of the library's
/// `steamapps/common` directory, so a corrupted manifest can never cause a
/// recursive delete elsewhere on disk.
pub fn uninstall(app: &InstalledApp) -> Result<(), Error> {
    let common =
        std::fs::canonicalize(app.library.common()).unwrap_or_else(|_| app.library.common());
    let target = app.path();
    if app.install_dir.is_empty()
        || app.install_dir.contains(['/', '\\'])
        || app.install_dir == ".."
        || app.install_dir == "."
    {
        return Err(Error::Invalid(format!(
            "refusing to uninstall suspicious directory {:?}",
            app.install_dir
        )));
    }
    if target.exists() {
        let canonical = std::fs::canonicalize(&target)?;
        if canonical.parent() != Some(common.as_path()) {
            return Err(Error::Invalid(
                "install directory is outside the library".into(),
            ));
        }
        std::fs::remove_dir_all(&canonical)?;
    }
    let manifest = app.library.manifest_path(app.app_id);
    if manifest.exists() {
        std::fs::remove_file(manifest)?;
    }
    Ok(())
}

/// A resolved way to start a game.
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub working_dir: PathBuf,
}

/// Splits a Steam launch argument string, honouring double quotes.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

/// Builds a launch spec for an executable path relative to the install dir.
///
/// The executable must resolve inside the install directory.
pub fn launch_spec(
    install_path: &Path,
    executable: &str,
    arguments: &str,
    working_dir: &str,
    user_args: &str,
) -> Result<LaunchSpec, Error> {
    let slashed = executable.replace('\\', "/");
    // Some entries start with a slash or "./"; both mean the install folder.
    let rel = slashed.trim_start_matches(['/', ' ']).trim_end();
    let drive = cfg!(windows) && rel.contains(':');
    if rel.is_empty() || drive || rel.split('/').any(|p| p == "..") {
        return Err(Error::Invalid(
            "launch executable escapes the install directory".into(),
        ));
    }
    let program = install_path.join(rel);
    let wd_rel = working_dir.replace('\\', "/");
    let working_dir =
        if wd_rel.is_empty() || wd_rel.split('/').any(|p| p == "..") || wd_rel.starts_with('/') {
            program.parent().unwrap_or(install_path).to_owned()
        } else {
            install_path.join(wd_rel)
        };
    let mut args = split_args(arguments);
    args.extend(split_args(user_args));
    Ok(LaunchSpec {
        program,
        args,
        working_dir,
    })
}

/// Starts a game. `app_id` is exported as `SteamAppId`/`SteamGameId` like Steam does.
///
/// Games built on Steamworks call `SteamAPI_RestartAppIfNecessary`, which
/// starts the official Steam client and relaunches the game through it unless
/// a `steam_appid.txt` file sits next to the game. That file is Valve's
/// documented way to run a game outside the Steam client, so it is written
/// (when missing) before every launch.
pub fn launch(spec: &LaunchSpec, app_id: u32) -> Result<Child, Error> {
    let program = resolve_program(&spec.program)?;
    write_steam_appid(spec, app_id);
    let mut cmd = Command::new(&program);
    cmd.args(&spec.args)
        .env("SteamAppId", app_id.to_string())
        .env("SteamGameId", app_id.to_string())
        .env("SteamOverlayGameId", app_id.to_string());
    // A wrong working folder in the game's settings must not stop it.
    if spec.working_dir.is_dir() {
        cmd.current_dir(&spec.working_dir);
    } else if let Some(dir) = spec.program.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn().map_err(|e| opening(&program, e))
}

/// Finds the file to start for a launch entry.
///
/// A launch entry on macOS usually names an application bundle, which is a
/// folder; the program is inside it. Entries may also differ from the files
/// on disk in upper and lower case, which matters on Linux and on some Macs.
pub fn resolve_program(path: &Path) -> Result<PathBuf, Error> {
    let missing = || Error::Invalid(format!("Could not find the game at {}.", path.display()));
    let found = match std::fs::metadata(path) {
        Ok(_) => path.to_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let bundle = path.with_file_name(format!(
                "{}.app",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
            ignoring_case(path)
                .or_else(|| ignoring_case(&bundle))
                .ok_or_else(missing)?
        }
        Err(e) => return Err(opening(path, e)),
    };
    let file = if found.is_dir() {
        bundle_program(&found)?
    } else {
        found
    };
    make_runnable(&file);
    Ok(file)
}

/// Says why a program could not be opened. A refusal is not a missing file.
fn opening(path: &Path, e: std::io::Error) -> Error {
    if e.kind() != std::io::ErrorKind::PermissionDenied {
        return Error::Invalid(format!("Could not start {}: {e}", path.display()));
    }
    let hint = if cfg!(target_os = "macos") {
        " In System Settings, open Privacy & Security, then Files & Folders (or Full Disk \
         Access), and allow STEArMh. Then try again."
    } else {
        ""
    };
    Error::Invalid(format!(
        "The system did not let STEArMh open {}.{hint}",
        path.display()
    ))
}

/// The path as it is spelled on disk.
fn ignoring_case(path: &Path) -> Option<PathBuf> {
    if path.exists() {
        return Some(path.to_owned());
    }
    let dir = ignoring_case(path.parent()?)?;
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().to_lowercase() == name)
        .map(|e| e.path())
}

/// The program inside an application bundle.
fn bundle_program(bundle: &Path) -> Result<PathBuf, Error> {
    let dir = bundle.join("Contents/MacOS");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                Error::Invalid(format!("There is no program in {}.", bundle.display()))
            }
            _ => opening(&dir, e),
        })?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let info = std::fs::read(bundle.join("Contents/Info.plist")).unwrap_or_default();
    let named = |name: &str| files.iter().find(|f| f.file_name() == Some(name.as_ref()));
    let declared = plist_string(&info, "CFBundleExecutable");
    let stem = bundle.file_stem().unwrap_or_default().to_string_lossy();
    declared
        .as_deref()
        .and_then(named)
        // A binary Info.plist still holds the name as plain text.
        .or_else(|| {
            let mut hits = files.iter().filter(|f| {
                let name = f.file_name().unwrap_or_default().to_string_lossy();
                let name = name.as_bytes();
                info.starts_with(b"bplist") && info.windows(name.len()).any(|w| w == name)
            });
            hits.next().filter(|_| hits.next().is_none())
        })
        .or_else(|| named(&stem))
        .or_else(|| files.iter().find(|f| f.extension().is_none()))
        .or(files.first())
        .cloned()
        .ok_or_else(|| Error::Invalid(format!("There is no program in {}.", bundle.display())))
}

/// A string from an XML property list.
fn plist_string(plist: &[u8], key: &str) -> Option<String> {
    let text = std::str::from_utf8(plist).ok()?;
    let rest = text.split_once(&format!("<key>{key}</key>"))?.1;
    let value = rest.split_once("<string>")?.1.split_once("</string>")?.0;
    let value = value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    Some(value.trim().to_owned())
}

/// Marks a game's program as one that may run, if that got lost in a copy.
#[cfg(unix)]
fn make_runnable(file: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(meta) = std::fs::metadata(file) else {
        return;
    };
    let mode = meta.permissions().mode();
    if mode & 0o111 == 0 {
        let run = std::fs::Permissions::from_mode(mode | ((mode & 0o444) >> 2));
        if let Err(e) = std::fs::set_permissions(file, run) {
            tracing::warn!("could not make {} runnable: {e}", file.display());
        }
    }
}

#[cfg(not(unix))]
fn make_runnable(_file: &Path) {}

/// Writes `steam_appid.txt` into the game's working directory and next to its
/// executable, where the Steamworks library looks for it. Existing files are
/// left alone; failures are logged, since the game may still start. Nothing is
/// written inside a macOS application: that breaks its signature, and the
/// system asks the user about it. `SteamAppId` is in the environment anyway.
fn write_steam_appid(spec: &LaunchSpec, app_id: u32) {
    let mut dirs = vec![spec.working_dir.clone()];
    if let Some(parent) = spec.program.parent()
        && parent != spec.working_dir
    {
        dirs.push(parent.to_owned());
    }
    let in_bundle = |d: &Path| {
        d.ancestors()
            .any(|a| a.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
    };
    for dir in dirs.into_iter().filter(|d| !in_bundle(d)) {
        let path = dir.join("steam_appid.txt");
        if path.exists() {
            continue;
        }
        if let Err(e) = std::fs::write(&path, format!("{app_id}\n")) {
            tracing::warn!("could not write {}: {e}", path.display());
        }
    }
}

/// User-tunable settings persisted as JSON in the config directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub extra_libraries: Vec<PathBuf>,
    pub store_country: String,
    pub store_language: String,
    pub remember_account: bool,
    pub last_account: Option<String>,
    pub start_minimized: bool,
    pub ui_scale: f32,
    /// The interface skin: "steam", "rmh", "aero" or "apple".
    pub skin: String,
    /// Short transitions for menus and page changes.
    pub animations: bool,
    pub show_offline_friends: bool,
    pub download_parallelism: usize,
    pub launch_options: BTreeMap<u32, String>,
    /// Games pinned to the Favorites group.
    pub favorites: BTreeSet<u32>,
    /// Games hidden from the library.
    pub hidden: BTreeSet<u32>,
    /// The user's own lists of games.
    pub collections: Vec<Collection>,
    /// Library groups the user has folded shut.
    pub collapsed_groups: BTreeSet<String>,
}

/// A named list of games.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub name: String,
    pub apps: BTreeSet<u32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            extra_libraries: Vec::new(),
            store_country: "US".into(),
            store_language: "english".into(),
            remember_account: true,
            last_account: None,
            start_minimized: false,
            ui_scale: 1.0,
            skin: "steam".into(),
            animations: true,
            show_offline_friends: true,
            download_parallelism: 16,
            launch_options: BTreeMap::new(),
            favorites: BTreeSet::new(),
            hidden: BTreeSet::new(),
            collections: Vec::new(),
            collapsed_groups: BTreeSet::new(),
        }
    }
}

impl Settings {
    /// Adds a collection, or returns the existing one with that name.
    pub fn collection_mut(&mut self, name: &str) -> &mut Collection {
        let i = match self.collections.iter().position(|c| c.name == name) {
            Some(i) => i,
            None => {
                self.collections.push(Collection {
                    name: name.to_owned(),
                    ..Default::default()
                });
                self.collections.len() - 1
            }
        };
        &mut self.collections[i]
    }

    fn path(dirs: &Dirs) -> PathBuf {
        dirs.config.join("settings.json")
    }

    pub fn load(dirs: &Dirs) -> Self {
        std::fs::read(Self::path(dirs))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dirs: &Dirs) -> Result<(), Error> {
        std::fs::create_dir_all(&dirs.config)?;
        let tmp = Self::path(dirs).with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).map_err(|e| Error::Invalid(e.to_string()))?,
        )?;
        std::fs::rename(tmp, Self::path(dirs))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_library_prefers_an_existing_steam_install() {
        let root = std::env::temp_dir().join(format!("stearmh-deflib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dirs = Dirs {
            config: root.join("c"),
            data: root.join("d"),
            cache: root.join("k"),
        };
        let (a, b) = (root.join("a/Steam"), root.join("b/Steam"));
        std::fs::create_dir_all(b.join("steamapps")).unwrap();
        let candidates = [a.clone(), b.clone()];
        assert_eq!(dirs.pick_default(&candidates).path, b);
        assert!(!a.exists(), "looking must not create other folders");
        // Without an install, Steam's usual location is created.
        std::fs::remove_dir_all(&b).unwrap();
        assert_eq!(dirs.pick_default(&candidates).path, a);
        assert!(a.join("steamapps").is_dir());
        assert_eq!(dirs.pick_default(&[]), dirs.legacy_library());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn collections_survive_old_and_new_settings_files() {
        let old: Settings = serde_json::from_str(r#"{"skin":"rmh"}"#).unwrap();
        assert!(old.collections.is_empty() && old.animations);
        let mut s = old;
        s.collection_mut("Co-op").apps.insert(620);
        s.collection_mut("Co-op").apps.insert(440);
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.collections.len(), 1);
        assert_eq!(back.collections[0].apps.len(), 2);
    }

    #[test]
    fn writes_steam_appid_without_overwriting() {
        let root = std::env::temp_dir().join(format!("stearmh-appid-{}", std::process::id()));
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(root.join("steam_appid.txt"), "999").unwrap();
        let spec = LaunchSpec {
            program: bin.join("game"),
            args: Vec::new(),
            working_dir: root.clone(),
        };
        write_steam_appid(&spec, 440);
        assert_eq!(
            std::fs::read_to_string(root.join("steam_appid.txt")).unwrap(),
            "999"
        );
        assert_eq!(
            std::fs::read_to_string(bin.join("steam_appid.txt")).unwrap(),
            "440\n"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn sample(lib: &LibraryFolder) -> InstalledApp {
        InstalledApp {
            app_id: 620,
            name: "Portal 2".into(),
            install_dir: "Portal 2".into(),
            library: lib.clone(),
            size_on_disk: 1234,
            build_id: 42,
            state_flags: state::FULLY_INSTALLED,
            last_updated: 1_700_000_000,
            installed_depots: [(621, 999)].into_iter().collect(),
        }
    }

    #[test]
    fn manifest_roundtrip_and_scan() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = LibraryFolder::new(tmp.path());
        let app = sample(&lib);
        write_manifest(&app).unwrap();
        let apps = scan(std::slice::from_ref(&lib));
        assert_eq!(apps.get(&620), Some(&app));
    }

    #[test]
    fn library_folders_vdf() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("steamapps")).unwrap();
        std::fs::write(
            tmp.path().join("steamapps/libraryfolders.vdf"),
            "\"libraryfolders\" { \"0\" { \"path\" \"/a\" } \"1\" { \"path\" \"/b\" } \"contentstatsid\" \"1\" }",
        )
        .unwrap();
        let libs = read_library_folders(tmp.path()).unwrap();
        assert_eq!(
            libs,
            vec![LibraryFolder::new("/a"), LibraryFolder::new("/b")]
        );
    }

    #[test]
    fn uninstall_is_contained() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = LibraryFolder::new(tmp.path());
        let mut app = sample(&lib);
        std::fs::create_dir_all(app.path().join("bin")).unwrap();
        std::fs::write(app.path().join("bin/game"), b"x").unwrap();
        write_manifest(&app).unwrap();
        uninstall(&app).unwrap();
        assert!(!app.path().exists());
        assert!(!lib.manifest_path(620).exists());

        app.install_dir = "../outside".into();
        assert!(uninstall(&app).is_err());
    }

    #[test]
    fn args_and_launch_paths() {
        assert_eq!(
            split_args(r#"-novid "+map ctf 2fort" -w 1920"#),
            vec!["-novid", "+map ctf 2fort", "-w", "1920"]
        );
        let spec = launch_spec(Path::new("/games/x"), "bin\\game.exe", "-a", "", "-b").unwrap();
        assert_eq!(spec.program, Path::new("/games/x/bin/game.exe"));
        assert_eq!(spec.working_dir, Path::new("/games/x/bin"));
        assert_eq!(spec.args, vec!["-a", "-b"]);
        assert!(launch_spec(Path::new("/games/x"), "../../bin/sh", "", "", "").is_err());
        let spec = launch_spec(Path::new("/games/x"), "/Game.app", "", "", "").unwrap();
        assert_eq!(spec.program, Path::new("/games/x/Game.app"));
    }

    fn bundle(root: &Path, name: &str, info: &[u8], files: &[&str]) -> PathBuf {
        let app = root.join(name);
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), info).unwrap();
        for f in files {
            std::fs::write(app.join("Contents/MacOS").join(f), "#!/bin/sh\nexit 0\n").unwrap();
        }
        app
    }

    #[test]
    fn the_program_inside_a_mac_application_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        let xml = b"<plist><dict><key>CFBundleName</key><string>X</string>\
            <key>CFBundleExecutable</key>\n<string>Tom &amp; Co</string></dict></plist>";
        let a = bundle(tmp.path(), "A.app", xml, &["Helper", "Tom & Co"]);
        assert!(resolve_program(&a).unwrap().ends_with("MacOS/Tom & Co"));
        let binary = b"bplist00\xd1\x01\x02_CFBundleExecutableTRun2";
        let b = bundle(tmp.path(), "B.app", binary, &["Helper", "Run2"]);
        assert!(resolve_program(&b).unwrap().ends_with("MacOS/Run2"));
        let c = bundle(tmp.path(), "C.app", b"", &["C", "crash"]);
        assert!(resolve_program(&c).unwrap().ends_with("MacOS/C"));
        // The entry may leave the ending out.
        assert!(
            resolve_program(&tmp.path().join("C"))
                .unwrap()
                .ends_with("MacOS/C")
        );
        std::fs::create_dir_all(tmp.path().join("Empty.app")).unwrap();
        assert!(resolve_program(&tmp.path().join("Empty.app")).is_err());
    }

    #[test]
    fn spelling_may_differ_in_case() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("Bin")).unwrap();
        std::fs::write(tmp.path().join("Bin/Game.sh"), "").unwrap();
        assert!(
            resolve_program(&tmp.path().join("bin/game.SH"))
                .unwrap()
                .is_file()
        );
        let e = resolve_program(&tmp.path().join("bin/other")).unwrap_err();
        assert!(e.to_string().contains("Could not find"));
    }

    #[cfg(unix)]
    #[test]
    fn a_mac_application_starts_and_is_left_untouched() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        // Written without the permission to run, as after some copies.
        let app = bundle(tmp.path(), "Game.app", b"", &["Game"]);
        let spec = launch_spec(tmp.path(), "Game.app", "", "missing", "").unwrap();
        assert!(launch(&spec, 620).unwrap().wait().unwrap().success());
        let program = app.join("Contents/MacOS/Game");
        let mode = std::fs::metadata(&program).unwrap().permissions().mode();
        assert_ne!(mode & 0o100, 0);

        let inner = launch_spec(tmp.path(), "Game.app/Contents/MacOS/Game", "", "", "").unwrap();
        assert!(launch(&inner, 620).unwrap().wait().unwrap().success());
        assert!(!app.join("Contents/MacOS/steam_appid.txt").exists());
    }

    #[test]
    fn a_refusal_is_not_called_missing() {
        let e = opening(
            Path::new("/g/Game"),
            std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        );
        assert!(e.to_string().contains("did not let STEArMh open /g/Game"));
    }
}
