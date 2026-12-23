//! Draws text people wrote on Steam: links, headings, emoticons, spoilers.

use eframe::egui::{self, Color32, RichText, Sense, Ui, Vec2};
use stearmh_steam::html::{Span, Style};

use crate::art::{Fit, paint_art};
use crate::fonts::RichWeight;
use crate::theme;

/// Shows `spans`; a clicked link is put in `go`.
pub fn show(ui: &mut Ui, spans: &[Span], size: f32, color: Color32, go: &mut Option<String>) {
    let line = size * 1.35;
    // Rows are as tall as the text, not as tall as buttons.
    let height = std::mem::replace(&mut ui.spacing_mut().interact_size.y, size);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
        let mut fresh = true;
        for span in spans {
            match span {
                Span::Break => {
                    // An empty line needs something to take up its height.
                    if fresh {
                        ui.allocate_space(Vec2::new(1.0, line * 0.7));
                    }
                    ui.end_row();
                    fresh = true;
                    continue;
                }
                Span::Text { text, style, url } => {
                    let resp = ui.add(words(text, *style, size, color, url.is_some()));
                    if let Some(url) = url
                        && resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(shown_address(url))
                            .clicked()
                    {
                        *go = Some(url.clone());
                    }
                }
                Span::Image { src, url, emoticon } => {
                    let resp = if *emoticon {
                        let side = (size * 1.4).max(18.0);
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                        paint_art(
                            ui,
                            std::slice::from_ref(src),
                            rect,
                            0,
                            Fit::Contain(egui::Align2::CENTER_CENTER),
                        );
                        resp
                    } else {
                        let max = ui.max_rect().width();
                        ui.add(
                            egui::Image::new(src.as_str())
                                .fit_to_original_size(1.0)
                                .max_width(max)
                                .show_loading_spinner(false)
                                .sense(Sense::click()),
                        )
                    };
                    if let Some(url) = url
                        && resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                    {
                        *go = Some(url.clone());
                    }
                }
            }
            fresh = false;
        }
    });
    ui.spacing_mut().interact_size.y = height;
}

fn words(text: &str, style: Style, size: f32, color: Color32, link: bool) -> egui::Label {
    let pal = theme::p();
    let mut t = RichText::new(text);
    t = match style.heading {
        // The address after a link is small print.
        _ if style.quiet => t.size(size * 0.77).color(pal.text_dim),
        n @ 1..=3 => t
            .size(size + [5.0, 3.0, 1.0][usize::from(n) - 1])
            .color(if link { pal.text_bright } else { pal.accent }),
        _ => t
            .size(size)
            .color(if link { pal.text_bright } else { color }),
    };
    if style.bold {
        t = t.medium();
    }
    if style.italic {
        t = t.italics();
    }
    if style.underline {
        t = t.underline();
    }
    if style.strike {
        t = t.strikethrough();
    }
    let label = egui::Label::new(if style.spoiler {
        // Black on black until selected, as on the site.
        t.color(Color32::BLACK).background_color(Color32::BLACK)
    } else {
        t
    });
    if link {
        label.sense(Sense::click())
    } else {
        label
    }
}

/// Where a link really goes: Steam wraps outside addresses.
fn shown_address(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .filter(|u| u.path().starts_with("/linkfilter"))
        .and_then(|u| {
            u.query_pairs()
                .find(|(k, _)| k == "u" || k == "url")
                .map(|(_, v)| v.into_owned())
        })
        .unwrap_or_else(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn wrapped_links_show_their_goal() {
        let f = super::shown_address;
        assert_eq!(
            f("https://steamcommunity.com/linkfilter/?u=https%3A%2F%2Fexample.com%2Fa"),
            "https://example.com/a"
        );
        assert_eq!(f("https://example.com/"), "https://example.com/");
    }
}
