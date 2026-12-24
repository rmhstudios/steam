//! Steam's artwork on screen: which address of a picture to show, and how it
//! arrives.
//!
//! The same picture often has several addresses. A game's hero, for example,
//! starts out at a standard place, and the game's details name a better one a
//! moment later. Each picture therefore has a slot that remembers what it
//! shows. What is on screen stays until its replacement is there; one that
//! turns out to be the same picture replaces it unnoticed, and only a really
//! different one is faded in.

use std::collections::VecDeque;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, Ui, Vec2,
    load::{SizedTexture, TexturePoll},
    pos2,
};

use crate::{images, theme};

/// How a picture fills its frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Fill it, cutting off what does not fit.
    Cover,
    /// Show all of it, aligned within the frame.
    Contain(Align2),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ready,
    Pending,
    Missing,
}

/// What a slot shows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shown {
    url: String,
    /// When it appeared; `None` if it was there from the start.
    since: Option<f64>,
    /// What it replaces, while it fades in.
    before: Option<String>,
    /// Whether the slot was drawn without a picture, so that the next one
    /// fades in instead of popping up.
    waited: bool,
}

/// The address to draw now. The first good one wins; while it is on its way,
/// what is already there stays.
fn choose<'a>(
    urls: &'a [String],
    shown: Option<&'a str>,
    state: impl Fn(&str) -> State,
) -> Option<&'a str> {
    for url in urls {
        match state(url) {
            State::Ready => return Some(url),
            State::Pending => break,
            State::Missing => {}
        }
    }
    shown.filter(|url| state(url) == State::Ready)
}

/// The slot after drawing `url` in it at `now`.
fn advance(
    old: Option<Shown>,
    url: Option<&str>,
    now: f64,
    same: impl Fn(&str, &str) -> bool,
) -> Shown {
    let Some(url) = url else {
        return Shown {
            waited: true,
            before: None,
            ..old.unwrap_or_default()
        };
    };
    let fresh = |since, before| Shown {
        url: url.to_owned(),
        since,
        before,
        waited: false,
    };
    match old {
        // Ready before it was ever asked to be on screen.
        None => fresh(None, None),
        Some(old) if old.waited => fresh(Some(now), None),
        Some(old) if old.url == url => old,
        Some(old) if same(&old.url, url) => fresh(old.since, old.before),
        Some(old) => fresh(Some(now), Some(old.url)),
    }
}

fn texture(ctx: &egui::Context, url: &str) -> Result<Option<SizedTexture>, ()> {
    match egui::Image::new(url).load_for_size(ctx, Vec2::splat(100.0)) {
        Ok(TexturePoll::Ready { texture }) => Ok(Some(texture)),
        Ok(TexturePoll::Pending { .. }) => Ok(None),
        Err(_) => Err(()),
    }
}

fn state(ctx: &egui::Context, url: &str) -> State {
    match texture(ctx, url) {
        Ok(Some(_)) => State::Ready,
        Ok(None) => State::Pending,
        Err(()) => State::Missing,
    }
}

/// A picture ready to be painted. See [`Art::find`].
pub struct Art {
    /// The pictures to draw, from back to front, with their opacity.
    layers: Vec<(String, SizedTexture, f32)>,
    missing: bool,
}

impl Art {
    /// Looks up the first of `urls` that exists. The last one names the slot,
    /// so it has to stay the same for the same picture.
    pub fn find(ui: &Ui, urls: &[String]) -> Self {
        let ctx = ui.ctx();
        let Some(name) = urls.last() else {
            return Self {
                layers: Vec::new(),
                missing: true,
            };
        };
        let id = egui::Id::unique(("art-slot", name));
        let old: Option<Shown> = ctx.data(|d| d.get_temp(id));
        let shown = old.as_ref().map(|s| s.url.as_str());
        let url = choose(urls, shown.filter(|u| !u.is_empty()), |u| state(ctx, u));
        let missing = url.is_none() && urls.iter().all(|u| state(ctx, u) == State::Missing);
        let now = ctx.input(|i| i.time);
        let next = advance(old.clone(), url, now, images::same_picture);

        let time = f64::from(theme::motion().menu);
        let t = match next.since {
            Some(at) if time > 0.0 => ((now - at) / time).clamp(0.0, 1.0) as f32,
            _ => 1.0,
        };
        let mut layers = Vec::new();
        if url.is_some() {
            if t < 1.0 {
                ctx.request_repaint();
                if let Some(before) = &next.before
                    && let Ok(Some(tex)) = texture(ctx, before)
                {
                    layers.push((before.clone(), tex, 1.0));
                }
            }
            if let Ok(Some(tex)) = texture(ctx, &next.url) {
                layers.push((next.url.clone(), tex, t));
            }
        }
        layers.retain(|(_, tex, _)| tex.size.x > 0.0 && tex.size.y > 0.0);
        for (url, tex, _) in &layers {
            images::touch(ctx, url, tex.size);
        }
        if old.as_ref() != Some(&next) {
            ctx.data_mut(|d| d.insert_temp(id, next));
        }
        Self { layers, missing }
    }

    /// Whether something is drawn.
    pub fn is_some(&self) -> bool {
        !self.layers.is_empty()
    }

    /// Whether the picture hides what is behind it. Until then a placeholder
    /// should still be drawn.
    pub fn covers(&self) -> bool {
        self.layers.iter().any(|(_, _, t)| *t >= 1.0)
    }

    /// Whether every address was tried in vain.
    pub fn missing(&self) -> bool {
        self.missing
    }

    pub fn paint(&self, ui: &Ui, rect: Rect, radius: impl Into<CornerRadius>, fit: Fit) {
        self.paint_part(
            ui,
            rect,
            radius,
            fit,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        );
    }

    /// Paints a part of the picture, given as fractions of its size.
    pub fn paint_part(
        &self,
        ui: &Ui,
        rect: Rect,
        radius: impl Into<CornerRadius>,
        fit: Fit,
        part: Rect,
    ) {
        let radius = radius.into();
        let arriving = self.layers.last().map_or(1.0, |(_, _, t)| *t);
        for (i, (url, tex, opacity)) in self.layers.iter().enumerate() {
            // Under a see-through picture the old one has to go, but late, so
            // that the two never add up to less than one.
            let leaving = i + 1 < self.layers.len() && matches!(fit, Fit::Contain(_));
            let opacity = if leaving {
                (2.0 - 2.0 * arriving).min(1.0)
            } else {
                *opacity
            };
            let size = tex.size * part.size();
            let (target, uv) = match fit {
                Fit::Cover => {
                    let scale = (rect.width() / size.x).max(rect.height() / size.y);
                    let seen = (rect.size() / (size * scale)).min(Vec2::splat(1.0));
                    (
                        rect,
                        Rect::from_center_size(part.center(), part.size() * seen),
                    )
                }
                Fit::Contain(align) => {
                    let scale = (rect.width() / size.x).min(rect.height() / size.y);
                    (align.align_size_within_rect(size * scale, rect), part)
                }
            };
            egui::Image::new(url.as_str())
                .uv(uv)
                .corner_radius(radius)
                .tint(Color32::from_white_alpha((255.0 * opacity) as u8))
                .paint_at(ui, target);
        }
    }
}

/// Paints the first of `urls` that exists; returns whether anything was drawn.
pub fn paint_art(
    ui: &Ui,
    urls: &[String],
    rect: Rect,
    radius: impl Into<CornerRadius>,
    fit: Fit,
) -> bool {
    let art = Art::find(ui, urls);
    art.paint(ui, rect, radius, fit);
    art.is_some()
}

/// Width and height of a picture, once it is here.
pub fn size_of(ctx: &egui::Context, url: &str) -> Option<Vec2> {
    texture(ctx, url)
        .ok()
        .flatten()
        .map(|t| t.size)
        .filter(|s| s.x > 0.0 && s.y > 0.0)
}

/// Loads the first of `urls` that exists without showing it. Call it each
/// frame until it returns true.
pub fn preload(ctx: &egui::Context, urls: &[String]) -> bool {
    for url in urls {
        match texture(ctx, url) {
            Ok(Some(tex)) => {
                images::touch(ctx, url, tex.size);
                return true;
            }
            Ok(None) => return false,
            Err(()) => {}
        }
    }
    true
}

/// How long the pointer rests on a game before its page is prepared. Short
/// enough to be done by the time of a click, long enough that moving across
/// the library does not load all of it.
const DWELL: f64 = 0.09;

/// Games whose pages are about to be opened.
#[derive(Default)]
pub struct Intent {
    hover: Option<(u32, f64)>,
    queue: VecDeque<u32>,
}

impl Intent {
    /// Records that the pointer or the keyboard is on a game.
    pub fn over(&mut self, ctx: &egui::Context, app_id: u32) {
        let now = ctx.input(|i| i.time);
        match self.hover {
            Some((id, since)) if id == app_id => {
                if now - since >= DWELL {
                    self.hover = Some((id, f64::INFINITY));
                    self.queue.retain(|q| *q != id);
                    self.queue.push_front(id);
                    // Only the latest few still matter.
                    self.queue.truncate(4);
                    ctx.request_repaint();
                }
            }
            _ => {
                self.hover = Some((app_id, now));
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
            }
        }
    }

    /// The games to prepare now.
    pub fn wanted(&self) -> Vec<u32> {
        self.queue.iter().copied().collect()
    }

    pub fn done(&mut self, app_id: u32) {
        self.queue.retain(|q| *q != app_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn what_is_shown_stays_until_the_better_one_is_here() {
        let list = urls(&["better", "usual"]);
        let pending = |u: &str| match u {
            "better" => State::Pending,
            _ => State::Ready,
        };
        assert_eq!(choose(&list, Some("usual"), pending), Some("usual"));
        assert_eq!(choose(&list, None, pending), None);
        // An address that is no longer listed still counts.
        assert_eq!(choose(&list, Some("old?t=1"), pending), Some("old?t=1"));
        assert_eq!(
            choose(&list, Some("usual"), |_| State::Ready),
            Some("better")
        );
        let gone = |u: &str| match u {
            "better" => State::Missing,
            _ => State::Ready,
        };
        assert_eq!(choose(&list, None, gone), Some("usual"));
        assert_eq!(choose(&list, Some("usual"), |_| State::Missing), None);
    }

    #[test]
    fn only_a_different_picture_fades_in() {
        let same = |_: &str, _: &str| true;
        let different = |_: &str, _: &str| false;
        // Loaded in advance: simply there.
        let first = advance(None, Some("a"), 1.0, different);
        assert_eq!((first.since, &first.before), (None, &None));
        // Drawn while still loading: fades in once.
        let waiting = advance(None, None, 1.0, different);
        assert!(waiting.waited);
        let arrived = advance(Some(waiting), Some("a"), 2.0, different);
        assert_eq!(arrived.since, Some(2.0));
        assert_eq!(
            advance(Some(arrived.clone()), Some("a"), 9.0, different),
            arrived
        );
        // The same picture elsewhere: nothing to see.
        let moved = advance(Some(arrived.clone()), Some("b"), 9.0, same);
        assert_eq!((moved.url.as_str(), moved.since), ("b", Some(2.0)));
        assert_eq!(moved.before, None);
        // Another picture: fades in over the old one.
        let other = advance(Some(arrived), Some("b"), 9.0, different);
        assert_eq!(other.since, Some(9.0));
        assert_eq!(other.before.as_deref(), Some("a"));
    }

    #[test]
    fn a_game_is_prepared_once_the_pointer_rests_on_it() {
        let ctx = egui::Context::default();
        let mut intent = Intent::default();
        let at = |time: f64, id: u32, intent: &mut Intent| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| intent.over(ui.ctx(), id));
            out.textures_delta.clear();
        };
        at(1.0, 620, &mut intent);
        at(1.05, 440, &mut intent);
        assert!(intent.wanted().is_empty(), "only passing by");
        at(1.2, 440, &mut intent);
        assert_eq!(intent.wanted(), [440]);
        intent.done(440);
        at(1.9, 440, &mut intent);
        assert!(intent.wanted().is_empty(), "once is enough");
    }
}
