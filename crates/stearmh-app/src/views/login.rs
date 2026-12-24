//! The sign-in screen: account name + password with Steam Guard, or QR code.

use eframe::egui::{self, Align, Color32, ColorImage, Layout, Margin, RichText, Vec2};
use stearmh_steam::auth::Confirmation;

use crate::app::StearmhApp;
use crate::backend::{Command, LoginStage};
use crate::fonts::RichWeight;
use crate::theme;

/// Renders a QR code for the mobile app to scan.
pub fn qr_image(url: &str) -> Option<ColorImage> {
    let code = qrcode::QrCode::new(url.as_bytes()).ok()?;
    let width = code.width();
    let quiet = 2;
    let size = width + quiet * 2;
    let mut pixels = vec![Color32::WHITE; size * size];
    for (i, c) in code.to_colors().iter().enumerate() {
        if *c == qrcode::Color::Dark {
            let (x, y) = (i % width + quiet, i / width + quiet);
            pixels[y * size + x] = Color32::BLACK;
        }
    }
    Some(ColorImage::new([size, size], pixels))
}

pub fn show(app: &mut StearmhApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(if theme::p().backdrop == theme::Backdrop::Flat {
            theme::p().title_bar
        } else {
            Color32::TRANSPARENT
        }))
        .show(ui, |ui| {
            let avail = ui.available_size();
            ui.add_space((avail.y * 0.12).max(20.0));
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(theme::caps("STEArMh")).size(40.0).bold().color(theme::p().text_bright));
                ui.label(RichText::new("A fast, native client for the Steam® network").color(theme::p().text_dim));
                ui.add_space(24.0);
            });
            let width = 760.0_f32.min(avail.x - 40.0);
            ui.horizontal(|ui| {
                ui.add_space(((avail.x - width) / 2.0).max(0.0));
                egui::Frame::new()
                    .fill(theme::p().login_card)
                    .inner_margin(Margin::same(32))
                    .corner_radius(theme::p().card_radius.max(4))
                    .stroke(egui::Stroke::new(1.0, theme::p().card_stroke))
                    .shadow(if theme::p().shadow {
                        egui::Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(40) }
                    } else {
                        egui::Shadow::NONE
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 64.0);
                        match app.login.stage.clone() {
                            LoginStage::Guard { code, mobile, email_link } => guard(app, ui, code, mobile, email_link),
                            LoginStage::Working(msg) => working(app, ui, &msg),
                            stage @ (LoginStage::Idle | LoginStage::Qr { .. }) => credentials(app, ui, &stage),
                        }
                    });
            });
            ui.add_space(16.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(theme::caps("STEArMh is an independent open-source project and is not affiliated with or endorsed by Valve Corporation."))
                        .size(11.0)
                        .color(theme::p().text_dim),
                );
                ui.label(
                    RichText::new("Your password is sent only to Steam, encrypted. STEArMh never stores it.")
                        .size(11.0)
                        .color(theme::p().text_dim),
                );
            });
        });
}

fn error_line(app: &StearmhApp, ui: &mut egui::Ui) {
    if let Some(e) = &app.login.error {
        ui.add_space(6.0);
        ui.label(RichText::new(e).color(theme::p().error));
    }
}

fn credentials(app: &mut StearmhApp, ui: &mut egui::Ui, stage: &LoginStage) {
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        ui.label(
            RichText::new(theme::caps("SIGN IN WITH ACCOUNT NAME"))
                .size(12.0)
                .bold()
                .color(theme::p().login_label_blue),
        );
        ui.add(
            egui::TextEdit::singleline(&mut app.login.account)
                .desired_width(f32::INFINITY)
                .margin(Margin::same(8)),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(theme::caps("PASSWORD"))
                .size(12.0)
                .bold()
                .color(theme::p().login_label_grey),
        );
        let pw = ui.add(
            egui::TextEdit::singleline(&mut app.login.password)
                .password(true)
                .desired_width(f32::INFINITY)
                .margin(Margin::same(8)),
        );
        ui.add_space(6.0);
        ui.checkbox(&mut app.login.remember, "Remember me");
        ui.add_space(12.0);
        let can_submit = !app.login.account.trim().is_empty() && !app.login.password.is_empty();
        let enter = pw.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.vertical_centered(|ui| {
            let clicked =
                theme::steam_button(ui, "Sign in", theme::p().sign_in, Vec2::new(270.0, 44.0))
                    .clicked();
            if (clicked || enter) && can_submit {
                let password = std::mem::take(&mut app.login.password);
                app.send(Command::LoginPassword {
                    account: app.login.account.trim().to_owned(),
                    password,
                    remember: app.login.remember,
                });
            }
        });
        error_line(app, ui);
        ui.add_space(10.0);
        if ui.link("Help, I can't sign in").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(
                "https://help.steampowered.com/wizard/HelpWithLogin",
            ));
        }
        if app.settings.last_account.is_some() && ui.link("Continue in offline mode").clicked() {
            app.offline = Some("Offline mode".into());
        }

        let ui = &mut cols[1];
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(theme::caps("OR SIGN IN WITH QR"))
                    .size(12.0)
                    .bold()
                    .color(theme::p().login_label_blue),
            );
            ui.add_space(8.0);
            match (stage, &app.login.qr) {
                (LoginStage::Qr { .. }, Some((_, tex))) => {
                    ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::splat(200.0)));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Use the Steam Mobile App to sign in via QR code")
                            .color(theme::p().text_dim),
                    );
                    if ui.link("Cancel").clicked() {
                        app.send(Command::CancelLogin);
                    }
                }
                _ => {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::splat(200.0), egui::Sense::click());
                    ui.painter().rect_filled(
                        rect,
                        theme::p().widget_radius.min(12),
                        if theme::p().dark {
                            theme::p().panel
                        } else {
                            theme::p().faint_bg
                        },
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Show QR code",
                        egui::FontId::proportional(16.0),
                        theme::p().text,
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        app.login.error = None;
                        app.send(Command::LoginQr);
                    }
                }
            }
        });
    });
}

fn guard(
    app: &mut StearmhApp,
    ui: &mut egui::Ui,
    code: Option<Confirmation>,
    mobile: bool,
    email_link: bool,
) {
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("Steam Guard")
                .size(24.0)
                .color(theme::p().text_bright),
        );
        ui.add_space(8.0);
        match &code {
            Some(Confirmation::EmailCode { domain }) => {
                ui.label(format!(
                    "Enter the code sent to your email address at {domain}"
                ));
            }
            Some(Confirmation::DeviceCode) => {
                ui.label("Enter the code from your Steam Mobile App");
            }
            _ => {}
        }
        if code.is_some() {
            ui.add_space(8.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut app.login.code)
                    .font(egui::FontId::monospace(28.0))
                    .align(egui::Align2::CENTER_CENTER)
                    .char_limit(8)
                    .desired_width(220.0),
            );
            resp.request_focus();
            app.login.code = app.login.code.to_uppercase();
            ui.add_space(10.0);
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (theme::blue_button(ui, "Submit", Vec2::new(200.0, 38.0)).clicked() || enter)
                && app.login.code.len() >= 5
            {
                app.send(Command::SubmitGuardCode(app.login.code.clone()));
                app.login.error = None;
            }
        }
        if mobile {
            ui.add_space(14.0);
            ui.label(
                RichText::new("You can also approve this sign-in in the Steam Mobile App.")
                    .color(theme::p().text_dim),
            );
        }
        if email_link {
            ui.add_space(6.0);
            ui.label(
                RichText::new("Or click the link in the email we sent you.")
                    .color(theme::p().text_dim),
            );
        }
        error_line(app, ui);
        ui.add_space(12.0);
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            if ui.link("Cancel").clicked() {
                app.send(Command::CancelLogin);
            }
        });
    });
}

fn working(app: &mut StearmhApp, ui: &mut egui::Ui, msg: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(30.0);
        ui.spinner();
        ui.add_space(10.0);
        ui.label(RichText::new(msg).size(16.0));
        ui.add_space(20.0);
        if ui.link("Cancel").clicked() {
            app.send(Command::CancelLogin);
        }
        ui.add_space(30.0);
    });
}
