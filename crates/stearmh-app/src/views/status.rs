//! The bar along the bottom: add a game, the current download, friends.

use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, Sense, Vec2, pos2};
use stearmh_steam::content::Phase;

use crate::app::{StearmhApp, Tab, fraction};
use crate::fonts::{Weight, font};
use crate::icons::{self, Icon};
use crate::theme;

pub fn bar(app: &mut StearmhApp, ui: &mut egui::Ui) {
    let style = theme::p().status_bar;
    theme::bar(
        ui,
        egui::Panel::bottom("status"),
        style,
        Margin::symmetric(14, 0),
        true,
        |ui| {
            // The client's bottom bar is 50px high.
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
            let third = rect.width() / 3.0;
            let part = |i: f32| {
                Rect::from_min_size(
                    rect.min + Vec2::new(third * i, 0.0),
                    Vec2::new(third, rect.height()),
                )
            };
            let mut left = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(part(0.0))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if link(&mut left, Icon::Plus, "Add a Game", style.text, false)
                .on_hover_text("Find games in the Store")
                .clicked()
            {
                app.go_tab(Tab::Store);
            }

            let mut right = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(part(2.0))
                    .layout(Layout::right_to_left(Align::Center)),
            );
            let unread: u32 = app.friends.chats.values().map(|c| c.unread).sum();
            let label = if unread > 0 {
                format!("Friends & Chat ({unread})")
            } else {
                "Friends & Chat".into()
            };
            if link(&mut right, Icon::People, &label, style.text, true).clicked() {
                app.friends.open = !app.friends.open;
            }

            downloads(app, ui, part(1.0));
        },
    );
}

/// An icon and a quiet label that brighten together under the pointer.
fn link(
    ui: &mut egui::Ui,
    icon: Icon,
    text: &str,
    color: Color32,
    icon_last: bool,
) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(12.5, Weight::Regular),
        Color32::PLACEHOLDER,
    );
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(galley.size().x + 24.0, 28.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let t = theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
    let color = color.gamma_multiply(0.62 + 0.38 * t);
    let (icon_x, text_x) = if icon_last {
        (rect.right() - 8.0, rect.left())
    } else {
        (rect.left() + 8.0, rect.left() + 24.0)
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(icon_x, rect.center().y), Vec2::splat(14.0)),
        icon,
        color,
    );
    ui.painter().galley(
        pos2(text_x, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The centre of the bar: "Manage Downloads", or the game being downloaded
/// over a thin progress line.
fn downloads(app: &mut StearmhApp, ui: &mut egui::Ui, rect: Rect) {
    let pal = theme::p();
    let color = pal.status_bar.text;
    let active = app
        .downloads
        .iter()
        .find(|(_, d)| !d.finished)
        .map(|(id, d)| (*id, d.name.clone(), d.progress.clone(), d.rate));
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let Some((app_id, name, progress, rate)) = active else {
        let resp = ui.add(
            egui::Label::new(
                RichText::new("Manage Downloads")
                    .font(font(12.5, Weight::Regular))
                    .color(color.gamma_multiply(0.75)),
            )
            .selectable(false)
            .sense(Sense::click()),
        );
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            app.go_tab(Tab::Downloads);
        }
        return;
    };
    let resp = ui
        .allocate_rect(rect, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let area = Rect::from_center_size(rect.center(), Vec2::new(rect.width().min(420.0), 32.0));
    let icon = Rect::from_min_size(area.min + Vec2::new(0.0, 3.0), Vec2::splat(26.0));
    if !super::library::paint_icon(app, &ui, app_id, icon) {
        icons::paint(ui.painter(), icon.shrink(5.0), Icon::Download, color);
    }
    let t = theme::hover_amount(&ui, resp.id, resp.hovered());
    let dim = color.gamma_multiply(0.62 + 0.38 * t);
    let text_x = icon.right() + 10.0;
    let y = area.top() + 8.0;
    let status = match progress.phase {
        Phase::Preparing => theme::caps("PREPARING"),
        Phase::Verifying => theme::caps("VERIFYING"),
        _ => format!(
            "{:.0}%  {}/s",
            fraction(&progress) * 100.0,
            theme::bytes(rate as u64)
        ),
    };
    let right = ui.painter().text(
        pos2(area.right(), y),
        egui::Align2::RIGHT_CENTER,
        status,
        font(12.0, Weight::Regular),
        dim,
    );
    ui.painter()
        .with_clip_rect(Rect::from_min_max(
            pos2(text_x, area.top()),
            pos2(right.left() - 10.0, area.bottom()),
        ))
        .text(
            pos2(text_x, y),
            egui::Align2::LEFT_CENTER,
            name,
            font(12.5, Weight::Medium),
            color.gamma_multiply(0.85 + 0.15 * t),
        );
    // `.ProgressBar`: 3px, blue on black.
    let line = Rect::from_min_max(pos2(text_x, area.bottom() - 7.0), area.right_bottom())
        .with_max_y(area.bottom() - 4.0);
    let mut fill = line;
    fill.set_width(line.width() * fraction(&progress));
    ui.painter().rect_filled(line, 2, pal.progress.track);
    ui.painter().rect_filled(fill, 2, pal.progress.fill.0);
    if resp.clicked() {
        app.go_tab(Tab::Downloads);
    }
}
