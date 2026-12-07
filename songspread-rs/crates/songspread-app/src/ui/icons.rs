//! Crisp, Lucide-inspired 100% Pure-Rust vector line icon set (`1.5px` uniform stroke).
//! Eliminates inconsistent monochrome/bitmap emoji fallbacks across the desktop chrome.

use std::f32::consts::PI;

use egui::{Color32, Painter, Pos2, Rect, Rounding, Stroke, Vec2};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Sounds,
    Playlist,
    Keyboard,
    Settings,
    Mic,
    MicOff,
    Headphones,
    VolumeOff,
    Palette,
    Wrench,
    Search,
    Play,
    Pause,
    Stop,
    Prev,
    Next,
    Repeat,
    Edit,
    Scissors,
    Trash,
    Plus,
    Check,
    Grid,
    List,
    Refresh,
    Pin,
    Eye,
    ChevronUp,
    ChevronDown,
    Expand,
    MiniPlayer,
    ArrowLeft,
    ArrowRight,
    Close,
    Minimize,
    Maximize,
    Restore,
    Fullscreen,
    ExitFullscreen,
    Sliders,
}

/// Paint a crisp `1.5px`-stroke vector icon centered inside `center` with logical box `size` (typically 15–16px).
pub fn paint_icon(p: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let s = size * 0.5;
    let stroke = Stroke::new(1.5_f32, color);
    let thin = Stroke::new(1.3_f32, color);
    let pt = |x: f32, y: f32| Pos2::new(center.x + x * s, center.y + y * s);

    match icon {
        Icon::Sounds => {
            // Audio waveform bars (5 clean vertical strokes)
            let bars = [(-0.72, 0.30), (-0.36, 0.65), (0.0, 0.92), (0.36, 0.55), (0.72, 0.28)];
            for (x, h) in bars {
                p.line_segment([pt(x, -h), pt(x, h)], stroke);
            }
        }
        Icon::Playlist => {
            p.line_segment([pt(-0.8, -0.55), pt(0.55, -0.55)], stroke);
            p.line_segment([pt(-0.8, 0.0), pt(0.25, 0.0)], stroke);
            p.line_segment([pt(-0.8, 0.55), pt(0.05, 0.55)], stroke);
            // Small music note at bottom-right
            p.line_segment([pt(0.55, 0.55), pt(0.55, -0.15)], thin);
            p.line_segment([pt(0.55, -0.15), pt(0.85, -0.05)], thin);
            p.circle_filled(pt(0.42, 0.58), s * 0.22, color);
        }
        Icon::Keyboard => {
            let r = Rect::from_min_max(pt(-0.85, -0.58), pt(0.85, 0.58));
            p.rect_stroke(r, Rounding::same(2.5), stroke);
            for gx in [-0.48, -0.16, 0.16, 0.48] {
                p.circle_filled(pt(gx, -0.18), 1.0, color);
            }
            p.line_segment([pt(-0.38, 0.24), pt(0.38, 0.24)], thin);
        }
        Icon::Settings | Icon::Sliders => {
            for (y, kx) in [(-0.52, -0.25), (0.0, 0.32), (0.52, -0.15)] {
                p.line_segment([pt(-0.82, y), pt(kx - 0.20, y)], thin);
                p.line_segment([pt(kx + 0.20, y), pt(0.82, y)], thin);
                p.circle_stroke(pt(kx, y), s * 0.20, stroke);
            }
        }
        Icon::Mic => {
            let cap = Rect::from_min_max(pt(-0.30, -0.82), pt(0.30, 0.10));
            p.rect_stroke(cap, Rounding::same(s * 0.30), stroke);
            draw_arc(p, pt(0.0, -0.02), s * 0.58, 0.0, PI, stroke, 12);
            p.line_segment([pt(0.0, 0.56), pt(0.0, 0.85)], stroke);
            p.line_segment([pt(-0.34, 0.85), pt(0.34, 0.85)], stroke);
        }
        Icon::MicOff => {
            paint_icon(p, center, size, Icon::Mic, color);
            p.line_segment([pt(-0.82, -0.82), pt(0.82, 0.82)], stroke);
        }
        Icon::Headphones => {
            draw_arc(p, pt(0.0, 0.10), s * 0.72, PI, 2.0 * PI, stroke, 14);
            let l_cup = Rect::from_min_max(pt(-0.82, 0.08), pt(-0.44, 0.74));
            let r_cup = Rect::from_min_max(pt(0.44, 0.08), pt(0.82, 0.74));
            p.rect_stroke(l_cup, Rounding::same(2.0), stroke);
            p.rect_stroke(r_cup, Rounding::same(2.0), stroke);
        }
        Icon::VolumeOff => {
            paint_icon(p, center, size, Icon::Headphones, color);
            p.line_segment([pt(-0.82, -0.82), pt(0.82, 0.82)], stroke);
        }
        Icon::Palette => {
            p.circle_stroke(center, s * 0.78, stroke);
            for (dx, dy) in [(-0.32, -0.25), (0.12, -0.36), (0.40, -0.02), (-0.28, 0.24)] {
                p.circle_filled(pt(dx, dy), s * 0.13, color);
            }
        }
        Icon::Wrench => {
            // Terminal prompt `>_` (clean technical Advanced icon)
            let box_r = Rect::from_min_max(pt(-0.82, -0.66), pt(0.82, 0.66));
            p.rect_stroke(box_r, Rounding::same(2.5), stroke);
            p.line_segment([pt(-0.46, -0.26), pt(-0.16, 0.0)], stroke);
            p.line_segment([pt(-0.16, 0.0), pt(-0.46, 0.26)], stroke);
            p.line_segment([pt(0.06, 0.26), pt(0.48, 0.26)], stroke);
        }
        Icon::Search => {
            p.circle_stroke(pt(-0.16, -0.16), s * 0.56, stroke);
            p.line_segment([pt(0.26, 0.26), pt(0.76, 0.76)], stroke);
        }
        Icon::Play => {
            let pts = vec![pt(-0.42, -0.64), pt(0.64, 0.0), pt(-0.42, 0.64)];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            let l = Rect::from_min_max(pt(-0.48, -0.62), pt(-0.14, 0.62));
            let r = Rect::from_min_max(pt(0.14, -0.62), pt(0.48, 0.62));
            p.rect_filled(l, Rounding::same(1.2), color);
            p.rect_filled(r, Rounding::same(1.2), color);
        }
        Icon::Stop => {
            let r = Rect::from_min_max(pt(-0.56, -0.56), pt(0.56, 0.56));
            p.rect_filled(r, Rounding::same(1.2), color);
        }
        Icon::Prev => {
            p.line_segment([pt(-0.58, -0.56), pt(-0.58, 0.56)], stroke);
            let pts = vec![pt(0.52, -0.56), pt(-0.34, 0.0), pt(0.52, 0.56)];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Next => {
            p.line_segment([pt(0.58, -0.56), pt(0.58, 0.56)], stroke);
            let pts = vec![pt(-0.52, -0.56), pt(0.34, 0.0), pt(-0.52, 0.56)];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Repeat => {
            p.line_segment([pt(-0.62, -0.36), pt(0.58, -0.36)], thin);
            p.line_segment([pt(0.32, -0.64), pt(0.60, -0.36)], thin);
            p.line_segment([pt(0.32, -0.08), pt(0.60, -0.36)], thin);
            p.line_segment([pt(0.62, 0.36), pt(-0.58, 0.36)], thin);
            p.line_segment([pt(-0.32, 0.64), pt(-0.60, 0.36)], thin);
            p.line_segment([pt(-0.32, 0.08), pt(-0.60, 0.36)], thin);
        }
        Icon::Edit => {
            p.line_segment([pt(-0.58, 0.62), pt(0.42, -0.38)], stroke);
            p.line_segment([pt(-0.34, 0.72), pt(0.66, -0.28)], stroke);
            p.line_segment([pt(0.42, -0.38), pt(0.66, -0.28)], stroke);
            p.line_segment([pt(-0.66, 0.72), pt(-0.58, 0.62)], stroke);
            p.line_segment([pt(-0.66, 0.72), pt(-0.34, 0.72)], stroke);
        }
        Icon::Scissors => {
            p.circle_stroke(pt(-0.46, -0.44), s * 0.24, thin);
            p.circle_stroke(pt(-0.46, 0.44), s * 0.24, thin);
            p.line_segment([pt(-0.24, -0.32), pt(0.68, 0.44)], thin);
            p.line_segment([pt(-0.24, 0.32), pt(0.68, -0.44)], thin);
        }
        Icon::Trash => {
            p.line_segment([pt(-0.66, -0.48), pt(0.66, -0.48)], stroke);
            p.line_segment([pt(-0.26, -0.74), pt(0.26, -0.74)], stroke);
            let body = Rect::from_min_max(pt(-0.48, -0.46), pt(0.48, 0.74));
            p.rect_stroke(body, Rounding::same(2.0), thin);
            p.line_segment([pt(-0.16, -0.18), pt(-0.16, 0.46)], thin);
            p.line_segment([pt(0.16, -0.18), pt(0.16, 0.46)], thin);
        }
        Icon::Plus => {
            p.line_segment([pt(-0.62, 0.0), pt(0.62, 0.0)], stroke);
            p.line_segment([pt(0.0, -0.62), pt(0.0, 0.62)], stroke);
        }
        Icon::Check => {
            p.line_segment([pt(-0.58, 0.04), pt(-0.14, 0.48)], stroke);
            p.line_segment([pt(-0.14, 0.48), pt(0.62, -0.44)], stroke);
        }
        Icon::Grid => {
            for (x0, x1) in [(-0.68, -0.10), (0.10, 0.68)] {
                for (y0, y1) in [(-0.68, -0.10), (0.10, 0.68)] {
                    p.rect_stroke(Rect::from_min_max(pt(x0, y0), pt(x1, y1)), Rounding::same(1.5), thin);
                }
            }
        }
        Icon::List => {
            for y in [-0.48, 0.0, 0.48] {
                p.line_segment([pt(-0.68, y), pt(0.68, y)], stroke);
            }
        }
        Icon::Refresh => {
            draw_arc(p, center, s * 0.62, -PI * 0.75, PI * 0.65, stroke, 14);
            p.line_segment([pt(0.48, -0.64), pt(0.52, -0.22)], stroke);
            p.line_segment([pt(0.14, -0.26), pt(0.52, -0.22)], stroke);
        }
        Icon::Pin => {
            p.line_segment([pt(-0.32, -0.68), pt(0.32, -0.68)], stroke);
            p.line_segment([pt(-0.24, -0.68), pt(-0.46, 0.14)], thin);
            p.line_segment([pt(0.24, -0.68), pt(0.46, 0.14)], thin);
            p.line_segment([pt(-0.54, 0.14), pt(0.54, 0.14)], stroke);
            p.line_segment([pt(0.0, 0.14), pt(0.0, 0.78)], stroke);
        }
        Icon::Eye => {
            draw_arc(p, pt(0.0, 0.56), s * 0.92, -PI * 0.80, -PI * 0.20, thin, 12);
            draw_arc(p, pt(0.0, -0.56), s * 0.92, PI * 0.20, PI * 0.80, thin, 12);
            p.circle_stroke(center, s * 0.24, thin);
        }
        Icon::ChevronUp => {
            p.line_segment([pt(-0.48, 0.22), pt(0.0, -0.26)], stroke);
            p.line_segment([pt(0.0, -0.26), pt(0.48, 0.22)], stroke);
        }
        Icon::ChevronDown => {
            p.line_segment([pt(-0.48, -0.22), pt(0.0, 0.26)], stroke);
            p.line_segment([pt(0.0, 0.26), pt(0.48, -0.22)], stroke);
        }
        Icon::Expand => {
            p.line_segment([pt(-0.66, 0.66), pt(0.66, -0.66)], thin);
            p.line_segment([pt(0.16, -0.66), pt(0.66, -0.66)], stroke);
            p.line_segment([pt(0.66, -0.66), pt(0.66, -0.16)], stroke);
            p.line_segment([pt(-0.16, 0.66), pt(-0.66, 0.66)], stroke);
            p.line_segment([pt(-0.66, 0.66), pt(-0.66, 0.16)], stroke);
        }
        Icon::MiniPlayer => {
            let outer = Rect::from_min_max(pt(-0.78, -0.62), pt(0.78, 0.62));
            p.rect_stroke(outer, Rounding::same(2.0), thin);
            let pip = Rect::from_min_max(pt(0.04, 0.02), pt(0.62, 0.46));
            p.rect_filled(pip, Rounding::same(1.5), color);
        }
        Icon::ArrowLeft => {
            p.line_segment([pt(0.60, 0.0), pt(-0.56, 0.0)], stroke);
            p.line_segment([pt(-0.12, -0.44), pt(-0.58, 0.0)], stroke);
            p.line_segment([pt(-0.12, 0.44), pt(-0.58, 0.0)], stroke);
        }
        Icon::ArrowRight => {
            p.line_segment([pt(-0.60, 0.0), pt(0.56, 0.0)], stroke);
            p.line_segment([pt(0.12, -0.44), pt(0.58, 0.0)], stroke);
            p.line_segment([pt(0.12, 0.44), pt(0.58, 0.0)], stroke);
        }
        Icon::Close => {
            p.line_segment([pt(-0.48, -0.48), pt(0.48, 0.48)], stroke);
            p.line_segment([pt(0.48, -0.48), pt(-0.48, 0.48)], stroke);
        }
        Icon::Minimize => {
            p.line_segment([pt(-0.52, 0.0), pt(0.52, 0.0)], stroke);
        }
        Icon::Maximize => {
            let r = Rect::from_min_max(pt(-0.48, -0.48), pt(0.48, 0.48));
            p.rect_stroke(r, Rounding::same(1.5), thin);
        }
        Icon::Restore => {
            let front = Rect::from_min_max(pt(-0.56, -0.28), pt(0.28, 0.56));
            p.rect_stroke(front, Rounding::same(1.2), thin);
            p.line_segment([pt(-0.28, -0.56), pt(0.56, -0.56)], thin);
            p.line_segment([pt(0.56, -0.56), pt(0.56, 0.28)], thin);
            p.line_segment([pt(-0.28, -0.56), pt(-0.28, -0.28)], thin);
            p.line_segment([pt(0.28, 0.28), pt(0.56, 0.28)], thin);
        }
        Icon::Fullscreen => {
            // Crisp 4 outward corner brackets
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                p.line_segment([pt(sx * 0.62, sy * 0.22), pt(sx * 0.62, sy * 0.62)], thin);
                p.line_segment([pt(sx * 0.22, sy * 0.62), pt(sx * 0.62, sy * 0.62)], thin);
            }
        }
        Icon::ExitFullscreen => {
            // Crisp 4 inward corner brackets
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                p.line_segment([pt(sx * 0.22, sy * 0.62), pt(sx * 0.22, sy * 0.22)], thin);
                p.line_segment([pt(sx * 0.62, sy * 0.22), pt(sx * 0.22, sy * 0.22)], thin);
            }
        }
    }
}

fn draw_arc(
    p: &Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    stroke: Stroke,
    steps: usize,
) {
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = start_rad + (end_rad - start_rad) * (i as f32 / steps as f32);
        pts.push(Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin()));
    }
    p.add(egui::Shape::line(pts, stroke));
}

/// Allocate a uniform `size × size` box and paint a vector icon inside it.
pub fn ui_icon(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_icon(ui.painter(), rect.center(), size, icon, color);
    resp
}
