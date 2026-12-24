//! The Settings window.

use eframe::egui::{self, RichText};

use crate::app::StearmhApp;
use crate::backend::Command;
use crate::theme;

pub fn window(app: &mut StearmhApp, ctx: &egui::Context) {
    if !app.settings_open {
        return;
    }
    let mut open = true;
    let mut save = false;
    let Some(draft) = app.settings_draft.as_mut() else {
        app.settings_open = false;
        return;
    };
    egui::Window::new("Settings")
        .open(&mut open)
        .collapsible(false)
        .default_width(520.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(theme::caps("ACCOUNT"))
                    .size(12.0)
                    .color(theme::p().text_dim),
            );
            if let Some(s) = &app.session {
                ui.label(format!(
                    "Signed in as {} ({})",
                    s.account,
                    s.steam_id.steam3()
                ));
            } else {
                ui.label("Offline");
            }
            ui.checkbox(
                &mut draft.remember_account,
                "Remember my sign-in on this computer",
            );
            ui.separator();

            ui.label(
                RichText::new(theme::caps("STORAGE"))
                    .size(12.0)
                    .color(theme::p().text_dim),
            );
            for lib in &app.library.libraries {
                ui.label(format!("{}", lib.path.display()));
            }
            ui.label(RichText::new("Additional library folders (one per line):").size(11.5));
            let mut text = draft
                .extra_libraries
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                draft.extra_libraries = text
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(Into::into)
                    .collect();
            }
            ui.separator();

            ui.label(
                RichText::new(theme::caps("STORE"))
                    .size(12.0)
                    .color(theme::p().text_dim),
            );
            ui.horizontal(|ui| {
                ui.label("Country code");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.store_country)
                        .char_limit(2)
                        .desired_width(40.0),
                );
                ui.label("Language");
                egui::ComboBox::from_id_salt("lang")
                    .selected_text(draft.store_language.clone())
                    .show_ui(ui, |ui| {
                        for lang in [
                            "english",
                            "german",
                            "french",
                            "spanish",
                            "italian",
                            "japanese",
                            "koreana",
                            "schinese",
                            "russian",
                            "brazilian",
                            "polish",
                        ] {
                            ui.selectable_value(&mut draft.store_language, lang.to_owned(), lang);
                        }
                    });
            });
            ui.separator();

            ui.label(
                RichText::new(theme::caps("INTERFACE"))
                    .size(12.0)
                    .color(theme::p().text_dim),
            );
            ui.horizontal(|ui| {
                ui.label("Skin");
                let current = theme::Skin::from_id(&draft.skin);
                egui::ComboBox::from_id_salt("skin")
                    .selected_text(current.label())
                    .show_ui(ui, |ui| {
                        for skin in theme::Skin::ALL {
                            ui.selectable_value(
                                &mut draft.skin,
                                skin.id().to_owned(),
                                skin.label(),
                            )
                            .on_hover_text(skin.description());
                        }
                    });
                ui.label(
                    RichText::new(theme::Skin::from_id(&draft.skin).description())
                        .size(12.0)
                        .color(theme::p().text_dim),
                );
            });
            ui.add(egui::Slider::new(&mut draft.ui_scale, 0.75..=2.0).text("Interface scale"));
            ui.checkbox(&mut draft.animations, "Smooth transitions");
            ui.checkbox(&mut draft.show_offline_friends, "Show offline friends");
            ui.separator();

            ui.label(
                RichText::new(theme::caps("DOWNLOADS"))
                    .size(12.0)
                    .color(theme::p().text_dim),
            );
            ui.add(
                egui::Slider::new(&mut draft.download_parallelism, 1..=32)
                    .text("Parallel chunk downloads"),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if theme::blue_button(ui, "Save", egui::Vec2::new(100.0, 30.0)).clicked() {
                    save = true;
                }
                if ui.button("Open data folder").clicked() {
                    let _ = open::that_detached(&app.dirs.data);
                }
            });
        });
    if save {
        draft.store_country = draft.store_country.to_uppercase();
        let new = draft.clone();
        let store_changed = new.store_country != app.settings.store_country
            || new.store_language != app.settings.store_language;
        let skin = theme::Skin::from_id(&new.skin);
        let motion_changed = new.animations != app.settings.animations;
        theme::set_animations(new.animations);
        if skin != theme::skin() || motion_changed {
            theme::set_skin(ctx, skin, new.ui_scale);
            // The page styles are baked into the webview; rebuild it.
            app.web.rebuild();
        } else {
            theme::apply(ctx, new.ui_scale);
        }
        app.settings = new.clone();
        app.send(Command::SaveSettings(Box::new(new)));
        if store_changed {
            app.store.front = None;
            app.store.details.clear();
            app.send(Command::LoadStoreFront);
        }
        app.settings_open = false;
    } else if !open {
        app.settings_open = false;
    }
}
