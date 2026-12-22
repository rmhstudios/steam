//! Small vector icons, drawn in code so they stay sharp at any scale and take
//! the skin's colours. They are STEArMh's own drawings.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    self, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    ChevronDown,
    ChevronRight,
    Gear,
    Heart,
    HeartFilled,
    Star,
    StarFilled,
    Plus,
    Play,
    Download,
    Pause,
    Close,
    People,
    Search,
    Grid,
    Trophy,
    Clock,
    Calendar,
    ThumbUp,
    ThumbDown,
    Comment,
    Lock,
    Info,
    Folder,
}

/// Paints `icon` centred in `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let o = rect.center() - Vec2::splat(s / 2.0);
    // Icons are drawn on a 16-unit grid.
    let at = |x: f32, y: f32| pos2(o.x + x * s / 16.0, o.y + y * s / 16.0);
    let u = s / 16.0;
    let stroke = Stroke::new((1.6 * u).max(1.0), color);
    let line = |pts: Vec<Pos2>| {
        painter.add(Shape::line(pts, stroke));
    };
    let closed = |pts: Vec<Pos2>| {
        painter.add(Shape::closed_line(pts, stroke));
    };
    let fill = |pts: Vec<Pos2>| {
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    };
    match icon {
        Icon::Back => {
            line(vec![at(7.5, 3.0), at(2.5, 8.0), at(7.5, 13.0)]);
            line(vec![at(2.8, 8.0), at(14.0, 8.0)]);
        }
        Icon::Forward => {
            line(vec![at(8.5, 3.0), at(13.5, 8.0), at(8.5, 13.0)]);
            line(vec![at(13.2, 8.0), at(2.0, 8.0)]);
        }
        Icon::ChevronDown => line(vec![at(3.5, 6.0), at(8.0, 10.5), at(12.5, 6.0)]),
        Icon::ChevronRight => line(vec![at(6.0, 3.5), at(10.5, 8.0), at(6.0, 12.5)]),
        Icon::Gear => {
            painter.circle_stroke(at(8.0, 8.0), 3.9 * u, Stroke::new(1.8 * u, color));
            for i in 0..8 {
                let (sin, cos) = (i as f32 * TAU / 8.0).sin_cos();
                painter.line_segment(
                    [
                        at(8.0 + cos * 4.6, 8.0 + sin * 4.6),
                        at(8.0 + cos * 7.0, 8.0 + sin * 7.0),
                    ],
                    Stroke::new(2.4 * u, color),
                );
            }
        }
        Icon::Heart | Icon::HeartFilled => {
            let pts: Vec<Pos2> = (0..40)
                .map(|i| {
                    let t = i as f32 / 40.0 * TAU;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos()
                        - 5.0 * (2.0 * t).cos()
                        - 2.0 * (3.0 * t).cos()
                        - (4.0 * t).cos();
                    at(8.0 + x * 0.42, 7.6 - y * 0.42)
                })
                .collect();
            if icon == Icon::HeartFilled {
                fan(painter, at(8.0, 8.0), &pts, color);
            } else {
                // The curve crowds at its two tips, where a stroke through
                // every point would grow a spike.
                let mut pts = pts;
                pts.dedup_by(|a, b| a.distance(*b) < u);
                closed(pts);
            }
        }
        Icon::Star | Icon::StarFilled => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let r = if i % 2 == 0 { 6.8 } else { 2.9 };
                    let (sin, cos) = (i as f32 * PI / 5.0 - PI / 2.0).sin_cos();
                    at(8.0 + cos * r, 8.4 + sin * r)
                })
                .collect();
            if icon == Icon::StarFilled {
                fan(painter, at(8.0, 8.4), &pts, color);
            }
            closed(pts);
        }
        Icon::Plus => {
            line(vec![at(8.0, 2.5), at(8.0, 13.5)]);
            line(vec![at(2.5, 8.0), at(13.5, 8.0)]);
        }
        Icon::Close => {
            line(vec![at(3.5, 3.5), at(12.5, 12.5)]);
            line(vec![at(12.5, 3.5), at(3.5, 12.5)]);
        }
        Icon::Play => fill(vec![at(3.5, 2.0), at(14.0, 8.0), at(3.5, 14.0)]),
        Icon::Pause => {
            fill(vec![
                at(3.5, 2.5),
                at(6.7, 2.5),
                at(6.7, 13.5),
                at(3.5, 13.5),
            ]);
            fill(vec![
                at(9.3, 2.5),
                at(12.5, 2.5),
                at(12.5, 13.5),
                at(9.3, 13.5),
            ]);
        }
        Icon::Download => {
            line(vec![at(8.0, 1.5), at(8.0, 10.5)]);
            line(vec![at(4.0, 6.8), at(8.0, 10.8), at(12.0, 6.8)]);
            line(vec![at(2.0, 14.0), at(14.0, 14.0)]);
        }
        Icon::People => {
            painter.circle_filled(at(5.8, 5.2), 2.6 * u, color);
            painter.circle_filled(at(11.4, 6.0), 2.0 * u, color);
            dome(painter, at(5.8, 13.6), 4.8 * u, 4.8 * u, color);
            dome(painter, at(11.8, 13.6), 3.6 * u, 4.4 * u, color);
        }
        Icon::Search => {
            painter.circle_stroke(at(6.8, 6.8), 4.4 * u, stroke);
            line(vec![at(10.1, 10.1), at(14.0, 14.0)]);
        }
        Icon::Grid => {
            for (x, y) in [(2.0, 2.0), (9.0, 2.0), (2.0, 9.0), (9.0, 9.0)] {
                fill(vec![
                    at(x, y),
                    at(x + 5.0, y),
                    at(x + 5.0, y + 5.0),
                    at(x, y + 5.0),
                ]);
            }
        }
        Icon::Trophy => {
            fill(vec![
                at(4.5, 2.0),
                at(11.5, 2.0),
                at(10.3, 8.4),
                at(5.7, 8.4),
            ]);
            line(vec![at(4.6, 3.6), at(2.0, 3.6), at(3.2, 7.0), at(5.6, 7.2)]);
            line(vec![
                at(11.4, 3.6),
                at(14.0, 3.6),
                at(12.8, 7.0),
                at(10.4, 7.2),
            ]);
            line(vec![at(8.0, 8.0), at(8.0, 12.4)]);
            line(vec![at(4.6, 13.4), at(11.4, 13.4)]);
        }
        Icon::Clock => {
            painter.circle_stroke(at(8.0, 8.0), 6.0 * u, stroke);
            line(vec![at(8.0, 4.4), at(8.0, 8.2), at(10.8, 9.8)]);
        }
        Icon::Calendar => {
            closed(vec![
                at(2.5, 3.5),
                at(13.5, 3.5),
                at(13.5, 13.5),
                at(2.5, 13.5),
            ]);
            line(vec![at(2.5, 6.8), at(13.5, 6.8)]);
            line(vec![at(5.4, 1.8), at(5.4, 4.6)]);
            line(vec![at(10.6, 1.8), at(10.6, 4.6)]);
        }
        Icon::ThumbUp | Icon::ThumbDown => {
            let flip = icon == Icon::ThumbDown;
            let p = |x: f32, y: f32| at(x, if flip { 16.0 - y } else { y });
            fill(vec![p(1.8, 7.0), p(4.4, 7.0), p(4.4, 14.0), p(1.8, 14.0)]);
            fill(vec![
                p(5.4, 7.4),
                p(8.4, 1.8),
                p(10.0, 2.6),
                p(9.4, 6.2),
                p(14.2, 6.2),
                p(13.2, 13.0),
                p(12.2, 14.0),
                p(5.4, 14.0),
            ]);
        }
        Icon::Comment => {
            fill(vec![
                at(2.0, 2.8),
                at(14.0, 2.8),
                at(14.0, 11.0),
                at(2.0, 11.0),
            ]);
            fill(vec![at(4.0, 10.6), at(8.2, 10.6), at(4.0, 14.6)]);
        }
        Icon::Lock => {
            fill(vec![
                at(3.2, 7.2),
                at(12.8, 7.2),
                at(12.8, 14.0),
                at(3.2, 14.0),
            ]);
            let arc = (0..=12)
                .map(|i| {
                    let (sin, cos) = (PI + i as f32 / 12.0 * PI).sin_cos();
                    at(8.0 + cos * 3.2, 5.4 + sin * 3.2)
                })
                .chain([at(11.2, 7.4)]);
            line([at(4.8, 7.4)].into_iter().chain(arc).collect());
        }
        Icon::Info => {
            painter.circle_stroke(at(8.0, 8.0), 6.2 * u, stroke);
            painter.circle_filled(at(8.0, 4.9), 1.0 * u, color);
            line(vec![at(8.0, 7.2), at(8.0, 11.6)]);
        }
        Icon::Folder => {
            fill(vec![at(1.8, 3.4), at(6.6, 3.4), at(8.0, 5.2), at(1.8, 5.2)]);
            fill(vec![
                at(1.8, 5.0),
                at(14.2, 5.0),
                at(14.2, 13.2),
                at(1.8, 13.2),
            ]);
        }
    }
}

/// Fills a star-shaped outline as triangles around `center`.
fn fan(painter: &Painter, center: Pos2, pts: &[Pos2], color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for p in pts {
        mesh.colored_vertex(*p, color);
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// The top half of an ellipse, standing on `base`.
fn dome(painter: &Painter, base: Pos2, rx: f32, ry: f32, color: Color32) {
    let pts = (0..=16)
        .map(|i| {
            let (sin, cos) = (PI + i as f32 / 16.0 * PI).sin_cos();
            base + vec2(cos * rx, sin * ry)
        })
        .collect();
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// An icon-only button: no background until the pointer is over it.
pub fn button(ui: &mut Ui, icon: Icon, size: f32, hint: &str) -> Response {
    colored_button(ui, icon, size, hint, crate::theme::p().text_dim)
}

pub fn colored_button(ui: &mut Ui, icon: Icon, size: f32, hint: &str, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), hint));
    if ui.is_rect_visible(rect) {
        let t = crate::theme::hover_amount(ui, resp.id, resp.hovered() || resp.has_focus());
        let color = if ui.is_enabled() {
            color.lerp_to_gamma(crate::theme::p().text_bright, t)
        } else {
            color.gamma_multiply(0.35)
        };
        paint(ui.painter(), rect.shrink(size * 0.22), icon, color);
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if hint.is_empty() {
        resp
    } else {
        resp.on_hover_text(hint)
    }
}
