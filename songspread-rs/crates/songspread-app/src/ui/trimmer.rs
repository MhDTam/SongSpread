use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use songspread_audio::{PlayRequest, PlaybackStatus};

use crate::app::SongSpreadApp;
use crate::arabic::shape_for_egui;
use crate::i18n::tr;
use crate::ui::widgets::{format_ms, primary_btn, secondary_btn, DESKTOP_RADIUS};

#[derive(Debug, Clone)]
pub struct TrimmerModal {
    pub clip_id: String,
    pub clip_name: String,
    pub file_path: String,
    pub duration_ms: u64,
    pub waveform: Vec<f32>,
    /// Normalized 0.0..1.0
    pub trim_start: f32,
    /// Normalized 0.0..1.0
    pub trim_end: f32,
    pub previewing: bool,
    pub error: Option<String>,
}

pub fn show_trimmer_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let Some(mut modal) = app.trimmer.clone() else {
        return;
    };
    let theme = app.theme();
    let lang = app.lang();
    let mut keep_open = true;
    let mut should_save = false;

    let win_w = (ctx.screen_rect().width() - 48.0).clamp(500.0, 740.0);

    egui::Window::new("Audio Trimmer")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(win_w, 438.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.2_f32, theme.border_active))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(20.0)),
        )
        .show(ctx, |ui| {
            let inner_w = win_w - 40.0;
            ui.set_max_width(inner_w);

            let (hdr_r, _) = ui.allocate_exact_size(Vec2::new(inner_w, 42.0), Sense::hover());
            let title_clip = Rect::from_min_max(
                hdr_r.min,
                Pos2::new(hdr_r.right() - 34.0, hdr_r.bottom()),
            );
            let tp = ui.painter().with_clip_rect(title_clip);
            tp.text(
                Pos2::new(hdr_r.left(), hdr_r.top() + 13.0),
                egui::Align2::LEFT_CENTER,
                tr(lang, "✂  Audio Trimmer", "✂  أداة قص الصوت"),
                egui::FontId::proportional(18.0),
                theme.text_primary,
            );
            tp.text(
                Pos2::new(hdr_r.left(), hdr_r.bottom() - 7.0),
                egui::Align2::LEFT_CENTER,
                format!(
                    "{}  ·  {}",
                    shape_for_egui(&modal.clip_name),
                    format_ms(modal.duration_ms)
                ),
                egui::FontId::proportional(11.5),
                theme.text_secondary,
            );

            let close_r = Rect::from_min_size(
                Pos2::new(hdr_r.right() - 28.0, hdr_r.top()),
                Vec2::splat(28.0),
            );
            let close_resp = ui.interact(close_r, ui.id().with("trim_close"), Sense::click());
            if close_resp.hovered() {
                ui.painter().rect_filled(
                    close_r,
                    Rounding::same(DESKTOP_RADIUS),
                    theme.card_hover,
                );
            }
            ui.painter().text(
                close_r.center(),
                egui::Align2::CENTER_CENTER,
                "✕",
                egui::FontId::proportional(13.5),
                if close_resp.hovered() {
                    theme.text_primary
                } else {
                    theme.text_hint
                },
            );
            if close_resp.clicked() {
                keep_open = false;
            }

            ui.add_space(12.0);

            if let Some(err) = &modal.error {
                ui.label(RichText::new(err).color(theme.error));
            } else {
                // Waveform box
                egui::Frame::none()
                    .fill(theme.background)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        let wf_size = Vec2::new((inner_w - 24.0).max(200.0), 172.0);
                        let (rect, resp) = ui.allocate_exact_size(wf_size, Sense::click_and_drag());
                        let p = ui.painter();

                        let bars = modal.waveform.len().max(1);
                        let bar_step = rect.width() / bars as f32;
                        let bar_w = (bar_step * 0.68).max(1.5);
                        let cy = rect.center().y;

                        for (i, &amp) in modal.waveform.iter().enumerate() {
                            let frac = i as f32 / bars as f32;
                            let in_range = frac >= modal.trim_start && frac <= modal.trim_end;
                            let col = if in_range {
                                theme.primary
                            } else {
                                Color32::from_rgba_unmultiplied(
                                    theme.text_hint.r(),
                                    theme.text_hint.g(),
                                    theme.text_hint.b(),
                                    90,
                                )
                            };
                            let h = (amp * rect.height() * 0.92).max(4.0);
                            let x = rect.left() + i as f32 * bar_step;
                            let r = Rect::from_min_max(
                                Pos2::new(x, cy - h * 0.5),
                                Pos2::new(x + bar_w, cy + h * 0.5),
                            );
                            p.rect_filled(r, Rounding::same(bar_w * 0.5), col);
                        }

                        let start_x = rect.left() + rect.width() * modal.trim_start;
                        let end_x = rect.left() + rect.width() * modal.trim_end;
                        let shade = Color32::from_rgba_unmultiplied(0, 0, 0, 125);
                        if start_x > rect.left() {
                            p.rect_filled(
                                Rect::from_min_max(rect.min, Pos2::new(start_x, rect.bottom())),
                                Rounding::ZERO,
                                shade,
                            );
                        }
                        if end_x < rect.right() {
                            p.rect_filled(
                                Rect::from_min_max(Pos2::new(end_x, rect.top()), rect.max),
                                Rounding::ZERO,
                                shade,
                            );
                        }

                        p.line_segment(
                            [Pos2::new(start_x, rect.top()), Pos2::new(start_x, rect.bottom())],
                            Stroke::new(2.5_f32, theme.primary_light),
                        );
                        p.line_segment(
                            [Pos2::new(end_x, rect.top()), Pos2::new(end_x, rect.bottom())],
                            Stroke::new(2.5_f32, theme.primary_light),
                        );

                        if modal.previewing && app.engine.status() == PlaybackStatus::Playing {
                            let pos_frac = (app.engine.position_ms() as f32
                                / modal.duration_ms.max(1) as f32)
                                .clamp(0.0, 1.0);
                            let px = rect.left() + rect.width() * pos_frac;
                            p.line_segment(
                                [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())],
                                Stroke::new(2.0_f32, theme.error),
                            );
                        }

                        if resp.dragged() {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                                let d_start = (frac - modal.trim_start).abs();
                                let d_end = (frac - modal.trim_end).abs();
                                if d_start <= d_end {
                                    modal.trim_start = frac.min(modal.trim_end - 0.02);
                                } else {
                                    modal.trim_end = frac.max(modal.trim_start + 0.02);
                                }
                            }
                        } else if resp.clicked() && modal.previewing {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                                app.engine
                                    .seek_ms((modal.duration_ms as f32 * frac) as u64);
                            }
                        }
                    });

                ui.add_space(12.0);

                // Precision 2-column sliders
                let start_ms = (modal.duration_ms as f32 * modal.trim_start) as u64;
                let end_ms = (modal.duration_ms as f32 * modal.trim_end) as u64;
                let selected_ms = end_ms.saturating_sub(start_ms);

                let half_w = (inner_w - 16.0) * 0.5;
                let (sl_rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, 42.0), Sense::hover());
                let left_sl = Rect::from_min_size(sl_rect.min, Vec2::new(half_w, 42.0));
                let right_sl = Rect::from_min_size(
                    Pos2::new(sl_rect.right() - half_w, sl_rect.top()),
                    Vec2::new(half_w, 42.0),
                );

                let mut l_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(left_sl)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                l_ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        tr(lang, "Start", "البداية"),
                        format_ms(start_ms)
                    ))
                    .monospace()
                    .size(11.5)
                    .color(theme.primary),
                );
                l_ui.spacing_mut().slider_width = (half_w - 8.0).max(120.0);
                let mut s = modal.trim_start;
                if l_ui
                    .add(
                        egui::Slider::new(&mut s, 0.0..=(modal.trim_end - 0.02).max(0.01))
                            .show_value(false),
                    )
                    .changed()
                {
                    modal.trim_start = s;
                }

                let mut r_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(right_sl)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                r_ui.label(
                    RichText::new(format!(
                        "{}: {}  ·  {}: {}",
                        tr(lang, "End", "النهاية"),
                        format_ms(end_ms),
                        tr(lang, "Length", "المدة"),
                        format_ms(selected_ms)
                    ))
                    .monospace()
                    .size(11.5)
                    .color(theme.success),
                );
                r_ui.spacing_mut().slider_width = (half_w - 8.0).max(120.0);
                let mut e = modal.trim_end;
                if r_ui
                    .add(
                        egui::Slider::new(&mut e, (modal.trim_start + 0.02).min(0.99)..=1.0)
                            .show_value(false),
                    )
                    .changed()
                {
                    modal.trim_end = e;
                }

                ui.add_space(16.0);

                // Uniform 30px desktop footer buttons
                ui.horizontal(|ui| {
                    let preview_lbl = if modal.previewing
                        && app.engine.status() == PlaybackStatus::Playing
                    {
                        tr(lang, "⏹ Stop Preview", "⏹ إيقاف المعاينة")
                    } else {
                        tr(lang, "▶ Preview Trim", "▶ معاينة القص")
                    };
                    if secondary_btn(ui, &preview_lbl, 126.0, &theme).clicked() {
                        if modal.previewing && app.engine.status() == PlaybackStatus::Playing {
                            app.engine.stop();
                            modal.previewing = false;
                        } else {
                            let _ = app.engine.play(PlayRequest {
                                clip_id: modal.clip_id.clone(),
                                file_path: modal.file_path.clone(),
                                trim_start_ms: start_ms,
                                trim_end_ms: end_ms,
                                volume_db: 0.0,
                                normalize: false,
                                loop_single: false,
                            });
                            modal.previewing = true;
                        }
                    }

                    let rst_lbl = tr(lang, "Reset Full", "إعادة كامل المقطع");
                    if secondary_btn(ui, &rst_lbl, 100.0, &theme).clicked() {
                        modal.trim_start = 0.0;
                        modal.trim_end = 1.0;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let save_lbl = tr(lang, "Save Trim", "حفظ القص");
                        let cancel_lbl = tr(lang, "Cancel", "إلغاء");
                        if primary_btn(ui, &save_lbl, 104.0, &theme).clicked() {
                            should_save = true;
                            keep_open = false;
                        }
                        ui.add_space(8.0);
                        if secondary_btn(ui, &cancel_lbl, 80.0, &theme).clicked() {
                            keep_open = false;
                        }
                    });
                });
            }
        });

    if should_save {
        let start_ms = (modal.duration_ms as f32 * modal.trim_start) as u64;
        let end_ms = if modal.trim_end >= 0.995 {
            0
        } else {
            (modal.duration_ms as f32 * modal.trim_end) as u64
        };
        if let Some(clip) = app.state.clips.iter_mut().find(|c| c.id == modal.clip_id) {
            clip.trim_start_ms = start_ms;
            clip.trim_end_ms = end_ms;
            clip.duration_ms = Some(modal.duration_ms);
        }
        app.resync_hotkeys();
        app.state.save();
        let msg = app.t("Trim points saved", "تم حفظ نقاط القص");
        app.toast(msg);
    }

    if !keep_open {
        if modal.previewing {
            app.engine.stop();
        }
        app.trimmer = None;
    } else {
        app.trimmer = Some(modal);
    }
}
