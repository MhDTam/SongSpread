//! Soft, studio-grade pure-Rust UI micro-animation utilities (Linear / Apple ease-out style).
//! Drives smooth 60 FPS page transitions, sliding tab pills, modal fades, toast glides,
//! and buttery hover/toggle color interpolations with zero external dependencies.

use std::time::Instant;

use egui::{Color32, Context, Id};

/// Unslop single motion curve: `cubic-bezier(0.22, 1.0, 0.36, 1.0)` solved accurately.
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x <= 0.0 || x >= 1.0 {
        return x;
    }
    // Solve B_x(u) = x for P1=(0.22, 1.0), P2=(0.36, 1.0) via 5 Newton steps
    let mut u = x;
    for _ in 0..5 {
        let inv = 1.0 - u;
        let bx = 3.0 * inv * inv * u * 0.22 + 3.0 * inv * u * u * 0.36 + u * u * u;
        let dbx = 3.0 * inv * inv * 0.22 + 6.0 * inv * u * (0.36 - 0.22) + 3.0 * u * u * (1.0 - 0.36);
        if dbx.abs() < 1e-5 {
            break;
        }
        u = (u - (bx - x) / dbx).clamp(0.0, 1.0);
    }
    let inv = 1.0 - u;
    3.0 * inv * inv * u * 1.0 + 3.0 * inv * u * u * 1.0 + u * u * u
}

/// Alias to the single unified easing curve (`cubic-bezier(0.22, 1, 0.36, 1)`).
#[inline]
pub fn ease_out_quart(t: f32) -> f32 {
    ease_out_cubic(t)
}

#[inline]
pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Smoothly interpolate two `Color32` colors (RGBA channels).
#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.001 {
        return a;
    }
    if t >= 0.999 {
        return b;
    }
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Animate a boolean state (`hovered`, `active`, `checked`) with smooth cubic ease-out (`0.0..=1.0`).
#[inline]
pub fn anim_bool(ctx: &Context, id: Id, value: bool, duration_s: f32) -> f32 {
    let raw = ctx.animate_bool_with_time(id, value, duration_s);
    if value {
        ease_out_cubic(raw)
    } else {
        1.0 - ease_out_cubic(1.0 - raw)
    }
}

/// Smoothly animate a floating-point coordinate or dimension (sliding indicator pill, underline, bar).
#[inline]
pub fn anim_f32(ctx: &Context, id: Id, target: f32, duration_s: f32) -> f32 {
    ctx.animate_value_with_time(id, target, duration_s)
}

/// Compute `(opacity, y_slide_px)` for a soft page or tab entrance transition.
/// Requests high-cadence repaint automatically while the animation is in flight.
pub fn entrance_transition(
    ctx: &Context,
    started_at: Instant,
    duration_s: f32,
    slide_px: f32,
) -> (f32, f32) {
    let elapsed = started_at.elapsed().as_secs_f32();
    let raw = (elapsed / duration_s.max(0.01)).clamp(0.0, 1.0);
    if raw < 1.0 {
        ctx.request_repaint();
    }
    let eased = ease_out_quart(raw);
    let opacity = eased.clamp(0.0, 1.0);
    let y_offset = (1.0 - eased) * slide_px;
    (opacity, y_offset)
}

/// Compute `(opacity, y_offset_px)` for the bottom floating confirmation toast:
/// silky slide-up + fade-in over `220ms`, hold crisp, then soft slide-down + fade-out over `320ms`.
pub fn toast_transition(ctx: &Context, elapsed_s: f32, total_s: f32) -> (f32, f32) {
    let enter_s = 0.22_f32;
    let exit_s = 0.32_f32;
    let remaining = (total_s - elapsed_s).max(0.0);

    if elapsed_s < enter_s {
        ctx.request_repaint();
        let e = ease_out_quart(elapsed_s / enter_s);
        (e, (1.0 - e) * 16.0)
    } else if remaining < exit_s {
        ctx.request_repaint();
        let e = ease_out_cubic(remaining / exit_s);
        (e, (1.0 - e) * 12.0)
    } else {
        (1.0, 0.0)
    }
}

/// Apply soft scale/alpha multipliers to a `Color32`.
#[inline]
pub fn with_alpha_mul(col: Color32, alpha_mul: f32) -> Color32 {
    let a = (col.a() as f32 * alpha_mul.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a)
}
