//! Someone's items: a tab per game, a grid, and the chosen item's details.

use eframe::egui::{
    self, Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
};
use stearmh_steam::profile::{InventoryApp, Item, Profile};

use super::library::{Fit, paint_art};
use super::profile::{columns, hand, look, nothing, radius, rgb};
use super::rich;
use crate::app::{InventoryUi, StearmhApp, Tab};
use crate::backend::ProfileRequest;
use crate::fonts::{RichWeight, Weight, font};
use crate::theme;

pub fn show(
    app: &mut StearmhApp,
    ui: &mut Ui,
    user: &str,
    p: &Profile,
    apps: &[InventoryApp],
    go: &mut Option<String>,
) {
    let Some(first) = apps.first() else {
        nothing(ui, "This inventory is empty.");
        return;
    };
    let place = app
        .profiles
        .visited
        .get(user)
        .and_then(|s| s.inventory.place.clone());
    let place = place.unwrap_or_else(|| {
        let context = first.contexts.first().map(|c| c.0.clone());
        let place = (first.app_id, context.unwrap_or_default());
        open(app, user, place.clone());
        place
    });
    let mut next = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for a in apps {
            if app_tab(ui, a, a.app_id == place.0) {
                let context = a.contexts.first().map(|c| c.0.clone());
                next = Some((a.app_id, context.unwrap_or_default()));
            }
        }
    });
    ui.add_space(10.0);
    let here = apps.iter().find(|a| a.app_id == place.0);
    ui.horizontal(|ui| {
        if let Some(state) = app.profiles.visited.get_mut(user) {
            ui.add_sized(
                [220.0, 28.0],
                egui::TextEdit::singleline(&mut state.filter)
                    .hint_text("Search items")
                    .align(Align2::LEFT_CENTER),
            );
        }
        // Steam's own inventory has several parts.
        if let Some(a) = here.filter(|a| a.contexts.len() > 1) {
            for (id, name, n) in &a.contexts {
                let on = *id == place.1;
                if ui.selectable_label(on, format!("{name} ({n})")).clicked() && !on {
                    next = Some((a.app_id, id.clone()));
                }
            }
        }
    });
    ui.add_space(10.0);
    if let Some(next) = next {
        open(app, user, next);
        return;
    }
    let Some(state) = app.profiles.visited.get_mut(user) else {
        return;
    };
    let filter = state.filter.trim().to_lowercase();
    let inv = &mut state.inventory;
    let mut more = false;
    let full = ui.available_width();
    let detail_w = if full > 640.0 { 280.0 } else { 0.0 };
    let mut web = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        ui.vertical(|ui| {
            ui.set_width(full - detail_w - if detail_w > 0.0 { 16.0 } else { 0.0 });
            more = items(ui, inv, &filter);
        });
        if detail_w > 0.0 {
            ui.vertical(|ui| {
                ui.set_width(detail_w);
                let chosen = inv
                    .selected
                    .as_ref()
                    .and_then(|id| inv.items.iter().find(|i| i.asset_id == *id));
                if let Some(item) = chosen
                    && details(ui, item, place.0, go)
                {
                    web = Some(format!(
                        "https://steamcommunity.com/profiles/{}/inventory/#{}_{}_{}",
                        p.steam_id.0, place.0, place.1, item.asset_id
                    ));
                }
            });
        }
    });
    if more {
        inv.loading = true;
        let from = inv.next.take();
        app.want_profile(
            user,
            ProfileRequest::Items {
                app_id: place.0,
                context: place.1,
                from,
            },
        );
    }
    if let Some(url) = web {
        app.open_web(Tab::Profile, &url);
    }
}

fn open(app: &mut StearmhApp, user: &str, place: (u32, String)) {
    if let Some(state) = app.profiles.visited.get_mut(user) {
        state.inventory = InventoryUi {
            place: Some(place.clone()),
            loading: true,
            ..Default::default()
        };
    }
    app.want_profile(
        user,
        ProfileRequest::Items {
            app_id: place.0,
            context: place.1,
            from: None,
        },
    );
}

fn app_tab(ui: &mut Ui, a: &InventoryApp, on: bool) -> bool {
    let pal = theme::p();
    let label = ui.painter().layout_no_wrap(
        format!("{} ({})", a.name, theme::count(a.count)),
        font(13.0, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(label.size().x + 50.0, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &a.name));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let idle = if on {
        pal.sidebar_selected
    } else {
        look().slot
    };
    ui.painter().rect_filled(
        rect,
        radius().min(8),
        idle.lerp_to_gamma(pal.widget_hovered, if on { 0.0 } else { t }),
    );
    let icon = Rect::from_min_size(rect.min + Vec2::new(8.0, 6.0), Vec2::splat(20.0));
    paint_art(ui, std::slice::from_ref(&a.icon), icon, 2, Fit::Cover);
    ui.painter().galley(
        pos2(icon.right() + 8.0, rect.center().y - label.size().y / 2.0),
        label,
        if on { pal.text_bright } else { pal.text },
    );
    hand(resp).clicked() && !on
}

/// The grid; returns whether to load the next part.
fn items(ui: &mut Ui, inv: &mut InventoryUi, filter: &str) -> bool {
    let pal = theme::p();
    if let Some(e) = &inv.error {
        nothing(ui, e);
        return false;
    }
    let shown: Vec<&Item> = inv
        .items
        .iter()
        .filter(|i| filter.is_empty() || i.name.to_lowercase().contains(filter))
        .collect();
    if shown.is_empty() && !inv.loading {
        nothing(ui, "No items to show.");
    }
    let (n, w) = columns(ui, 96.0, 6.0);
    let mut chosen = None;
    for row in shown.chunks(n) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for item in row {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(w), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, &item.name)
                });
                let on = inv.selected.as_ref() == Some(&item.asset_id);
                let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
                let r = radius().min(8);
                ui.painter().rect_filled(rect, r, look().slot);
                paint_art(
                    ui,
                    std::slice::from_ref(&item.icon),
                    rect.shrink(4.0),
                    0,
                    Fit::Contain(Align2::CENTER_CENTER),
                );
                let line = item.color.map(rgb).unwrap_or(pal.text_dim);
                let color = if on {
                    pal.accent
                } else {
                    line.gamma_multiply(0.45 + 0.55 * t)
                };
                ui.painter().rect_stroke(
                    rect,
                    r,
                    Stroke::new(if on { 2.0 } else { 1.0 }, color),
                    StrokeKind::Inside,
                );
                if item.amount > 1 {
                    ui.painter().text(
                        rect.right_bottom() - Vec2::splat(6.0),
                        Align2::RIGHT_BOTTOM,
                        theme::count(item.amount),
                        font(11.0, Weight::Medium),
                        pal.text_bright,
                    );
                }
                if hand(resp).on_hover_text(&item.name).clicked() {
                    chosen = Some(item.asset_id.clone());
                }
            }
        });
        ui.add_space(6.0);
    }
    if chosen.is_some() {
        inv.selected = chosen;
    } else if inv.selected.is_none() {
        inv.selected = inv.items.first().map(|i| i.asset_id.clone());
    }
    let mut more = false;
    if inv.loading {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| ui.spinner());
    } else if inv.next.is_some() {
        let label = format!(
            "Load more ({} of {})",
            theme::count(inv.items.len() as u64),
            theme::count(inv.total)
        );
        more = ui.button(label).clicked();
    }
    more
}

/// The chosen item; returns whether to open it on the site, where trading
/// and selling happen.
fn details(ui: &mut Ui, item: &Item, app_id: u32, go: &mut Option<String>) -> bool {
    let pal = theme::p();
    let mut web = false;
    super::profile::panel(ui, "", "", |ui| {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.8), Sense::hover());
        paint_art(
            ui,
            &[format!("{}/330x192", item.icon), item.icon.clone()],
            rect,
            0,
            Fit::Contain(Align2::CENTER_CENTER),
        );
        ui.label(
            RichText::new(&item.name)
                .size(18.0)
                .medium()
                .color(item.color.map(rgb).filter(|_| pal.dark).unwrap_or(pal.text)),
        );
        ui.label(RichText::new(&item.kind).size(12.5).color(pal.text_dim));
        ui.add_space(4.0);
        rich::show(ui, &item.about, 12.5, pal.text, go);
        ui.add_space(6.0);
        let mut notes = Vec::new();
        if !item.tradable {
            notes.push("Not tradable");
        }
        if !item.marketable {
            notes.push("Not marketable");
        }
        if !notes.is_empty() {
            ui.label(
                RichText::new(notes.join("  ·  "))
                    .size(12.0)
                    .color(pal.text_dim),
            );
        }
        if item.marketable && ui.button("View in Community Market").clicked() {
            let mut url = url::Url::parse("https://steamcommunity.com/market/listings")
                .expect("constant address");
            if let Ok(mut path) = url.path_segments_mut() {
                path.extend([app_id.to_string().as_str(), &item.market_name]);
            }
            *go = Some(url.to_string());
        }
        web = ui.button("Trade, sell or use on Steam").clicked();
    });
    web
}
