//! Friends list and chat windows.

use std::time::Instant;

use eframe::egui::{self, Align, Color32, Layout, RichText, ScrollArea, Sense, Vec2};
use stearmh_steam::{EFriendRelationship, EPersonaState, Persona, SteamId};

use crate::app::{ProfileSection, StearmhApp};
use crate::backend::Command;
use crate::fonts::{RichWeight, Weight, font};
use crate::icons::{self, Icon};
use crate::theme;

fn status_color(p: Option<&Persona>) -> Color32 {
    match p {
        Some(p) if p.game_app_id.is_some() || p.game_name.is_some() => theme::p().in_game,
        Some(p) if p.state.is_some_and(EPersonaState::is_online) => theme::p().online,
        _ => theme::p().offline,
    }
}

fn status_text(p: Option<&Persona>, app: &StearmhApp) -> String {
    match p {
        Some(p) if p.game_app_id.is_some() || p.game_name.is_some() => {
            let game = p
                .game_name
                .clone()
                .or_else(|| p.game_app_id.map(|id| app.game_name(id)))
                .unwrap_or_default();
            format!("In-Game\n{game}")
        }
        Some(p) => match p.state {
            Some(s) if s.is_online() => s.label().to_owned(),
            _ => match p.last_logoff.filter(|&t| t > 0) {
                Some(t) => format!("Last online {}", theme::date(u64::from(t))),
                None => "Offline".into(),
            },
        },
        None => "Offline".into(),
    }
}

pub fn panel(app: &mut StearmhApp, ui: &mut egui::Ui) {
    egui::Panel::right("friends")
        .resizable(true)
        .show_separator_line(theme::p().side_inset == 0)
        .default_size(270.0)
        .size_range(220.0..=420.0)
        .frame(theme::side_frame(theme::p().friends_bg))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(theme::caps("FRIENDS"))
                        .bold()
                        .color(theme::p().text_bright),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::button(ui, Icon::Close, 22.0, "Close").clicked() {
                        app.friends.open = false;
                    }
                });
            });
            ui.add(
                egui::TextEdit::singleline(&mut app.friends.filter)
                    .hint_text("Search friends")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);

            let mut pending: Vec<SteamId> = Vec::new();
            let mut list: Vec<(SteamId, u8, String)> = Vec::new();
            let filter = app.friends.filter.to_lowercase();
            for (&id, rel) in &app.friends.relationships {
                if !id.is_individual() {
                    continue;
                }
                match rel {
                    EFriendRelationship::RequestRecipient => pending.push(id),
                    EFriendRelationship::Friend => {
                        let p = app.friends.personas.get(&id);
                        let name = app.friends.name(id);
                        if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                            continue;
                        }
                        let rank = match p {
                            Some(p) if p.game_app_id.is_some() || p.game_name.is_some() => 0,
                            Some(p) if p.state.is_some_and(EPersonaState::is_online) => 1,
                            _ => 2,
                        };
                        list.push((id, rank, name));
                    }
                    _ => {}
                }
            }
            list.sort_by(|a, b| {
                a.1.cmp(&b.1)
                    .then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase()))
            });

            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if !pending.is_empty() {
                    ui.label(
                        RichText::new(format!("FRIEND REQUESTS ({})", pending.len()))
                            .size(11.0)
                            .color(theme::p().accent),
                    );
                    for id in pending {
                        ui.horizontal(|ui| {
                            ui.label(app.friends.name(id));
                            if ui.small_button("Accept").clicked() {
                                app.send(Command::AddFriend(id));
                            }
                            if ui.small_button("Ignore").clicked() {
                                app.send(Command::RemoveFriend(id));
                            }
                        });
                    }
                    ui.separator();
                }
                let groups = [(0u8, "IN-GAME"), (1, "ONLINE"), (2, "OFFLINE")];
                let mut open_chat = None;
                for (rank, title) in groups {
                    let members: Vec<&(SteamId, u8, String)> =
                        list.iter().filter(|(_, r, _)| *r == rank).collect();
                    if members.is_empty() || (rank == 2 && !app.settings.show_offline_friends) {
                        continue;
                    }
                    ui.label(
                        RichText::new(format!("{} ({})", theme::caps(title), members.len()))
                            .size(11.0)
                            .color(theme::p().text_dim),
                    );
                    for (id, _, name) in members {
                        let p = app.friends.personas.get(id);
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 42.0),
                            Sense::click(),
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, name)
                        });
                        let lit = resp.hovered() || resp.context_menu_opened();
                        let t = theme::hover_amount(ui, resp.id, lit);
                        ui.painter().rect_filled(
                            rect,
                            theme::p().widget_radius.min(8),
                            theme::p().sidebar_hover.gamma_multiply(t),
                        );
                        let avatar = egui::Rect::from_min_size(
                            rect.min + Vec2::new(4.0, 5.0),
                            Vec2::splat(32.0),
                        );
                        let url = p
                            .map(Persona::avatar_url)
                            .unwrap_or_else(|| stearmh_steam::client::avatar_url(None));
                        super::library::paint_art(
                            ui,
                            &[url],
                            avatar,
                            2,
                            super::library::Fit::Cover,
                        );
                        // Steam marks status with a strip beside the avatar.
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                avatar.right_top() + Vec2::new(1.0, 0.0),
                                Vec2::new(2.0, 32.0),
                            ),
                            0,
                            status_color(p),
                        );
                        let unread = app.friends.chats.get(id).map(|c| c.unread).unwrap_or(0);
                        let label = if unread > 0 {
                            format!("{name}  ({unread})")
                        } else {
                            name.clone()
                        };
                        let painter = ui.painter().with_clip_rect(rect);
                        painter.text(
                            rect.min + Vec2::new(46.0, 13.0),
                            egui::Align2::LEFT_CENTER,
                            label,
                            font(13.5, Weight::Medium),
                            status_color(p),
                        );
                        painter.text(
                            rect.min + Vec2::new(46.0, 30.0),
                            egui::Align2::LEFT_CENTER,
                            status_text(p, app).replace('\n', " · "),
                            font(11.5, Weight::Regular),
                            theme::p().text_dim,
                        );
                        if resp.clicked() {
                            open_chat = Some(*id);
                        }
                        theme::context_menu(&resp, |ui| person_menu(app, ui, *id));
                    }
                    ui.add_space(6.0);
                }
                if let Some(id) = open_chat {
                    app.open_chat(id);
                }
                ui.separator();
                ui.label(
                    RichText::new(theme::caps("ADD A FRIEND (SteamID64)"))
                        .size(11.0)
                        .color(theme::p().text_dim),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.friends.add_input).desired_width(150.0),
                    );
                    if ui.button("Send Invite").clicked() {
                        match app.friends.add_input.trim().parse::<u64>().map(SteamId) {
                            Ok(id) if id.is_individual() => {
                                app.send(Command::AddFriend(id));
                                app.friends.add_input.clear();
                            }
                            _ => app.toast("Enter a valid 17-digit SteamID64.", true),
                        }
                    }
                });
            });
        });
}

/// The right-click menu of a person.
pub fn person_menu(app: &mut StearmhApp, ui: &mut egui::Ui, id: SteamId) {
    let friend = matches!(
        app.friends.relationships.get(&id),
        Some(EFriendRelationship::Friend)
    );
    let profile = |section| (Some(format!("profiles/{}", id.0)), section);
    if friend && ui.button("Send Message").clicked() {
        app.open_chat(id);
    }
    if ui.button("View Profile").clicked() {
        let (user, section) = profile(ProfileSection::Main);
        app.open_profile(user, section);
    }
    ui.menu_button("View", |ui| {
        for (label, section) in [
            ("Games", ProfileSection::Games),
            ("Badges", ProfileSection::Badges),
            ("Inventory", ProfileSection::Inventory),
            ("Friends", ProfileSection::Friends),
        ] {
            if ui.button(label).clicked() {
                let (user, section) = profile(section);
                app.open_profile(user, section);
            }
        }
    });
    let game = app.friends.personas.get(&id).and_then(|p| p.game_app_id);
    if let Some(game) = game.filter(|&g| g != 0)
        && ui.button("View Game").clicked()
    {
        app.open_store_app(game);
    }
    ui.separator();
    if ui.button("Copy Steam ID").clicked() {
        ui.ctx().copy_text(id.0.to_string());
    }
    if friend {
        ui.separator();
        if ui
            .button(RichText::new("Remove Friend").color(theme::p().error))
            .clicked()
        {
            app.send(Command::RemoveFriend(id));
        }
    }
}

pub fn chat_windows(app: &mut StearmhApp, ctx: &egui::Context) {
    let me = app.session.as_ref().map(|s| s.steam_id).unwrap_or_default();
    let my_name = app
        .session
        .as_ref()
        .map(|s| s.persona_name.clone())
        .unwrap_or_default();
    let ids: Vec<SteamId> = app
        .friends
        .chats
        .iter()
        .filter(|(_, c)| c.open)
        .map(|(id, _)| *id)
        .collect();
    for id in ids {
        let name = app.friends.name(id);
        let persona = app.friends.personas.get(&id).cloned();
        let status = status_text(persona.as_ref(), app);
        let mut open = true;
        let mut send = None;
        // Each chat is its own OS window, as in Steam. That also keeps it
        // above the embedded store and community pages.
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of(("chat", id.0)),
            egui::ViewportBuilder::default()
                .with_title(format!("{name} - Chat"))
                .with_inner_size([380.0, 460.0])
                .with_min_inner_size([300.0, 300.0]),
            |ui, _class| {
                if ui.ctx().input(|i| i.viewport().close_requested()) {
                    open = false;
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(theme::p().panel)
                            .inner_margin(egui::Margin::same(10)),
                    )
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if let Some(p) = &persona {
                                ui.add(
                                    egui::Image::new(p.avatar_url())
                                        .fit_to_exact_size(Vec2::splat(36.0)),
                                );
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&name)
                                        .color(status_color(persona.as_ref()))
                                        .bold(),
                                );
                                ui.label(
                                    RichText::new(status.replace('\n', " · "))
                                        .size(11.0)
                                        .color(theme::p().text_dim),
                                );
                            });
                        });
                        ui.separator();
                        let chat = app.friends.chats.get_mut(&id).expect("chat exists");
                        chat.unread = 0;
                        let input_h = 70.0;
                        ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .auto_shrink(false)
                            .max_height(ui.available_height() - input_h)
                            .show(ui, |ui| {
                                let mut last_from = None;
                                for line in &chat.lines {
                                    if last_from != Some(line.from) {
                                        ui.add_space(6.0);
                                        let (who, color) = if line.from == me {
                                            (my_name.as_str(), theme::p().accent)
                                        } else {
                                            (name.as_str(), theme::p().online)
                                        };
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(who).color(color).bold());
                                            ui.label(
                                                RichText::new(theme::date(u64::from(
                                                    line.timestamp,
                                                )))
                                                .size(10.0)
                                                .color(theme::p().text_dim),
                                            );
                                        });
                                        last_from = Some(line.from);
                                    }
                                    ui.add(egui::Label::new(&line.text).wrap());
                                }
                                if chat.typing_until.is_some_and(|t| t > Instant::now()) {
                                    ui.label(
                                        RichText::new(format!("{name} is typing…"))
                                            .italics()
                                            .size(11.0)
                                            .color(theme::p().text_dim),
                                    );
                                }
                            });
                        ui.separator();
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::multiline(&mut chat.input)
                                    .desired_rows(2)
                                    .desired_width(ui.available_width() - 60.0)
                                    .hint_text("Type a message"),
                            );
                            let enter = resp.has_focus()
                                && ui.input(|i| {
                                    i.key_pressed(egui::Key::Enter) && !i.modifiers.shift
                                });
                            if (ui.button("Send").clicked() || enter)
                                && !chat.input.trim().is_empty()
                            {
                                send = Some(chat.input.trim().to_owned());
                                chat.input.clear();
                            }
                        });
                    });
            },
        );
        if let Some(text) = send {
            app.send(Command::SendChat { to: id, text });
        }
        if !open && let Some(c) = app.friends.chats.get_mut(&id) {
            c.open = false;
        }
    }
}
