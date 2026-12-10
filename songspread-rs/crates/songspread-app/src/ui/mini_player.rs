use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};
use songspread_audio::PlaybackStatus;

use crate::anim::{anim_bool, lerp_color};
use crate::app::SongSpreadApp;
use crate::arabic::shape_for_egui;
use crate::i18n::tr;
use crate::models::{InjectionModeSetting, SoundClip};
use crate::ui::icons::{paint_icon, ui_icon, Icon};
use crate::ui::widgets::{
    draw_logo_icon, draw_volume_meter, format_ms, paint_keycap, primary_btn, rtl_text_edit,
};

/// Crisp Windows desktop bottom playback bar (66px height, exact 3-column geometry).
pub fn show_bottom_player(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let theme = app.theme();
    let status = app.engine.status();
    let is_playing = status == PlaybackStatus::Playing;
    let is_loading = app.engine.is_loading();
    let cur_id = app.engine.current_clip_id();
    let current_clip = cur_id
        .as_deref()
        .and_then(|id| app.state.clips.iter().find(|c| c.id == id))
        .cloned();

    let scrub_id = egui::Id::new("bottom_seek_scrub_preview_ms");
    if status == PlaybackStatus::Idle {
        ctx.data_mut(|d| d.remove::<u64>(scrub_id));
    }
    let scrub_preview: Option<u64> = ctx.data(|d| d.get_temp::<u64>(scrub_id));
    let pos_ms = scrub_preview.unwrap_or_else(|| app.engine.position_ms());
    let dur_ms = app.engine.duration_ms().max(1);
    let progress = if status == PlaybackStatus::Idle {
        0.0
    } else {
        (pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0)
    };

    egui::TopBottomPanel::bottom("bottom_mini_player")
        .exact_height(66.0)
        .frame(
            egui::Frame::none()
                .fill(theme.mini_player_bg)
                .inner_margin(egui::Margin::ZERO),
        )
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let full_w = full.width();

            // 1. Top seek track (expands on hover)
            let (bar_rect, bar_resp) =
                ui.allocate_exact_size(Vec2::new(full_w, 4.0), Sense::click_and_drag());
            let track_h = if bar_resp.hovered() || bar_resp.dragged() {
                4.0
            } else {
                2.5
            };
            let track_rect = Rect::from_min_size(bar_rect.min, Vec2::new(full_w, track_h));
            ui.painter()
                .rect_filled(track_rect, Rounding::ZERO, theme.surface_variant);
            if progress > 0.0 {
                let fill = Rect::from_min_size(
                    track_rect.min,
                    Vec2::new(track_rect.width() * progress, track_h),
                );
                ui.painter().rect_filled(fill, Rounding::ZERO, theme.primary);
            }
            if status != PlaybackStatus::Idle {
                if bar_resp.dragged() {
                    if let Some(pos) = bar_resp.interact_pointer_pos() {
                        let frac = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
                        let target_ms = (dur_ms as f32 * frac) as u64;
                        ctx.data_mut(|d| d.insert_temp(scrub_id, target_ms));
                        // Live 0ms scrub if already resident in RAM; otherwise preview smoothly & commit on release!
                        if app.engine.is_position_resident(target_ms) {
                            app.engine.seek_ms(target_ms);
                        }
                    }
                } else if bar_resp.drag_stopped() {
                    let target_ms = bar_resp
                        .interact_pointer_pos()
                        .map(|pos| {
                            let frac = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
                            (dur_ms as f32 * frac) as u64
                        })
                        .or(scrub_preview);
                    ctx.data_mut(|d| d.remove::<u64>(scrub_id));
                    if let Some(ms) = target_ms {
                        app.engine.seek_ms(ms);
                    }
                } else if bar_resp.clicked() {
                    ctx.data_mut(|d| d.remove::<u64>(scrub_id));
                    if let Some(pos) = bar_resp.interact_pointer_pos() {
                        let frac = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
                        app.engine.seek_ms((dur_ms as f32 * frac) as u64);
                    }
                } else if scrub_preview.is_some() {
                    ctx.data_mut(|d| d.remove::<u64>(scrub_id));
                }
            }

            // 2. True symmetric 3-column desktop geometry (transport controls DEAD CENTER at every width!)
            let row_rect = Rect::from_min_size(
                Pos2::new(full.left(), bar_rect.bottom()),
                Vec2::new(full_w, full.bottom() - bar_rect.bottom()),
            );

            let right_w = 396.0_f32.min((full_w * 0.42).max(290.0));
            let center_w = 196.0_f32;
            let center_x = (row_rect.center().x - center_w * 0.5)
                .clamp(row_rect.left() + 170.0, (row_rect.right() - right_w - center_w - 8.0).max(row_rect.left() + 170.0));

            let left_rect = Rect::from_min_size(
                Pos2::new(row_rect.left() + 16.0, row_rect.top()),
                Vec2::new((center_x - row_rect.left() - 28.0).clamp(120.0, 460.0), row_rect.height()),
            );
            let center_rect = Rect::from_min_size(
                Pos2::new(center_x, row_rect.top()),
                Vec2::new(center_w, row_rect.height()),
            );
            let right_rect = Rect::from_min_size(
                Pos2::new(row_rect.right() - right_w, row_rect.top()),
                Vec2::new(right_w - 14.0, row_rect.height()),
            );

            // LEFT COLUMN: Now Playing
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            left_ui.set_clip_rect(left_rect);
            if let Some(clip) = &current_clip {
                let (badge_col, badge_fg) = if clip.use_custom_color {
                    let rgb = clip.color_rgb;
                    (
                        Color32::from_rgb(
                            ((rgb >> 16) & 0xFF) as u8,
                            ((rgb >> 8) & 0xFF) as u8,
                            (rgb & 0xFF) as u8,
                        ),
                        Color32::WHITE,
                    )
                } else {
                    (theme.primary, theme.on_primary)
                };
                let (r, _) = left_ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                left_ui.painter().rect_filled(r, Rounding::same(6.0), badge_col);
                if !clip.emoji.is_empty()
                    && clip.emoji.chars().all(|c| (c as u32) < 0x2000 && !c.is_control())
                {
                    left_ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        &clip.emoji,
                        egui::FontId::proportional(15.0),
                        badge_fg,
                    );
                } else {
                    paint_icon(left_ui.painter(), r.center(), 16.0, Icon::Sounds, badge_fg);
                }

                let text_x = r.right() + 10.0;
                let text_clip = Rect::from_min_max(
                    Pos2::new(text_x, left_rect.top()),
                    Pos2::new(left_rect.right(), left_rect.bottom()),
                );
                let tp = left_ui.painter().with_clip_rect(text_clip);
                let display_name = shape_for_egui(&clip.name);
                tp.text(
                    Pos2::new(text_x, left_rect.center().y - 8.0),
                    egui::Align2::LEFT_CENTER,
                    display_name,
                    egui::FontId::proportional(12.5),
                    theme.text_primary,
                );
                let sub = if is_loading {
                    app.t("Loading audio...", "جارٍ تحميل الصوت...")
                } else {
                    format!("{} / {}", format_ms(pos_ms), format_ms(dur_ms))
                };
                tp.text(
                    Pos2::new(text_x, left_rect.center().y + 9.0),
                    egui::Align2::LEFT_CENTER,
                    sub,
                    egui::FontId::monospace(10.5),
                    theme.text_hint,
                );
            } else {
                let (r, _) = left_ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                left_ui
                    .painter()
                    .rect_filled(r, Rounding::same(6.0), theme.surface_variant);
                paint_icon(left_ui.painter(), r.center(), 15.0, Icon::Sounds, theme.text_hint);
                left_ui.add_space(10.0);
                let idle_lbl = app.t("Ready — select a sound", "جاهز — اختر مقطعاً صوتياً");
                left_ui.label(RichText::new(idle_lbl).size(12.0).color(theme.text_hint));
            }

            // CENTER COLUMN: Crisp Desktop Transport Bar
            let mut center_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(center_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            center_ui.spacing_mut().item_spacing.x = 6.0;
            let controls_w = 28.0 * 4.0 + 36.0 + 6.0 * 4.0;
            let pad = ((center_rect.width() - controls_w) * 0.5).max(0.0);
            if pad > 0.0 {
                center_ui.add_space(pad);
            }
            let tip_prev = app.t("Previous", "السابق");
            let tip_stop = app.t("Stop All", "إيقاف الكل");
            let tip_next = app.t("Next", "التالي");
            let tip_loop = app.t("Toggle Loop", "تبديل التكرار");

            if transport_btn(&mut center_ui, Icon::Prev, theme.text_secondary, 13.0, &theme)
                .on_hover_text(tip_prev)
                .clicked()
            {
                app.play_previous_clip();
            }
            if transport_btn(&mut center_ui, Icon::Stop, theme.text_secondary, 11.5, &theme)
                .on_hover_text(tip_stop)
                .clicked()
            {
                app.engine.stop();
            }

            // Desktop square-rounded Play / Pause button
            let (play_rect, play_resp) =
                center_ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
            let btn_bg = if play_resp.hovered() {
                theme.primary_light
            } else {
                theme.primary
            };
            center_ui
                .painter()
                .rect_filled(play_rect, Rounding::same(8.0), btn_bg);
            if is_loading {
                center_ui.painter().text(
                    play_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "…",
                    egui::FontId::proportional(14.5),
                    theme.on_primary,
                );
            } else {
                paint_icon(
                    center_ui.painter(),
                    play_rect.center(),
                    14.5,
                    if is_playing { Icon::Pause } else { Icon::Play },
                    theme.on_primary,
                );
            }
            if play_resp.clicked() {
                app.toggle_play_pause();
            }

            if transport_btn(&mut center_ui, Icon::Next, theme.text_secondary, 13.0, &theme)
                .on_hover_text(tip_next)
                .clicked()
            {
                app.play_next_clip();
            }
            let loop_col = if app.state.settings.loop_single {
                theme.primary
            } else {
                theme.text_secondary
            };
            if transport_btn(&mut center_ui, Icon::Repeat, loop_col, 13.0, &theme)
                .on_hover_text(tip_loop)
                .clicked()
            {
                app.state.settings.loop_single = !app.state.settings.loop_single;
                app.engine.set_loop_single(app.state.settings.loop_single);
                app.resync_hotkeys();
                app.state.save();
            }

            // RIGHT COLUMN: STREAM + MONITOR + Compact HUD button
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            // Expand clip rect by 4px so slider knob outer strokes at 0% are never clipped!
            right_ui.set_clip_rect(right_rect.expand(4.0));
            right_ui.spacing_mut().interact_size.y = 18.0;
            right_ui.spacing_mut().button_padding = Vec2::new(2.0, 1.0);
            // Generous 14px spacing between Mic mix, Headset, and Mini-HUD button so labels NEVER collide or clip!
            let col_gap = 14.0_f32;
            let slider_col_w = ((right_rect.width() - 36.0 - col_gap * 2.0) * 0.5).clamp(118.0, 158.0);
            let slider_w = (slider_col_w - 60.0).max(58.0);
            right_ui.spacing_mut().slider_width = slider_w;
            right_ui.spacing_mut().item_spacing.x = col_gap;
            right_ui.add_space(4.0);

            let mut inj_on = app.state.settings.injection_enabled;
            let mut sv = app.state.settings.stream_volume;
            let stream_lbl = if inj_on {
                app.t("Mic mix", "بث المايك")
            } else {
                app.t("Mic off", "البث مكتوم")
            };
            let stream_tip = app.t("Toggle mic injection", "تفعيل أو كتم الحقن");
            right_ui.allocate_ui_with_layout(
                Vec2::new(slider_col_w, 44.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let lbl_col = if inj_on {
                        theme.text_secondary
                    } else {
                        theme.error
                    };
                    let clicked_hdr = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let r1 = ui_icon(
                                ui,
                                if inj_on { Icon::Mic } else { Icon::MicOff },
                                11.5,
                                if inj_on { theme.primary } else { theme.error },
                            );
                            let r2 = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(&stream_lbl).size(10.5).color(lbl_col),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text(stream_tip);
                            r1.interact(Sense::click()).clicked() || r2.clicked()
                        })
                        .inner;
                    if clicked_hdr {
                        inj_on = !inj_on;
                        app.state.settings.injection_enabled = inj_on;
                        app.engine.set_injection_enabled(inj_on);
                        app.state.save();
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.add_space(2.0);
                        if ui
                            .add(egui::Slider::new(&mut sv, 0.0..=1.5).show_value(false))
                            .changed()
                        {
                            app.state.settings.stream_volume = sv;
                            app.engine.set_stream_volume(sv);
                            app.state.save();
                        }
                        ui.label(
                            RichText::new(format!("{}%", (sv * 100.0).round() as i32))
                                .monospace()
                                .size(10.0)
                                .color(theme.text_secondary),
                        );
                    });
                },
            );

            let mut mon_on = app.state.settings.monitor_enabled;
            let mut mv = app.state.settings.monitor_volume;
            let mon_lbl = if mon_on {
                app.t("Headset", "السماعة")
            } else {
                app.t("Muted", "مكتوم")
            };
            let mon_tip = app.t("Mute or unmute headphones", "كتم أو تشغيل السماعة");
            right_ui.allocate_ui_with_layout(
                Vec2::new(slider_col_w, 44.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let lbl_col = if mon_on {
                        theme.text_secondary
                    } else {
                        theme.error
                    };
                    let clicked_hdr = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let r1 = ui_icon(
                                ui,
                                if mon_on { Icon::Headphones } else { Icon::VolumeOff },
                                11.5,
                                if mon_on { theme.text_secondary } else { theme.error },
                            );
                            let r2 = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(&mon_lbl).size(10.5).color(lbl_col),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text(mon_tip);
                            r1.interact(Sense::click()).clicked() || r2.clicked()
                        })
                        .inner;
                    if clicked_hdr {
                        mon_on = !mon_on;
                        app.state.settings.monitor_enabled = mon_on;
                        app.engine.set_monitor_enabled(mon_on);
                        app.state.save();
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.add_space(2.0);
                        if ui
                            .add(egui::Slider::new(&mut mv, 0.0..=1.5).show_value(false))
                            .changed()
                        {
                            app.state.settings.monitor_volume = mv;
                            app.engine.set_monitor_volume(mv);
                            app.state.save();
                        }
                        ui.label(
                            RichText::new(format!("{}%", (mv * 100.0).round() as i32))
                                .monospace()
                                .size(10.0)
                                .color(theme.text_secondary),
                        );
                    });
                },
            );

            // Compact Mini-HUD vector button
            let (m_rect, m_resp) = right_ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
            let m_hov = anim_bool(right_ui.ctx(), m_resp.id.with("mh"), m_resp.hovered(), 0.12);
            if m_hov > 0.01 {
                right_ui.painter().rect_filled(
                    m_rect,
                    Rounding::same(6.0),
                    lerp_color(Color32::TRANSPARENT, theme.card_hover, m_hov),
                );
            }
            paint_icon(
                right_ui.painter(),
                m_rect.center(),
                15.0,
                Icon::MiniPlayer,
                lerp_color(theme.text_secondary, theme.primary_light, m_hov),
            );
            let mini_tip = app.t("Floating mini player", "النافذة المصغّرة العائمة");
            if m_resp.on_hover_text(mini_tip).clicked() {
                app.toggle_mini_mode(ctx);
            }
        });
}

/// Pro Floating Mini-Player Deck HUD (100% Pure Rust):
/// - Draggable studio header with live APO status pill, Pin, Opacity drawer, Deck collapse, Expand & Minimize.
/// - Now-Playing hero card with live seek/scrub bar, transport controls, loop toggle, and peak meter.
/// - Dual-channel Mic Injection & Headphones quick mixer with click-to-mute icons.
/// - Expandable 2-column Quick-Fire Sound Pads Deck with live RTL Arabic/English search & hotkey badges.
pub fn show_floating_mini_player(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let theme = app.theme();
    let lang = app.lang();
    let status = app.engine.status();
    let is_playing = status == PlaybackStatus::Playing;
    let is_loading = app.engine.is_loading();
    let cur_id = app.engine.current_clip_id();
    let current_clip = cur_id
        .as_deref()
        .and_then(|id| app.state.clips.iter().find(|c| c.id == id))
        .cloned();

    let mini_scrub_id = egui::Id::new("mini_seek_scrub_preview_ms");
    if status == PlaybackStatus::Idle {
        ctx.data_mut(|d| d.remove::<u64>(mini_scrub_id));
    }
    let mini_scrub_preview: Option<u64> = ctx.data(|d| d.get_temp::<u64>(mini_scrub_id));
    let pos_ms = mini_scrub_preview.unwrap_or_else(|| app.engine.position_ms());
    let dur_ms = app.engine.duration_ms().max(1);
    let progress = if status == PlaybackStatus::Idle {
        0.0
    } else {
        (pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0)
    };

    let alpha = (app.state.settings.mini_player_opacity.clamp(0.40, 1.0) * 255.0) as u8;
    let bg = Color32::from_rgba_unmultiplied(
        theme.background.r(),
        theme.background.g(),
        theme.background.b(),
        alpha,
    );
    let card_bg = Color32::from_rgba_unmultiplied(
        theme.card.r(),
        theme.card.g(),
        theme.card.b(),
        alpha.saturating_add(16),
    );

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, theme.border_active))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::symmetric(8.0, 7.0)),
        )
        .show(ctx, |ui| {
            let avail_w = ui.available_width().max(280.0);

            // ── ZONE 1: SLIM DRAGGABLE HEADER BAR (22px) ──
            let (hdr_rect, hdr_drag) =
                ui.allocate_exact_size(Vec2::new(avail_w, 22.0), Sense::drag());
            if hdr_drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            let right_btns_w = 5.0 * 21.0 + 4.0 * 2.0;
            let left_hdr_rect = Rect::from_min_size(
                hdr_rect.min,
                Vec2::new((avail_w - right_btns_w - 6.0).max(110.0), 22.0),
            );
            let right_hdr_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.right() - right_btns_w, hdr_rect.top()),
                Vec2::new(right_btns_w, 22.0),
            );

            // Left: Logo + Brand + Live APO Status Pill
            let mut l_hdr = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_hdr_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            l_hdr.spacing_mut().item_spacing.x = 5.0;
            draw_logo_icon(&mut l_hdr, 14.0, theme.primary);
            l_hdr.label(
                RichText::new("SongSpread")
                    .size(11.5)
                    .strong()
                    .color(theme.text_primary),
            );

            let (dot_col, status_txt) = if !app.state.settings.injection_enabled {
                (theme.text_hint, tr(lang, "Muted", "مكتوم"))
            } else if app.state.settings.injection_mode == InjectionModeSetting::VirtualCable {
                (theme.primary, tr(lang, "VB-Cable", "كابل افتراضي"))
            } else if app.apo_status.ipc_connected {
                (theme.success, tr(lang, "APO · 0ms", "APO · 0ms"))
            } else if app.apo_status.attached_stage.is_some() {
                (theme.warning, tr(lang, "APO Ready", "APO جاهز"))
            } else {
                (theme.error, tr(lang, "No APO", "غير متصل"))
            };

            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(
                    dot_col.r(),
                    dot_col.g(),
                    dot_col.b(),
                    28,
                ))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 90),
                ))
                .rounding(Rounding::same(5.0))
                .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                .show(&mut l_hdr, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.0, dot_col);
                        ui.label(RichText::new(status_txt).size(10.0).strong().color(dot_col));
                    });
                });

            // If a newer GitHub release is available, show a clickable update pill even in Mini Mode!
            if let crate::updater::UpdateState::Available(info) = app.updater.state() {
                let pill_lbl = format!("↑ v{}", info.version);
                let upd_btn = l_hdr.add(
                    egui::Button::new(
                        RichText::new(pill_lbl)
                            .size(10.0)
                            .strong()
                            .color(theme.on_primary),
                    )
                    .fill(theme.primary)
                    .rounding(Rounding::same(5.0))
                    .min_size(Vec2::new(48.0, 18.0)),
                );
                if upd_btn
                    .on_hover_text(tr(
                        lang,
                        "New update available — click to install",
                        "يتوفر تحديث جديد — اضغط للتثبيت",
                    ))
                    .clicked()
                {
                    app.updater.modal_dismissed_tag = None;
                    app.toggle_mini_mode(ctx);
                }
            }

            // Right: Pin | Opacity | Collapse/Expand Deck | Full Window | Minimize
            let mut r_hdr = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_hdr_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            r_hdr.spacing_mut().item_spacing.x = 3.0;

            let pin_tip = if app.mini_always_on_top {
                tr(lang, "Always on top: on", "التثبيت فوق النوافذ: مفعّل")
            } else {
                tr(lang, "Always on top: off", "التثبيت فوق النوافذ: متوقف")
            };
            if mini_hdr_btn(&mut r_hdr, Icon::Pin, app.mini_always_on_top, false, &theme)
                .on_hover_text(pin_tip)
                .clicked()
            {
                app.mini_always_on_top = !app.mini_always_on_top;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                    if app.mini_always_on_top {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    },
                ));
            }

            let op_tip = tr(lang, "Opacity", "الشفافية");
            if mini_hdr_btn(&mut r_hdr, Icon::Eye, app.mini_show_opacity, false, &theme)
                .on_hover_text(op_tip)
                .clicked()
            {
                app.mini_show_opacity = !app.mini_show_opacity;
                app.apply_mini_window_size(ctx);
            }

            let deck_icon = if app.mini_deck_expanded {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            };
            let deck_tip = if app.mini_deck_expanded {
                tr(lang, "Collapse sound pads", "طي لوحة الأصوات")
            } else {
                tr(lang, "Expand sound pads", "فتح لوحة الأصوات")
            };
            if mini_hdr_btn(&mut r_hdr, deck_icon, false, false, &theme)
                .on_hover_text(deck_tip)
                .clicked()
            {
                app.mini_deck_expanded = !app.mini_deck_expanded;
                app.apply_mini_window_size(ctx);
            }

            let expand_tip = tr(lang, "Full window", "النافذة الكاملة");
            if mini_hdr_btn(&mut r_hdr, Icon::Expand, false, true, &theme)
                .on_hover_text(expand_tip)
                .clicked()
            {
                app.toggle_mini_mode(ctx);
            }

            let min_tip = tr(lang, "Minimize", "تصغير");
            if mini_hdr_btn(&mut r_hdr, Icon::Minimize, false, false, &theme)
                .on_hover_text(min_tip)
                .clicked()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }

            // Optional collapsible Opacity Slider Drawer
            if app.mini_show_opacity {
                ui.add_space(4.0);
                egui::Frame::none()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                    .show(ui, |ui| {
                        ui.set_width((avail_w - 18.0).max(200.0));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(tr(lang, "Opacity", "الشفافية"))
                                    .size(10.5)
                                    .color(theme.text_secondary),
                            );
                            ui.spacing_mut().slider_width = (avail_w - 122.0).max(100.0);
                            let mut op = app.state.settings.mini_player_opacity;
                            if ui
                                .add(egui::Slider::new(&mut op, 0.40..=1.0).show_value(false))
                                .changed()
                            {
                                app.state.settings.mini_player_opacity = op;
                                app.state.save();
                            }
                            ui.label(
                                RichText::new(format!("{}%", (op * 100.0).round() as i32))
                                    .monospace()
                                    .size(10.0)
                                    .color(theme.primary_light),
                            );
                        });
                    });
            }

            ui.add_space(5.0);

            // ── ZONE 2: COMPACT NOW-PLAYING CARD (52px) ──
            egui::Frame::none()
                .fill(card_bg)
                .stroke(Stroke::new(
                    1.0_f32,
                    if is_playing {
                        theme.border_active
                    } else {
                        theme.border
                    },
                ))
                .rounding(Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    let inner_w = (avail_w - 18.0).max(240.0);
                    ui.set_width(inner_w);

                    let trans_w = 128.0_f32;
                    let (top_r, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 28.0), Sense::hover());

                    let info_r = Rect::from_min_size(
                        top_r.min,
                        Vec2::new((inner_w - trans_w - 6.0).max(96.0), 28.0),
                    );
                    let trans_r = Rect::from_min_size(
                        Pos2::new(top_r.right() - trans_w, top_r.top()),
                        Vec2::new(trans_w, 28.0),
                    );

                    // Left: Theme-matched clip badge + Title + Time
                    let (badge_col, badge_fg) = if let Some(c) = &current_clip {
                        if c.use_custom_color {
                            (
                                Color32::from_rgb(
                                    ((c.color_rgb >> 16) & 0xFF) as u8,
                                    ((c.color_rgb >> 8) & 0xFF) as u8,
                                    (c.color_rgb & 0xFF) as u8,
                                ),
                                Color32::WHITE,
                            )
                        } else {
                            (theme.primary, theme.on_primary)
                        }
                    } else {
                        (theme.surface_variant, theme.text_hint)
                    };

                    let p = ui.painter();
                    let icon_r = Rect::from_min_size(
                        Pos2::new(info_r.left(), info_r.center().y - 13.0),
                        Vec2::splat(26.0),
                    );
                    p.rect_filled(icon_r, Rounding::same(6.0), badge_col);
                    if is_playing {
                        paint_icon(p, icon_r.center(), 13.0, Icon::Sounds, badge_fg);
                    } else if let Some(c) = &current_clip {
                        if !c.emoji.is_empty()
                            && c.emoji.chars().all(|ch| (ch as u32) < 0x2000 && !ch.is_control())
                        {
                            p.text(
                                icon_r.center(),
                                egui::Align2::CENTER_CENTER,
                                c.emoji.as_str(),
                                egui::FontId::proportional(12.5),
                                badge_fg,
                            );
                        } else {
                            paint_icon(p, icon_r.center(), 12.5, Icon::Sounds, badge_fg);
                        }
                    } else {
                        paint_icon(p, icon_r.center(), 12.5, Icon::Sounds, badge_fg);
                    }

                    let tx = icon_r.right() + 7.0;
                    let tp = p.with_clip_rect(Rect::from_min_max(
                        Pos2::new(tx, info_r.top()),
                        info_r.max,
                    ));
                    let title_str = current_clip
                        .as_ref()
                        .map(|c| shape_for_egui(&c.name))
                        .unwrap_or_else(|| tr(lang, "Ready", "جاهز"));
                    tp.text(
                        Pos2::new(tx, info_r.center().y - 6.5),
                        egui::Align2::LEFT_CENTER,
                        title_str,
                        egui::FontId::proportional(11.5),
                        if current_clip.is_some() {
                            theme.text_primary
                        } else {
                            theme.text_secondary
                        },
                    );
                    let sub_str = if is_loading {
                        tr(lang, "Loading...", "جارٍ التحميل...")
                    } else if current_clip.is_some() {
                        format!("{} / {}", format_ms(pos_ms), format_ms(dur_ms))
                    } else {
                        tr(lang, "Select a sound", "اختر مقطعاً")
                    };
                    tp.text(
                        Pos2::new(tx, info_r.center().y + 7.0),
                        egui::Align2::LEFT_CENTER,
                        sub_str,
                        egui::FontId::monospace(9.5),
                        if is_playing {
                            theme.primary_light
                        } else {
                            theme.text_hint
                        },
                    );

                    // Right: Compact Transport Controls
                    let mut t_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(trans_r)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    t_ui.spacing_mut().item_spacing.x = 2.0;

                    let loop_col = if app.state.settings.loop_single {
                        theme.primary
                    } else {
                        theme.text_hint
                    };
                    if mini_trans_btn(&mut t_ui, Icon::Repeat, loop_col, 11.0, app.state.settings.loop_single, &theme)
                        .on_hover_text(tr(lang, "Loop sound", "تكرار المقطع"))
                        .clicked()
                    {
                        app.state.settings.loop_single = !app.state.settings.loop_single;
                        app.engine.set_loop_single(app.state.settings.loop_single);
                        app.resync_hotkeys();
                        app.state.save();
                    }

                    if mini_trans_btn(&mut t_ui, Icon::Next, theme.text_secondary, 11.0, false, &theme)
                        .on_hover_text(tr(lang, "Next", "التالي"))
                        .clicked()
                    {
                        app.play_next_clip();
                    }

                    // Primary Play/Pause compact square-rounded button
                    let (pr, presp) = t_ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    let play_bg = if presp.hovered() {
                        theme.primary_light
                    } else {
                        theme.primary
                    };
                    t_ui.painter().rect_filled(pr, Rounding::same(6.0), play_bg);
                    paint_icon(
                        t_ui.painter(),
                        pr.center(),
                        12.0,
                        if is_playing { Icon::Pause } else { Icon::Play },
                        theme.on_primary,
                    );
                    if presp.clicked() {
                        app.toggle_play_pause();
                    }

                    if mini_trans_btn(&mut t_ui, Icon::Stop, theme.text_secondary, 10.0, false, &theme)
                        .on_hover_text(tr(lang, "Stop all", "إيقاف الكل"))
                        .clicked()
                    {
                        app.engine.stop();
                    }

                    if mini_trans_btn(&mut t_ui, Icon::Prev, theme.text_secondary, 11.0, false, &theme)
                        .on_hover_text(tr(lang, "Previous", "السابق"))
                        .clicked()
                    {
                        app.play_previous_clip();
                    }

                    ui.add_space(4.0);

                    // Interactive Seek/Scrub Progress Bar
                    let (seek_r, seek_resp) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 8.0), Sense::click_and_drag());
                    let track_r = Rect::from_min_max(
                        Pos2::new(seek_r.left(), seek_r.center().y - 1.5),
                        Pos2::new(seek_r.right(), seek_r.center().y + 1.5),
                    );
                    ui.painter()
                        .rect_filled(track_r, Rounding::same(1.5), theme.surface_variant);
                    if progress > 0.001 {
                        let fill_w = track_r.width() * progress;
                        ui.painter().rect_filled(
                            Rect::from_min_size(track_r.min, Vec2::new(fill_w, 3.0)),
                            Rounding::same(1.5),
                            theme.primary,
                        );
                        if seek_resp.hovered() || seek_resp.dragged() || is_playing {
                            ui.painter().circle_filled(
                                Pos2::new(track_r.left() + fill_w, track_r.center().y),
                                if seek_resp.hovered() { 4.0 } else { 3.0 },
                                theme.primary_light,
                            );
                        }
                    }
                    if current_clip.is_some() {
                        if seek_resp.dragged() {
                            if let Some(pos) = seek_resp.interact_pointer_pos() {
                                let frac =
                                    ((pos.x - track_r.left()) / track_r.width()).clamp(0.0, 1.0);
                                let target_ms = (dur_ms as f32 * frac) as u64;
                                ctx.data_mut(|d| d.insert_temp(mini_scrub_id, target_ms));
                                if app.engine.is_position_resident(target_ms) {
                                    app.engine.seek_ms(target_ms);
                                }
                            }
                        } else if seek_resp.drag_stopped() {
                            let target_ms = seek_resp
                                .interact_pointer_pos()
                                .map(|pos| {
                                    let frac = ((pos.x - track_r.left()) / track_r.width())
                                        .clamp(0.0, 1.0);
                                    (dur_ms as f32 * frac) as u64
                                })
                                .or(mini_scrub_preview);
                            ctx.data_mut(|d| d.remove::<u64>(mini_scrub_id));
                            if let Some(ms) = target_ms {
                                app.engine.seek_ms(ms);
                            }
                        } else if seek_resp.clicked() {
                            ctx.data_mut(|d| d.remove::<u64>(mini_scrub_id));
                            if let Some(pos) = seek_resp.interact_pointer_pos() {
                                let frac =
                                    ((pos.x - track_r.left()) / track_r.width()).clamp(0.0, 1.0);
                                app.engine.seek_ms((dur_ms as f32 * frac) as u64);
                            }
                        } else if mini_scrub_preview.is_some() {
                            ctx.data_mut(|d| d.remove::<u64>(mini_scrub_id));
                        }
                    }
                });

            ui.add_space(5.0);

            // ── ZONE 3: ULTRA-SLIM DUAL MIXER STRIP (24px, crisp vector icons) ──
            egui::Frame::none()
                .fill(card_bg)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                .show(ui, |ui| {
                    let inner_w = (avail_w - 18.0).max(240.0);
                    let half_w = ((inner_w - 10.0) * 0.5).max(100.0);
                    let sl_w = (half_w - 50.0).max(46.0);
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.spacing_mut().slider_width = sl_w;

                        let inj_on = app.state.settings.injection_enabled;
                        let mic_tip = tr(lang, "Toggle mic injection", "تفعيل أو إيقاف حقن المايك");
                        let (mr, mresp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                        paint_icon(
                            ui.painter(),
                            mr.center(),
                            12.0,
                            if inj_on { Icon::Mic } else { Icon::MicOff },
                            if inj_on { theme.primary } else { theme.error },
                        );
                        if mresp.on_hover_text(mic_tip).clicked() {
                            app.state.settings.injection_enabled = !inj_on;
                            app.engine.set_injection_enabled(!inj_on);
                            app.state.save();
                        }
                        let mut sv = app.state.settings.stream_volume;
                        if ui
                            .add(egui::Slider::new(&mut sv, 0.0..=1.5).show_value(false))
                            .changed()
                        {
                            app.state.settings.stream_volume = sv;
                            app.engine.set_stream_volume(sv);
                            app.state.save();
                        }
                        ui.label(
                            RichText::new(format!("{}%", (sv * 100.0).round() as i32))
                                .monospace()
                                .size(9.5)
                                .color(theme.text_secondary),
                        );

                        ui.add_space(4.0);

                        let mon_on = app.state.settings.monitor_enabled;
                        let mon_tip = tr(lang, "Mute or unmute headphones", "كتم أو تشغيل السماعة");
                        let (hr, hresp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                        paint_icon(
                            ui.painter(),
                            hr.center(),
                            12.0,
                            if mon_on { Icon::Headphones } else { Icon::VolumeOff },
                            if mon_on {
                                theme.text_secondary
                            } else {
                                theme.error
                            },
                        );
                        if hresp.on_hover_text(mon_tip).clicked() {
                            app.state.settings.monitor_enabled = !mon_on;
                            app.engine.set_monitor_enabled(!mon_on);
                            app.state.save();
                        }
                        let mut mv = app.state.settings.monitor_volume;
                        if ui
                            .add(egui::Slider::new(&mut mv, 0.0..=1.5).show_value(false))
                            .changed()
                        {
                            app.state.settings.monitor_volume = mv;
                            app.engine.set_monitor_volume(mv);
                            app.state.save();
                        }
                        ui.label(
                            RichText::new(format!("{}%", (mv * 100.0).round() as i32))
                                .monospace()
                                .size(9.5)
                                .color(theme.text_secondary),
                        );
                    });
                });

            // ── ZONE 4: QUICK-FIRE SOUND PADS DECK (auto-fitted height, zero empty void!) ──
            if app.mini_deck_expanded {
                ui.add_space(5.0);

                let hint = tr(lang, "Search", "بحث");
                egui::Frame::none()
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(egui::Margin::symmetric(7.0, 2.0))
                    .show(ui, |ui| {
                        let inner_w = (avail_w - 16.0).max(180.0);
                        ui.set_width(inner_w);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui_icon(ui, Icon::Search, 11.5, theme.text_hint);
                            let clear_w = if app.search_query.is_empty() { 0.0 } else { 15.0 };
                            rtl_text_edit(
                                ui,
                                &mut app.search_query,
                                (inner_w - 64.0 - clear_w).max(80.0),
                                &hint,
                                11.0,
                                false,
                                &theme,
                            );
                            if !app.search_query.is_empty() {
                                let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                                paint_icon(ui.painter(), cr.center(), 10.0, Icon::Close, theme.text_hint);
                                if cresp.clicked() {
                                    app.search_query.clear();
                                }
                            }
                            draw_volume_meter(
                                ui,
                                app.stream_peak.max(app.monitor_peak),
                                36.0,
                                4.0,
                                &theme,
                                Some(theme.primary),
                            );
                        });
                    });

                ui.add_space(5.0);

                // 2-Column Tactile Sound Pads Deck
                let clips = app.filtered_clips();
                if clips.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(34.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "No sounds available",
                                "لا توجد مقاطع صوتية",
                            ))
                            .size(12.5)
                            .color(theme.text_hint),
                        );
                        ui.add_space(8.0);
                        let add_lbl = tr(lang, "+  Add Sound", "+  إضافة صوت");
                        if primary_btn(ui, &add_lbl, 126.0, &theme).clicked() {
                            app.import_files_via_dialog();
                        }
                    });
                } else {
                    let mut fire_id: Option<String> = None;
                    let mut stop_req = false;

                    egui::ScrollArea::vertical()
                        .id_salt("mini_deck_pads_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let deck_w = (ui.available_width() - 4.0).max(240.0);
                            let gap = 6.0_f32;
                            let pad_w = ((deck_w - gap) * 0.5).max(110.0);

                            for row in clips.chunks(2) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for clip in row {
                                        let playing_this = is_playing
                                            && cur_id.as_deref() == Some(clip.id.as_str());
                                        let resp = draw_mini_sound_pad(
                                            ui,
                                            clip,
                                            pad_w,
                                            playing_this,
                                            card_bg,
                                            &theme,
                                        );
                                        if resp.clicked() {
                                            fire_id = Some(clip.id.clone());
                                        }
                                        if resp.secondary_clicked() {
                                            stop_req = true;
                                        }
                                    }
                                });
                                ui.add_space(gap);
                            }
                        });

                    if let Some(id) = fire_id {
                        app.play_clip_by_id(&id);
                    } else if stop_req {
                        app.engine.stop();
                    }
                }
            }
        });
}

fn mini_hdr_btn(
    ui: &mut Ui,
    icon: Icon,
    active: bool,
    accent: bool,
    theme: &crate::theme::AppThemeData,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(21.0), Sense::click());
    let hov_t = anim_bool(ui.ctx(), resp.id.with("mh_hov"), resp.hovered(), 0.12);
    let bg = if active {
        theme.primary_subtle
    } else {
        lerp_color(Color32::TRANSPARENT, theme.card_hover, hov_t)
    };
    let fg = if active || accent {
        theme.primary_light
    } else {
        lerp_color(theme.text_secondary, theme.text_primary, hov_t)
    };
    if bg.a() > 0 {
        ui.painter().rect_filled(r, Rounding::same(5.0), bg);
    }
    paint_icon(ui.painter(), r.center(), 11.0, icon, fg);
    resp
}

fn mini_trans_btn(
    ui: &mut Ui,
    icon: Icon,
    color: Color32,
    size: f32,
    active: bool,
    theme: &crate::theme::AppThemeData,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let hov_t = anim_bool(ui.ctx(), resp.id.with("mt_hov"), resp.hovered(), 0.12);
    let bg = if active {
        theme.primary_subtle
    } else {
        lerp_color(Color32::TRANSPARENT, theme.card_hover, hov_t)
    };
    if bg.a() > 0 {
        ui.painter().rect_filled(r, Rounding::same(5.0), bg);
    }
    paint_icon(
        ui.painter(),
        r.center(),
        size,
        icon,
        lerp_color(color, theme.text_primary, hov_t),
    );
    resp
}

fn draw_mini_sound_pad(
    ui: &mut Ui,
    clip: &SoundClip,
    width: f32,
    is_playing: bool,
    card_bg: Color32,
    theme: &crate::theme::AppThemeData,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let hovered = resp.hovered();
    let hov_t = anim_bool(ui.ctx(), resp.id.with("mp_hov"), hovered, 0.13);
    let p = ui.painter();

    let accent = if clip.use_custom_color {
        Color32::from_rgb(
            ((clip.color_rgb >> 16) & 0xFF) as u8,
            ((clip.color_rgb >> 8) & 0xFF) as u8,
            (clip.color_rgb & 0xFF) as u8,
        )
    } else {
        theme.primary
    };

    let bg = if is_playing {
        theme.primary_subtle
    } else {
        lerp_color(card_bg, theme.card_hover, hov_t)
    };
    let stroke = if is_playing {
        Stroke::new(1.3_f32, theme.primary)
    } else {
        Stroke::new(1.0_f32, lerp_color(theme.border, theme.border_active, hov_t))
    };
    p.rect(rect, Rounding::same(8.0), bg, stroke);

    // Crisp left accent stripe
    let stripe = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.top() + 6.0),
        Pos2::new(rect.left() + 3.5, rect.bottom() - 6.0),
    );
    p.rect_filled(stripe, Rounding::same(1.5), accent);

    let mut rx = rect.right() - 7.0;

    // Signature tactile keycap on right of pad
    if let Some(hk) = &clip.hotkey {
        let hk_tw = ui.fonts(|f| {
            f.layout_no_wrap(hk.label.clone(), egui::FontId::monospace(9.5), theme.text_primary)
                .size()
                .x
        });
        let hk_w = (hk_tw + 10.0).clamp(28.0, (width * 0.42).max(28.0));
        let hk_r = Rect::from_min_max(
            Pos2::new(rx - hk_w, rect.center().y - 9.0),
            Pos2::new(rx, rect.center().y + 9.0),
        );
        paint_keycap(p, hk_r, &hk.label, theme);
        rx -= hk_w + 6.0;
    }

    // Play/vector icon indicator + clipped shaped name
    let icon_pos = Pos2::new(rect.left() + 15.0, rect.center().y);
    let icon_col = if is_playing || hovered {
        theme.primary_light
    } else {
        accent
    };
    if is_playing {
        paint_icon(p, icon_pos, 11.5, Icon::Sounds, icon_col);
    } else if hovered {
        paint_icon(p, icon_pos, 10.5, Icon::Play, icon_col);
    } else if !clip.emoji.is_empty()
        && clip.emoji.chars().all(|ch| (ch as u32) < 0x2000 && !ch.is_control())
    {
        p.text(
            icon_pos,
            egui::Align2::CENTER_CENTER,
            clip.emoji.as_str(),
            egui::FontId::proportional(11.5),
            icon_col,
        );
    } else {
        paint_icon(p, icon_pos, 11.0, Icon::Sounds, icon_col);
    }

    let text_left = rect.left() + 26.0;
    let text_clip = Rect::from_min_max(
        Pos2::new(text_left, rect.top()),
        Pos2::new(rx.max(text_left + 12.0), rect.bottom()),
    );
    p.with_clip_rect(text_clip).text(
        Pos2::new(text_left, rect.center().y),
        egui::Align2::LEFT_CENTER,
        shape_for_egui(&clip.name),
        egui::FontId::proportional(11.5),
        if is_playing {
            theme.primary_light
        } else {
            theme.text_primary
        },
    );

    resp
}

fn transport_btn(
    ui: &mut Ui,
    icon: Icon,
    color: Color32,
    size: f32,
    theme: &crate::theme::AppThemeData,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hov_t = anim_bool(ui.ctx(), resp.id.with("tb_hov"), resp.hovered(), 0.12);
    if hov_t > 0.01 {
        ui.painter().rect_filled(
            rect,
            Rounding::same(6.0),
            lerp_color(Color32::TRANSPARENT, theme.card_hover, hov_t),
        );
    }
    paint_icon(
        ui.painter(),
        rect.center(),
        size,
        icon,
        lerp_color(color, theme.text_primary, hov_t),
    );
    resp
}
