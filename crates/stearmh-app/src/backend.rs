//! The network/IO side of the app. Runs on a Tokio runtime and talks to the UI
//! exclusively through [`Command`]s (UI → backend) and [`Update`]s (backend → UI),
//! so the UI thread never blocks on the network or disk.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui;
use stearmh_library::{Dirs, InstalledApp, LibraryFolder, Settings, arak};
use stearmh_steam::apps::OwnedGame;
use stearmh_steam::auth::{AuthSession, Confirmation, Tokens};
use stearmh_steam::community::{Community, Feed, Found, Hub, Section};
use stearmh_steam::content::{self, CancelToken, Progress, TargetOs};
use stearmh_steam::game::{self, Achievement, Branding, FriendsWhoPlay, NewsItem};
use stearmh_steam::profile::{
    self, BadgesPage, Comments, Files, GroupCard, InventoryApp, Items, Person, Profile, Review,
};
use stearmh_steam::store::{self, AppDetails, SearchItem, StoreFront, StoreLocale};
use stearmh_steam::{
    EChatEntryType, EFriendRelationship, EPersonaState, EResult, Error as SteamError, Event,
    LogonCredentials, Persona, SteamClient, SteamId,
};
use stearmh_vdf::KeyValues;
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::{credentials, windows_games};

/// The message of a download that stopped because the user paused it.
pub const PAUSED: &str = "Paused";

/// Requests from the UI.
#[derive(Debug)]
pub enum Command {
    LoginPassword {
        account: String,
        password: String,
        remember: bool,
    },
    LoginQr,
    SubmitGuardCode(String),
    CancelLogin,
    Resume {
        account: String,
    },
    Logout {
        forget: bool,
    },
    /// Mint a web access token so the embedded store and community pages
    /// are signed in.
    WebSession,
    LoadStoreFront,
    StoreSearch(String),
    LoadAppDetails(u32),
    RefreshLibrary,
    /// Get the official client ready in the background for installed games.
    WarmUpSteam,
    LoadOwnedGames,
    Install {
        app_id: u32,
        library: Option<PathBuf>,
    },
    CancelDownload(u32),
    Uninstall(u32),
    Launch(u32),
    /// The user accepted Apple's licence for D3DMetal, which this game needs.
    AcceptAppleLicence(u32),
    RequestFreeLicense(u32),
    SetPersonaState(EPersonaState),
    SendChat {
        to: SteamId,
        text: String,
    },
    LoadChatHistory(SteamId),
    AddFriend(SteamId),
    RemoveFriend(SteamId),
    SaveSettings(Box<Settings>),
    /// Look up artwork file names for these apps.
    LoadAssets(Vec<u32>),
    /// Load or change part of a profile: whose (`profiles/<id>` or
    /// `id/<name>`), their SteamID once known, and what.
    Profile(String, SteamId, ProfileRequest),
    LoadFeed {
        section: Section,
        recent: bool,
        page: u32,
    },
    LoadHubs,
    SearchHubs(String),
    SearchPeople(String),
    /// Load what a library game page shows: news, achievements, friends.
    LoadGame(u32),
}

/// What the login screen should show.
#[derive(Debug, Clone, PartialEq)]
pub enum LoginStage {
    Idle,
    Working(String),
    /// Steam Guard: `code` is the code type to ask for; `mobile` means the app can approve too.
    Guard {
        code: Option<Confirmation>,
        mobile: bool,
        email_link: bool,
    },
    Qr {
        url: String,
    },
}

/// A chat line for the UI.
#[derive(Debug, Clone)]
pub struct ChatLine {
    pub from: SteamId,
    pub text: String,
    pub timestamp: u32,
}

/// Notifications from the backend.
#[derive(Debug)]
pub enum Update {
    Login(LoginStage),
    LoginError(String),
    LoggedIn {
        steam_id: SteamId,
        account: String,
    },
    PersonaName(String),
    /// A web access token for the embedded Steam pages.
    WebSession {
        steam_id: SteamId,
        access_token: String,
    },
    /// The sign-in choices the backend stored in the settings file.
    RememberedAccount {
        remember: bool,
        account: Option<String>,
    },
    /// Artwork file names for apps, from the store.
    Assets(HashMap<u32, store::ItemAssets>),
    Profile(String, ProfileRequest, Result<ProfileReply, String>),
    Feed {
        section: Section,
        recent: bool,
        page: u32,
        result: Result<Feed, String>,
    },
    Hubs(Vec<Hub>),
    HubResults(String, Result<Vec<Hub>, String>),
    PeopleResults(String, Result<Vec<Found>, String>),
    /// Part of a library game page.
    Game(u32, GamePart),
    /// Session ended. `reconnecting` means STEArMh is trying to restore it.
    Disconnected {
        reason: String,
        reconnecting: bool,
    },
    LoggedOut,
    Toast(String),
    Error(String),
    StoreFront(Result<StoreFront, String>),
    SearchResults(String, Vec<SearchItem>),
    AppDetails(u32, Result<Box<AppDetails>, String>),
    OwnedGames(Vec<OwnedGame>),
    Installed {
        apps: BTreeMap<u32, InstalledApp>,
        libraries: Vec<LibraryFolder>,
    },
    UpdatesAvailable(HashSet<u32>),
    Friends {
        incremental: bool,
        friends: Vec<(SteamId, EFriendRelationship)>,
    },
    Personas(Vec<Persona>),
    Chat {
        friend: SteamId,
        line: ChatLine,
    },
    Typing(SteamId),
    ChatHistory(SteamId, Vec<ChatLine>),
    DownloadStarted {
        app_id: u32,
        name: String,
    },
    DownloadProgress {
        app_id: u32,
        progress: Progress,
    },
    DownloadFinished {
        app_id: u32,
        error: Option<String>,
    },
    GameRunning {
        app_id: u32,
        running: bool,
    },
    /// What is being done to get a game ready, until it is.
    GameStatus {
        app_id: u32,
        text: Option<String>,
    },
    /// A Windows game needs the user to accept Apple's licence for D3DMetal.
    AppleLicence {
        app_id: u32,
        text: String,
    },
}

/// Something a profile page needs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ProfileRequest {
    Main,
    Games,
    Friends,
    Groups,
    Badges(u32),
    Files(FileKind, u32),
    Reviews(u32),
    Inventory,
    Items {
        app_id: u32,
        context: String,
        from: Option<String>,
    },
    Comments {
        start: u64,
        count: u32,
    },
    Aliases,
    PostComment(String),
    DeleteComment(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    Screenshots,
    Artwork,
    Videos,
    Workshop,
    Guides,
}

#[derive(Debug)]
pub enum ProfileReply {
    Main(Box<Profile>),
    Games(Vec<OwnedGame>),
    Friends(Vec<Person>),
    Groups(Vec<GroupCard>),
    Badges(BadgesPage),
    Files(Files),
    Reviews(Vec<Review>, u32),
    Inventory(Vec<InventoryApp>),
    Items(Items),
    Comments(Comments),
    Aliases(Vec<(String, String)>),
}

/// The parts of a library game page, which arrive separately.
#[derive(Debug)]
pub enum GamePart {
    Branding(Box<Branding>, Vec<u32>),
    News(Result<Vec<NewsItem>, String>),
    Friends(FriendsWhoPlay),
    Achievements(Vec<Achievement>),
}

/// UI-side handle for sending commands.
#[derive(Clone)]
pub struct BackendHandle {
    tx: mpsc::UnboundedSender<Command>,
}

impl BackendHandle {
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }
}

pub struct Shared {
    ui_tx: std::sync::mpsc::Sender<Update>,
    egui: egui::Context,
    runtime: tokio::runtime::Handle,
    pub dirs: Dirs,
    settings: Mutex<Settings>,
    client: Mutex<Option<SteamClient>>,
    auth: tokio::sync::Mutex<Option<(AuthSession, bool)>>,
    login_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// (account name, refresh token) for the live session; used to reconnect.
    session_tokens: Mutex<Option<(String, String)>>,
    user_logged_out: std::sync::atomic::AtomicBool,
    downloads: Mutex<HashMap<u32, CancelToken>>,
    appinfo: Mutex<HashMap<u32, KeyValues>>,
    /// The signed-in community site, once there is a web token.
    community: Mutex<Option<Community>>,
    friends: Mutex<HashSet<SteamId>>,
}

pub type S = Arc<Shared>;

impl Shared {
    pub fn emit(&self, u: Update) {
        let _ = self.ui_tx.send(u);
        self.egui.request_repaint();
    }

    fn client(&self) -> Option<SteamClient> {
        self.client
            .lock()
            .expect("client lock")
            .clone()
            .filter(SteamClient::is_connected)
    }

    fn logged_in_client(&self) -> Result<SteamClient, String> {
        self.client()
            .filter(|c| c.session().logged_on)
            .ok_or_else(|| "You are offline. Sign in to Steam to do this.".to_owned())
    }

    fn locale(&self) -> StoreLocale {
        let s = self.settings.lock().expect("settings lock");
        StoreLocale {
            country: s.store_country.clone(),
            language: s.store_language.clone(),
        }
    }

    fn libraries(&self) -> Vec<LibraryFolder> {
        let extra = self
            .settings
            .lock()
            .expect("settings lock")
            .extra_libraries
            .clone();
        let mut libraries = stearmh_library::discover_libraries(&self.dirs, &extra);
        if arak::supported()
            && let Some(home) = arak::home()
        {
            libraries.extend(arak::libraries(&home));
        }
        libraries
    }
}

/// Starts the backend. Returns the command handle and the update receiver.
pub fn spawn(
    runtime: tokio::runtime::Handle,
    egui: egui::Context,
    dirs: Dirs,
    settings: Settings,
) -> (BackendHandle, std::sync::mpsc::Receiver<Update>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (ui_tx, ui_rx) = std::sync::mpsc::channel();
    let shared = Arc::new(Shared {
        ui_tx,
        egui,
        runtime: runtime.clone(),
        dirs,
        settings: Mutex::new(settings),
        client: Mutex::new(None),
        auth: tokio::sync::Mutex::new(None),
        login_task: Mutex::new(None),
        session_tokens: Mutex::new(None),
        community: Mutex::new(None),
        user_logged_out: std::sync::atomic::AtomicBool::new(false),
        downloads: Mutex::new(HashMap::new()),
        appinfo: Mutex::new(HashMap::new()),
        friends: Mutex::new(HashSet::new()),
    });
    runtime.spawn(async move {
        while let Some(cmd) = rx.recv().await {
            let s = shared.clone();
            tokio::spawn(async move { handle(s, cmd).await });
        }
    });
    (BackendHandle { tx }, ui_rx)
}

async fn handle(s: S, cmd: Command) {
    match cmd {
        Command::LoginPassword {
            account,
            password,
            remember,
        } => {
            let task_s = s.clone();
            let task = tokio::spawn(async move {
                if let Err(e) = login_password(&task_s, &account, &password, remember).await {
                    task_s.emit(Update::LoginError(friendly(&e)));
                }
            });
            replace_login_task(&s, task);
        }
        Command::LoginQr => {
            let task_s = s.clone();
            let task = tokio::spawn(async move {
                if let Err(e) = login_qr(&task_s).await {
                    task_s.emit(Update::LoginError(friendly(&e)));
                }
            });
            replace_login_task(&s, task);
        }
        Command::SubmitGuardCode(code) => {
            let guard = s.auth.lock().await;
            if let Some((session, _)) = guard.as_ref() {
                let conf = session
                    .confirmations
                    .iter()
                    .find(|c| c.needs_code())
                    .cloned();
                if let Some(conf) = conf
                    && let Err(e) = session.submit_code(&conf, &code).await
                {
                    s.emit(Update::LoginError(friendly(&e)));
                }
            }
        }
        Command::CancelLogin => {
            if let Some(t) = s.login_task.lock().expect("login lock").take() {
                t.abort();
            }
            *s.auth.lock().await = None;
            s.emit(Update::Login(LoginStage::Idle));
        }
        Command::Resume { account } => {
            let task_s = s.clone();
            let task = tokio::spawn(async move { resume(&task_s, &account).await });
            replace_login_task(&s, task);
        }
        Command::Logout { forget } => {
            s.user_logged_out
                .store(true, std::sync::atomic::Ordering::Release);
            if let Some(c) = s.client.lock().expect("client lock").take() {
                let _ = c.logoff();
            }
            if let Some((account, _)) = s.session_tokens.lock().expect("tokens lock").take()
                && forget
            {
                credentials::delete_refresh_token(&account);
            }
            *s.community.lock().expect("community lock") = None;
            s.emit(Update::LoggedOut);
        }
        Command::WebSession => {
            let tokens = s.session_tokens.lock().expect("tokens lock").clone();
            if let (Ok(client), Some((_, refresh))) = (s.logged_in_client(), tokens) {
                let steam_id = client.steam_id();
                match stearmh_steam::auth::web_access_token(&client, &refresh, steam_id).await {
                    Ok(access_token) => {
                        match Community::new(Some((steam_id, access_token.clone()))) {
                            Ok(c) => *s.community.lock().expect("community lock") = Some(c),
                            Err(e) => tracing::warn!("community sign-in failed: {e}"),
                        }
                        s.emit(Update::WebSession {
                            steam_id,
                            access_token,
                        });
                    }
                    Err(e) => tracing::warn!("web sign-in failed: {e}"),
                }
            }
        }
        Command::LoadStoreFront => {
            let r = store::front_page(&s.locale())
                .await
                .map_err(|e| friendly(&e));
            s.emit(Update::StoreFront(r));
        }
        Command::StoreSearch(term) => match store::search(&term, &s.locale()).await {
            Ok(items) => s.emit(Update::SearchResults(term, items)),
            Err(e) => s.emit(Update::Error(friendly(&e))),
        },
        Command::LoadAppDetails(app_id) => {
            let r = store::app_details(app_id, &s.locale())
                .await
                .map(Box::new)
                .map_err(|e| friendly(&e));
            s.emit(Update::AppDetails(app_id, r));
        }
        Command::RefreshLibrary => refresh_installed(&s).await,
        Command::WarmUpSteam => warm_up_steam(&s).await,
        Command::LoadOwnedGames => load_owned_games(&s).await,
        Command::Install { app_id, library } => install(&s, app_id, library).await,
        Command::CancelDownload(app_id) => {
            if let Some(token) = s.downloads.lock().expect("downloads lock").get(&app_id) {
                token.cancel();
            }
        }
        Command::Uninstall(app_id) => uninstall(&s, app_id).await,
        Command::Launch(app_id) => {
            if let Err(e) = launch(&s, app_id, false).await {
                s.emit(Update::Error(e));
            }
        }
        Command::AcceptAppleLicence(app_id) => {
            if let Err(e) = launch(&s, app_id, true).await {
                s.emit(Update::Error(e));
            }
        }
        Command::RequestFreeLicense(app_id) => match s.logged_in_client() {
            Ok(c) => match c.request_free_license(&[app_id]).await {
                Ok(granted) if granted.contains(&app_id) => {
                    s.emit(Update::Toast("Added to your library.".into()));
                    load_owned_games(&s).await;
                }
                Ok(_) => s.emit(Update::Error(
                    "Steam did not grant a license for this app.".into(),
                )),
                Err(e) => s.emit(Update::Error(friendly(&e))),
            },
            Err(e) => s.emit(Update::Error(e)),
        },
        Command::SetPersonaState(state) => {
            if let Ok(c) = s.logged_in_client() {
                let _ = c.set_persona_state(state);
            }
        }
        Command::SendChat { to, text } => match s.logged_in_client() {
            Ok(c) => match c.send_chat_message(to, &text).await {
                Ok(ts) => {
                    let line = ChatLine {
                        from: c.steam_id(),
                        text,
                        timestamp: ts.max(now()),
                    };
                    s.emit(Update::Chat { friend: to, line });
                }
                Err(e) => s.emit(Update::Error(friendly(&e))),
            },
            Err(e) => s.emit(Update::Error(e)),
        },
        Command::LoadChatHistory(friend) => {
            if let Ok(c) = s.logged_in_client()
                && let Ok(history) = c.chat_history(friend, 50).await
            {
                let lines = history
                    .into_iter()
                    .map(|m| ChatLine {
                        from: m.from,
                        text: m.message,
                        timestamp: m.timestamp,
                    })
                    .collect();
                s.emit(Update::ChatHistory(friend, lines));
            }
        }
        Command::AddFriend(id) => match s.logged_in_client() {
            Ok(c) => match c.add_friend(id).await {
                Ok(()) => s.emit(Update::Toast("Friend request sent.".into())),
                Err(e) => s.emit(Update::Error(friendly(&e))),
            },
            Err(e) => s.emit(Update::Error(e)),
        },
        Command::RemoveFriend(id) => {
            if let Ok(c) = s.logged_in_client() {
                let _ = c.remove_friend(id);
            }
        }
        Command::LoadAssets(ids) => load_assets(&s, ids).await,
        Command::LoadGame(app_id) => load_game(&s, app_id).await,
        Command::Profile(user, id, req) => {
            let r = load_profile(&s, &user, id, req.clone())
                .await
                .map_err(|e| friendly(&e));
            s.emit(Update::Profile(user, req, r));
        }
        Command::LoadFeed {
            section,
            recent,
            page,
        } => {
            let result = match community(&s) {
                Ok(c) => c.feed(section, recent, page).await,
                Err(e) => Err(e),
            };
            s.emit(Update::Feed {
                section,
                recent,
                page,
                result: result.map_err(|e| friendly(&e)),
            });
        }
        Command::LoadHubs => {
            // The page is fine without this list.
            if let Ok(c) = community(&s)
                && let Ok(hubs) = c.popular_hubs().await
            {
                s.emit(Update::Hubs(hubs));
            }
        }
        Command::SearchHubs(term) => {
            let r = match community(&s) {
                Ok(c) => c.search_hubs(&term).await,
                Err(e) => Err(e),
            };
            s.emit(Update::HubResults(term, r.map_err(|e| friendly(&e))));
        }
        Command::SearchPeople(term) => {
            let r = match community(&s) {
                Ok(c) => c.search_people(&term).await,
                Err(e) => Err(e),
            };
            s.emit(Update::PeopleResults(term, r.map_err(|e| friendly(&e))));
        }
        Command::SaveSettings(settings) => {
            if let Err(e) = settings.save(&s.dirs) {
                s.emit(Update::Error(format!("Could not save settings: {e}")));
            }
            let old = std::mem::replace(&mut *s.settings.lock().expect("settings lock"), *settings);
            let folders_changed =
                old.extra_libraries != s.settings.lock().expect("settings lock").extra_libraries;
            if folders_changed {
                refresh_installed(&s).await;
            }
        }
    }
}

fn replace_login_task(s: &S, task: tokio::task::JoinHandle<()>) {
    if let Some(old) = s.login_task.lock().expect("login lock").replace(task) {
        old.abort();
    }
}

fn now() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or_default()
}

/// Turns protocol errors into the messages Steam's own client shows.
fn friendly(e: &SteamError) -> String {
    match e {
        SteamError::Auth(msg) => msg.clone(),
        SteamError::Logon(EResult::InvalidPassword) | SteamError::Logon(EResult::AccessDenied) => {
            "Your saved sign-in has expired. Please sign in again.".into()
        }
        SteamError::Logon(EResult::ServiceUnavailable | EResult::TryAnotherCM) => {
            "Steam is currently unavailable. Please try again later.".into()
        }
        SteamError::Logon(EResult::RateLimitExceeded) => {
            "Too many sign-in attempts. Please wait and try again.".into()
        }
        SteamError::Timeout => {
            "Steam did not respond in time. Check your connection and try again.".into()
        }
        SteamError::Disconnected | SteamError::Io(_) | SteamError::WebSocket(_) => {
            "Could not connect to Steam. Check your internet connection.".into()
        }
        other => other.to_string(),
    }
}

async fn ensure_client(s: &S) -> Result<SteamClient, SteamError> {
    if let Some(c) = s.client() {
        return Ok(c);
    }
    s.emit(Update::Login(LoginStage::Working(
        "Connecting to Steam…".into(),
    )));
    let c = SteamClient::connect().await?;
    *s.client.lock().expect("client lock") = Some(c.clone());
    Ok(c)
}

async fn login_password(
    s: &S,
    account: &str,
    password: &str,
    remember: bool,
) -> Result<(), SteamError> {
    s.user_logged_out
        .store(false, std::sync::atomic::Ordering::Release);
    let client = ensure_client(s).await?;
    s.emit(Update::Login(LoginStage::Working("Signing in…".into())));
    let guard = credentials::load_guard_data(account);
    let session = AuthSession::with_credentials(&client, account, password, guard).await?;

    let code = session
        .confirmations
        .iter()
        .find(|c| c.needs_code())
        .cloned();
    let mobile = session
        .confirmations
        .contains(&Confirmation::DeviceConfirmation);
    let email_link = session
        .confirmations
        .contains(&Confirmation::EmailConfirmation);
    let trivially_done = session
        .confirmations
        .iter()
        .any(|c| matches!(c, Confirmation::None | Confirmation::MachineToken));
    if !trivially_done {
        s.emit(Update::Login(LoginStage::Guard {
            code,
            mobile,
            email_link,
        }));
    }
    *s.auth.lock().await = Some((session, remember));
    poll_until_done(s, false).await
}

async fn login_qr(s: &S) -> Result<(), SteamError> {
    s.user_logged_out
        .store(false, std::sync::atomic::Ordering::Release);
    let client = ensure_client(s).await?;
    let session = AuthSession::with_qr(&client).await?;
    if let Some(url) = &session.challenge_url {
        s.emit(Update::Login(LoginStage::Qr { url: url.clone() }));
    }
    *s.auth.lock().await = Some((session, true));
    poll_until_done(s, true).await
}

async fn poll_until_done(s: &S, qr: bool) -> Result<(), SteamError> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(300);
    loop {
        let (tokens, remember, interval) = {
            let mut guard = s.auth.lock().await;
            let Some((session, remember)) = guard.as_mut() else {
                return Ok(());
            };
            let before = session.challenge_url.clone();
            let tokens = session.poll().await?;
            if qr
                && session.challenge_url != before
                && let Some(url) = &session.challenge_url
            {
                s.emit(Update::Login(LoginStage::Qr { url: url.clone() }));
            }
            (tokens, *remember, session.interval())
        };
        if let Some(tokens) = tokens {
            *s.auth.lock().await = None;
            return finish_login(s, tokens, remember).await;
        }
        if tokio::time::Instant::now() > deadline {
            *s.auth.lock().await = None;
            return Err(SteamError::Auth(
                "The sign-in request expired. Please try again.".into(),
            ));
        }
        tokio::time::sleep(interval).await;
    }
}

async fn finish_login(s: &S, tokens: Tokens, remember: bool) -> Result<(), SteamError> {
    s.emit(Update::Login(LoginStage::Working("Logging in…".into())));
    let client = ensure_client(s).await?;
    let account = tokens.account_name.clone();
    client
        .logon(&LogonCredentials::RefreshToken {
            account_name: account.clone(),
            refresh_token: tokens.refresh_token.clone(),
        })
        .await?;
    if let Some(guard) = &tokens.guard_data {
        credentials::save_guard_data(&account, guard);
    }
    {
        let mut settings = s.settings.lock().expect("settings lock");
        settings.remember_account = remember;
        settings.last_account = remember.then(|| account.clone());
        let _ = settings.save(&s.dirs);
        s.emit(Update::RememberedAccount {
            remember,
            account: settings.last_account.clone(),
        });
    }
    if remember && !credentials::save_refresh_token(&account, &tokens.refresh_token) {
        s.emit(Update::Toast(
            "No system keychain found: you will need to sign in again next time.".into(),
        ));
    }
    *s.session_tokens.lock().expect("tokens lock") = Some((account.clone(), tokens.refresh_token));
    on_logged_in(s, client, account).await;
    Ok(())
}

async fn resume(s: &S, account: &str) {
    s.user_logged_out
        .store(false, std::sync::atomic::Ordering::Release);
    let Some(token) = credentials::load_refresh_token(account) else {
        s.emit(Update::Login(LoginStage::Idle));
        return;
    };
    let expired =
        stearmh_steam::auth::jwt_expiry(&token).is_some_and(|exp| exp <= u64::from(now()));
    if expired {
        credentials::delete_refresh_token(account);
        s.emit(Update::LoginError(
            "Your saved sign-in has expired. Please sign in again.".into(),
        ));
        return;
    }
    let result = async {
        let client = ensure_client(s).await?;
        s.emit(Update::Login(LoginStage::Working("Logging in…".into())));
        client
            .logon(&LogonCredentials::RefreshToken {
                account_name: account.to_owned(),
                refresh_token: token.clone(),
            })
            .await?;
        Ok::<_, SteamError>(client)
    }
    .await;
    match result {
        Ok(client) => {
            *s.session_tokens.lock().expect("tokens lock") = Some((account.to_owned(), token));
            on_logged_in(s, client, account.to_owned()).await;
        }
        Err(e) => {
            if matches!(
                e,
                SteamError::Logon(
                    EResult::InvalidPassword
                        | EResult::AccessDenied
                        | EResult::Expired
                        | EResult::Revoked
                )
            ) {
                credentials::delete_refresh_token(account);
            }
            s.emit(Update::LoginError(friendly(&e)));
        }
    }
}

async fn on_logged_in(s: &S, client: SteamClient, account: String) {
    info!(steam_id = %client.steam_id(), "logged in");
    let _ = client.set_persona_state(EPersonaState::Online);
    s.emit(Update::LoggedIn {
        steam_id: client.steam_id(),
        account,
    });
    tokio::spawn(event_loop(s.clone(), client.clone()));
    let _ = client.request_personas(&[client.steam_id()]);
    load_owned_games(s).await;
    refresh_installed(s).await;
    check_updates(s).await;
}

async fn event_loop(s: S, client: SteamClient) {
    let mut events = client.events();
    loop {
        let event = match events.recv().await {
            Ok(e) => e,
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            Err(_) => break,
        };
        match event {
            Event::AccountInfo { persona_name, .. } => s.emit(Update::PersonaName(persona_name)),
            Event::FriendsList {
                incremental,
                friends,
            } => {
                {
                    let mut set = s.friends.lock().expect("friends lock");
                    if !incremental {
                        set.clear();
                    }
                    for (id, rel) in &friends {
                        if *rel == EFriendRelationship::None {
                            set.remove(id);
                        } else {
                            set.insert(*id);
                        }
                    }
                }
                let ids: Vec<SteamId> = friends
                    .iter()
                    .filter(|(id, _)| id.is_individual())
                    .map(|(id, _)| *id)
                    .collect();
                let _ = client.request_personas(&ids);
                s.emit(Update::Friends {
                    incremental,
                    friends,
                });
            }
            Event::Personas(p) => s.emit(Update::Personas(p)),
            Event::FriendMessage {
                from,
                kind,
                message,
                timestamp,
                local_echo,
            } => match kind {
                EChatEntryType::ChatMsg if !local_echo => {
                    s.emit(Update::Chat {
                        friend: from,
                        line: ChatLine {
                            from,
                            text: message,
                            timestamp,
                        },
                    });
                }
                EChatEntryType::Typing => s.emit(Update::Typing(from)),
                _ => {}
            },
            Event::LoggedOff { result } => {
                warn!(%result, "logged off by server");
                break;
            }
            Event::Disconnected { reason } => {
                warn!(%reason, "disconnected");
                break;
            }
            Event::Licenses(_) | Event::Notification { .. } => {}
        }
    }
    reconnect(s).await;
}

/// Boxed so the `event_loop -> reconnect -> on_logged_in -> event_loop` cycle has a
/// nameable `Send` type.
fn reconnect(s: S) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
    Box::pin(async move {
        if s.user_logged_out.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let Some((account, token)) = s.session_tokens.lock().expect("tokens lock").clone() else {
            return;
        };
        *s.client.lock().expect("client lock") = None;
        let mut delay = Duration::from_secs(2);
        for attempt in 1..=8 {
            s.emit(Update::Disconnected {
                reason: format!("Connection to Steam lost. Reconnecting (attempt {attempt})…"),
                reconnecting: true,
            });
            tokio::time::sleep(delay).await;
            if s.user_logged_out.load(std::sync::atomic::Ordering::Acquire) {
                return;
            }
            let result = async {
                let c = SteamClient::connect().await?;
                c.logon(&LogonCredentials::RefreshToken {
                    account_name: account.clone(),
                    refresh_token: token.clone(),
                })
                .await?;
                Ok::<_, SteamError>(c)
            }
            .await;
            match result {
                Ok(c) => {
                    *s.client.lock().expect("client lock") = Some(c.clone());
                    on_logged_in(&s, c, account).await;
                    return;
                }
                Err(SteamError::Logon(
                    EResult::InvalidPassword | EResult::AccessDenied | EResult::Revoked,
                )) => break,
                Err(e) => warn!(error = %e, "reconnect failed"),
            }
            delay = (delay * 2).min(Duration::from_secs(60));
        }
        s.emit(Update::Disconnected {
            reason: "Could not reconnect to Steam. You are in offline mode.".into(),
            reconnecting: false,
        });
    })
}

async fn load_owned_games(s: &S) {
    let Ok(client) = s.logged_in_client() else {
        return;
    };
    match client.owned_games(client.steam_id()).await {
        Ok(games) => s.emit(Update::OwnedGames(games)),
        Err(e) => s.emit(Update::Error(format!(
            "Could not load your library: {}",
            friendly(&e)
        ))),
    }
}

/// Resolves artwork file names, answering from the disk cache first so the
/// library paints at once.
async fn load_assets(s: &S, ids: Vec<u32>) {
    const MAX_AGE: Duration = Duration::from_secs(7 * 86_400);
    let path = s.dirs.cache.join("assets.json");
    let mut cached: HashMap<u32, store::ItemAssets> = tokio::fs::read(&path)
        .await
        .ok()
        .and_then(|b| store::ItemAssets::map_from_json(&b))
        .unwrap_or_default();
    let fresh = tokio::fs::metadata(&path)
        .await
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < MAX_AGE);
    let known: HashMap<_, _> = ids
        .iter()
        .filter_map(|id| Some((*id, cached.get(id)?.clone())))
        .collect();
    if !known.is_empty() {
        s.emit(Update::Assets(known));
    }
    let wanted: Vec<u32> = ids
        .into_iter()
        .filter(|id| !fresh || !cached.contains_key(id))
        .collect();
    let mut changed = false;
    for chunk in wanted.chunks(store::ASSET_BATCH) {
        match store::item_assets(chunk, &s.locale()).await {
            Ok(found) => {
                cached.extend(found.clone());
                changed = true;
                s.emit(Update::Assets(found));
            }
            Err(e) => {
                warn!(error = %e, "artwork lookup failed");
                break;
            }
        }
    }
    if changed && let Some(json) = store::ItemAssets::map_to_json(&cached) {
        let _ = tokio::fs::create_dir_all(&s.dirs.cache).await;
        let _ = tokio::fs::write(&path, json).await;
    }
}

/// The community site, signed in when possible.
fn community(s: &S) -> Result<Community, SteamError> {
    match s.community.lock().expect("community lock").clone() {
        Some(c) => Ok(c),
        None => Community::new(None),
    }
}

async fn load_profile(
    s: &S,
    user: &str,
    id: SteamId,
    req: ProfileRequest,
) -> Result<ProfileReply, SteamError> {
    let c = community(s)?;
    let paged = |n: u32| n.to_string();
    Ok(match req {
        ProfileRequest::Main => {
            let html = c.profile_page(user, "", &[]).await?;
            ProfileReply::Main(Box::new(profile::parse(&html)?))
        }
        ProfileRequest::Games => {
            let client = s.logged_in_client().map_err(SteamError::Community)?;
            ProfileReply::Games(client.owned_games(id).await?)
        }
        ProfileRequest::Friends => {
            let html = c.profile_page(user, "friends/", &[]).await?;
            ProfileReply::Friends(profile::parse_friends(&html)?)
        }
        ProfileRequest::Groups => {
            let html = c.profile_page(user, "groups/", &[]).await?;
            ProfileReply::Groups(profile::parse_groups(&html)?)
        }
        ProfileRequest::Badges(page) => {
            let html = c
                .profile_page(user, "badges/", &[("p", &paged(page))])
                .await?;
            ProfileReply::Badges(profile::parse_badges(&html)?)
        }
        ProfileRequest::Files(kind, page) => {
            let page = paged(page);
            let mut query = vec![("p", page.as_str())];
            let section = match kind {
                FileKind::Screenshots => "screenshots/",
                FileKind::Artwork => "images/",
                FileKind::Videos => "videos/",
                FileKind::Workshop => "myworkshopfiles/",
                FileKind::Guides => {
                    query.push(("section", "guides"));
                    "myworkshopfiles/"
                }
            };
            match kind {
                FileKind::Screenshots | FileKind::Artwork => {
                    query.extend([("sort", "newestfirst"), ("view", "imagewall")]);
                }
                FileKind::Workshop => query.push(("numperpage", "30")),
                _ => {}
            }
            let html = c.profile_page(user, section, &query).await?;
            ProfileReply::Files(profile::parse_files(&html)?)
        }
        ProfileRequest::Reviews(page) => {
            let html = c
                .profile_page(user, "recommended/", &[("p", &paged(page))])
                .await?;
            let (list, pages) = profile::parse_reviews(&html)?;
            ProfileReply::Reviews(list, pages)
        }
        ProfileRequest::Inventory => {
            let html = c.profile_page(user, "inventory/", &[]).await?;
            ProfileReply::Inventory(profile::parse_inventory_apps(&html)?)
        }
        ProfileRequest::Items {
            app_id,
            context,
            from,
        } => ProfileReply::Items(c.items(id, app_id, &context, from.as_deref()).await?),
        ProfileRequest::Comments { start, count } => {
            ProfileReply::Comments(c.comments(id, start, count).await?)
        }
        ProfileRequest::Aliases => ProfileReply::Aliases(c.aliases(user).await?),
        ProfileRequest::PostComment(text) => {
            ProfileReply::Comments(c.post_comment(id, &text).await?)
        }
        ProfileRequest::DeleteComment(gid) => {
            ProfileReply::Comments(c.delete_comment(id, &gid).await?)
        }
    })
}

/// Loads the parts of a game page side by side, each shown as it arrives.
async fn load_game(s: &S, app_id: u32) {
    let part = |p| s.emit(Update::Game(app_id, p));
    let branding = async {
        let read = |app: &KeyValues| (Branding::from_appinfo(app_id, app), game::dlc_ids(app));
        // What is on disk comes first, so the page looks right at once.
        let kept = kept_app_info(s, app_id).await.as_ref().map(read);
        if let Some((branding, dlc)) = kept.clone() {
            part(GamePart::Branding(Box::new(branding), dlc));
        }
        let now = app_info(s, &[app_id]).await.get(&app_id).map(read);
        match now {
            Some(now) if kept.as_ref() != Some(&now) => {
                part(GamePart::Branding(Box::new(now.0), now.1));
            }
            // Nothing is known about it; the page need not wait.
            None if kept.is_none() => part(GamePart::Branding(Box::default(), Vec::new())),
            _ => {}
        }
    };
    let news = async {
        let locale = s.locale();
        let r = game::news(app_id, 12, &locale).await;
        part(GamePart::News(r.map_err(|e| friendly(&e))));
    };
    let client = s.logged_in_client().ok();
    let friends = async {
        if let Some(c) = &client
            && let Ok(f) = c.friends_who_play(app_id).await
        {
            part(GamePart::Friends(f));
        }
    };
    let achievements = async {
        if let Some(c) = &client
            && let Ok(a) = c.achievements(app_id).await
        {
            part(GamePart::Achievements(a));
        }
    };
    tokio::join!(branding, news, friends, achievements);
}

async fn refresh_installed(s: &S) {
    let s2 = s.clone();
    let result = tokio::task::spawn_blocking(move || {
        let libs = s2.libraries();
        (stearmh_library::scan(&libs), libs)
    })
    .await;
    if let Ok((apps, libraries)) = result {
        s.emit(Update::Installed { apps, libraries });
    }
}

fn appinfo_cache_path(s: &S, app_id: u32) -> PathBuf {
    s.dirs.cache.join("appinfo").join(format!("{app_id}.vdf"))
}

/// Fetches PICS info (and caches it on disk for offline launching).
async fn app_info(s: &S, ids: &[u32]) -> HashMap<u32, KeyValues> {
    let mut out = HashMap::new();
    if let Ok(client) = s.logged_in_client() {
        for chunk in ids.chunks(50) {
            match client.app_info(chunk).await {
                Ok(map) => {
                    for (id, kv) in map {
                        let path = appinfo_cache_path(s, id);
                        if let Some(dir) = path.parent() {
                            let _ = tokio::fs::create_dir_all(dir).await;
                        }
                        let mut root = KeyValues::new();
                        root.push("appinfo", stearmh_vdf::Value::Object(kv.clone()));
                        let _ = tokio::fs::write(path, root.to_text()).await;
                        s.appinfo
                            .lock()
                            .expect("appinfo lock")
                            .insert(id, kv.clone());
                        out.insert(id, kv);
                    }
                }
                Err(e) => warn!(error = %e, "app info request failed"),
            }
        }
    }
    for &id in ids {
        if out.contains_key(&id) {
            continue;
        }
        if let Some(kv) = kept_app_info(s, id).await {
            out.insert(id, kv);
        }
    }
    out
}

/// PICS info from this session or an earlier one.
async fn kept_app_info(s: &S, id: u32) -> Option<KeyValues> {
    if let Some(kv) = s.appinfo.lock().expect("appinfo lock").get(&id).cloned() {
        return Some(kv);
    }
    let text = tokio::fs::read_to_string(appinfo_cache_path(s, id))
        .await
        .ok()?;
    let kv = stearmh_vdf::parse_text(&text).ok()?;
    kv.obj("appinfo").cloned()
}

async fn check_updates(s: &S) {
    let s2 = s.clone();
    let Ok(installed) =
        tokio::task::spawn_blocking(move || stearmh_library::scan(&s2.libraries())).await
    else {
        return;
    };
    let ids: Vec<u32> = installed.keys().copied().collect();
    if ids.is_empty() {
        return;
    }
    let info = app_info(s, &ids).await;
    let updates: HashSet<u32> = installed
        .values()
        .filter(|app| {
            info.get(&app.app_id)
                .and_then(|kv| kv.u64("depots/branches/public/buildid"))
                .is_some_and(|build| build != app.build_id)
        })
        .map(|a| a.app_id)
        .collect();
    s.emit(Update::UpdatesAvailable(updates));
}

async fn install(s: &S, app_id: u32, library: Option<PathBuf>) {
    let client = match s.logged_in_client() {
        Ok(c) => c,
        Err(e) => return s.emit(Update::Error(e)),
    };
    if s.downloads
        .lock()
        .expect("downloads lock")
        .contains_key(&app_id)
    {
        return;
    }
    let token = CancelToken::default();
    s.downloads
        .lock()
        .expect("downloads lock")
        .insert(app_id, token.clone());

    let result = async {
        let info = app_info(s, &[app_id]).await;
        let app = info
            .get(&app_id)
            .ok_or_else(|| "Steam returned no information for this app.".to_owned())?;
        let existing = stearmh_library::scan(&s.libraries()).remove(&app_id);
        // Where the Windows build goes, if that is the one to install.
        let bottle = match &existing {
            Some(a) if is_in_bottle(a) => Some(a.library.clone()),
            None if arak::supported() && content::mac_needs_windows_build(app) => {
                arak::home().map(|h| arak::install_library(&h))
            }
            _ => None,
        };
        let os = match bottle {
            Some(_) => TargetOs::Windows,
            None => TargetOs::current(),
        };
        let plan =
            content::plan_from_appinfo(app_id, app, os, "public").map_err(|e| e.to_string())?;
        s.emit(Update::DownloadStarted {
            app_id,
            name: plan.name.clone(),
        });

        let arak = match (&bottle, &existing) {
            (Some(_), None) => Some(windows_games::set_up(s, app_id, &token).await?),
            _ => None,
        };

        // Prefer the library that already holds the game, then the requested/default one.
        let lib = existing
            .as_ref()
            .map(|a| a.library.clone())
            .or(bottle)
            .or_else(|| library.map(LibraryFolder::new))
            .unwrap_or_else(|| s.dirs.default_library());
        let mut record = existing.unwrap_or_else(|| InstalledApp {
            app_id,
            name: plan.name.clone(),
            install_dir: plan.install_dir.clone(),
            library: lib.clone(),
            size_on_disk: 0,
            build_id: 0,
            state_flags: 0,
            last_updated: 0,
            installed_depots: BTreeMap::new(),
        });
        // Like Steam, a game stays "fully installed" while it is updated, so
        // it keeps its place in the library.
        let installed_flag = record.state_flags & stearmh_library::state::FULLY_INSTALLED;
        record.state_flags = installed_flag
            | stearmh_library::state::UPDATE_REQUIRED
            | stearmh_library::state::UPDATE_RUNNING;
        stearmh_library::write_manifest(&record).map_err(|e| e.to_string())?;
        // Arak judges games it can see, and nothing is downloaded yet.
        if let Some(arak) = arak
            && windows_games::is_blocked(&arak, app_id).await
        {
            let _ = std::fs::remove_file(record.library.manifest_path(app_id));
            return Err(
                "its anti-cheat only allows Windows PCs, so it cannot run on a Mac.".into(),
            );
        }
        s.emit(Update::GameStatus { app_id, text: None });
        refresh_installed(s).await;

        let (tx, mut rx) = tokio::sync::watch::channel(Progress::default());
        let fwd_s = s.clone();
        let forwarder = tokio::spawn(async move {
            while rx.changed().await.is_ok() {
                let progress = rx.borrow_and_update().clone();
                fwd_s.emit(Update::DownloadProgress { app_id, progress });
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        });
        let dest = record.path();
        let manifests = content::install(&client, &plan, &dest, tx, token.clone()).await;
        let _ = forwarder.await;
        let manifests = match manifests {
            Ok(m) => m,
            Err(e) => {
                record.state_flags = installed_flag
                    | stearmh_library::state::UPDATE_REQUIRED
                    | stearmh_library::state::UPDATE_PAUSED;
                let _ = stearmh_library::write_manifest(&record);
                return Err(if token.is_cancelled() {
                    PAUSED.to_owned()
                } else {
                    e.to_string()
                });
            }
        };

        record.installed_depots = manifests
            .iter()
            .map(|m| (m.depot_id, m.manifest_id))
            .collect();
        record.build_id = plan.build_id;
        record.state_flags = stearmh_library::state::FULLY_INSTALLED;
        record.last_updated = u64::from(now());
        let path = record.path();
        record.size_on_disk = tokio::task::spawn_blocking(move || stearmh_library::dir_size(&path))
            .await
            .unwrap_or(0);
        stearmh_library::write_manifest(&record).map_err(|e| e.to_string())?;
        Ok::<_, String>(())
    }
    .await;

    s.downloads.lock().expect("downloads lock").remove(&app_id);
    s.emit(Update::DownloadFinished {
        app_id,
        error: result.err(),
    });
    refresh_installed(s).await;
    check_updates(s).await;
}

async fn uninstall(s: &S, app_id: u32) {
    let s2 = s.clone();
    let result = tokio::task::spawn_blocking(move || {
        let apps = stearmh_library::scan(&s2.libraries());
        match apps.get(&app_id) {
            Some(app) => stearmh_library::uninstall(app).map_err(|e| e.to_string()),
            None => Err("This game is not installed.".to_owned()),
        }
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(()) => s.emit(Update::Toast("Uninstalled.".into())),
        Err(e) => s.emit(Update::Error(e)),
    }
    refresh_installed(s).await;
}

/// Whether an installed game is a Windows build that runs through Arak.
fn is_in_bottle(app: &InstalledApp) -> bool {
    arak::supported() && arak::home().is_some_and(|h| arak::holds(&h, &app.library))
}

async fn launch(s: &S, app_id: u32, accept_licence: bool) -> Result<(), String> {
    let s2 = s.clone();
    let installed = tokio::task::spawn_blocking(move || stearmh_library::scan(&s2.libraries()))
        .await
        .map_err(|e| e.to_string())?;
    let app = installed
        .get(&app_id)
        .ok_or("This game is not installed.")?
        .clone();
    if is_in_bottle(&app) {
        let result = windows_games::play(s, &app, accept_licence).await;
        load_owned_games(s).await;
        return result;
    }
    let info = app_info(s, &[app_id]).await;
    let options = info
        .get(&app_id)
        .map(content::launch_options)
        .unwrap_or_default();
    let os = TargetOs::current().steam_name();
    let mut fitting: Vec<_> = options
        .iter()
        .filter(|o| {
            o.os.as_deref()
                .is_none_or(|l| l.split(',').any(|x| x.trim() == os))
        })
        .collect();
    if fitting.is_empty() {
        return Err("No launch option is available for this platform.".into());
    }
    if !cfg!(windows) {
        fitting.retain(|o| !o.executable.to_ascii_lowercase().ends_with(".exe"));
        if fitting.is_empty() {
            return Err("This game only runs on Windows.".into());
        }
    }
    fitting.sort_by_key(|o| {
        let usual = matches!(o.kind.as_str(), "default" | "none" | "");
        // An entry for this system beats one that names none.
        (!usual, o.os.is_none())
    });
    let user_args = s
        .settings
        .lock()
        .expect("settings lock")
        .launch_options
        .get(&app_id)
        .cloned()
        .unwrap_or_default();
    let spec = |o: &content::LaunchOption| {
        stearmh_library::launch_spec(
            &app.path(),
            &o.executable,
            &o.arguments,
            &o.working_dir,
            &user_args,
        )
    };
    // Entries for test versions or other processors name files that are not
    // here, so take the first one that is. If none is, say why for the first.
    let option = fitting
        .iter()
        .find(|o| spec(o).is_ok_and(|s| stearmh_library::resolve_program(&s.program).is_ok()))
        .unwrap_or(&fitting[0]);
    let spec = spec(option).map_err(|e| e.to_string())?;
    // Report a missing program before spending time on starting Steam.
    let program = stearmh_library::resolve_program(&spec.program).map_err(|e| e.to_string())?;

    s.emit(Update::GameRunning {
        app_id,
        running: true,
    });
    let steam = prepare_steam(s, app.path(), program).await;
    let mut child = match stearmh_library::launch(&spec, app_id) {
        Ok(child) => child,
        Err(e) => {
            s.emit(Update::GameRunning {
                app_id,
                running: false,
            });
            return Err(e.to_string());
        }
    };

    // The official client reports the game itself. Reporting it from this
    // session too would look like the account playing in two places, which
    // Steam does not allow.
    let report_playing = matches!(steam, SteamService::NotNeeded | SteamService::Missing);
    if report_playing && let Ok(c) = s.logged_in_client() {
        let _ = c.set_games_played(&[app_id]);
    }
    let s2 = s.clone();
    let runtime = s.runtime.clone();
    let started = std::time::Instant::now();
    std::thread::spawn(move || {
        let status = child.wait();
        // A game that cannot use Steam usually quits straight away, often
        // with an error code. Say why instead of failing silently.
        let quick_failure = started.elapsed() < std::time::Duration::from_secs(10)
            && status.as_ref().is_ok_and(|st| !st.success());
        if quick_failure {
            s2.emit(Update::Error(steam.quick_failure_message().into()));
        }
        runtime.spawn(async move {
            if report_playing && let Ok(c) = s2.logged_in_client() {
                let _ = c.set_games_played(&[]);
            }
            s2.emit(Update::GameRunning {
                app_id,
                running: false,
            });
            load_owned_games(&s2).await;
        });
    });
    Ok(())
}

/// What a game about to start can expect from the official Steam client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SteamService {
    /// The game does not use Steamworks.
    NotNeeded,
    Ready,
    NotSignedIn,
    /// The client is not installed or could not be started.
    Missing,
}

impl SteamService {
    fn quick_failure_message(self) -> &'static str {
        match self {
            Self::NotNeeded => "The game closed right after starting.",
            Self::Ready => {
                "The game closed right after starting. Check that the Steam client is \
                 signed in to the account that owns this game."
            }
            Self::NotSignedIn => {
                "This game needs you to be signed in to the Steam client. Press Play again \
                 and sign in with \u{201c}Remember me\u{201d} ticked."
            }
            Self::Missing => {
                "This game needs the official Steam client, which STEArMh runs in the \
                 background. Install it, then press Play again."
            }
        }
    }
}

/// Starts the official client ahead of time if an installed game will need it,
/// so that Play does not have to wait for it.
async fn warm_up_steam(s: &S) {
    use stearmh_library::steam_client::{SteamClient, ships_steamworks};

    let s = s.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let Some(client) = SteamClient::find().filter(|c| !c.is_running()) else {
            return;
        };
        let needed = stearmh_library::scan(&s.libraries())
            .values()
            .any(|a| a.is_fully_installed() && !is_in_bottle(a) && ships_steamworks(&a.path()));
        if needed && let Err(e) = client.ensure_ready() {
            tracing::warn!("could not start Steam: {e}");
        }
    })
    .await;
}

/// Gets the official client running in the background if the game needs it.
///
/// Problems are not fatal: many games treat Steam as optional.
async fn prepare_steam(s: &S, install_path: PathBuf, program: PathBuf) -> SteamService {
    use stearmh_library::steam_client::{Readiness, SteamClient, needs_steam_client};

    let s = s.clone();
    tokio::task::spawn_blocking(move || {
        if !needs_steam_client(&install_path, &program) {
            return SteamService::NotNeeded;
        }
        let Some(client) = SteamClient::find() else {
            return SteamService::Missing;
        };
        if client.needs_sign_in() {
            s.emit(Update::Toast(
                "Sign in to Steam in the window that opens, with \u{201c}Remember me\u{201d} \
                 ticked. Your games need it once; after that it stays hidden."
                    .into(),
            ));
            match client.sign_in() {
                Ok(true) => {}
                Ok(false) => return SteamService::NotSignedIn,
                Err(e) => tracing::warn!("could not open Steam: {e}"),
            }
        }
        match client.ensure_ready() {
            Ok(Readiness::Ready) => SteamService::Ready,
            Ok(Readiness::NotSignedIn) => SteamService::NotSignedIn,
            Err(e) => {
                tracing::warn!("could not start Steam: {e}");
                SteamService::Missing
            }
        }
    })
    .await
    .unwrap_or(SteamService::Missing)
}
