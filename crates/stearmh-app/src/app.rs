//! Application state and the main window chrome.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, Margin, RichText, Vec2};
use stearmh_library::{Dirs, InstalledApp, LibraryFolder, Settings};
use stearmh_steam::apps::OwnedGame;
use stearmh_steam::community::{Card, Found, Hub};
use stearmh_steam::content::Progress;
use stearmh_steam::game::{Achievement, Branding, FriendsWhoPlay, NewsItem};
use stearmh_steam::profile::{Comments, Item, Profile};
use stearmh_steam::store::{AppDetails, ItemAssets, SearchItem, StoreFront};
use stearmh_steam::{EFriendRelationship, EPersonaState, Persona, SteamId};

use crate::backend::{
    self, BackendHandle, ChatLine, Command, GamePart, LoginStage, ProfileReply, ProfileRequest,
    Update,
};
use crate::links::{self, Target};
use crate::webview::{self, WebPane};
use crate::{images, theme, views};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    /// Any other store page, such as the wishlist.
    Url(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LibraryPage {
    Home,
    Game(u32),
    Collections,
    Collection(String),
}

/// The community's tabs.
pub use stearmh_steam::community::Section as CommunitySection;

/// Part of a Steam profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ProfileSection {
    #[default]
    Main,
    Activity,
    Games,
    Friends,
    Groups,
    Screenshots,
    Artwork,
    Videos,
    Workshop,
    Reviews,
    Guides,
    Badges,
    Inventory,
    Comments,
}

/// A profile page: whose, and which part.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ProfilePage {
    /// `profiles/<SteamID>` or `id/<name>`; `None` is the signed-in user.
    pub user: Option<String>,
    pub section: ProfileSection,
}

/// A navigation location, for back/forward.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub tab: Tab,
    pub store: StorePage,
    pub library: LibraryPage,
    pub community: CommunitySection,
    pub profile: ProfilePage,
    /// A Steam community web page shown in the tab instead of a native one.
    pub web: Option<String>,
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

/// The visited profiles and what has been loaded of them.
#[derive(Default)]
pub struct ProfileUi {
    pub visited: HashMap<String, ProfileState>,
}

#[derive(Default)]
pub struct ProfileState {
    pub main: Option<Result<Box<Profile>, String>>,
    /// Everything but the front page, by what was asked for.
    pub parts: HashMap<ProfileRequest, Result<ProfileReply, String>>,
    asked: HashSet<ProfileRequest>,
    pub comments: Option<Comments>,
    /// The comment being written, and whether it is being sent.
    pub draft: String,
    pub sending: bool,
    pub filter: String,
    pub games: GameSort,
    pub recent_only: bool,
    /// Page numbers per section.
    pub pages: HashMap<ProfileSection, u32>,
    pub inventory: InventoryUi,
}

#[derive(Default)]
pub struct InventoryUi {
    pub place: Option<(u32, String)>,
    pub items: Vec<Item>,
    pub total: u64,
    pub next: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    pub selected: Option<String>,
}

/// The community page's feed and searches.
#[derive(Default)]
pub struct CommunityUi {
    /// The tab and order the cards belong to.
    pub showing: Option<(CommunitySection, bool)>,
    pub recent: bool,
    pub cards: Vec<Card>,
    pub page: u32,
    pub loading: bool,
    pub ended: bool,
    pub error: Option<String>,
    pub hubs: Option<Vec<Hub>>,
    pub hubs_asked: bool,
    pub hub_term: String,
    pub hub_results: Option<(String, Result<Vec<Hub>, String>)>,
    pub people_term: String,
    pub people_results: Option<(String, Result<Vec<Found>, String>)>,
    /// When a search was last typed in, to wait for a pause.
    pub typed: Option<Instant>,
}

/// The order of the library's game grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameSort {
    #[default]
    Name,
    Playtime,
    LastPlayed,
}

impl GameSort {
    pub const ALL: [GameSort; 3] = [GameSort::Name, GameSort::Playtime, GameSort::LastPlayed];

    pub fn label(self) -> &'static str {
        match self {
            GameSort::Name => "Alphabetical",
            GameSort::Playtime => "Hours Played",
            GameSort::LastPlayed => "Last Played",
        }
    }
}

/// Details of one game, filled in as they arrive.
#[derive(Default)]
pub struct GamePage {
    /// When its artwork was asked for, until the answer is in.
    asked: Option<f64>,
    /// Whether it was loaded, and is still up to date.
    requested: bool,
    pub dlc: Vec<u32>,
    pub news: Option<Result<Vec<NewsItem>, String>>,
    pub friends: Option<FriendsWhoPlay>,
    pub achievements: Option<Vec<Achievement>>,
    pub show_all_achievements: bool,
}

#[derive(Default)]
pub struct LibraryUi {
    pub owned: Vec<OwnedGame>,
    pub owned_loaded: bool,
    pub installed: BTreeMap<u32, InstalledApp>,
    pub libraries: Vec<LibraryFolder>,
    pub updates: HashSet<u32>,
    pub running: HashSet<u32>,
    /// What is being done to get a game ready.
    pub status: HashMap<u32, String>,
    /// Apple's licence for D3DMetal, and the game that waits for it.
    pub apple_licence: Option<(u32, String)>,
    pub filter: String,
    pub installed_only: bool,
    pub sort: GameSort,
    pub properties_for: Option<u32>,
    pub confirm_uninstall: Option<u32>,
    /// Artwork file names from the store.
    pub assets: HashMap<u32, ItemAssets>,
    assets_asked: HashSet<u32>,
    /// What the visited game pages show.
    pub pages: HashMap<u32, GamePage>,
    /// Hero and logo of games, kept for as long as the app runs.
    pub branding: HashMap<u32, Branding>,
    /// The "New collection" dialog: the typed name and the game to add.
    pub new_collection: Option<(String, Option<u32>)>,
    /// The "Rename collection" dialog: the old and new names.
    pub rename_collection: Option<(String, String)>,
    pub confirm_delete_collection: Option<String>,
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
    /// Games about to be opened.
    pub intent: crate::art::Intent,
    pub profiles: ProfileUi,
    pub community: CommunityUi,
    pub friends: FriendsUi,
    pub downloads: BTreeMap<u32, DownloadUi>,
    pub toasts: Vec<Toast>,
    pub settings_open: bool,
    pub about_open: bool,
    pub settings_draft: Option<Settings>,
    pub web: WebState,
    pub nav_menu: views::nav::NavMenu,
}

/// The embedded Steam web pages (see [`crate::webview`]).
#[derive(Default)]
pub struct WebState {
    /// Whether the platform can host a webview at all.
    pub supported: bool,
    /// Set when creating a pane failed; the native pages are used instead.
    pub failed: bool,
    pub store: Option<WebPane>,
    pub community: Option<WebPane>,
    /// Cookies and caches. Declared after the panes, so it is dropped last.
    context: Option<wry::WebContext>,
    /// The web session (SteamID, access token), applied to every new pane.
    pub session: Option<webview::Session>,
    waiting_since: Option<Instant>,
}

impl WebState {
    /// Whether the embedded pages are in use (otherwise native fallbacks).
    pub fn active(&self) -> bool {
        self.supported && !self.failed
    }

    fn panes_mut(&mut self) -> impl Iterator<Item = &mut WebPane> {
        self.store.iter_mut().chain(self.community.iter_mut())
    }

    /// The pane on screen, if any.
    pub fn visible_pane(&self) -> Option<&WebPane> {
        self.store
            .iter()
            .chain(self.community.iter())
            .find(|p| p.is_visible())
    }

    /// Drops the panes, so they are rebuilt with the current skin's styles.
    pub fn rebuild(&mut self) {
        self.store = None;
        self.community = None;
    }
}

impl LibraryUi {
    /// Whether a dialog of the library's is open.
    pub fn dialog_open(&self) -> bool {
        self.properties_for.is_some()
            || self.confirm_uninstall.is_some()
            || self.new_collection.is_some()
            || self.apple_licence.is_some()
            || self.rename_collection.is_some()
            || self.confirm_delete_collection.is_some()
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
        // `STEARMH_SKIN` picks a skin for this run without changing settings.
        let skin = theme::Skin::from_id(
            &std::env::var("STEARMH_SKIN").unwrap_or_else(|_| settings.skin.clone()),
        );
        theme::select(skin);
        theme::set_animations(settings.animations);
        crate::fonts::install(&cc.egui_ctx, skin);
        theme::apply(&cc.egui_ctx, settings.ui_scale);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        // Keep decoded artwork on the graphics card only.
        cc.egui_ctx.options_mut(|o| o.reduce_texture_memory = true);
        cc.egui_ctx
            .add_bytes_loader(Arc::new(images::HttpImageLoader::new(
                dirs.cache.join("images"),
                runtime.clone(),
            )));

        let (backend, rx) =
            backend::spawn(runtime, cc.egui_ctx.clone(), dirs.clone(), settings.clone());
        backend.send(Command::LoadStoreFront);
        backend.send(Command::RefreshLibrary);
        if !start_offline {
            backend.send(Command::WarmUpSteam);
        }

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
                community: CommunitySection::All,
                profile: ProfilePage::default(),
                web: None,
            },
            back: Vec::new(),
            forward: Vec::new(),
            store: StoreUi::default(),
            library: LibraryUi::default(),
            intent: crate::art::Intent::default(),
            profiles: ProfileUi::default(),
            community: CommunityUi::default(),
            friends: FriendsUi::default(),
            downloads: BTreeMap::new(),
            toasts: Vec::new(),
            settings_open: false,
            about_open: false,
            settings_draft: None,
            web: WebState {
                supported: webview::init_platform(),
                ..Default::default()
            },
            nav_menu: Default::default(),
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
        loc.web = None;
        self.navigate(loc);
    }

    pub fn go_back(&mut self) {
        if let Some(prev) = self.back.pop() {
            self.forward
                .push(std::mem::replace(&mut self.location, prev));
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(next) = self.forward.pop() {
            self.back.push(std::mem::replace(&mut self.location, next));
        }
    }

    pub fn open_store_page(&mut self, page: StorePage) {
        let mut loc = self.location.clone();
        loc.tab = Tab::Store;
        loc.store = page;
        loc.web = None;
        if loc == self.location {
            // Already there by name, but the page may have been browsed away.
            let url = self.store_url();
            if let Some(pane) = &mut self.web.store {
                pane.load(&url);
            }
        }
        self.navigate(loc);
    }

    /// Shows a community web page in `tab`.
    pub fn open_web(&mut self, tab: Tab, url: &str) {
        if !self.web.active() {
            let _ = open::that_detached(url);
            return;
        }
        let mut loc = self.location.clone();
        loc.tab = tab;
        loc.web = Some(url.to_owned());
        if loc == self.location
            && let Some(pane) = &mut self.web.community
        {
            pane.load(url);
        }
        self.navigate(loc);
    }

    /// Follows any link: Steam addresses open their native page or an
    /// embedded one, everything else opens in the system browser.
    pub fn open_url(&mut self, ctx: &egui::Context, url: &str) {
        match links::target(url) {
            Some(Target::StoreHome) => self.open_store_page(StorePage::Home),
            Some(Target::StoreApp(id)) => self.open_store_app(id),
            Some(Target::StoreWeb) if self.web.active() => {
                self.open_store_page(StorePage::Url(url.to_owned()));
            }
            Some(Target::CommunityHome) => self.open_community(CommunitySection::All),
            Some(Target::Profile(user, section)) => {
                let me = self
                    .session
                    .as_ref()
                    .is_some_and(|s| user == format!("profiles/{}", s.steam_id.0));
                self.open_profile((!me).then_some(user), section);
            }
            Some(Target::CommunityWeb | Target::OtherSteam) if self.web.active() => {
                self.open_web(Tab::Community, url);
            }
            _ if url.starts_with("https://") || url.starts_with("http://") => {
                ctx.open_url(egui::OpenUrl::new_tab(url));
            }
            _ => {}
        }
    }

    pub fn open_library_page(&mut self, page: LibraryPage) {
        let mut loc = self.location.clone();
        loc.tab = Tab::Library;
        loc.library = page;
        self.navigate(loc);
    }

    pub fn open_community(&mut self, section: CommunitySection) {
        let mut loc = self.location.clone();
        loc.tab = Tab::Community;
        loc.community = section;
        loc.web = None;
        self.navigate(loc);
    }

    /// Opens a profile page; `user` is `profiles/<SteamID>` or `id/<name>`,
    /// or `None` for the signed-in user.
    pub fn open_profile(&mut self, user: Option<String>, section: ProfileSection) {
        // The activity feed is the one part only the site has.
        if section == ProfileSection::Activity {
            let user = user.clone().or_else(|| {
                self.session
                    .as_ref()
                    .map(|s| format!("profiles/{}", s.steam_id.0))
            });
            if let Some(user) = user {
                let path = views::profile::web_path(section);
                self.open_web(
                    Tab::Profile,
                    &format!("https://steamcommunity.com/{user}/{path}"),
                );
                return;
            }
        }
        let mut loc = self.location.clone();
        loc.tab = Tab::Profile;
        loc.profile = ProfilePage { user, section };
        loc.web = None;
        self.navigate(loc);
    }

    pub fn save_settings(&self) {
        self.send(Command::SaveSettings(Box::new(self.settings.clone())));
    }

    /// Whether a game belongs under "Installed": on disk, or on its way there.
    pub fn is_installed(&self, app_id: u32) -> bool {
        self.library.installed.contains_key(&app_id)
            || self.downloads.get(&app_id).is_some_and(|d| !d.finished)
    }

    /// Asks for part of a profile once. The front page comes first, since
    /// it tells whose profile it is.
    pub fn want_profile(&mut self, user: &str, req: ProfileRequest) {
        let state = self.profiles.visited.entry(user.to_owned()).or_default();
        let id = match (&state.main, &req) {
            (_, ProfileRequest::Main) => stearmh_steam::SteamId::default(),
            (Some(Ok(p)), _) => p.steam_id,
            _ => return,
        };
        // Pages of comments and changes are asked for every time.
        let again = matches!(
            req,
            ProfileRequest::Comments { .. }
                | ProfileRequest::PostComment(_)
                | ProfileRequest::DeleteComment(_)
                | ProfileRequest::Items { .. }
        );
        if again || state.asked.insert(req.clone()) {
            self.send(Command::Profile(user.to_owned(), id, req));
        }
    }

    /// Forgets part of a profile so it is asked for again.
    pub fn forget_profile(&mut self, user: &str) {
        self.profiles.visited.remove(user);
    }

    fn profile_reply(
        &mut self,
        user: String,
        req: ProfileRequest,
        reply: Result<ProfileReply, String>,
    ) {
        let Some(state) = self.profiles.visited.get_mut(&user) else {
            return;
        };
        let mut problem = None;
        match (req, reply) {
            (ProfileRequest::Main, Ok(ProfileReply::Main(p))) => {
                state.comments.clone_from(&p.comments);
                state.main = Some(Ok(p));
            }
            (ProfileRequest::Main, Err(e)) => state.main = Some(Err(e)),
            (ProfileRequest::PostComment(_), r) => {
                state.sending = false;
                match r {
                    Ok(ProfileReply::Comments(c)) => {
                        state.draft.clear();
                        state.comments = Some(c);
                    }
                    Err(e) => problem = Some(e),
                    Ok(_) => {}
                }
            }
            (
                ProfileRequest::DeleteComment(_) | ProfileRequest::Comments { .. },
                Ok(ProfileReply::Comments(c)),
            ) => state.comments = Some(c),
            (ProfileRequest::DeleteComment(_) | ProfileRequest::Comments { .. }, Err(e)) => {
                problem = Some(e);
            }
            (
                ProfileRequest::Items {
                    app_id, context, ..
                },
                r,
            ) => {
                let inv = &mut state.inventory;
                if inv.place == Some((app_id, context)) {
                    inv.loading = false;
                    match r {
                        Ok(ProfileReply::Items(items)) => {
                            inv.items.extend(items.list);
                            inv.total = items.total;
                            inv.next = items.next;
                        }
                        Err(e) => inv.error = Some(e),
                        Ok(_) => {}
                    }
                }
            }
            (req, r) => {
                state.parts.insert(req, r);
            }
        }
        if let Some(e) = problem {
            self.toast(e, true);
        }
    }

    /// Starts loading a game page's details on the first visit.
    pub fn want_game_page(&mut self, app_id: u32) {
        let known = self.library.pages.get(&app_id);
        if known.is_some_and(|p| p.requested) {
            return;
        }
        // A page that is out of date keeps showing what it has meanwhile.
        let page = self.library.pages.entry(app_id).or_default();
        page.requested = true;
        self.send(Command::LoadGame(app_id));
    }

    /// Whether a game's own artwork is known, or has been waited for long
    /// enough to go on without it.
    pub fn branding_settled(&mut self, ctx: &egui::Context, app_id: u32) -> bool {
        const PATIENCE: f64 = 1.2;
        if self.library.branding.contains_key(&app_id) {
            return true;
        }
        let now = ctx.input(|i| i.time);
        let page = self.library.pages.entry(app_id).or_default();
        let waited = now - *page.asked.get_or_insert(now);
        if waited < PATIENCE {
            ctx.request_repaint_after(Duration::from_secs_f64(PATIENCE - waited));
        }
        waited >= PATIENCE
    }

    /// Asks the store for artwork names of any app not asked about yet.
    pub fn want_assets(&mut self, ids: impl IntoIterator<Item = u32>) {
        let new: Vec<u32> = ids
            .into_iter()
            .filter(|id| self.library.assets_asked.insert(*id))
            .collect();
        if !new.is_empty() {
            self.send(Command::LoadAssets(new));
        }
    }

    pub fn open_store_app(&mut self, app_id: u32) {
        if !self.store.details.contains_key(&app_id) {
            self.send(Command::LoadAppDetails(app_id));
        }
        self.open_store_page(StorePage::App(app_id));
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
                } => {
                    for pane in self.web.panes_mut() {
                        pane.sign_in(steam_id.0, &access_token);
                    }
                    self.web.session = Some((steam_id.0, access_token));
                    // Signed in, pages show more than they did before.
                    self.profiles.visited.clear();
                }
                Update::LoggedOut => {
                    self.web.session = None;
                    for pane in self.web.panes_mut() {
                        pane.sign_out();
                    }
                    self.session = None;
                    self.offline = None;
                    self.library.owned.clear();
                    self.library.owned_loaded = false;
                    self.friends = FriendsUi::default();
                    self.profiles = ProfileUi::default();
                    self.login.stage = LoginStage::Idle;
                }
                Update::Toast(t) => self.toast(t, false),
                Update::Error(e) => self.toast(e, true),
                Update::StoreFront(r) => self.store.front = Some(r),
                Update::SearchResults(term, items) => self.store.results = Some((term, items)),
                Update::AppDetails(id, r) => {
                    self.store.details.insert(id, r);
                }
                Update::RememberedAccount { remember, account } => {
                    self.settings.remember_account = remember;
                    self.settings.last_account = account;
                }
                Update::Profile(user, req, reply) => self.profile_reply(user, req, reply),
                Update::Feed {
                    section,
                    recent,
                    page,
                    result,
                } => {
                    let c = &mut self.community;
                    if c.showing == Some((section, recent)) && page == c.page + 1 {
                        c.loading = false;
                        c.page = page;
                        match result {
                            Ok(feed) => {
                                c.ended = feed.cards.is_empty();
                                c.error = None;
                                // Popular items move between pages.
                                for card in feed.cards {
                                    let seen = card.url.is_some()
                                        && c.cards.iter().any(|o| o.url == card.url);
                                    if !seen {
                                        c.cards.push(card);
                                    }
                                }
                            }
                            Err(e) => {
                                c.page -= 1;
                                c.error = Some(e);
                            }
                        }
                    }
                }
                Update::Hubs(hubs) => self.community.hubs = Some(hubs),
                Update::HubResults(term, r) => self.community.hub_results = Some((term, r)),
                Update::PeopleResults(term, r) => self.community.people_results = Some((term, r)),
                Update::Game(app_id, part) => {
                    let page = self.library.pages.entry(app_id).or_default();
                    match part {
                        GamePart::Branding(b, dlc) => {
                            page.dlc = dlc;
                            self.library.branding.insert(app_id, *b);
                        }
                        GamePart::News(n) => page.news = Some(n),
                        GamePart::Friends(f) => page.friends = Some(f),
                        GamePart::Achievements(a) => page.achievements = Some(a),
                    }
                }
                Update::Assets(found) => self.library.assets.extend(found),
                Update::OwnedGames(games) => {
                    // Signing in or finishing a game changes what game pages
                    // show, so they load afresh on their next visit.
                    for page in self.library.pages.values_mut() {
                        page.requested = false;
                    }
                    self.want_assets(games.iter().map(|g| g.app_id).collect::<Vec<_>>());
                    self.library.owned = games;
                    self.library.owned_loaded = true;
                }
                Update::Installed { apps, libraries } => {
                    self.want_assets(apps.keys().copied().collect::<Vec<_>>());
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
                    self.library.status.remove(&app_id);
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
                        self.library.status.remove(&app_id);
                    }
                }
                Update::GameStatus { app_id, text } => match text {
                    Some(text) => {
                        self.library.status.insert(app_id, text);
                    }
                    None => {
                        self.library.status.remove(&app_id);
                    }
                },
                Update::AppleLicence { app_id, text } => {
                    self.library.apple_licence = Some((app_id, text));
                }
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        theme::bar(
            ui,
            egui::Panel::top("menu"),
            theme::p().menu_bar,
            Margin::symmetric(8, 4),
            false,
            |ui| {
                let config = egui::containers::menu::MenuConfig::new()
                    .style(theme::menu_style as fn(&mut egui::Style));
                egui::MenuBar::new().config(config).ui(ui, |ui| {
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
                                EPersonaState::Offline | EPersonaState::Invisible => {
                                    theme::p().offline
                                }
                                _ => theme::p().online,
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
                            ui.label(RichText::new("OFFLINE").color(theme::p().error))
                                .on_hover_text(reason);
                        }
                    });
                });
            },
        );
    }

    /// The store web page for the current location.
    fn store_url(&self) -> String {
        match &self.location.store {
            StorePage::Home => "https://store.steampowered.com/".into(),
            StorePage::App(id) => format!("https://store.steampowered.com/app/{id}/"),
            StorePage::Search(term) => format!(
                "https://store.steampowered.com/search/?term={}",
                url::form_urlencoded::byte_serialize(term.as_bytes()).collect::<String>()
            ),
            StorePage::Url(url) => url.clone(),
        }
    }

    /// Creates the pane for the store or community, hidden and loading `url`.
    fn make_pane(&mut self, ctx: &egui::Context, frame: &eframe::Frame, store: bool, url: &str) {
        let dir = self.dirs.data.join("webview");
        let context = self
            .web
            .context
            .get_or_insert_with(|| webview::context(&dir));
        let session = self.web.session.as_ref();
        match WebPane::new(frame, ctx, context, url, session, theme::skin()) {
            Ok(pane) if store => self.web.store = Some(pane),
            Ok(pane) => self.web.community = Some(pane),
            Err(e) => {
                tracing::warn!("embedded browser unavailable, using built-in pages: {e}");
                self.web.failed = true;
            }
        }
    }

    /// Loads the store in the background once the app has settled, so the
    /// Store tab opens at once.
    fn prewarm(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.web.active() || self.web.store.is_some() {
            return;
        }
        let waited = self
            .web
            .waiting_since
            .get_or_insert_with(Instant::now)
            .elapsed();
        // The page should be requested signed in, so wait briefly for the
        // web session when there is going to be one.
        let patience = if self.web.session.is_some() || self.session.is_none() {
            Duration::from_millis(800)
        } else {
            Duration::from_secs(6)
        };
        if waited < patience {
            ctx.request_repaint_after(patience - waited);
            return;
        }
        let url = self.store_url();
        self.make_pane(ctx, frame, true, &url);
    }

    /// Shows the embedded Steam page for the current tab. Returns false when
    /// the webview cannot be used, so the native page is drawn instead.
    fn web_page(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) -> bool {
        let store = self.location.tab == Tab::Store;
        let url = match &self.location.web {
            Some(url) if !store => url.clone(),
            _ => self.store_url(),
        };
        let missing = if store {
            self.web.store.is_none()
        } else {
            self.web.community.is_none()
        };
        if missing {
            self.make_pane(ui.ctx(), frame, store, &url);
        }
        // egui menus and dialogs are drawn under the native webview, so it
        // steps aside while one is open.
        let overlay = ui.ctx().any_popup_open()
            || self.settings_open
            || self.about_open
            || self.library.dialog_open();
        let ppp = ui.ctx().pixels_per_point();
        let (pane, other) = if store {
            (&mut self.web.store, &mut self.web.community)
        } else {
            (&mut self.web.community, &mut self.web.store)
        };
        let Some(pane) = pane else {
            return false;
        };
        pane.navigate(&url);
        if let Some(other) = other {
            other.hide();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::p().store_bg))
            .show(ui, |ui| {
                // Skins with a backdrop frame the page with a margin.
                let rect = ui.max_rect().shrink(theme::page_inset());
                if overlay {
                    pane.hide();
                } else {
                    pane.show_at(rect, ppp);
                }
            });
        true
    }

    /// Handles links and requests raised by the embedded pages.
    fn web_events(&mut self, ctx: &egui::Context) {
        let events: Vec<_> = self.web.panes_mut().flat_map(|p| p.poll()).collect();
        for event in events {
            match event {
                webview::WebEvent::External(url) => {
                    if !url.is_empty() {
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                    }
                }
                webview::WebEvent::SteamLink(link) => self.steam_link(ctx, &link),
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
            "openurl" | "openurl_external" => self.open_url(ctx, arg),
            // Our own navigation menu, drawn inside the page.
            "stearmh" if arg.starts_with("menu/") => {
                views::nav::follow(self, &arg["menu/".len()..]);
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
                    if self.library.installed.contains_key(&app_id)
                        && !self.library.running.contains(&app_id)
                    {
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
                        theme::p().toast_error
                    } else {
                        theme::p().toast
                    };
                    theme::card_frame(fill).show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.label(RichText::new(&t.text).color(theme::p().text_bright));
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
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // A running game still needs the client.
        if self.library.running.is_empty()
            && let Some(client) = stearmh_library::steam_client::SteamClient::find()
        {
            client.stop_if_started();
        }
        crate::windows_games::finish(&self.dirs);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_updates(&ctx);

        webview::pump();
        self.web_events(&ctx);
        ui.painter()
            .rect_filled(ui.max_rect(), 0, theme::p().library_bg);
        theme::paint_backdrop(ui.painter(), ui.max_rect(), 0.0);
        if self.session.is_none() && self.offline.is_none() {
            for pane in self.web.panes_mut() {
                pane.hide();
            }
            views::login::show(self, ui);
            self.toasts(&ctx);
            return;
        }
        self.prewarm(&ctx, frame);
        views::game::prepare(self, &ctx);

        self.menu_bar(ui);
        views::nav::bar(self, ui);
        views::status::bar(self, ui);
        if self.friends.open {
            views::friends::panel(self, ui);
        }
        let web_tab = match self.location.tab {
            Tab::Store => true,
            Tab::Community | Tab::Profile => self.location.web.is_some(),
            _ => false,
        };
        if web_tab && self.web.active() && self.web_page(ui, frame) {
            // The embedded Steam page fills the central panel.
        } else {
            for pane in self.web.panes_mut() {
                pane.hide();
            }
            let tab = self.location.tab;
            theme::page_transition(ui, "tab", egui::Id::unique(tab), |ui| match tab {
                Tab::Store => views::store::show(self, ui),
                Tab::Library => views::library::show(self, ui),
                Tab::Community => views::community::show(self, ui),
                Tab::Profile => views::profile::show(self, ui),
                Tab::Downloads => views::downloads::show(self, ui),
            });
        }
        if cfg!(target_os = "linux")
            && self
                .web
                .panes_mut()
                .any(|p| p.is_visible() || p.is_loading())
        {
            // WebKitGTK only loads, paints and handles input while GTK runs.
            ctx.request_repaint_after(Duration::from_millis(16));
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
