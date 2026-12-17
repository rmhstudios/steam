//! Application state and the main window chrome.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Vec2};
use stearmh_library::{Dirs, InstalledApp, LibraryFolder, Settings};
use stearmh_steam::apps::OwnedGame;
use stearmh_steam::content::Progress;
use stearmh_steam::store::{AppDetails, SearchItem, StoreFront};
use stearmh_steam::{EFriendRelationship, EPersonaState, Persona, SteamId};

use crate::backend::{self, BackendHandle, ChatLine, Command, LoginStage, Update};
use crate::{images, theme, views};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Store,
    Library,
    Community,
    Profile,
    Downloads,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StorePage {
    Home,
    Search(String),
    App(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum LibraryPage {
    Home,
    Game(u32),
}

/// A navigation location, for back/forward.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub tab: Tab,
    pub store: StorePage,
    pub library: LibraryPage,
}

pub struct LoginUi {
    pub account: String,
    pub password: String,
    pub remember: bool,
    pub code: String,
    pub stage: LoginStage,
    pub error: Option<String>,
    pub qr: Option<(String, egui::TextureHandle)>,
}

#[derive(Clone)]
pub struct UserSession {
    pub steam_id: SteamId,
    pub account: String,
    pub persona_name: String,
    pub state: EPersonaState,
}

#[derive(Default)]
pub struct StoreUi {
    pub front: Option<Result<StoreFront, String>>,
    pub search_input: String,
    pub results: Option<(String, Vec<SearchItem>)>,
    pub details: HashMap<u32, Result<Box<AppDetails>, String>>,
    pub featured_index: usize,
    pub screenshot_index: HashMap<u32, usize>,
}

#[derive(Default)]
pub struct LibraryUi {
    pub owned: Vec<OwnedGame>,
    pub owned_loaded: bool,
    pub installed: BTreeMap<u32, InstalledApp>,
    pub libraries: Vec<LibraryFolder>,
    pub updates: HashSet<u32>,
    pub running: HashSet<u32>,
    pub filter: String,
    pub installed_only: bool,
    pub properties_for: Option<u32>,
    pub confirm_uninstall: Option<u32>,
}

#[derive(Default)]
pub struct ChatState {
    pub lines: Vec<ChatLine>,
    pub input: String,
    pub open: bool,
    pub unread: u32,
    pub history_loaded: bool,
    pub typing_until: Option<Instant>,
}

#[derive(Default)]
pub struct FriendsUi {
    pub open: bool,
    pub relationships: BTreeMap<SteamId, EFriendRelationship>,
    pub personas: HashMap<SteamId, Persona>,
    pub chats: BTreeMap<SteamId, ChatState>,
    pub filter: String,
    pub add_input: String,
}

impl FriendsUi {
    pub fn name(&self, id: SteamId) -> String {
        self.personas
            .get(&id)
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| id.steam3())
    }
}

pub struct DownloadUi {
    pub name: String,
    pub progress: Progress,
    pub rate: f64,
    pub last_sample: (Instant, u64),
    pub error: Option<String>,
    pub finished: bool,
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    pub until: Instant,
}

pub struct StearmhApp {
    pub backend: BackendHandle,
    rx: std::sync::mpsc::Receiver<Update>,
    pub dirs: Dirs,
    pub settings: Settings,
    pub login: LoginUi,
    pub session: Option<UserSession>,
    pub offline: Option<String>,
    pub location: Location,
    pub back: Vec<Location>,
    pub forward: Vec<Location>,
    pub store: StoreUi,
    pub library: LibraryUi,
    pub friends: FriendsUi,
    pub downloads: BTreeMap<u32, DownloadUi>,
    pub toasts: Vec<Toast>,
    pub settings_open: bool,
    pub about_open: bool,
    pub settings_draft: Option<Settings>,
    pub web: WebState,
}

/// The embedded Steam web pages (see [`crate::webview`]).
#[derive(Default)]
pub struct WebState {
    /// Whether the platform can host a webview at all.
    pub supported: bool,
    pub pane: Option<crate::webview::WebPane>,
    /// Set when creating the pane failed; the native pages are used instead.
    pub failed: bool,
    /// The location the pane was last pointed at.
    pub shown_for: Option<Location>,
    /// A web session that arrived before the pane existed.
    pub pending_session: Option<(u64, String)>,
}

impl WebState {
    /// Whether the embedded pages are in use (otherwise native fallbacks).
    pub fn active(&self) -> bool {
        self.supported && !self.failed
    }
}

impl StearmhApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        runtime: tokio::runtime::Handle,
        start_offline: bool,
    ) -> Self {
        let dirs = Dirs::new().unwrap_or_else(|| {
            let base = std::env::temp_dir().join("stearmh");
            Dirs {
                config: base.join("config"),
                data: base.join("data"),
                cache: base.join("cache"),
            }
        });
        let settings = Settings::load(&dirs);
        crate::fonts::install(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, settings.ui_scale);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        cc.egui_ctx
            .add_bytes_loader(Arc::new(images::HttpImageLoader::new(
                dirs.cache.join("images"),
                runtime.clone(),
            )));

        let (backend, rx) =
            backend::spawn(runtime, cc.egui_ctx.clone(), dirs.clone(), settings.clone());
        backend.send(Command::LoadStoreFront);
        backend.send(Command::RefreshLibrary);

        let mut login = LoginUi {
            account: settings.last_account.clone().unwrap_or_default(),
            password: String::new(),
            remember: settings.remember_account,
            code: String::new(),
            stage: LoginStage::Idle,
            error: None,
            qr: None,
        };
        if start_offline {
            // Offline mode: browse the store and launch installed games without signing in.
        } else if let Some(account) = settings
            .last_account
            .clone()
            .filter(|_| settings.remember_account)
        {
            login.stage = LoginStage::Working("Logging in…".into());
            backend.send(Command::Resume { account });
        }

        Self {
            backend,
            rx,
            dirs,
            settings,
            login,
            session: None,
            offline: start_offline.then(|| "Offline mode".to_owned()),
            location: Location {
                tab: Tab::Library,
                store: StorePage::Home,
                library: LibraryPage::Home,
            },
            back: Vec::new(),
            forward: Vec::new(),
            store: StoreUi::default(),
            library: LibraryUi::default(),
            friends: FriendsUi::default(),
            downloads: BTreeMap::new(),
            toasts: Vec::new(),
            settings_open: false,
            about_open: false,
            settings_draft: None,
            web: WebState {
                supported: crate::webview::init_platform(),
                ..Default::default()
            },
        }
    }

    pub fn send(&self, cmd: Command) {
        self.backend.send(cmd);
    }

    pub fn navigate(&mut self, to: Location) {
        if to != self.location {
            self.back.push(std::mem::replace(&mut self.location, to));
            self.forward.clear();
        }
    }

    pub fn go_tab(&mut self, tab: Tab) {
        let mut loc = self.location.clone();
        loc.tab = tab;
        self.navigate(loc);
    }

    pub fn open_store_app(&mut self, app_id: u32) {
        if !self.store.details.contains_key(&app_id) {
            self.send(Command::LoadAppDetails(app_id));
        }
        let mut loc = self.location.clone();
        loc.tab = Tab::Store;
        loc.store = StorePage::App(app_id);
        self.navigate(loc);
    }

    pub fn open_library_game(&mut self, app_id: u32) {
        let mut loc = self.location.clone();
        loc.tab = Tab::Library;
        loc.library = LibraryPage::Game(app_id);
        self.navigate(loc);
    }

    pub fn toast(&mut self, text: impl Into<String>, error: bool) {
        let secs = if error { 8 } else { 4 };
        self.toasts.push(Toast {
            text: text.into(),
            error,
            until: Instant::now() + Duration::from_secs(secs),
        });
    }

    pub fn open_chat(&mut self, friend: SteamId) {
        let chat = self.friends.chats.entry(friend).or_default();
        chat.open = true;
        chat.unread = 0;
        if !chat.history_loaded {
            chat.history_loaded = true;
            self.backend.send(Command::LoadChatHistory(friend));
        }
    }

    pub fn game_name(&self, app_id: u32) -> String {
        self.library
            .owned
            .iter()
            .find(|g| g.app_id == app_id)
            .map(|g| g.name.clone())
            .or_else(|| self.library.installed.get(&app_id).map(|a| a.name.clone()))
            .unwrap_or_else(|| format!("App {app_id}"))
    }

    fn handle_updates(&mut self, ctx: &egui::Context) {
        while let Ok(update) = self.rx.try_recv() {
            match update {
                Update::Login(stage) => {
                    if let LoginStage::Qr { url } = &stage
                        && self.login.qr.as_ref().is_none_or(|(u, _)| u != url)
                        && let Some(img) = views::login::qr_image(url)
                    {
                        let tex = ctx.load_texture("login-qr", img, egui::TextureOptions::NEAREST);
                        self.login.qr = Some((url.clone(), tex));
                    }
                    if !matches!(stage, LoginStage::Guard { .. }) {
                        self.login.code.clear();
                    }
                    self.login.error = None;
                    self.login.stage = stage;
                }
                Update::LoginError(e) => {
                    self.login.error = Some(e);
                    if !matches!(self.login.stage, LoginStage::Guard { .. }) {
                        self.login.stage = LoginStage::Idle;
                    }
                }
                Update::LoggedIn { steam_id, account } => {
                    if self.web.active() {
                        self.send(Command::WebSession);
                    }
                    self.login.password.clear();
                    self.login.code.clear();
                    self.login.stage = LoginStage::Idle;
                    self.login.error = None;
                    self.offline = None;
                    let persona_name = self
                        .session
                        .as_ref()
                        .map(|s| s.persona_name.clone())
                        .unwrap_or_else(|| account.clone());
                    self.session = Some(UserSession {
                        steam_id,
                        account,
                        persona_name,
                        state: EPersonaState::Online,
                    });
                }
                Update::PersonaName(name) => {
                    if let Some(s) = &mut self.session {
                        s.persona_name = name;
                    }
                }
                Update::Disconnected {
                    reason,
                    reconnecting,
                } => {
                    self.offline = Some(reason.clone());
                    if !reconnecting {
                        self.toast(reason, true);
                    }
                }
                Update::WebSession {
                    steam_id,
                    access_token,
                } => match &self.web.pane {
                    Some(pane) => pane.sign_in(steam_id.0, &access_token),
                    None => self.web.pending_session = Some((steam_id.0, access_token)),
                },
                Update::LoggedOut => {
                    self.web.pending_session = None;
                    if let Some(pane) = &self.web.pane {
                        pane.sign_out();
                    }
                    self.session = None;
                    self.offline = None;
                    self.library.owned.clear();
                    self.library.owned_loaded = false;
                    self.friends = FriendsUi::default();
                    self.login.stage = LoginStage::Idle;
                }
                Update::Toast(t) => self.toast(t, false),
                Update::Error(e) => self.toast(e, true),
                Update::StoreFront(r) => self.store.front = Some(r),
                Update::SearchResults(term, items) => self.store.results = Some((term, items)),
                Update::AppDetails(id, r) => {
                    self.store.details.insert(id, r);
                }
                Update::OwnedGames(games) => {
                    self.library.owned = games;
                    self.library.owned_loaded = true;
                }
                Update::Installed { apps, libraries } => {
                    self.library.installed = apps;
                    self.library.libraries = libraries;
                }
                Update::UpdatesAvailable(set) => self.library.updates = set,
                Update::Friends {
                    incremental,
                    friends,
                } => {
                    if !incremental {
                        self.friends.relationships.clear();
                    }
                    for (id, rel) in friends {
                        if rel == EFriendRelationship::None {
                            self.friends.relationships.remove(&id);
                        } else {
                            self.friends.relationships.insert(id, rel);
                        }
                    }
                }
                Update::Personas(list) => {
                    for p in list {
                        let entry = self.friends.personas.entry(p.steam_id).or_default();
                        merge_persona(entry, p);
                    }
                    if let Some(s) = &mut self.session
                        && let Some(me) = self.friends.personas.get(&s.steam_id)
                    {
                        if let Some(name) = &me.name {
                            s.persona_name = name.clone();
                        }
                        if let Some(state) = me.state {
                            s.state = state;
                        }
                    }
                }
                Update::Chat { friend, line } => {
                    let me = self.session.as_ref().map(|s| s.steam_id);
                    let chat = self.friends.chats.entry(friend).or_default();
                    if line.from != me.unwrap_or_default() && !chat.open {
                        chat.unread += 1;
                    }
                    chat.typing_until = None;
                    chat.lines.push(line);
                }
                Update::Typing(friend) => {
                    self.friends.chats.entry(friend).or_default().typing_until =
                        Some(Instant::now() + Duration::from_secs(8));
                }
                Update::ChatHistory(friend, lines) => {
                    let chat = self.friends.chats.entry(friend).or_default();
                    let newer: Vec<ChatLine> = std::mem::take(&mut chat.lines);
                    chat.lines = lines;
                    let last = chat.lines.last().map(|l| l.timestamp).unwrap_or_default();
                    chat.lines
                        .extend(newer.into_iter().filter(|l| l.timestamp > last));
                }
                Update::DownloadStarted { app_id, name } => {
                    self.downloads.insert(
                        app_id,
                        DownloadUi {
                            name,
                            progress: Progress::default(),
                            rate: 0.0,
                            last_sample: (Instant::now(), 0),
                            error: None,
                            finished: false,
                        },
                    );
                }
                Update::DownloadProgress { app_id, progress } => {
                    if let Some(d) = self.downloads.get_mut(&app_id) {
                        let (t0, b0) = d.last_sample;
                        let dt = t0.elapsed().as_secs_f64();
                        if dt >= 1.0 {
                            let inst = progress.done_bytes.saturating_sub(b0) as f64 / dt;
                            d.rate = if d.rate == 0.0 {
                                inst
                            } else {
                                d.rate * 0.6 + inst * 0.4
                            };
                            d.last_sample = (Instant::now(), progress.done_bytes);
                        }
                        d.progress = progress;
                    }
                }
                Update::DownloadFinished { app_id, error } => {
                    let name = self.game_name(app_id);
                    if let Some(d) = self.downloads.get_mut(&app_id) {
                        d.finished = true;
                        d.rate = 0.0;
                        d.error = error.clone();
                    }
                    match error {
                        None => self.toast(format!("{name} is ready to play."), false),
                        Some(e) => self.toast(format!("{name}: {e}"), true),
                    }
                }
                Update::GameRunning { app_id, running } => {
                    if running {
                        self.library.running.insert(app_id);
                    } else {
                        self.library.running.remove(&app_id);
                    }
                }
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menu")
            .frame(
                egui::Frame::new()
                    .fill(theme::TITLE_BAR)
                    .inner_margin(Margin::symmetric(8, 4)),
            )
            .show(ui, |ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button("STEArMh", |ui| {
                        if ui.button("Settings").clicked() {
                            self.settings_draft = Some(self.settings.clone());
                            self.settings_open = true;
                        }
                        if self.session.is_some() {
                            if ui.button("Change Account…").clicked() {
                                self.send(Command::Logout { forget: false });
                            }
                            if ui.button("Sign Out").clicked() {
                                self.send(Command::Logout { forget: true });
                            }
                        }
                        ui.separator();
                        if ui.button("Exit").clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button("View", |ui| {
                        for (label, tab) in [
                            ("Store", Tab::Store),
                            ("Library", Tab::Library),
                            ("Community", Tab::Community),
                            ("Downloads", Tab::Downloads),
                        ] {
                            if ui.button(label).clicked() {
                                self.go_tab(tab);
                            }
                        }
                        ui.separator();
                        if ui.button("Friends").clicked() {
                            self.friends.open = true;
                        }
                    });
                    ui.menu_button("Friends", |ui| {
                        if ui.button("View Friends List").clicked() {
                            self.friends.open = true;
                        }
                        ui.separator();
                        for state in [
                            EPersonaState::Online,
                            EPersonaState::Away,
                            EPersonaState::Invisible,
                            EPersonaState::Offline,
                        ] {
                            if ui.button(state.label()).clicked() {
                                self.send(Command::SetPersonaState(state));
                                if let Some(s) = &mut self.session {
                                    s.state = state;
                                }
                            }
                        }
                    });
                    ui.menu_button("Games", |ui| {
                        if ui.button("View Games Library").clicked() {
                            self.go_tab(Tab::Library);
                        }
                        if ui.button("Refresh Library").clicked() {
                            self.send(Command::RefreshLibrary);
                            self.send(Command::LoadOwnedGames);
                        }
                    });
                    ui.menu_button("Help", |ui| {
                        if ui.button("About STEArMh").clicked() {
                            self.about_open = true;
                        }
                        if ui.button("Report a Bug").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(
                                "https://github.com/rmhstudios/steam/issues",
                            ));
                        }
                        if ui.button("Steam Support (web)").clicked() {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab("https://help.steampowered.com/"));
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(s) = &self.session {
                            let color = match s.state {
                                EPersonaState::Offline | EPersonaState::Invisible => theme::OFFLINE,
                                _ => theme::ONLINE,
                            };
                            let avatar = self
                                .friends
                                .personas
                                .get(&s.steam_id)
                                .map(Persona::avatar_url);
                            ui.label(RichText::new(&s.persona_name).color(color));
                            if let Some(url) = avatar {
                                ui.add(
                                    egui::Image::new(url)
                                        .fit_to_exact_size(Vec2::splat(22.0))
                                        .corner_radius(2),
                                );
                            }
                        }
                        if let Some(reason) = &self.offline {
                            ui.label(RichText::new("OFFLINE").color(theme::ERROR))
                                .on_hover_text(reason);
                        }
                    });
                });
            });
    }

    fn nav_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("nav")
            .frame(
                egui::Frame::new()
                    .fill(theme::TITLE_BAR)
                    .inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 4,
                        bottom: 8,
                    }),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // On a Steam web page the arrows drive its history, as in
                    // the official client.
                    let on_web = self.web.pane.as_ref().is_some_and(|p| p.is_visible());
                    let back = ui.add_enabled(
                        on_web || !self.back.is_empty(),
                        egui::Button::new("<").frame(false),
                    );
                    if back.clicked() {
                        if let (true, Some(pane)) = (on_web, &self.web.pane) {
                            pane.back();
                        } else if let Some(prev) = self.back.pop() {
                            self.forward
                                .push(std::mem::replace(&mut self.location, prev));
                        }
                    }
                    let fwd = ui.add_enabled(
                        on_web || !self.forward.is_empty(),
                        egui::Button::new(">").frame(false),
                    );
                    if fwd.clicked() {
                        if let (true, Some(pane)) = (on_web, &self.web.pane) {
                            pane.forward();
                        } else if let Some(next) = self.forward.pop() {
                            self.back.push(std::mem::replace(&mut self.location, next));
                        }
                    }
                    ui.add_space(16.0);
                    let profile_label = self
                        .session
                        .as_ref()
                        .map(|s| s.persona_name.to_uppercase())
                        .unwrap_or_else(|| "PROFILE".into());
                    for (label, tab) in [
                        ("STORE".to_owned(), Tab::Store),
                        ("LIBRARY".to_owned(), Tab::Library),
                        ("COMMUNITY".to_owned(), Tab::Community),
                        (profile_label, Tab::Profile),
                    ] {
                        let active = self.location.tab == tab;
                        let font = crate::fonts::font(18.0, crate::fonts::Weight::Medium);
                        let width = ui
                            .painter()
                            .layout_no_wrap(label.clone(), font.clone(), theme::NAV_TEXT)
                            .size()
                            .x
                            + 0.6 * label.chars().count() as f32;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(width, 26.0), egui::Sense::click());
                        let color = if active {
                            theme::ACCENT
                        } else if resp.hovered() {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::NAV_TEXT
                        };
                        let mut job = egui::text::LayoutJob::default();
                        job.append(
                            &label,
                            0.0,
                            egui::TextFormat {
                                font_id: font,
                                color,
                                extra_letter_spacing: 0.6,
                                ..Default::default()
                            },
                        );
                        let galley = ui.painter().layout_job(job);
                        let pos = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
                        ui.painter().galley(pos, galley, color);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            if tab == Tab::Store && self.location.tab == Tab::Store {
                                let mut loc = self.location.clone();
                                loc.store = StorePage::Home;
                                self.navigate(loc);
                            } else {
                                self.go_tab(tab);
                            }
                        }
                        ui.add_space(14.0);
                    }
                });
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(theme::TITLE_BAR)
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0x23, 0x28, 0x31)))
                    .inner_margin(Margin::symmetric(12, 7)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let flat = |text: String| {
                        egui::Button::new(RichText::new(text).size(13.0).color(theme::NAV_TEXT))
                            .frame(false)
                    };
                    if ui
                        .add(flat("+  Add a Game".into()))
                        .on_hover_text("Find games in the Store")
                        .clicked()
                    {
                        self.go_tab(Tab::Store);
                    }
                    let download_text = match self.downloads.values().find(|d| !d.finished) {
                        Some(d) => format!(
                            "DOWNLOADING  {}  {:.0}%",
                            d.name,
                            fraction(&d.progress) * 100.0
                        ),
                        None => "Manage Downloads".into(),
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let unread: u32 = self.friends.chats.values().map(|c| c.unread).sum();
                        let label = if unread > 0 {
                            format!("Friends & Chat ({unread})")
                        } else {
                            "Friends & Chat".into()
                        };
                        if ui.add(flat(label)).clicked() {
                            self.friends.open = !self.friends.open;
                        }
                        let center = ui.available_width() / 2.0 - 110.0;
                        ui.add_space(center.max(0.0));
                        if ui.add(flat(download_text)).clicked() {
                            self.go_tab(Tab::Downloads);
                        }
                    });
                });
            });
    }

    /// The Steam web page for the current location.
    fn web_url(&self) -> String {
        match (&self.location.tab, &self.location.store) {
            (Tab::Store, StorePage::App(id)) => format!("https://store.steampowered.com/app/{id}/"),
            (Tab::Store, StorePage::Search(term)) => format!(
                "https://store.steampowered.com/search/?term={}",
                url::form_urlencoded::byte_serialize(term.as_bytes()).collect::<String>()
            ),
            (Tab::Community, _) => "https://steamcommunity.com/".into(),
            (Tab::Profile, _) => match &self.session {
                Some(s) => format!("https://steamcommunity.com/profiles/{}/", s.steam_id.0),
                None => "https://steamcommunity.com/".into(),
            },
            _ => "https://store.steampowered.com/".into(),
        }
    }

    /// Shows the embedded Steam page for the current tab. Returns false when
    /// the webview cannot be used, so the native page is drawn instead.
    fn web_page(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) -> bool {
        if self.web.pane.is_none() {
            let dir = self.dirs.data.join("webview");
            match crate::webview::WebPane::new(frame, &self.web_url(), &dir) {
                Ok(pane) => {
                    if let Some((id, token)) = self.web.pending_session.take() {
                        pane.sign_in(id, &token);
                    }
                    self.web.pane = Some(pane);
                    self.web.shown_for = Some(self.location.clone());
                }
                Err(e) => {
                    tracing::warn!("embedded browser unavailable, using built-in pages: {e}");
                    self.web.failed = true;
                    return false;
                }
            }
        }
        if self.web.shown_for.as_ref() != Some(&self.location) {
            let url = self.web_url();
            if let Some(pane) = &mut self.web.pane {
                pane.navigate(&url);
            }
            self.web.shown_for = Some(self.location.clone());
        }
        // egui menus and dialogs are drawn under the native webview, so it
        // steps aside while one is open.
        let overlay = ui.ctx().any_popup_open()
            || self.settings_open
            || self.about_open
            || self.library.properties_for.is_some()
            || self.library.confirm_uninstall.is_some();
        let ppp = ui.ctx().pixels_per_point();
        let pane = self.web.pane.as_mut().expect("pane created above");
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::STORE_BG))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                if overlay {
                    pane.hide();
                } else {
                    pane.show_at(rect, ppp);
                }
            });
        if cfg!(target_os = "linux") {
            // WebKitGTK only paints and handles input while GTK runs.
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        true
    }

    /// Handles links and requests raised by the embedded pages.
    fn web_events(&mut self, ctx: &egui::Context) {
        let events = self.web.pane.as_ref().map(|p| p.poll()).unwrap_or_default();
        for event in events {
            match event {
                crate::webview::WebEvent::External(url) => {
                    if !url.is_empty() {
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                    }
                }
                crate::webview::WebEvent::SteamLink(link) => self.steam_link(ctx, &link),
            }
        }
    }

    /// Acts on a `steam://` link the way the official client does.
    fn steam_link(&mut self, ctx: &egui::Context, link: &str) {
        let rest = link.trim_start_matches("steam://");
        let (command, arg) = rest.split_once('/').unwrap_or((rest, ""));
        let id = || {
            arg.split(['/', '?'])
                .next()
                .and_then(|x| x.parse::<u32>().ok())
        };
        match command.to_ascii_lowercase().as_str() {
            "openurl" | "openurl_external" => {
                if crate::webview::is_allowed(arg) {
                    let tab = if arg.contains("steamcommunity.com") {
                        Tab::Community
                    } else {
                        Tab::Store
                    };
                    self.go_tab(tab);
                    self.web.shown_for = Some(self.location.clone());
                    if let Some(pane) = &mut self.web.pane {
                        pane.navigate(arg);
                    }
                } else if arg.starts_with("https://") {
                    ctx.open_url(egui::OpenUrl::new_tab(arg));
                }
            }
            "install" => {
                if let Some(app_id) = id() {
                    self.open_library_game(app_id);
                    if !self.library.installed.contains_key(&app_id) {
                        self.send(Command::Install {
                            app_id,
                            library: None,
                        });
                    }
                }
            }
            "run" | "rungameid" | "launch" => {
                if let Some(app_id) = id() {
                    if self.library.installed.contains_key(&app_id) {
                        self.send(Command::Launch(app_id));
                    } else {
                        self.open_library_game(app_id);
                    }
                }
            }
            "store" | "advertise" => {
                if let Some(app_id) = id() {
                    self.open_store_app(app_id);
                }
            }
            "nav" if arg.starts_with("games/details/") => {
                if let Ok(app_id) = arg.trim_start_matches("games/details/").parse::<u32>() {
                    self.open_library_game(app_id);
                }
            }
            "url" if arg.starts_with("StoreAppPage/") => {
                if let Ok(app_id) = arg.trim_start_matches("StoreAppPage/").parse::<u32>() {
                    self.open_store_app(app_id);
                }
            }
            _ => self.toast(
                format!("This Steam link isn't supported yet: {link}"),
                false,
            ),
        }
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|t| t.until > now);
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -48.0))
            .show(ctx, |ui| {
                for t in &self.toasts {
                    let fill = if t.error {
                        Color32::from_rgb(0x5a, 0x22, 0x22)
                    } else {
                        Color32::from_rgb(0x23, 0x3c, 0x51)
                    };
                    theme::card_frame(fill).show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.label(RichText::new(&t.text).color(theme::TEXT_BRIGHT));
                    });
                    ui.add_space(6.0);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

pub fn fraction(p: &Progress) -> f32 {
    if p.total_bytes == 0 {
        0.0
    } else {
        (p.done_bytes as f64 / p.total_bytes as f64) as f32
    }
}

fn merge_persona(into: &mut Persona, p: Persona) {
    into.steam_id = p.steam_id;
    if p.state.is_some() {
        into.state = p.state;
    }
    if p.name.is_some() {
        into.name = p.name;
    }
    if p.avatar_hash.is_some() {
        into.avatar_hash = p.avatar_hash;
    }
    if p.state.is_some() {
        into.game_app_id = p.game_app_id;
        into.game_name = p.game_name;
        into.rich_presence = p.rich_presence;
        into.on_steam_deck = p.on_steam_deck;
    }
    if p.last_logoff.is_some() {
        into.last_logoff = p.last_logoff;
    }
    if p.last_seen_online.is_some() {
        into.last_seen_online = p.last_seen_online;
    }
}

impl eframe::App for StearmhApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_updates(&ctx);

        crate::webview::pump();
        self.web_events(&ctx);
        if self.session.is_none() && self.offline.is_none() {
            if let Some(pane) = &mut self.web.pane {
                pane.hide();
            }
            views::login::show(self, ui);
            self.toasts(&ctx);
            return;
        }

        self.menu_bar(ui);
        self.nav_bar(ui);
        self.status_bar(ui);
        if self.friends.open {
            views::friends::panel(self, ui);
        }
        let web_tab = matches!(
            self.location.tab,
            Tab::Store | Tab::Community | Tab::Profile
        );
        if web_tab && self.web.active() && self.web_page(ui, frame) {
            // The embedded Steam page fills the central panel.
        } else {
            if let Some(pane) = &mut self.web.pane {
                pane.hide();
            }
            match self.location.tab {
                Tab::Store => views::store::show(self, ui),
                Tab::Library => views::library::show(self, ui),
                Tab::Community => views::community::show(self, ui),
                Tab::Profile => views::community::profile(self, ui),
                Tab::Downloads => views::downloads::show(self, ui),
            }
        }
        views::friends::chat_windows(self, &ctx);
        views::settings::window(self, &ctx);
        views::library::dialogs(self, &ctx);
        self.toasts(&ctx);

        if self.downloads.values().any(|d| !d.finished) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}
