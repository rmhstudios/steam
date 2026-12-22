//! Embedded Steam web pages.
//!
//! The official client's Store tab is a browser showing
//! store.steampowered.com. STEArMh does the same with the operating system's
//! webview (WebView2, WKWebView or WebKitGTK) instead of a bundled Chromium,
//! so the store, wishlist, cart and checkout are Steam's own. Community pages
//! with no native version (the Market, Workshop, discussions, trade offers)
//! open the same way in the Community tab.
//!
//! To feel quick, the store's pane is created in the background before the
//! Store tab is first opened, its session cookies are set before the first
//! page is requested (so nothing loads twice), and it keeps its page while
//! another tab is showing.
//!
//! Navigation is confined to Valve's web properties. Other links open in the
//! system browser, and `steam://` links are handed back to the app.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::theme::{self, Flyout, Skin};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

/// Hosts the embedded browser may navigate to. Subdomains are included.
const ALLOWED_HOSTS: &[&str] = &[
    "steampowered.com",
    "steamcommunity.com",
    "steamstatic.com",
    "steamusercontent.com",
    "steam-chat.com",
    "steamserver.net",
    "valvesoftware.com",
    "steamdeck.com",
];

/// Something the page asked the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebEvent {
    /// A `steam://` link, e.g. `steam://install/440`.
    SteamLink(String),
    /// A link to a site outside Steam; open it in the system browser.
    External(String),
}

/// Applied to every page: the client has its own top navigation, so the
/// website's global header and "Install Steam" prompts are hidden, as in the
/// official client.
const CLIENT_CSS: &str = "
#global_header, .responsive_header, .header_installsteam_btn,
#footer_spacer.home_page_gutter_spacer { display: none !important; }
html, body { scrollbar-color: #4b5f78 transparent; }
";

/// The RMH Studios skin: warm ink with the dotted grid, burnt-orange accents,
/// pill buttons. Artwork and text colours are left alone so pages stay
/// readable.
const RMH_CSS: &str = r#"
body, body.v6, body.v7, body.responsive_page {
  background-color: #16171a !important;
  background-image: radial-gradient(rgba(239, 238, 234, .07) 1px, transparent 1.2px) !important;
  background-size: 22px 22px !important;
  font-family: "PP Neue Montreal", Inter, system-ui, sans-serif !important;
}
#footer { background: #0f1012 !important; }
a:not([class*="btn"]):not([class*="capsule"]) { color: #f08a5d; }
html, body { scrollbar-color: #b33507 rgba(255, 255, 255, .06) !important; }
.btn_green_steamui > span, .btn_green_steamui, .btn_blue_steamui > span, .btn_blue_steamui {
  background: #b33507 !important; color: #fff !important; border-radius: 999px !important;
}
.discount_pct, .discount_block .discount_pct { background: #b33507 !important; color: #fff !important; }
"#;

/// The Frutiger Aero skin: a deep sky gradient, sky-blue links and glossy
/// Windows 7 buttons.
const AERO_CSS: &str = r#"
body, body.v6, body.v7, body.responsive_page {
  background-color: #0c2f57 !important;
  background-image: radial-gradient(ellipse 1200px 500px at 50% -10%, rgba(140, 210, 255, .55), rgba(140, 210, 255, 0) 70%),
    linear-gradient(180deg, #10508f 0px, #0c3a6c 420px, #0a2a4e 1200px) !important;
  background-attachment: fixed !important;
  font-family: "Segoe UI", Selawik, "Motiva Sans", Arial, sans-serif !important;
}
#footer { background: rgba(6, 26, 50, .85) !important; }
a:not([class*="btn"]):not([class*="capsule"]) { color: #8fd3ff; }
html, body { scrollbar-color: #7cc4f5 rgba(255, 255, 255, .08) !important; }
.btn_green_steamui > span, .btn_green_steamui {
  background: linear-gradient(180deg, #a2e46e 0%, #6fc23d 49%, #4ea520 51%, #3b9a1c 100%) !important;
  color: #fff !important; border-radius: 4px !important;
  box-shadow: inset 0 1px rgba(255, 255, 255, .6), 0 1px 3px rgba(0, 0, 0, .4);
}
.btn_blue_steamui > span, .btn_blue_steamui, .btnv6_blue_hoverfade > span {
  background: linear-gradient(180deg, #8ccdfa 0%, #4aa6ec 49%, #2a84d6 51%, #1c6ec6 100%) !important;
  color: #fff !important; border-radius: 4px !important;
}
.discount_pct, .discount_block .discount_pct { background: #4cb026 !important; color: #fff !important; }
"#;

/// The Apple-style skin: apple.com's dark pages, with system type, blue pill
/// buttons and rounded tiles.
const APPLE_CSS: &str = r#"
body, body.v6, body.v7, body.responsive_page {
  background: #000 !important;
  font-family: "SF Pro Text", -apple-system, BlinkMacSystemFont, Inter, "Helvetica Neue", Arial, sans-serif !important;
  letter-spacing: -.01em;
}
#footer { background: #161617 !important; }
a:not([class*="btn"]):not([class*="capsule"]) { color: #2997ff; }
html, body { scrollbar-color: #6e6e73 transparent !important; }
.btn_green_steamui > span, .btn_green_steamui, .btn_blue_steamui > span, .btn_blue_steamui,
.btnv6_blue_hoverfade > span, .btnv6_blue_hoverfade {
  background: #0071e3 !important; color: #fff !important; border-radius: 980px !important;
  transition: background .2s cubic-bezier(.4, 0, .6, 1);
}
.btn_green_steamui:hover > span, .btn_blue_steamui:hover > span, .btnv6_blue_hoverfade:hover > span {
  background: #0077ed !important;
}
.discount_pct, .discount_block .discount_pct { background: #b64400 !important; color: #fff !important; }
.game_area_purchase_game { background: #1d1d1f !important; border-radius: 18px !important; }
"#;

/// The page script that installs the client and skin styles.
fn client_script(skin: Skin) -> String {
    let skin_css = match skin {
        Skin::Steam => "",
        Skin::Rmh => RMH_CSS,
        Skin::Aero => AERO_CSS,
        Skin::Apple => APPLE_CSS,
    };
    // Pages cross-fade into each other where the engine supports it.
    let m = theme::motion();
    let transition = if m.page > 0.0 {
        format!(
            "@view-transition {{ navigation: auto; }}
             ::view-transition-old(root), ::view-transition-new(root) {{ animation-duration: {}s; }}",
            m.page
        )
    } else {
        String::new()
    };
    CLIENT_SCRIPT
        .replace(
            "__CSS__",
            &js_string(&format!("{CLIENT_CSS}{skin_css}{transition}")),
        )
        .replace("__RULES__", &js_string(SPECULATION_RULES))
        .replace("__MENU_CSS__", &js_string(&menu_css(skin)))
}

/// Links the browser may fetch early (Chromium only; others ignore this):
/// listings when hovered, and any store page once the mouse button goes down.
/// Game pages are not fetched on hover because Steam would count them as
/// viewed.
const SPECULATION_RULES: &str = r#"{"prefetch":[
  {"where":{"or":[{"href_matches":"/search/*"},{"href_matches":"/genre/*"},
    {"href_matches":"/category/*"},{"href_matches":"/tags/*"},{"href_matches":"/charts/*"}]},
   "eagerness":"moderate"},
  {"where":{"or":[{"href_matches":"/app/*"},{"href_matches":"/sub/*"},{"href_matches":"/bundle/*"}]},
   "eagerness":"conservative"}
]}"#;

/// Styles for the navigation menu drawn over a page, matching the skin's
/// native menus.
fn menu_css(skin: Skin) -> String {
    let pal = skin.palette();
    let m = pal.menu;
    let motion = theme::motion();
    let css = |c: egui::Color32| {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        format!("rgba({r},{g},{b},{})", f32::from(a) / 255.0)
    };
    let font = match skin {
        Skin::Steam => "'Motiva Sans', Arial, Helvetica, sans-serif",
        Skin::Rmh => "'PP Neue Montreal', Inter, system-ui, sans-serif",
        Skin::Aero => "'Segoe UI', Selawik, Arial, sans-serif",
        Skin::Apple => "'SF Pro Text', -apple-system, Inter, 'Helvetica Neue', Arial, sans-serif",
    };
    let ease = if motion.ease == theme::Ease::InOut {
        "cubic-bezier(.4,0,.6,1)"
    } else {
        "ease-out"
    };
    let common = format!(
        ".m{{position:fixed;top:0;z-index:2147483647;box-sizing:border-box;font-family:{font};\
         background:{bg};color:{text};transition:opacity {t}s {ease},transform {t}s {ease};\
         opacity:0;transform:translateY(-{slide}px)}}\
         .m.on{{opacity:1;transform:none}}\
         a{{display:flex;align-items:center;color:inherit;text-decoration:none;cursor:pointer;outline:0}}",
        bg = css(m.bg),
        text = css(m.text),
        t = motion.menu,
        slide = motion.menu_slide,
    );
    match pal.flyout {
        Flyout::Menu => format!(
            "{common}.m{{width:{w}px;padding:{pad}px;border-radius:{r}px;font-size:14px;\
             box-shadow:0 10px 32px rgba(0,0,0,{shadow})}}\
             a{{height:{h}px;padding:0 10px;border-radius:{ir}px}}\
             a:hover,a:focus-visible{{background:{hover};color:{hover_text}}}\
             h6,.scrim{{display:none}}",
            w = 170 + 2 * i32::from(m.margin),
            pad = m.margin,
            r = m.radius,
            shadow = if pal.dark { 0.67 } else { 0.22 },
            h = m.item_height,
            ir = m.item_radius,
            hover = css(m.hover),
            hover_text = css(m.hover_text),
        ),
        Flyout::Sheet => format!(
            "{common}.m{{left:0!important;right:0;padding:40px 0 44px calc(var(--x) + 12px)}}\
             h6{{margin:0;height:28px;line-height:28px;font-size:12px;font-weight:400;color:{dim}}}\
             a{{height:36px;font-size:24px;font-weight:600;color:#333336;width:300px;\
             transition:color .2s}}a:hover,a:focus-visible{{color:{accent}}}\
             .scrim{{position:fixed;inset:0;z-index:2147483646;background:rgba(232,232,237,.4);\
             backdrop-filter:blur(20px);opacity:0;transition:opacity {t}s {ease};pointer-events:none}}\
             .scrim.on{{opacity:1}}",
            dim = css(pal.text_dim),
            accent = css(pal.accent),
            t = motion.menu,
        ),
    }
}

/// Quotes `s` as a JavaScript string literal.
fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '<' => out.push_str("\\u003c"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const CLIENT_SCRIPT: &str = r#"
(function () {
  const css = __CSS__;
  function add() {
    if (document.getElementById('stearmh-client-style')) return;
    const style = document.createElement('style');
    style.id = 'stearmh-client-style';
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }
  function rules() {
    if (!HTMLScriptElement.supports || !HTMLScriptElement.supports('speculationrules')) return;
    const script = document.createElement('script');
    script.type = 'speculationrules';
    script.textContent = __RULES__;
    document.head.appendChild(script);
  }
  if (document.documentElement) add();
  document.addEventListener('DOMContentLoaded', function () { add(); rules(); });

  // The app's navigation menu, drawn here while this page covers its window.
  let host = null, menu = null, scrim = null, timer = 0;
  function later() { clearTimeout(timer); timer = setTimeout(shut, 180); }
  function shut() {
    clearTimeout(timer);
    if (!host) return;
    const old = host;
    menu.classList.remove('on'); scrim.classList.remove('on');
    host = menu = scrim = null;
    setTimeout(function () { old.remove(); }, 350);
  }
  Object.defineProperty(window, '__stearmhMenu', { value: Object.freeze({
    open: function (tab, title, labels, x) {
      if (host) { host.remove(); host = null; }
      clearTimeout(timer);
      host = document.createElement('div');
      const root = host.attachShadow({ mode: 'closed' });
      const style = document.createElement('style');
      style.textContent = __MENU_CSS__;
      scrim = document.createElement('div'); scrim.className = 'scrim';
      menu = document.createElement('nav'); menu.className = 'm';
      menu.style.left = x + 'px'; menu.style.setProperty('--x', x + 'px');
      const head = document.createElement('h6'); head.textContent = title;
      menu.appendChild(head);
      labels.forEach(function (label, i) {
        const a = document.createElement('a');
        a.href = 'steam://stearmh/menu/' + tab + '/' + i;
        a.textContent = label;
        a.addEventListener('click', shut);
        menu.appendChild(a);
      });
      menu.addEventListener('mouseenter', function () { clearTimeout(timer); });
      menu.addEventListener('mouseleave', later);
      root.append(style, scrim, menu);
      document.documentElement.appendChild(host);
      menu.getBoundingClientRect();
      menu.classList.add('on'); scrim.classList.add('on');
    },
    close: function () { if (menu && !menu.matches(':hover')) shut(); }
  }) });
  document.addEventListener('mousemove', function (e) {
    if (host && e.target !== host && !timer) later();
    if (e.target === host) { clearTimeout(timer); timer = 0; }
  }, { passive: true });
  document.addEventListener('mousedown', function (e) { if (host && e.target !== host) shut(); });
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape') shut(); });
})();
"#;

/// Whether the embedded browser may load `url` itself.
pub fn is_allowed(url: &str) -> bool {
    if url == "about:blank" {
        return true;
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    parsed.host_str().is_some_and(|host| {
        ALLOWED_HOSTS
            .iter()
            .any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
    })
}

fn classify(url: &str) -> Option<WebEvent> {
    if url.starts_with("steam://") {
        Some(WebEvent::SteamLink(url.to_owned()))
    } else if is_allowed(url) {
        None
    } else if url.starts_with("https://") || url.starts_with("http://") {
        Some(WebEvent::External(url.to_owned()))
    } else {
        // javascript:, file:, data: and other schemes are refused outright.
        Some(WebEvent::External(String::new()))
    }
}

/// What the page is doing, as reported by the webview.
#[derive(Default)]
struct PageState {
    /// When the page being loaded was asked for.
    loading: Option<Instant>,
}

/// After this long a page counts as loaded, however slow its last request.
const LOAD_LIMIT: Duration = Duration::from_secs(20);

/// A signed-in web session: the SteamID and a web access token.
pub type Session = (u64, String);

/// A browser pane laid over part of the egui window.
pub struct WebPane {
    view: WebView,
    events: Receiver<WebEvent>,
    page: Arc<Mutex<PageState>>,
    rect: Option<egui::Rect>,
    visible: bool,
    /// The address last asked for.
    url: String,
    /// Whose session the cookies hold.
    user: Option<u64>,
}

/// Creates the store of cookies and caches the panes share, separate from
/// any other browser. It must outlive the panes.
pub fn context(data_dir: &Path) -> WebContext {
    let _ = std::fs::create_dir_all(data_dir);
    WebContext::new(Some(data_dir.to_owned()))
}

/// Where a pane waits until it is shown: outside the window, but as large as
/// the window so the page is laid out at about its final size.
fn parked(ctx: &egui::Context) -> Rect {
    let size = ctx.content_rect().size() * ctx.pixels_per_point();
    Rect {
        position: PhysicalPosition::new(-30_000, -30_000).into(),
        size: PhysicalSize::new(size.x.max(1.0) as u32, size.y.max(1.0) as u32).into(),
    }
}

impl WebPane {
    /// Creates a hidden pane as a child of the app window and starts loading
    /// `url`, already signed in when a session is given.
    pub fn new(
        frame: &eframe::Frame,
        ctx: &egui::Context,
        context: &mut WebContext,
        url: &str,
        session: Option<&Session>,
        skin: Skin,
    ) -> Result<Self, String> {
        let (tx, events) = channel::<WebEvent>();
        let nav_tx: Sender<WebEvent> = tx.clone();
        let nav_ctx = ctx.clone();
        let window_ctx = ctx.clone();
        let page = Arc::new(Mutex::new(PageState {
            loading: Some(Instant::now()),
        }));
        let load_page = page.clone();
        let load_ctx = ctx.clone();
        let [r, g, b, _] = page_background(skin);
        let view = WebViewBuilder::new_with_web_context(context)
            .with_initialization_script(client_script(skin))
            .with_background_color((r, g, b, 0xff))
            .with_visible(false)
            .with_bounds(parked(ctx))
            .with_on_page_load_handler(move |event, _url| {
                if let Ok(mut state) = load_page.lock() {
                    state.loading = match event {
                        PageLoadEvent::Started => Some(Instant::now()),
                        PageLoadEvent::Finished => None,
                    };
                }
                load_ctx.request_repaint();
            })
            .with_navigation_handler(move |url| match classify(&url) {
                None => true,
                Some(event) => {
                    let _ = nav_tx.send(event);
                    nav_ctx.request_repaint();
                    false
                }
            })
            .with_new_window_req_handler(move |url, _features| {
                // Pop-ups and target=_blank links: Steam pages open in this
                // pane (handled by the app), others in the system browser.
                let event = match classify(&url) {
                    None => WebEvent::SteamLink(format!("steam://openurl/{url}")),
                    Some(event) => event,
                };
                let _ = tx.send(event);
                window_ctx.request_repaint();
                wry::NewWindowResponse::Deny
            })
            .build_as_child(frame)
            .map_err(|e| e.to_string())?;
        let mut pane = Self {
            view,
            events,
            page,
            rect: None,
            visible: false,
            url: String::new(),
            user: None,
        };
        // The cookies go in before the first request, so the first page is
        // already the signed-in one.
        if let Some((id, token)) = session {
            pane.set_session(*id, token);
        }
        // GTK shows new child windows whatever the builder was told.
        let _ = pane.view.set_visible(false);
        pane.load(url);
        Ok(pane)
    }

    /// Goes to `url` unless that is what the pane was last asked to show.
    pub fn navigate(&mut self, url: &str) {
        if url != self.url {
            self.load(url);
        }
    }

    /// Loads `url` if it is a Steam page.
    pub fn load(&mut self, url: &str) {
        if !is_allowed(url) {
            return;
        }
        self.url = url.to_owned();
        if let Ok(mut state) = self.page.lock() {
            state.loading = Some(Instant::now());
        }
        if let Err(e) = self.view.load_url(url) {
            tracing::warn!("webview navigation failed: {e}");
        }
    }

    pub fn is_loading(&self) -> bool {
        self.page
            .lock()
            .is_ok_and(|p| p.loading.is_some_and(|t| t.elapsed() < LOAD_LIMIT))
    }

    pub fn can_go_back(&self) -> bool {
        self.view.can_go_back().unwrap_or(false)
    }

    pub fn back(&self) {
        let _ = self.view.go_back();
    }

    pub fn forward(&self) {
        let _ = self.view.go_forward();
    }

    /// Opens the navigation menu for tab `index` inside the page, `x` CSS
    /// pixels from its left edge.
    pub fn open_menu(&self, index: usize, title: &str, labels: &[&str], x: f32) {
        let list = labels
            .iter()
            .map(|l| js_string(l))
            .collect::<Vec<_>>()
            .join(",");
        let _ = self.view.evaluate_script(&format!(
            "window.__stearmhMenu && __stearmhMenu.open({index}, {}, [{list}], {x:.1})",
            js_string(title)
        ));
    }

    /// Closes the menu unless the pointer is over it.
    pub fn close_menu(&self) {
        let _ = self
            .view
            .evaluate_script("window.__stearmhMenu && __stearmhMenu.close()");
    }

    /// Shows the pane over `rect` (egui points).
    pub fn show_at(&mut self, rect: egui::Rect, pixels_per_point: f32) {
        if !self.visible {
            // Showing can reset the size on some platforms, so bounds are
            // applied after it.
            self.visible = true;
            let _ = self.view.set_visible(true);
            self.rect = None;
        }
        if self.rect != Some(rect) {
            self.rect = Some(rect);
            let bounds = Rect {
                position: PhysicalPosition::new(
                    (rect.min.x * pixels_per_point).round() as i32,
                    (rect.min.y * pixels_per_point).round() as i32,
                )
                .into(),
                size: PhysicalSize::new(
                    (rect.width() * pixels_per_point).round().max(1.0) as u32,
                    (rect.height() * pixels_per_point).round().max(1.0) as u32,
                )
                .into(),
            };
            if let Err(e) = self.view.set_bounds(bounds) {
                tracing::warn!("webview resize failed: {e}");
            }
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            let _ = self.view.set_visible(false);
            let _ = self.view.focus_parent();
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Events raised by the page since the last call.
    pub fn poll(&self) -> Vec<WebEvent> {
        self.events.try_iter().collect()
    }

    /// Signs the pages in. The current page reloads only if it was loaded
    /// signed out or as someone else, not when a token is merely renewed.
    pub fn sign_in(&mut self, steam_id: u64, access_token: &str) {
        let same_user = self.user == Some(steam_id);
        self.set_session(steam_id, access_token);
        if !same_user {
            let _ = self.view.reload();
        }
    }

    /// Stores the session the way the Steam website's own login does: a
    /// `steamLoginSecure` cookie holding a web access token.
    fn set_session(&mut self, steam_id: u64, access_token: &str) {
        self.user = Some(steam_id);
        let value = format!("{steam_id}%7C%7C{access_token}");
        for domain in [
            "store.steampowered.com",
            "steamcommunity.com",
            "help.steampowered.com",
            "checkout.steampowered.com",
        ] {
            let cookie = cookie::Cookie::build(("steamLoginSecure", value.clone()))
                .domain(domain)
                .path("/")
                .secure(true)
                .http_only(true)
                .same_site(cookie::SameSite::None)
                .build();
            if let Err(e) = self.view.set_cookie(&cookie) {
                tracing::warn!("could not set Steam web session for {domain}: {e}");
            }
        }
    }

    /// Removes the web session, e.g. on sign-out.
    pub fn sign_out(&mut self) {
        self.user = None;
        if let Ok(cookies) = self.view.cookies() {
            for c in cookies {
                if c.name() == "steamLoginSecure" || c.name() == "sessionid" {
                    let _ = self.view.delete_cookie(&c);
                }
            }
        }
        let _ = self.view.reload();
    }
}

/// The colour behind a page until its own styles arrive.
fn page_background(skin: Skin) -> [u8; 4] {
    match skin {
        Skin::Steam => [0x1b, 0x28, 0x38, 0xff],
        Skin::Rmh => [0x16, 0x17, 0x1a, 0xff],
        Skin::Aero => [0x0c, 0x2f, 0x57, 0xff],
        Skin::Apple => [0x00, 0x00, 0x00, 0xff],
    }
}

/// Initialises GTK for WebKitGTK. Returns false when no display is
/// available, in which case the app falls back to its native store.
#[cfg(target_os = "linux")]
pub fn init_platform() -> bool {
    gtk::init().is_ok()
}

#[cfg(not(target_os = "linux"))]
pub fn init_platform() -> bool {
    true
}

/// Runs pending GTK work; WebKitGTK only paints and reacts while it runs.
#[cfg(target_os = "linux")]
pub fn pump() {
    while gtk::events_pending() {
        gtk::main_iteration_do(false);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn pump() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_script_quotes_css() {
        assert_eq!(
            js_string("a\"b\\c\n</style>"),
            "\"a\\\"b\\\\c\\n\\u003c/style>\""
        );
        for skin in Skin::ALL {
            let script = client_script(skin);
            for slot in ["__CSS__", "__RULES__", "__MENU_CSS__"] {
                assert!(!script.contains(slot));
            }
            assert!(script.contains("global_header"));
        }
    }

    #[test]
    fn navigation_policy() {
        assert!(is_allowed("https://store.steampowered.com/app/440/"));
        assert!(is_allowed("https://steamcommunity.com/id/someone"));
        assert!(is_allowed("https://shared.fastly.steamstatic.com/x.png"));
        assert!(!is_allowed("http://store.steampowered.com/"));
        assert!(!is_allowed("https://steampowered.com.evil.example/"));
        assert!(!is_allowed("https://evilsteampowered.com/"));
        assert!(!is_allowed("file:///etc/passwd"));
        assert_eq!(
            classify("steam://install/440"),
            Some(WebEvent::SteamLink("steam://install/440".into()))
        );
        assert_eq!(
            classify("https://example.com/"),
            Some(WebEvent::External("https://example.com/".into()))
        );
        assert_eq!(
            classify("javascript:alert(1)"),
            Some(WebEvent::External(String::new()))
        );
        assert_eq!(classify("https://store.steampowered.com/"), None);
    }
}
