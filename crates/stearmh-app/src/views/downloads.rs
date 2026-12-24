//! The Downloads page.

use eframe::egui::{self, Margin, RichText, ScrollArea, Sense, Vec2};

use super::library;
use crate::app::StearmhApp;
use crate::art::{Fit, paint_art};
use crate::backend::Command;
use crate::fonts::RichWeight;
use crate::theme;

pub fn show(app: &mut StearmhApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::p().library_bg)
                .inner_margin(Margin::same(24)),
        )
        .show(ui, |ui| {
            ui.label(
                RichText::new("Downloads")
                    .size(24.0)
                    .medium()
                    .color(theme::p().text_bright),
            );
            ui.add_space(10.0);
            if app.downloads.is_empty() {
                ui.label("There are no downloads in the queue.");
                return;
            }
            // Running downloads first.
            let mut ids: Vec<(bool, u32)> = app
                .downloads
                .iter()
                .map(|(id, d)| (d.finished, *id))
                .collect();
            ids.sort_unstable();
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (_, app_id) in ids {
                    item(app, ui, app_id);
                    ui.add_space(8.0);
                }
            });
        });
}

fn item(app: &mut StearmhApp, ui: &mut egui::Ui, app_id: u32) {
    let pal = theme::p();
    let Some(d) = app.downloads.get(&app_id) else {
        return;
    };
    let (name, progress, rate) = (d.name.clone(), d.progress.clone(), d.rate);
    let (error, finished) = (d.error.clone(), d.finished);
    let card = theme::card_frame(pal.panel).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (art, resp) = ui.allocate_exact_size(Vec2::new(184.0, 86.0), Sense::click());
            ui.painter()
                .rect_filled(art, pal.card_radius.min(8), pal.placeholder.1);
            paint_art(
                ui,
                &library::header_urls(app, app_id),
                art,
                pal.card_radius.min(8),
                Fit::Cover,
            );
            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                app.open_library_game(app_id);
            }
            ui.add_space(8.0);
            let button_w = 110.0;
            let width = (ui.available_width() - button_w).max(180.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(&name)
                        .size(16.0)
                        .medium()
                        .color(pal.text_bright),
                );
                match (&error, finished) {
                    (Some(e), _) => {
                        let paused = e == crate::backend::PAUSED;
                        ui.label(RichText::new(e).color(if paused {
                            pal.text_dim
                        } else {
                            pal.error
                        }));
                    }
                    (None, true) => {
                        ui.label(RichText::new("Completed").color(pal.text_dim));
                    }
                    (None, false) => {
                        super::game::download_status(
                            ui,
                            &progress,
                            rate,
                            app.library.status.get(&app_id).map(String::as_str),
                            width.min(560.0),
                        );
                        if progress.total_files > 0 {
                            ui.label(
                                RichText::new(format!(
                                    "{} of {} files",
                                    progress.done_files, progress.total_files
                                ))
                                .size(12.0)
                                .color(pal.text_dim),
                            );
                        }
                    }
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !finished {
                    if ui.button("Pause").clicked() {
                        app.send(Command::CancelDownload(app_id));
                    }
                } else {
                    if ui.button("Clear").clicked() {
                        app.downloads.remove(&app_id);
                    }
                    if error.is_some() && ui.button("Resume").clicked() {
                        app.send(Command::Install {
                            app_id,
                            library: None,
                        });
                    }
                }
            });
        });
    });
    // Anywhere on the card opens its menu, over the buttons too.
    egui::Popup::context_menu(&card.response)
        .style(theme::menu_style as fn(&mut egui::Style))
        .show(|ui| {
            if finished && ui.button("Clear from list").clicked() {
                app.downloads.remove(&app_id);
            }
            library::game_menu(app, ui, app_id);
        });
}
