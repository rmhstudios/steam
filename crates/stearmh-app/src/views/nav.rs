//! The main navigation bar: history arrows, the four tabs and the menus that
//! drop down from them.
//!
//! The menus normally are egui areas. While an embedded Steam page is showing
//! they are drawn inside that page instead, because the operating system
//! always puts the page above everything egui paints.

use eframe::egui::{self, Color32, Margin, Rect, RichText, Sense, Stroke, Vec2, pos2};

use crate::app::{CommunitySection, LibraryPage, ProfileSection, StearmhApp, StorePage, Tab};
use crate::fonts::{Weight, font};
use crate::icons::{self, Icon};
use crate::theme::{self, Flyout, NavStyle};

/// How long the pointer may be away before a menu closes (apple.com uses
/// 120ms; a little more forgives diagonal movement).
const CLOSE_DELAY: f64 = 0.18;

/// Where a dropdown item leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    Store(&'static str),
    Library(LibraryPage),
    Downloads,
    Community(CommunitySection),
    CommunityWeb(&'static str),
    Profile(ProfileSection),
}

/// The items of each tab's menu, as in the Steam client.
pub fn items(tab: Tab) -> Vec<(&'static str, Go)> {
    match tab {
        Tab::Store => vec![
            ("Home", Go::Store("https://store.steampowered.com/")),
            (
                "Discovery Queue",
                Go::Store("https://store.steampowered.com/explore/"),
            ),
            (
                "Wishlist",
                Go::Store("https://store.steampowered.com/wishlist/"),
            ),
            (
                "Points Shop",
                Go::Store("https://store.steampowered.com/points/shop/"),
            ),
            ("News", Go::Store("https://store.steampowered.com/news/")),
            (
                "Charts",
                Go::Store("https://store.steampowered.com/charts/"),
            ),
        ],
        Tab::Library => vec![
            ("Home", Go::Library(LibraryPage::Home)),
            ("Collections", Go::Library(LibraryPage::Collections)),
            ("Downloads", Go::Downloads),
        ],
        Tab::Community => vec![
            ("Home", Go::Community(CommunitySection::All)),
            (
                "Discussions",
                Go::CommunityWeb("https://steamcommunity.com/discussions/"),
            ),
            (
                "Workshop",
                Go::CommunityWeb("https://steamcommunity.com/workshop/"),
            ),
            (
                "Market",
                Go::CommunityWeb("https://steamcommunity.com/market/"),
            ),
            ("Broadcasts", Go::Community(CommunitySection::Broadcasts)),
        ],
        Tab::Profile => vec![
            ("Activity", Go::Profile(ProfileSection::Activity)),
            ("Profile", Go::Profile(ProfileSection::Main)),
            ("Friends", Go::Profile(ProfileSection::Friends)),
            ("Groups", Go::Profile(ProfileSection::Groups)),
            ("Content", Go::Profile(ProfileSection::Screenshots)),
            ("Badges", Go::Profile(ProfileSection::Badges)),
            ("Inventory", Go::Profile(ProfileSection::Inventory)),
        ],
        Tab::Downloads => Vec::new(),
    }
}

/// The small heading over a sheet's links.
fn title(tab: Tab) -> &'static str {
    match tab {
        Tab::Store => "Explore the Store",
        Tab::Library => "Your Library",
        Tab::Community => "Explore the Community",
        _ => "You",
    }
}

/// The open dropdown, if any.
#[derive(Default)]
pub struct NavMenu {
    tab: Option<Tab>,
    open: bool,
    /// Left edge of the tab the menu hangs from.
    x: f32,
    /// Bottom of the navigation bar.
    y: f32,
    last_over: f64,
    /// The menu was handed to the embedded page.
    in_page: bool,
}

pub fn go(app: &mut StearmhApp, to: Go) {
    match to {
        Go::Store(url) => app.open_store_page(if url == "https://store.steampowered.com/" {
            StorePage::Home
        } else {
            StorePage::Url(url.to_owned())
        }),
        Go::Library(page) => app.open_library_page(page),
        Go::Downloads => app.go_tab(Tab::Downloads),
        Go::Community(section) => app.open_community(section),
        Go::CommunityWeb(url) => app.open_web(Tab::Community, url),
        Go::Profile(section) => app.open_profile(None, section),
    }
}

/// Follows a menu link clicked inside an embedded page (`<tab>/<index>`).
pub fn follow(app: &mut StearmhApp, arg: &str) {
    let mut parts = arg.split('/').filter_map(|p| p.parse::<usize>().ok());
    let tabs = [Tab::Store, Tab::Library, Tab::Community, Tab::Profile];
    if let (Some(t), Some(i)) = (parts.next(), parts.next())
        && let Some(tab) = tabs.get(t)
        && let Some((_, to)) = items(*tab).into_iter().nth(i)
    {
        app.nav_menu.open = false;
        go(app, to);
    }
}

pub fn bar(app: &mut StearmhApp, ui: &mut egui::Ui) {
    let pal = theme::p();
    let margin = match pal.nav_style {
        NavStyle::Text => Margin {
            left: 8,
            right: 12,
            top: 2,
            bottom: 6,
        },
        // apple.com's bar is 44px high.
        NavStyle::Global => Margin::symmetric(14, 0),
        _ => Margin {
            left: 12,
            right: 12,
            top: 4,
            bottom: 6,
        },
    };
    let mut hovered: Option<(Tab, Rect)> = None;
    let top = ui.available_rect_before_wrap().top();
    theme::bar(
        ui,
        egui::Panel::top("nav"),
        pal.nav_bar,
        margin,
        false,
        |ui| {
            // Tabs set the row's height, so the arrows centre on them.
            let height = if pal.nav_style == NavStyle::Global {
                44.0
            } else {
                30.0
            };
            let size = Vec2::new(ui.available_width(), height);
            let row = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(size, row, |ui| {
                history(app, ui);
                ui.add_space(8.0);
                let me = app
                    .session
                    .as_ref()
                    .map(|s| s.persona_name.clone())
                    .unwrap_or_else(|| "Profile".into());
                ui.spacing_mut().item_spacing.x = match pal.nav_style {
                    NavStyle::Text | NavStyle::Global => 0.0,
                    _ => 4.0,
                };
                for (label, tab) in [
                    ("Store".to_owned(), Tab::Store),
                    ("Library".to_owned(), Tab::Library),
                    ("Community".to_owned(), Tab::Community),
                    (me, Tab::Profile),
                ] {
                    let open = app.nav_menu.open && app.nav_menu.tab == Some(tab);
                    let resp = tab_button(ui, &label, app.location.tab == tab, open);
                    if resp.hovered() {
                        hovered = Some((tab, resp.rect));
                    }
                    if resp.clicked() {
                        app.nav_menu.open = false;
                        // Clicking a tab goes to its front page, like Steam's.
                        match tab {
                            Tab::Store if app.location.tab == Tab::Store => {
                                app.open_store_page(StorePage::Home);
                            }
                            Tab::Library if app.location.tab == Tab::Library => {
                                app.open_library_page(LibraryPage::Home);
                            }
                            Tab::Community if app.location.tab == Tab::Community => {
                                app.open_community(CommunitySection::All);
                            }
                            Tab::Profile => app.open_profile(None, ProfileSection::Main),
                            _ => app.go_tab(tab),
                        }
                        hovered = None;
                    }
                }
            });
        },
    );
    let bottom = ui.available_rect_before_wrap().top();
    loading_line(app, ui, bottom);
    dropdown(app, ui, hovered, bottom.max(top));
}

fn history(app: &mut StearmhApp, ui: &mut egui::Ui) {
    // On a Steam web page the arrows drive its history first, as in the
    // official client.
    let on_web = app.web.visible_pane().is_some();
    let size = 26.0;
    ui.spacing_mut().item_spacing.x = 2.0;
    let back = ui
        .add_enabled_ui(on_web || !app.back.is_empty(), |ui| {
            icons::button(ui, Icon::Back, size, "Back")
        })
        .inner;
    if back.clicked() {
        match app.web.visible_pane() {
            Some(pane) if pane.can_go_back() => pane.back(),
            _ => app.go_back(),
        }
    }
    let fwd = ui
        .add_enabled_ui(on_web || !app.forward.is_empty(), |ui| {
            icons::button(ui, Icon::Forward, size, "Forward")
        })
        .inner;
    if fwd.clicked() {
        match app.web.visible_pane() {
            Some(pane) if app.forward.is_empty() => pane.forward(),
            _ => app.go_forward(),
        }
    }
}

/// A thin bar under the navigation while an embedded page loads.
fn loading_line(app: &StearmhApp, ui: &egui::Ui, y: f32) {
    if !app.web.visible_pane().is_some_and(|p| p.is_loading()) {
        return;
    }
    ui.ctx().request_repaint();
    let full = ui.max_rect().x_range();
    let t = (ui.input(|i| i.time) * 0.8).fract() as f32;
    let w = full.span() * 0.35;
    let x = full.min + (full.span() + w) * t - w;
    let rect = Rect::from_x_y_ranges(x..=x + w, y - 2.0..=y);
    ui.painter().rect_filled(
        rect.intersect(ui.max_rect().expand(2.0)),
        1,
        theme::p().accent,
    );
}

/// One main navigation tab, drawn in the skin's style.
fn tab_button(ui: &mut egui::Ui, label: &str, active: bool, open: bool) -> egui::Response {
    let pal = theme::p();
    let (label, font_id, spacing, pad, height) = match pal.nav_style {
        // `.SuperNavMenu`: 18px, weight 500, uppercase, 10px side padding.
        NavStyle::Text => (
            label.to_uppercase(),
            font(18.0, Weight::Medium),
            0.0,
            10.0,
            30.0,
        ),
        NavStyle::Pills | NavStyle::Glass => (
            label.to_owned(),
            font(15.0, Weight::Medium),
            0.0,
            14.0,
            30.0,
        ),
        // apple.com: 12px labels in a 44px bar.
        NavStyle::Global => (
            label.to_owned(),
            font(12.0, Weight::Regular),
            -0.12,
            12.0,
            44.0,
        ),
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &label,
        0.0,
        egui::TextFormat {
            font_id,
            color: Color32::PLACEHOLDER,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + pad * 2.0, height),
        Sense::click(),
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, active, &label));
    let hot = resp.hovered() || open || resp.has_focus();
    let t = theme::hover_amount(ui, resp.id, hot);
    let painter = ui.painter();
    let color = match pal.nav_style {
        NavStyle::Text => {
            // The selected tab is blue over a 3px rounded underline.
            let line = ui.ctx().animate_bool_with_time(
                resp.id.with("line"),
                active,
                theme::motion().hover.min(0.1),
            );
            if line > 0.0 {
                let w = (rect.width() - pad * 2.0) * line;
                let r = Rect::from_center_size(
                    pos2(rect.center().x, rect.bottom() - 1.5),
                    Vec2::new(w, 3.0),
                );
                painter.rect_filled(r, 2, pal.accent);
            }
            if active {
                pal.accent
            } else {
                pal.nav_text.lerp_to_gamma(pal.text_bright, t)
            }
        }
        NavStyle::Pills => {
            // rmhstudios.com's sidebar: a soft filled pill marks the page.
            let fill = if active {
                pal.sidebar_selected
            } else {
                pal.sidebar_hover.gamma_multiply(t)
            };
            painter.rect_filled(rect, 10, fill);
            pal.nav_text
        }
        NavStyle::Glass => {
            if active {
                let glass = (Color32::WHITE, Color32::from_rgb(0xc6, 0xe2, 0xfa));
                let style = theme::ButtonStyle {
                    idle: glass,
                    hover: glass,
                    border: Color32::from_rgb(0x6f, 0x9c, 0xd0),
                    radius: 4,
                    gloss: true,
                    shadow: true,
                    ..pal.secondary
                };
                theme::paint_button_body(painter, rect, &style, false, false);
                pal.text_bright
            } else {
                painter.rect_filled(rect, 4, Color32::from_white_alpha((120.0 * t) as u8));
                painter.rect_stroke(
                    rect,
                    4,
                    Stroke::new(1.0, Color32::from_rgb(0xa8, 0xd1, 0xf0).gamma_multiply(t)),
                    egui::StrokeKind::Inside,
                );
                pal.nav_text
            }
        }
        NavStyle::Global => {
            if active {
                pal.text_bright
            } else {
                pal.nav_text
                    .gamma_multiply(0.8)
                    .lerp_to_gamma(pal.text_bright, t)
            }
        }
    };
    let pos = rect.center() - galley.size() / 2.0;
    if active && pal.nav_style == NavStyle::Global {
        // The current page's label looks slightly heavier.
        painter.galley(pos + Vec2::new(0.3, 0.0), galley.clone(), color);
    }
    painter.galley(pos, galley, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Opens, draws and closes the menu under the tabs.
fn dropdown(app: &mut StearmhApp, ui: &egui::Ui, hovered: Option<(Tab, Rect)>, y: f32) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let full = ui.max_rect().x_range();
    if let Some((tab, rect)) = hovered {
        let m = &mut app.nav_menu;
        m.last_over = now;
        // One menu at a time.
        let busy = !m.open && egui::Popup::is_any_open(&ctx);
        if !busy && (!m.open || m.tab != Some(tab)) {
            m.open = true;
            m.tab = Some(tab);
            m.x = rect.left();
            m.y = y;
            m.in_page = false;
        }
    }
    let Some(tab) = app.nav_menu.tab else { return };

    if let Some(pane) = app.web.visible_pane() {
        if app.nav_menu.open && !app.nav_menu.in_page {
            let index = [Tab::Store, Tab::Library, Tab::Community, Tab::Profile]
                .iter()
                .position(|t| *t == tab)
                .unwrap_or(0);
            let labels: Vec<&str> = items(tab).iter().map(|(l, _)| *l).collect();
            let inset = theme::page_inset();
            // CSS pixels follow the window, not the interface scale.
            let x = (app.nav_menu.x - full.min - inset) * ctx.zoom_factor();
            pane.open_menu(index, title(tab), &labels, x);
            app.nav_menu.in_page = true;
        } else if app.nav_menu.open && now - app.nav_menu.last_over > CLOSE_DELAY {
            // The page keeps the menu while the pointer is over it.
            pane.close_menu();
            app.nav_menu.open = false;
        } else if app.nav_menu.open {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        return;
    }

    let m = theme::motion();
    let id = egui::Id::unique("nav-menu");
    let t = ctx.animate_bool_with_time(id, app.nav_menu.open, m.menu);
    if t <= 0.0 && !app.nav_menu.open {
        app.nav_menu.tab = None;
        return;
    }
    let t = m.ease.at(t);
    let (rect, chosen) = match theme::p().flyout {
        Flyout::Menu => small_menu(&ctx, id, tab, pos2(app.nav_menu.x, y), t),
        Flyout::Sheet => sheet(&ctx, id, tab, app.nav_menu.x, full, y, t),
    };
    // The strip between the tab and the menu counts as over the menu.
    let over = ctx
        .pointer_hover_pos()
        .is_some_and(|p| rect.expand2(Vec2::new(4.0, 8.0)).contains(p));
    if over {
        app.nav_menu.last_over = now;
    } else if now - app.nav_menu.last_over > CLOSE_DELAY {
        app.nav_menu.open = false;
    } else {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.nav_menu.open = false;
    }
    if let Some(to) = chosen {
        app.nav_menu.open = false;
        go(app, to);
    }
}

fn small_menu(
    ctx: &egui::Context,
    id: egui::Id,
    tab: Tab,
    at: egui::Pos2,
    t: f32,
) -> (Rect, Option<Go>) {
    let mut chosen = None;
    let slide = (1.0 - t) * theme::motion().menu_slide;
    let resp = egui::Area::new(id.with("menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(at - Vec2::new(0.0, slide))
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_opacity(t);
            theme::menu_style(ui.style_mut());
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_width(170.0);
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    for (label, to) in items(tab) {
                        if ui.button(label).clicked() {
                            chosen = Some(to);
                        }
                    }
                });
            });
        });
    (resp.response.rect, chosen)
}

/// apple.com's flyout: a sheet the width of the window that rolls down under
/// the bar, with large links, over a dimmed page.
fn sheet(
    ctx: &egui::Context,
    id: egui::Id,
    tab: Tab,
    x: f32,
    full: egui::Rangef,
    y: f32,
    t: f32,
) -> (Rect, Option<Go>) {
    let pal = theme::p();
    let mut chosen = None;
    let list = items(tab);
    let height = 40.0 + 28.0 + list.len() as f32 * 36.0 + 44.0;
    let screen = ctx.content_rect();
    // The page behind fades back.
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, id.with("scrim")))
        .rect_filled(
            Rect::from_x_y_ranges(full, y..=screen.bottom()),
            0,
            Color32::from_rgba_unmultiplied(0xe8, 0xe8, 0xed, (120.0 * t) as u8),
        );
    let shown = Rect::from_x_y_ranges(full, y..=y + height * t);
    egui::Area::new(id.with("sheet"))
        .order(egui::Order::Foreground)
        .fixed_pos(shown.min)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(shown);
            ui.painter().rect_filled(shown, 0, pal.menu.bg);
            ui.allocate_rect(shown, Sense::hover());
            let area = Rect::from_min_size(
                pos2(x + 12.0, y + 40.0 - (1.0 - t) * theme::motion().menu_slide),
                Vec2::new(360.0, height),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                ui.set_opacity(t);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(title(tab)).size(12.0).color(pal.text_dim));
                ui.add_space(10.0);
                for (label, to) in list {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(300.0, 36.0), Sense::click());
                    let h = theme::hover_amount(ui, resp.id, resp.hovered());
                    ui.painter().text(
                        rect.left_center(),
                        egui::Align2::LEFT_CENTER,
                        label,
                        font(24.0, Weight::Medium),
                        Color32::from_rgb(0x33, 0x33, 0x36).lerp_to_gamma(pal.accent, h),
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        chosen = Some(to);
                    }
                }
            });
        });
    (shown, chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_has_the_clients_menu() {
        let labels = |t| items(t).iter().map(|(l, _)| *l).collect::<Vec<_>>();
        assert_eq!(labels(Tab::Library), ["Home", "Collections", "Downloads"]);
        assert_eq!(labels(Tab::Store).len(), 6);
        assert_eq!(labels(Tab::Community).len(), 5);
        assert_eq!(labels(Tab::Profile).len(), 7);
        for tab in [Tab::Store, Tab::Community] {
            for (_, to) in items(tab) {
                if let Go::Store(url) | Go::CommunityWeb(url) = to {
                    assert!(crate::webview::is_allowed(url));
                }
            }
        }
    }
}
