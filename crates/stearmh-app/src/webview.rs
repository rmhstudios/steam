//! Embedded Steam web pages.
//!
//! The official client's Store and Community tabs are a browser showing
//! store.steampowered.com and steamcommunity.com. STEArMh does the same with
//! the operating system's webview (WebView2, WKWebView or WebKitGTK) instead
//! of a bundled Chromium, so those pages are identical to Steam's: infinite
//! scroll, the Workshop, profiles, wishlist, cart and checkout.
//!
//! Navigation is confined to Valve's web properties. Other links open in the
//! system browser, and `steam://` links are handed back to the app.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{Rect, WebContext, WebView, WebViewBuilder};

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
const CLIENT_STYLE: &str = r#"
(function () {
  const css = `
    #global_header, .responsive_header, .header_installsteam_btn,
    #footer_spacer.home_page_gutter_spacer { display: none !important; }
    html, body { scrollbar-color: #4b5f78 transparent; }
  `;
  function add() {
    if (document.getElementById('stearmh-client-style')) return;
    const style = document.createElement('style');
    style.id = 'stearmh-client-style';
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }
  if (document.documentElement) add();
  document.addEventListener('DOMContentLoaded', add);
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

/// A browser pane laid over part of the egui window.
pub struct WebPane {
    view: WebView,
    // The context must outlive the webview on Linux.
    _context: WebContext,
    events: Receiver<WebEvent>,
    rect: Option<egui::Rect>,
    visible: bool,
    url: String,
}

impl WebPane {
    /// Creates the pane as a child of the app window. Cookies and storage
    /// live in `data_dir`, separate from any other browser.
    pub fn new(frame: &eframe::Frame, url: &str, data_dir: &Path) -> Result<Self, String> {
        let _ = std::fs::create_dir_all(data_dir);
        let mut context = WebContext::new(Some(data_dir.to_owned()));
        let (tx, events) = channel::<WebEvent>();
        let nav_tx: Sender<WebEvent> = tx.clone();
        let view = WebViewBuilder::new_with_web_context(&mut context)
            .with_url(url)
            .with_initialization_script(CLIENT_STYLE)
            .with_background_color((0x1b, 0x28, 0x38, 0xff))
            .with_visible(false)
            .with_navigation_handler(move |url| match classify(&url) {
                None => true,
                Some(event) => {
                    let _ = nav_tx.send(event);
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
                wry::NewWindowResponse::Deny
            })
            .build_as_child(frame)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            view,
            _context: context,
            events,
            rect: None,
            visible: false,
            url: url.to_owned(),
        })
    }

    /// Loads `url` if it is a Steam page.
    pub fn navigate(&mut self, url: &str) {
        if is_allowed(url) && url != self.url {
            self.url = url.to_owned();
            if let Err(e) = self.view.load_url(url) {
                tracing::warn!("webview navigation failed: {e}");
            }
        }
    }

    /// Reloads the current page.
    pub fn reload(&self) {
        let _ = self.view.evaluate_script("location.reload()");
    }

    pub fn back(&self) {
        let _ = self.view.evaluate_script("history.back()");
    }

    pub fn forward(&self) {
        let _ = self.view.evaluate_script("history.forward()");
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

    /// Signs the pages in as `steam_id`, the way the Steam website's own
    /// login does: a `steamLoginSecure` cookie holding a web access token.
    pub fn sign_in(&self, steam_id: u64, access_token: &str) {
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
        self.reload();
    }

    /// Removes the web session, e.g. on sign-out.
    pub fn sign_out(&self) {
        if let Ok(cookies) = self.view.cookies() {
            for c in cookies {
                if c.name() == "steamLoginSecure" || c.name() == "sessionid" {
                    let _ = self.view.delete_cookie(&c);
                }
            }
        }
        self.reload();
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
