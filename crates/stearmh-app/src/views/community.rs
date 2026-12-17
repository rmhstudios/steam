//! Community and profile tabs.

use eframe::egui::{self, Margin, RichText, ScrollArea, Vec2};
use stearmh_steam::apps::art;

use crate::app::StearmhApp;
use crate::fonts::RichWeight;
use crate::theme;

fn link_card(ui: &mut egui::Ui, title: &str, body: &str, url: &str) {
    let resp = theme::card_frame(theme::p().store_card)
        .show(ui, |ui| {
            ui.set_width(280.0);
            ui.set_height(80.0);
            ui.label(
                RichText::new(title)
                    .size(16.0)
                    .color(theme::p().text_bright),
            );
            ui.label(RichText::new(body).size(12.0).color(theme::p().text_dim));
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

pub fn show(app: &mut StearmhApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::p().store_bg)
                .inner_margin(Margin::same(24)),
        )
        .show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.label(
                    RichText::new("Community Activity")
                        .size(24.0)
                        .color(theme::p().text_bright),
                );
                ui.label(
                    RichText::new("What your friends are playing right now.")
                        .color(theme::p().text_dim),
                );
                ui.add_space(12.0);
                let mut playing: Vec<_> = app
                    .friends
                    .personas
                    .values()
                    .filter(|p| app.friends.relationships.contains_key(&p.steam_id))
                    .filter(|p| p.game_app_id.is_some())
                    .cloned()
                    .collect();
                playing.sort_by_key(|p| p.name.clone().unwrap_or_default().to_lowercase());
                if playing.is_empty() {
                    ui.label("None of your friends are in-game right now.");
                }
                for p in playing {
                    let app_id = p.game_app_id.unwrap_or_default();
                    theme::card_frame(theme::p().store_card).show(ui, |ui| {
                        ui.set_width(ui.available_width().min(720.0));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Image::new(p.avatar_url())
                                    .fit_to_exact_size(Vec2::splat(40.0)),
                            );
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(p.name.clone().unwrap_or_default())
                                        .color(theme::p().in_game)
                                        .bold(),
                                );
                                ui.label(format!(
                                    "is playing {}",
                                    p.game_name.clone().unwrap_or_else(|| app.game_name(app_id))
                                ));
                            });
                            ui.add_space(12.0);
                            ui.add(
                                egui::Image::new(art::capsule_small(app_id))
                                    .fit_to_exact_size(Vec2::new(184.0, 69.0)),
                            );
                        });
                    });
                    ui.add_space(6.0);
                }
                theme::section_header(ui, "Explore");
                ui.horizontal_wrapped(|ui| {
                    link_card(
                        ui,
                        "Discussions",
                        "Talk about games with the community",
                        "https://steamcommunity.com/discussions/",
                    );
                    link_card(
                        ui,
                        "Workshop",
                        "Discover and subscribe to mods",
                        "https://steamcommunity.com/workshop/",
                    );
                    link_card(
                        ui,
                        "Market",
                        "Buy and sell in-game items",
                        "https://steamcommunity.com/market/",
                    );
                    link_card(
                        ui,
                        "Broadcasts",
                        "Watch live game streams",
                        "https://steamcommunity.com/?subsection=broadcasts",
                    );
                    link_card(
                        ui,
                        "Guides",
                        "Learn from experienced players",
                        "https://steamcommunity.com/?subsection=guides",
                    );
                    link_card(
                        ui,
                        "Screenshots & Artwork",
                        "See what players share",
                        "https://steamcommunity.com/?subsection=screenshots",
                    );
                });
            });
        });
}

pub fn profile(app: &mut StearmhApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::p().store_bg)
                .inner_margin(Margin::same(24)),
        )
        .show(ui, |ui| {
            let Some(session) = app.session.clone() else {
                ui.label("You are in offline mode.");
                return;
            };
            let persona = app.friends.personas.get(&session.steam_id).cloned();
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let url = persona
                        .as_ref()
                        .map(|p| p.avatar_url())
                        .unwrap_or_else(|| stearmh_steam::client::avatar_url(None));
                    ui.add(egui::Image::new(url).fit_to_exact_size(Vec2::splat(164.0)));
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&session.persona_name)
                                .size(28.0)
                                .color(theme::p().text_bright),
                        );
                        ui.label(RichText::new(session.state.label()).color(theme::p().online));
                        ui.label(
                            RichText::new(format!("Account: {}", session.account))
                                .color(theme::p().text_dim),
                        );
                        ui.label(
                            RichText::new(format!(
                                "SteamID: {}  {}",
                                session.steam_id,
                                session.steam_id.steam3()
                            ))
                            .color(theme::p().text_dim),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("View full profile").clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(
                                    session.steam_id.profile_url(),
                                ));
                            }
                            if ui.button("Edit Profile").clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                                    "{}/edit/info",
                                    session.steam_id.profile_url()
                                )));
                            }
                            if ui.button("Inventory").clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                                    "{}/inventory",
                                    session.steam_id.profile_url()
                                )));
                            }
                        });
                    });
                });
                ui.add_space(16.0);
                let total_minutes: u64 = app
                    .library
                    .owned
                    .iter()
                    .map(|g| u64::from(g.playtime_forever))
                    .sum();
                let friend_count = app
                    .friends
                    .relationships
                    .values()
                    .filter(|r| **r == stearmh_steam::EFriendRelationship::Friend)
                    .count();
                ui.horizontal(|ui| {
                    for (label, value) in [
                        ("Games", app.library.owned.len().to_string()),
                        ("Friends", friend_count.to_string()),
                        (
                            "Hours played",
                            format!("{:.0}", total_minutes as f64 / 60.0),
                        ),
                        ("Installed", app.library.installed.len().to_string()),
                    ] {
                        theme::card_frame(theme::p().store_card).show(ui, |ui| {
                            ui.set_width(140.0);
                            ui.label(
                                RichText::new(value)
                                    .size(24.0)
                                    .color(theme::p().text_bright),
                            );
                            ui.label(RichText::new(label).color(theme::p().text_dim));
                        });
                    }
                });
                theme::section_header(ui, "Recent Activity");
                let mut recent: Vec<_> = app
                    .library
                    .owned
                    .iter()
                    .filter(|g| g.playtime_2weeks > 0)
                    .cloned()
                    .collect();
                recent.sort_by_key(|g| std::cmp::Reverse(g.playtime_2weeks));
                if recent.is_empty() {
                    ui.label("No games played in the past two weeks.");
                }
                let mut open = None;
                for g in recent.iter().take(10) {
                    let resp = theme::card_frame(theme::p().store_card)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().min(720.0));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Image::new(art::capsule_small(g.app_id))
                                        .fit_to_exact_size(Vec2::new(184.0, 69.0)),
                                );
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&g.name)
                                            .size(15.0)
                                            .color(theme::p().text_bright),
                                    );
                                    ui.label(format!(
                                        "{} on record  •  {} past 2 weeks",
                                        theme::playtime(g.playtime_forever),
                                        theme::playtime(g.playtime_2weeks)
                                    ));
                                    ui.label(
                                        RichText::new(format!(
                                            "last played on {}",
                                            theme::date(u64::from(g.last_played))
                                        ))
                                        .color(theme::p().text_dim),
                                    );
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        open = Some(g.app_id);
                    }
                    ui.add_space(6.0);
                }
                if let Some(id) = open {
                    app.open_library_game(id);
                }
            });
        });
}
