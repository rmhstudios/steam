//! The Downloads page.

use eframe::egui::{self, Margin, RichText, ScrollArea, Vec2};
use stearmh_steam::apps::art;
use stearmh_steam::content::Phase;

use crate::app::{StearmhApp, fraction};
use crate::backend::Command;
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
                    .color(theme::p().text_bright),
            );
            ui.add_space(10.0);
            if app.downloads.is_empty() {
                ui.label("There are no downloads in the queue.");
                return;
            }
            let mut cancel = None;
            let mut resume = None;
            let mut clear = Vec::new();
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (&app_id, d) in &app.downloads {
                    theme::card_frame(theme::p().panel).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Image::new(art::capsule_small(app_id))
                                    .fit_to_exact_size(Vec2::new(184.0, 69.0)),
                            );
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&d.name)
                                        .size(16.0)
                                        .color(theme::p().text_bright),
                                );
                                let status = match (&d.error, d.finished, d.progress.phase) {
                                    (Some(e), _, _) => e.clone(),
                                    (None, true, _) => "Completed".into(),
                                    (None, false, Phase::Preparing) => "Preparing…".into(),
                                    (None, false, Phase::Verifying) => {
                                        "Verifying existing files…".into()
                                    }
                                    (None, false, _) => format!(
                                        "{} of {}  •  {}/s  •  {} of {} files",
                                        theme::bytes(d.progress.done_bytes),
                                        theme::bytes(d.progress.total_bytes),
                                        theme::bytes(d.rate as u64),
                                        d.progress.done_files,
                                        d.progress.total_files
                                    ),
                                };
                                ui.label(RichText::new(status).color(if d.error.is_some() {
                                    theme::p().error
                                } else {
                                    theme::p().text
                                }));
                                ui.add(
                                    egui::ProgressBar::new(fraction(&d.progress))
                                        .desired_width(ui.available_width().min(500.0)),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if d.finished {
                                        if ui.button("x").on_hover_text("Clear").clicked() {
                                            clear.push(app_id);
                                        }
                                        if d.error.is_some() && ui.button("Resume").clicked() {
                                            resume = Some(app_id);
                                        }
                                    } else if ui.button("Pause").clicked() {
                                        cancel = Some(app_id);
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(8.0);
                }
            });
            if let Some(id) = cancel {
                app.send(Command::CancelDownload(id));
            }
            if let Some(id) = resume {
                app.downloads.remove(&id);
                app.send(Command::Install {
                    app_id: id,
                    library: None,
                });
            }
            for id in clear {
                app.downloads.remove(&id);
            }
        });
}
