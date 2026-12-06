use egui::{Color32, Pos2, Rect, Response, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use crate::anim::{anim_bool, anim_f32, lerp_color, lerp_f32};
use crate::theme::AppThemeData;

/// Uniform Windows desktop control height on the 4px spacing grid (`8 × 4px = 32px`).
pub const DESKTOP_BTN_H: f32 = 32.0;
/// Control corner radius (`8px`; cards use `12px`, windows/modals use `14px`).
pub const DESKTOP_RADIUS: f32 = 8.0;

/// Draws the SongSpread equalizer-bars logo vector icon.
pub fn draw_logo_icon(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let heights = [0.38, 0.72, 1.0, 0.62, 0.34];
    let bar_w = size * 0.12;
    let gap = (size - bar_w * heights.len() as f32) / (heights.len() as f32 + 1.0);
    let cy = rect.center().y;

    for (i, &h_frac) in heights.iter().enumerate() {
        let x = rect.left() + gap * (i as f32 + 1.0) + bar_w * i as f32;
        let h = size * 0.85 * h_frac;
        let bar = Rect::from_min_max(Pos2::new(x, cy - h * 0.5), Pos2::new(x + bar_w, cy + h * 0.5));
        p.rect_filled(bar, Rounding::same(bar_w * 0.5), color);
    }
}

/// Smooth audio peak meter.
pub fn draw_volume_meter(
    ui: &mut Ui,
    value: f32,
    width: f32,
    height: f32,
    theme: &AppThemeData,
    fill_override: Option<Color32>,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();
    let rounding = Rounding::same(height * 0.5);

    p.rect_filled(rect, rounding, theme.surface_variant);

    let clamped = value.clamp(0.0, 1.0);
    if clamped > 0.005 {
        let fill_w = (rect.width() * clamped).max(height);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        let col = fill_override.unwrap_or_else(|| {
            if clamped > 0.88 {
                theme.error
            } else if clamped > 0.7 {
                theme.warning
            } else {
                theme.primary
            }
        });
        p.rect_filled(fill_rect, rounding, col);
    }
}

/// High-contrast Windows 11 desktop toggle switch (unmistakable ON vs OFF!).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, theme: &AppThemeData) -> Response {
    let desired_size = Vec2::new(38.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = anim_bool(ui.ctx(), response.id.with("on"), *on, 0.18);
        let hover_t = anim_bool(ui.ctx(), response.id.with("hov"), response.hovered(), 0.13);
        let p = ui.painter();
        let radius = rect.height() * 0.5;

        let off_bg = lerp_color(theme.surface_variant, theme.card_hover, hover_t);
        let bg = lerp_color(off_bg, theme.primary, how_on);

        let off_border = lerp_color(theme.border, theme.border_active, hover_t);
        let border_col = lerp_color(off_border, theme.primary_light, how_on);

        p.rect(
            rect,
            Rounding::same(radius),
            bg,
            Stroke::new(1.0_f32, border_col),
        );

        let circle_x = lerp_f32(rect.left() + radius, rect.right() - radius, how_on);
        let center = Pos2::new(circle_x, rect.center().y);
        let knob_col = lerp_color(theme.text_secondary, theme.on_primary, how_on);
        let knob_r = lerp_f32(radius - 3.8, radius - 3.2, how_on.max(hover_t * 0.5));
        p.circle_filled(center, knob_r, knob_col);
    }

    response
}

/// Crisp Windows desktop card container (12px outer radius, 20px padding on 4px grid).
pub fn card_frame(theme: &AppThemeData) -> egui::Frame {
    egui::Frame::none()
        .fill(theme.card)
        .stroke(Stroke::new(1.0_f32, theme.border))
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::same(20.0))
}

/// Signature tactile keycap badge for bound global hotkeys (4px radius, hairline border, mono text).
pub fn paint_keycap(p: &egui::Painter, rect: Rect, label: &str, theme: &AppThemeData) {
    p.rect(
        rect,
        Rounding::same(4.0),
        theme.surface_variant,
        Stroke::new(1.0_f32, theme.border),
    );
    // Subtle recessed bottom lip (hardware keycap tactile cue)
    p.line_segment(
        [
            Pos2::new(rect.left() + 3.0, rect.bottom() - 0.5),
            Pos2::new(rect.right() - 3.0, rect.bottom() - 0.5),
        ],
        Stroke::new(1.0_f32, theme.border_active),
    );
    p.with_clip_rect(rect.shrink2(Vec2::new(3.0, 0.0))).text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::monospace(10.0),
        theme.text_primary,
    );
}

/// Uniform primary desktop action button (`30px` height, solid `theme.primary` fill).
pub fn primary_btn(ui: &mut Ui, label: &str, min_w: f32, theme: &AppThemeData) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.0)
                .strong()
                .color(theme.on_primary),
        )
        .fill(theme.primary)
        .stroke(Stroke::new(1.0_f32, theme.primary_light))
        .rounding(Rounding::same(DESKTOP_RADIUS))
        .min_size(Vec2::new(min_w, DESKTOP_BTN_H)),
    )
}

/// Uniform secondary desktop button (`30px` height, bordered surface).
pub fn secondary_btn(ui: &mut Ui, label: &str, min_w: f32, theme: &AppThemeData) -> Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.0).color(theme.text_primary))
            .fill(theme.surface_variant)
            .stroke(Stroke::new(1.0_f32, theme.border))
            .rounding(Rounding::same(DESKTOP_RADIUS))
            .min_size(Vec2::new(min_w, DESKTOP_BTN_H)),
    )
}

/// Uniform danger desktop button (`30px` height).
pub fn danger_btn(ui: &mut Ui, label: &str, min_w: f32, theme: &AppThemeData) -> Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.0).strong().color(theme.error))
            .fill(theme.surface_variant)
            .stroke(Stroke::new(1.0_f32, theme.border))
            .rounding(Rounding::same(DESKTOP_RADIUS))
            .min_size(Vec2::new(min_w, DESKTOP_BTN_H)),
    )
}

/// Crisp segmented tab/option button with smooth soft color transition.
pub fn seg_btn(
    ui: &mut Ui,
    label: &str,
    active: bool,
    width: f32,
    height: f32,
    theme: &AppThemeData,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let act_t = anim_bool(ui.ctx(), resp.id.with("act"), active, 0.16);
    let hov_t = anim_bool(ui.ctx(), resp.id.with("hov"), resp.hovered(), 0.12);

    let idle_bg = lerp_color(Color32::TRANSPARENT, theme.card_hover, hov_t);
    let bg = lerp_color(idle_bg, theme.primary, act_t);

    let idle_fg = lerp_color(theme.text_secondary, theme.text_primary, hov_t);
    let fg = lerp_color(idle_fg, theme.on_primary, act_t);

    if bg.a() > 0 {
        ui.painter().rect_filled(rect, Rounding::same(5.0), bg);
    }
    ui.painter()
        .with_clip_rect(rect.shrink2(Vec2::new(4.0, 0.0)))
        .text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(12.0),
            fg,
        );
    resp.clicked()
}

/// Studio segmented tab bar with a SINGLE smoothly gliding active pill indicator
/// (Linear / Apple Framer-Motion style!). Returns `Some(clicked_idx)` when a tab is clicked.
pub fn sliding_tab_bar(
    ui: &mut Ui,
    id_salt: &str,
    labels: &[String],
    active_idx: usize,
    total_w: f32,
    height: f32,
    theme: &AppThemeData,
) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }
    let count = labels.len();
    let active_clamped = active_idx.min(count - 1);
    let mut clicked = None;

    let (outer, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    let p = ui.painter().clone();
    p.rect(
        outer,
        Rounding::same(8.0),
        theme.surface,
        Stroke::new(1.0_f32, theme.border),
    );

    let pad = 3.0_f32;
    let gap = 3.0_f32;
    let inner_w = (outer.width() - pad * 2.0 - gap * (count as f32 - 1.0)).max(40.0);
    let tab_w = inner_w / count as f32;
    let tab_h = (outer.height() - pad * 2.0).max(18.0);

    // Smoothly glide the active pill X across the tab bar
    let target_x = outer.left() + pad + active_clamped as f32 * (tab_w + gap);
    let pill_id = ui.id().with(id_salt).with("slide_x");
    let anim_x = anim_f32(ui.ctx(), pill_id, target_x, 0.20);
    let pill_rect = Rect::from_min_size(Pos2::new(anim_x, outer.top() + pad), Vec2::new(tab_w, tab_h));
    p.rect_filled(pill_rect, Rounding::same(6.0), theme.primary);

    for (i, label) in labels.iter().enumerate() {
        let tx = outer.left() + pad + i as f32 * (tab_w + gap);
        let tab_rect = Rect::from_min_size(Pos2::new(tx, outer.top() + pad), Vec2::new(tab_w, tab_h));
        let resp = ui.interact(tab_rect, ui.id().with(id_salt).with(i), Sense::click());
        let is_act = i == active_clamped;
        let act_t = anim_bool(ui.ctx(), resp.id.with("t_act"), is_act, 0.16);
        let hov_t = anim_bool(ui.ctx(), resp.id.with("t_hov"), resp.hovered() && !is_act, 0.12);

        if hov_t > 0.01 && !is_act {
            p.rect_filled(
                tab_rect,
                Rounding::same(6.0),
                lerp_color(Color32::TRANSPARENT, theme.card_hover, hov_t * 0.8),
            );
        }

        let idle_fg = lerp_color(theme.text_secondary, theme.text_primary, hov_t);
        let fg = lerp_color(idle_fg, theme.on_primary, act_t);
        p.with_clip_rect(tab_rect.shrink2(Vec2::new(4.0, 0.0))).text(
            tab_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(12.0),
            fg,
        );

        if resp.clicked() {
            clicked = Some(i);
        }
    }

    clicked
}

/// Format milliseconds as `MM:SS`.
pub fn format_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

/// Pure-Rust single-line `TextEdit` with full connected RTL Arabic shaping,
/// accurate blinking caret, selection highlight, horizontal auto-scroll, and click-to-place cursor.
/// Automatically falls back to standard `egui::TextEdit` when the text has no Arabic characters.
pub fn rtl_text_edit(
    ui: &mut Ui,
    text: &mut String,
    width: f32,
    hint: &str,
    font_size: f32,
    frame: bool,
    theme: &AppThemeData,
) -> Response {
    let font_id = egui::FontId::proportional(font_size);
    if !crate::arabic::contains_arabic(text) {
        return ui.add(
            egui::TextEdit::singleline(text)
                .hint_text(hint)
                .frame(frame)
                .desired_width(width)
                .font(font_id),
        );
    }

    // Let egui own native Windows keyboard input, IME, Backspace, Ctrl+A/C/V/X, and focus,
    // while rendering the connected RTL Arabic presentation cleanly on top.
    let mut output = ui
        .scope(|ui| {
            ui.visuals_mut().text_cursor.stroke = Stroke::NONE;
            ui.visuals_mut().selection.bg_fill = Color32::TRANSPARENT;
            egui::TextEdit::singleline(text)
                .hint_text(hint)
                .frame(frame)
                .desired_width(width)
                .font(font_id.clone())
                .text_color(Color32::TRANSPARENT)
                .show(ui)
        })
        .inner;

    let rect = output.response.rect;
    let pad_x = if frame { 7.0 } else { 1.0 };
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + pad_x, rect.top() + 2.0),
        Pos2::new((rect.right() - pad_x).max(rect.left() + pad_x + 4.0), rect.bottom() - 2.0),
    );

    let shaped_full = crate::arabic::shape_for_egui(text);
    let measure = |s: &str| -> f32 {
        ui.fonts(|f| {
            f.layout_no_wrap(s.to_string(), font_id.clone(), theme.text_primary)
                .size()
                .x
        })
    };
    let total_w = measure(&shaped_full);

    let char_count = text.chars().count();
    let (sel_start, sel_end, caret_idx) = if let Some(cr) = output.cursor_range {
        let a = cr.primary.ccursor.index.min(char_count);
        let b = cr.secondary.ccursor.index.min(char_count);
        (a.min(b), a.max(b), a)
    } else {
        (char_count, char_count, char_count)
    };

    let prefix_w = |idx: usize| -> f32 {
        if idx == 0 {
            0.0
        } else if idx >= char_count {
            total_w
        } else {
            let prefix: String = text.chars().take(idx).collect();
            measure(&crate::arabic::shape_for_egui(&prefix))
        }
    };

    let caret_off = prefix_w(caret_idx);
    let mut anchor_right_x = inner.right();
    if total_w > inner.width() {
        let caret_x = anchor_right_x - caret_off;
        if caret_x < inner.left() + 8.0 {
            anchor_right_x += (inner.left() + 8.0) - caret_x;
        }
        anchor_right_x = anchor_right_x
            .min(inner.left() + total_w + 2.0)
            .max(inner.right());
    }

    // Map mouse clicks inside the Arabic string back to the nearest logical character index
    if output.response.clicked() {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let dist_from_right = (anchor_right_x - pos.x).clamp(0.0, total_w);
            let mut best_idx = 0usize;
            let mut best_err = f32::MAX;
            for idx in 0..=char_count {
                let err = (prefix_w(idx) - dist_from_right).abs();
                if err < best_err {
                    best_err = err;
                    best_idx = idx;
                }
            }
            output.state.cursor.set_char_range(Some(
                egui::text::CCursorRange::one(egui::text::CCursor::new(best_idx)),
            ));
            output.state.store(ui.ctx(), output.response.id);
        }
    }

    let p = ui.painter().with_clip_rect(inner);

    // Selection highlight
    if output.response.has_focus() && sel_start < sel_end {
        let x_right = anchor_right_x - prefix_w(sel_start);
        let x_left = anchor_right_x - prefix_w(sel_end);
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(x_left, inner.top() + 1.0),
                Pos2::new(x_right, inner.bottom() - 1.0),
            ),
            Rounding::same(2.0),
            theme.primary_subtle,
        );
    }

    // Connected RTL Arabic text
    p.text(
        Pos2::new(anchor_right_x, inner.center().y),
        egui::Align2::RIGHT_CENTER,
        &shaped_full,
        font_id,
        theme.text_primary,
    );

    // Blinking RTL caret when focused
    if output.response.has_focus() {
        let blink_on = ((ui.input(|i| i.time) * 2.0) as i64) % 2 == 0;
        if blink_on {
            let cx = (anchor_right_x - caret_off).clamp(inner.left() + 1.0, inner.right() - 1.0);
            p.line_segment(
                [Pos2::new(cx, inner.top() + 2.0), Pos2::new(cx, inner.bottom() - 2.0)],
                Stroke::new(1.5_f32, theme.primary),
            );
        }
    }

    output.response
}
