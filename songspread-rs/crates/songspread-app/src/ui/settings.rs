use std::time::Instant;

use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};
use songspread_audio::{launch_installer_elevated, InjectionMode, PlaybackMode};

use crate::anim::{anim_bool, entrance_transition, lerp_color};
use crate::app::SongSpreadApp;
use crate::arabic::shape_for_egui;
use crate::i18n::{tr, AppLanguage};
use crate::models::{InjectionModeSetting, PlaybackModeSetting};
use crate::theme::{AppThemeData, AppThemeType};
use crate::ui::widgets::{
    card_frame, danger_btn, draw_volume_meter, primary_btn, secondary_btn, seg_btn,
    sliding_tab_bar, toggle_switch, DESKTOP_BTN_H, DESKTOP_RADIUS,
};
use crate::updater::{UpdateState, CURRENT_VERSION};

/// Crisp Windows Desktop 4-tab Settings interface (fully bilingual En/Ar).
pub fn show_settings(app: &mut SongSpreadApp, ui: &mut Ui) {
    let theme = app.theme();
    let lang = app.lang();

    let raw_w = ui.available_width().max(380.0);
    // True responsive desktop container:
    // - Wide / Ultrawide (>= 1340px): Audio tab expands gracefully to 1560px with 2-column side-by-side cards!
    // - Other tabs expand cleanly to 1120px centered.
    // - Normal windows: crisp 860px single column.
    let wide_two_col = app.settings_tab == 0 && raw_w >= 1340.0;
    let max_content_w = if wide_two_col {
        1560.0_f32
    } else if raw_w >= 1340.0 {
        1120.0_f32
    } else {
        860.0_f32
    };
    let h_pad = (((raw_w - max_content_w) * 0.5).max(24.0)).floor();

    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(h_pad, 16.0))
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(360.0);
            let content_w = (avail_w - 8.0).clamp(360.0, max_content_w);
            let inner_w = (content_w - 32.0).max(320.0);

            ui.set_max_width(content_w);

            // ── FIXED DESKTOP HEADER ROW ──
            let (hdr_r, _) = ui.allocate_exact_size(Vec2::new(content_w, 42.0), Sense::hover());
            let title_clip = Rect::from_min_max(
                hdr_r.min,
                Pos2::new(hdr_r.right() - 266.0, hdr_r.bottom()),
            );
            let tp = ui.painter().with_clip_rect(title_clip);
            tp.text(
                Pos2::new(hdr_r.left(), hdr_r.top() + 13.0),
                egui::Align2::LEFT_CENTER,
                tr(lang, "Settings", "الإعدادات"),
                egui::FontId::proportional(20.0),
                theme.text_primary,
            );
            tp.text(
                Pos2::new(hdr_r.left(), hdr_r.bottom() - 7.0),
                egui::Align2::LEFT_CENTER,
                tr(
                    lang,
                    "Audio routing, mirroring, appearance and engine",
                    "توجيه الصوت، الإخراج المتعدد، المظهر واللغة، والمحرك",
                ),
                egui::FontId::proportional(11.5),
                theme.text_secondary,
            );

            let ref_r = Rect::from_min_size(
                Pos2::new(hdr_r.right() - 260.0, hdr_r.top() + 5.0),
                Vec2::new(260.0, DESKTOP_BTN_H),
            );
            let mut ref_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(ref_r)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            ref_ui.spacing_mut().item_spacing.x = 8.0;
            let ref_lbl = tr(lang, "Refresh devices", "تحديث الأجهزة");
            if secondary_btn(&mut ref_ui, &ref_lbl, 124.0, &theme).clicked() {
                app.refresh_devices();
                app.engine.ensure_monitor_stream_alive();
                let msg = app.t("Audio devices refreshed", "تم تحديث أجهزة الصوت");
                app.toast(msg);
            }
            let qs_lbl = tr(lang, "Quick setup", "الإعداد السريع");
            if secondary_btn(&mut ref_ui, &qs_lbl, 108.0, &theme).clicked() {
                app.refresh_devices();
                app.state.settings.quick_setup_done = false;
                app.modal_opened_at = Instant::now();
            }

            ui.add_space(12.0);

            // ── 4-TAB SEGMENTED DESKTOP BAR (clean text, zero emoji slop) ──
            let mirror_count = app.state.settings.extra_mirror_names.len();
            let t0 = tr(lang, "Audio & mic", "الصوت والمايك");
            let t1 = if mirror_count > 0 {
                if lang.is_ar() {
                    shape_for_egui(&format!("إخراج متعدد ({mirror_count})"))
                } else {
                    format!("Multi-output ({mirror_count})")
                }
            } else {
                tr(lang, "Multi-output", "إخراج متعدد")
            };
            let t2 = tr(lang, "Appearance", "المظهر واللغة");
            let t3 = tr(lang, "Advanced", "متقدم");

            let tab_labels = [t0, t1, t2, t3];
            if let Some(new_tab) = sliding_tab_bar(
                ui,
                "settings_tabs",
                &tab_labels,
                app.settings_tab,
                content_w,
                34.0,
                &theme,
            ) {
                if new_tab != app.settings_tab {
                    app.settings_tab = new_tab;
                    app.settings_tab_changed_at = Instant::now();
                }
            }

            ui.add_space(14.0);

            let (tab_alpha, tab_y) =
                entrance_transition(ui.ctx(), app.settings_tab_changed_at, 0.19, 8.0);

            // ── SCROLLABLE TAB BODY (with soft ease-out transition) ──
            egui::ScrollArea::vertical()
                .id_salt(("settings_tab_scroll", app.settings_tab))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(content_w);
                    ui.multiply_opacity(tab_alpha);
                    if tab_y > 0.1 {
                        ui.add_space(tab_y);
                    }
                    match app.settings_tab {
                        0 => show_tab_audio(app, ui, content_w, inner_w, wide_two_col),
                        1 => show_tab_multi_output(app, ui, inner_w),
                        2 => show_tab_appearance(app, ui, inner_w),
                        _ => show_tab_advanced(app, ui, inner_w),
                    }
                    ui.add_space(16.0);
                });
        });
}

// ============================================================================
// TAB 0: AUDIO & MIC
// ============================================================================

fn show_tab_audio(
    app: &mut SongSpreadApp,
    ui: &mut Ui,
    content_w: f32,
    inner_w: f32,
    two_col: bool,
) {
    let theme = app.theme();
    let lang = app.lang();

    if two_col {
        let gap = 16.0_f32;
        let col_outer_w = ((content_w - gap) * 0.5).floor();
        let col_inner_w = (col_outer_w - 32.0).max(320.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(col_outer_w);
                draw_audio_mic_card(app, ui, col_inner_w);
            });
            ui.vertical(|ui| {
                ui.set_width(col_outer_w);
                draw_audio_playback_card(app, ui, col_inner_w);
            });
        });
    } else {
        draw_audio_mic_card(app, ui, inner_w);
        ui.add_space(12.0);
        draw_audio_playback_card(app, ui, inner_w);
    }

    ui.add_space(10.0);

    let tip = match app.state.settings.injection_mode {
        InjectionModeSetting::NativeApo => tr(
            lang,
            "Keep your normal real microphone selected in your apps — SongSpread injects at 0ms automatically.",
            "أبقِ المايكروفون الحقيقي مختاراً في برامجك كالمعتاد — البرنامج يحقن الصوت بـ 0ms تلقائياً.",
        ),
        InjectionModeSetting::VirtualCable => tr(
            lang,
            "Select \"CABLE Output (VB-Audio Virtual Cable)\" as your Input Device in your apps.",
            "اختر \"CABLE Output (VB-Audio Virtual Cable)\" كجهاز إدخال في برامجك.",
        ),
    };
    egui::Frame::none()
        .fill(theme.surface)
        .stroke(Stroke::new(1.0_f32, theme.border))
        .rounding(Rounding::same(DESKTOP_RADIUS))
        .inner_margin(egui::Margin::symmetric(16.0, 10.0))
        .show(ui, |ui| {
            let tip_inner = (content_w - 32.0).max(320.0);
            ui.set_min_width(tip_inner);
            ui.set_max_width(tip_inner);
            ui.add(
                egui::Label::new(RichText::new(tip).size(11.5).color(theme.text_secondary)).wrap(),
            );
        });
}

fn draw_audio_mic_card(app: &mut SongSpreadApp, ui: &mut Ui, inner_w: f32) {
    let theme = app.theme();
    let lang = app.lang();

    // ── CARD 1: MICROPHONE & INJECTION ──
    card_frame(&theme).show(ui, |ui| {
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);

        let mode_w = if app.state.settings.vb_cable_enabled {
            248.0_f32
        } else {
            136.0_f32
        };
        let (top_r, _) = ui.allocate_exact_size(Vec2::new(inner_w, 30.0), Sense::hover());
        let title_r = Rect::from_min_size(
            top_r.min,
            Vec2::new((inner_w - mode_w - 12.0).max(120.0), 30.0),
        );
        let mode_r = Rect::from_min_size(
            Pos2::new(top_r.right() - mode_w, top_r.top()),
            Vec2::new(mode_w, 30.0),
        );

        crate::ui::icons::paint_icon(
            ui.painter(),
            Pos2::new(title_r.left() + 8.0, title_r.center().y),
            14.0,
            crate::ui::icons::Icon::Mic,
            theme.primary,
        );
        ui.painter().with_clip_rect(title_r).text(
            Pos2::new(title_r.left() + 24.0, title_r.center().y),
            egui::Align2::LEFT_CENTER,
            tr(lang, "Microphone Injection", "حقن الصوت عبر المايك"),
            egui::FontId::proportional(14.5),
            theme.text_primary,
        );

        let mut m_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(mode_r)
                .layout(Layout::left_to_right(Align::Center)),
        );
        if app.state.settings.vb_cable_enabled {
            egui::Frame::none()
                .fill(theme.surface_variant)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(DESKTOP_RADIUS))
                .inner_margin(egui::Margin::same(2.0))
                .show(&mut m_ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let is_apo =
                            app.state.settings.injection_mode == InjectionModeSetting::NativeApo;
                        let m_apo = tr(lang, "Rust APO (0ms)", "APO فوري (0ms)");
                        let m_vc = tr(lang, "VB-Cable", "كابل افتراضي");
                        if seg_btn(ui, &m_apo, is_apo, 126.0, 24.0, &theme) && !is_apo {
                            app.state.settings.injection_mode = InjectionModeSetting::NativeApo;
                            app.engine.stop_virtual_cable_routing();
                            app.engine.set_injection_mode(InjectionMode::NativeApo);
                            app.state.save();
                        }
                        if seg_btn(ui, &m_vc, !is_apo, 112.0, 24.0, &theme) && is_apo {
                            app.state.settings.injection_mode = InjectionModeSetting::VirtualCable;
                            app.engine.set_injection_mode(InjectionMode::VirtualCable);
                            app.apply_vc_routing();
                            app.state.save();
                        }
                    });
                });
        } else {
            egui::Frame::none()
                .fill(theme.primary_subtle)
                .stroke(Stroke::new(1.0_f32, theme.border_active))
                .rounding(Rounding::same(DESKTOP_RADIUS))
                .inner_margin(egui::Margin::symmetric(10.0, 4.0))
                .show(&mut m_ui, |ui| {
                    ui.label(
                        RichText::new(tr(lang, "Native APO (0ms)", "APO فوري (0ms)"))
                            .size(11.5)
                            .strong()
                            .color(theme.primary_light),
                    );
                });
        }

        ui.add_space(10.0);
        draw_injection_status_banner(app, ui, inner_w);
        ui.add_space(12.0);

        let is_apo = app.state.settings.injection_mode == InjectionModeSetting::NativeApo;
        let selected_id = app.state.settings.selected_mic_id.clone();
        let selected_name = app.state.settings.selected_mic_name.clone();
        let selected_mic_label = selected_name
            .as_deref()
            .map(shape_for_egui)
            .unwrap_or_else(|| tr(lang, "Select Microphone", "اختر المايكروفون"));

        // Unified right-column control width with exact pixel text elision + bounded ComboBox
        // so long device names NEVER overflow out of the card or push the action button outside!
        let ctrl_col_w = (inner_w * 0.56).clamp(280.0, 410.0);
        let action_btn_w = if is_apo { 122.0_f32 } else { 0.0 };
        let mic_combo_w = (ctrl_col_w - action_btn_w - if is_apo { 8.0 } else { 0.0 }).max(140.0);
        let mic_display = elide_to_px(
            ui,
            &selected_mic_label,
            egui::FontId::proportional(13.0),
            (mic_combo_w - 36.0).max(60.0),
        );

        let mut mic_changed = false;
        let mic_title = tr(lang, "Input Microphone", "مايكروفون الإدخال");
        let mic_sub = tr(
            lang,
            "Target microphone for real-time injection.",
            "المايكروفون المستهدف لحقن الصوت الفوري.",
        );
        setting_row(ui, inner_w, ctrl_col_w, &mic_title, &mic_sub, &theme, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(mic_combo_w, DESKTOP_BTN_H),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_max_width(mic_combo_w);
                        ui.spacing_mut().interact_size.y = DESKTOP_BTN_H;
                        egui::ComboBox::from_id_salt("mic_selector")
                            .selected_text(&mic_display)
                            .width(mic_combo_w)
                            .truncate()
                            .show_ui(ui, |ui| {
                                let show_vc = app.state.settings.vb_cable_enabled;
                                for dev in &app.capture_devices {
                                    let active = selected_id.as_deref() == Some(dev.id.as_str());
                                    if !show_vc && dev.is_virtual_cable && !active {
                                        continue;
                                    }
                                    let clean_name = shape_for_egui(&dev.name);
                                    let tag = if let Some(st) = &dev.apo_attached_stage {
                                        format!("{}  [APO: {}]", clean_name, st.to_uppercase())
                                    } else if dev.is_default {
                                        format!("{}  (Default)", clean_name)
                                    } else {
                                        clean_name
                                    };
                                    if ui.selectable_label(active, tag).clicked() {
                                        app.state.settings.selected_mic_id = Some(dev.id.clone());
                                        app.state.settings.selected_mic_name =
                                            Some(dev.name.clone());
                                        mic_changed = true;
                                    }
                                }
                            });
                    },
                );

                if is_apo {
                    let is_attached = app.apo_status.attached_stage.is_some();
                    if !is_attached {
                        let lbl = tr(lang, "Install APO", "تثبيت APO");
                        if ui
                            .add_enabled(
                                selected_id.is_some(),
                                egui::Button::new(
                                    RichText::new(lbl)
                                        .size(12.0)
                                        .strong()
                                        .color(theme.on_primary),
                                )
                                .fill(theme.primary)
                                .rounding(Rounding::same(DESKTOP_RADIUS))
                                .min_size(Vec2::new(action_btn_w, DESKTOP_BTN_H)),
                            )
                            .clicked()
                        {
                            if let Some(id) = &selected_id {
                                let stage = &app.state.settings.apo_stage;
                                let args = format!(
                                    "install-and-attach --device-id \"{}\" --stage {}",
                                    id, stage
                                );
                                match launch_installer_elevated(&args) {
                                    Ok(()) => {
                                        let m = app.t(
                                            "Installing APO — accept UAC prompt...",
                                            "جارٍ التثبيت — وافق على نافذة الصلاحيات...",
                                        );
                                        app.toast(m);
                                    }
                                    Err(e) => app.toast(format!("APO Install Error: {e}")),
                                }
                            }
                        }
                    } else {
                        let lbl = tr(lang, "Test APO Mic", "اختبار المايك");
                        if secondary_btn(ui, &lbl, action_btn_w, &theme).clicked() {
                            app.engine.wake_apo_probe(selected_name);
                            let m = app.t("Probing microphone for 2s...", "جارٍ اختبار المايك...");
                            app.toast(m);
                        }
                    }
                }
            });
        });

        if mic_changed {
            app.refresh_apo_status();
            if !is_apo {
                app.apply_vc_routing();
            }
            app.state.save();
        }

        ui.add_space(6.0);
        thin_divider(ui, inner_w, &theme);
        ui.add_space(6.0);

        // Voice Gain row (aligned cleanly with Input Microphone column!)
        let gain_title = tr(lang, "Mic Voice Gain", "مستوى صوتك في المايك");
        let gain_sub = tr(
            lang,
            "Adjust your live speaking volume mixed with sounds.",
            "ضبط مستوى صوتك الطبيعي المدمج مع المقاطع.",
        );
        setting_row(ui, inner_w, ctrl_col_w, &gain_title, &gain_sub, &theme, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.spacing_mut().slider_width = (ctrl_col_w - 48.0).max(120.0);
                let mut mg = app.state.settings.mic_gain;
                if ui
                    .add(egui::Slider::new(&mut mg, 0.0..=1.5).show_value(false))
                    .changed()
                {
                    app.state.settings.mic_gain = mg;
                    app.engine.set_mic_gain(mg);
                    app.state.save();
                }
                ui.label(
                    RichText::new(format!("{}%", (mg * 100.0).round() as i32))
                        .monospace()
                        .size(11.5)
                        .color(theme.text_primary),
                );
            });
        });

        ui.add_space(6.0);
        draw_volume_meter(ui, app.mic_peak, inner_w, 5.0, &theme, Some(theme.success));
    });
}

fn draw_audio_playback_card(app: &mut SongSpreadApp, ui: &mut Ui, inner_w: f32) {
    let theme = app.theme();
    let lang = app.lang();

    // ── CARD 2: HEADPHONES & PLAYBACK ──
    card_frame(&theme).show(ui, |ui| {
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);

        let ctrl_col_w = (inner_w * 0.56).clamp(280.0, 410.0);

        ui.horizontal(|ui| {
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            crate::ui::icons::paint_icon(
                ui.painter(),
                ir.center(),
                14.0,
                crate::ui::icons::Icon::Headphones,
                theme.primary,
            );
            ui.label(
                RichText::new(tr(
                    lang,
                    "Headphones & Playback",
                    "السماعة والتشغيل",
                ))
                .size(14.5)
                .strong()
                .color(theme.text_primary),
            );
        });
        ui.add_space(8.0);

        let sys_def = tr(lang, "System Default Output", "المخرج الافتراضي للنظام");
        let selected_mon_label = app
            .state
            .settings
            .selected_monitor_name
            .as_deref()
            .map(shape_for_egui)
            .unwrap_or_else(|| sys_def.clone());
        let mon_display = elide_to_px(
            ui,
            &selected_mon_label,
            egui::FontId::proportional(13.0),
            (ctrl_col_w - 36.0).max(80.0),
        );
        let mut mon_changed = false;
        let mon_title = tr(lang, "Local Output (Monitor)", "سماعة الاستماع المحلية");
        let mon_sub = tr(
            lang,
            "Headphones or speakers for local preview.",
            "السماعة أو مكبّر الصوت لسماع المقاطع محلياً.",
        );
        setting_row(ui, inner_w, ctrl_col_w, &mon_title, &mon_sub, &theme, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ctrl_col_w, DESKTOP_BTN_H),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_max_width(ctrl_col_w);
                    ui.spacing_mut().interact_size.y = DESKTOP_BTN_H;
                    egui::ComboBox::from_id_salt("monitor_selector")
                        .selected_text(&mon_display)
                        .width(ctrl_col_w)
                        .truncate()
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    app.state.settings.selected_monitor_name.is_none(),
                                    &sys_def,
                                )
                                .clicked()
                            {
                                app.state.settings.selected_monitor_name = None;
                                mon_changed = true;
                            }
                            for dev in &app.render_devices {
                                let active = app.state.settings.selected_monitor_name.as_deref()
                                    == Some(dev.name.as_str());
                                let clean_name = shape_for_egui(&dev.name);
                                let lbl = if dev.is_default {
                                    format!("{}  (Default)", clean_name)
                                } else {
                                    clean_name
                                };
                                if ui.selectable_label(active, lbl).clicked() {
                                    app.state.settings.selected_monitor_name =
                                        Some(dev.name.clone());
                                    mon_changed = true;
                                }
                            }
                        });
                },
            );
        });
        if mon_changed {
            let pref = app.state.settings.selected_monitor_name.as_deref();
            if let Err(e) = app.engine.start_monitor_stream(pref) {
                app.toast(format!("Monitor switch failed: {e}"));
            } else {
                let m = app.t("Headphone output updated", "تم تحديث سماعة الاستماع");
                app.toast(m);
            }
            app.state.save();
        }

        ui.add_space(6.0);
        draw_volume_meter(
            ui,
            app.monitor_peak.max(app.stream_peak),
            inner_w,
            5.0,
            &theme,
            None,
        );

        ui.add_space(10.0);
        thin_divider(ui, inner_w, &theme);
        ui.add_space(6.0);

        let pm_title = tr(lang, "Playback Mode", "وضع التشغيل");
        let pm_sub = tr(
            lang,
            "Interrupt previous clip or overlap multiple clips.",
            "إيقاف المقطع الحالي أو دمج عدة مقاطع معاً.",
        );
        setting_row(ui, inner_w, 198.0, &pm_title, &pm_sub, &theme, |ui| {
            egui::Frame::none()
                .fill(theme.surface_variant)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(DESKTOP_RADIUS))
                .inner_margin(egui::Margin::same(2.0))
                .show(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let is_int =
                            app.state.settings.playback_mode == PlaybackModeSetting::Interrupt;
                        let l_int = tr(lang, "Interrupt", "فردي");
                        let l_ov = tr(lang, "Overlap", "متداخل");
                        if seg_btn(ui, &l_int, is_int, 92.0, 24.0, &theme) && !is_int {
                            app.state.settings.playback_mode = PlaybackModeSetting::Interrupt;
                            app.engine.set_playback_mode(PlaybackMode::Interrupt);
                            app.state.save();
                        }
                        if seg_btn(ui, &l_ov, !is_int, 92.0, 24.0, &theme) && is_int {
                            app.state.settings.playback_mode = PlaybackModeSetting::Overlap;
                            app.engine.set_playback_mode(PlaybackMode::Overlap);
                            app.state.save();
                        }
                    });
                });
        });

        ui.add_space(6.0);
        thin_divider(ui, inner_w, &theme);
        ui.add_space(6.0);

        let norm_title = tr(lang, "Auto-Normalize (-16 dBFS)", "توحيد مستوى الصوت تلقائياً");
        let norm_sub = tr(
            lang,
            "Balance quiet and loud clips to a consistent level.",
            "موازنة المقاطع العالية والمنخفضة بمستوى متناسق.",
        );
        setting_row(ui, inner_w, 50.0, &norm_title, &norm_sub, &theme, |ui| {
            let mut norm = app.state.settings.normalization_enabled;
            if toggle_switch(ui, &mut norm, &theme).changed() {
                app.state.settings.normalization_enabled = norm;
                app.state.save();
            }
        });
    });
}

fn draw_injection_status_banner(app: &mut SongSpreadApp, ui: &mut Ui, inner_w: f32) {
    let theme = app.theme();
    let lang = app.lang();
    let is_apo = app.state.settings.injection_mode == InjectionModeSetting::NativeApo;

    let (dot_col, status_text) = if is_apo {
        let st = &app.apo_status;
        if st.apo_live {
            let ch_str = match st.apo_channels {
                1 => "Mono",
                2 => "Stereo",
                n => return_ch_label(n),
            };
            let txt = if lang.is_ar() {
                shape_for_egui(&format!(
                    "APO نشط بـ 0ms · {} Hz · {} · {} قناة مفتوحة",
                    st.apo_sample_rate, ch_str, st.apo_active_instances
                ))
            } else {
                format!(
                    "Zero-Latency APO Live · {} Hz · {} · {} active stream(s)",
                    st.apo_sample_rate, ch_str, st.apo_active_instances
                )
            };
            (theme.success, txt)
        } else if let Some(stage) = &st.attached_stage {
            let txt = if lang.is_ar() {
                shape_for_egui(&format!(
                    "APO مثبّت ({}) — افتح أي تطبيق صوتي أو اضغط اختبار المايك للتفعيل",
                    stage.to_uppercase()
                ))
            } else {
                format!(
                    "APO Installed ({}) — Open any voice app or click Test APO Mic",
                    stage.to_uppercase()
                )
            };
            (theme.warning, txt)
        } else {
            (
                theme.error,
                tr(
                    lang,
                    "APO not attached to this microphone yet — click Install APO",
                    "الـ APO غير مرتبط بهذا المايك بعد — اضغط تثبيت APO",
                ),
            )
        }
    } else if app.engine.is_vc_routing_active() {
        (
            theme.success,
            tr(
                lang,
                "VB-Cable Routing Active — Mic + Clips streaming to CABLE Input",
                "توجيه VB-Cable نشط — المايك والمقاطع تُبث بنجاح",
            ),
        )
    } else {
        (
            theme.warning,
            tr(
                lang,
                "VB-Cable Inactive — Ensure VB-Cable is installed",
                "VB-Cable غير نشط — تأكد من تثبيته وتفعيله",
            ),
        )
    };

    let banner_bg = Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 20);
    let banner_border = Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 80);

    egui::Frame::none()
        .fill(banner_bg)
        .stroke(Stroke::new(1.0_f32, banner_border))
        .rounding(Rounding::same(DESKTOP_RADIUS))
        .inner_margin(egui::Margin::symmetric(10.0, 7.0))
        .show(ui, |ui| {
            let bw = (inner_w - 20.0).max(240.0);
            let toggle_zone_w = 132.0_f32;
            let (row_r, _) = ui.allocate_exact_size(Vec2::new(bw, 24.0), Sense::hover());

            let left_r = Rect::from_min_size(
                row_r.min,
                Vec2::new((bw - toggle_zone_w - 8.0).max(110.0), 24.0),
            );
            let right_r = Rect::from_min_size(
                Pos2::new(row_r.right() - toggle_zone_w, row_r.top()),
                Vec2::new(toggle_zone_w, 24.0),
            );

            ui.painter().circle_filled(
                Pos2::new(left_r.left() + 6.0, left_r.center().y),
                4.0,
                dot_col,
            );
            ui.painter()
                .with_clip_rect(Rect::from_min_max(
                    Pos2::new(left_r.left() + 18.0, left_r.top()),
                    left_r.max,
                ))
                .text(
                    Pos2::new(left_r.left() + 18.0, left_r.center().y),
                    egui::Align2::LEFT_CENTER,
                    &status_text,
                    egui::FontId::proportional(11.5),
                    dot_col,
                );

            let mut r_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_r)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            let mut enabled = app.state.settings.injection_enabled;
            if toggle_switch(&mut r_ui, &mut enabled, &theme).changed() {
                app.state.settings.injection_enabled = enabled;
                app.engine.set_injection_enabled(enabled);
                if !is_apo {
                    app.apply_vc_routing();
                }
                app.state.save();
            }
            r_ui.add_space(6.0);
            r_ui.label(
                RichText::new(tr(lang, "Inject Audio", "حقن الصوت"))
                    .size(11.5)
                    .color(theme.text_primary),
            );
        });
}

// ============================================================================
// TAB 1: MULTI-OUTPUT (Low-Latency <10ms Drift-Free Audio Mirroring)
// ============================================================================

fn show_tab_multi_output(app: &mut SongSpreadApp, ui: &mut Ui, inner_w: f32) {
    let theme = app.theme();
    let lang = app.lang();

    card_frame(&theme).show(ui, |ui| {
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);

        ui.label(
            RichText::new(tr(
                lang,
                "Low-Latency Audio Mirroring (~10ms · No Stereo Mix Needed)",
                "عكس الصوت لعدة سماعات (~10ms · بدون Stereo Mix)",
            ))
            .size(14.5)
            .strong()
            .color(theme.text_primary),
        );
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new(tr(
                    lang,
                    "Mirror all PC audio or soundboard clips only to extra headsets using native Windows WASAPI Loopback.",
                    "اعكس كامل صوت الحاسوب أو مقاطع البرنامج فقط إلى سماعات إضافية مباشرة عبر WASAPI Loopback بدون تأخير أو Stereo Mix.",
                ))
                .size(11.5)
                .color(theme.text_secondary),
            )
            .wrap(),
        );
        ui.add_space(10.0);

        // Mirror Source Mode selector (clean uniform segmented pill — no oversized loose buttons)
        let all_pc = app.state.settings.mirror_all_pc_audio;
        let seg_total_w = inner_w.min(480.0);
        let seg_btn_w = ((seg_total_w - 8.0) / 2.0).max(140.0);
        egui::Frame::none()
            .fill(theme.surface_variant)
            .stroke(Stroke::new(1.0_f32, theme.border))
            .rounding(Rounding::same(DESKTOP_RADIUS))
            .inner_margin(egui::Margin::same(2.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if seg_btn(
                        ui,
                        &tr(lang, "All PC Audio (~10ms)", "كامل صوت الحاسوب (~10ms)"),
                        all_pc,
                        seg_btn_w,
                        24.0,
                        &theme,
                    ) && !all_pc
                    {
                        app.state.settings.mirror_all_pc_audio = true;
                        app.engine.set_mirror_all_pc_audio(true);
                        app.state.save();
                    }
                    if seg_btn(
                        ui,
                        &tr(lang, "Soundboard Clips Only", "مقاطع البرنامج فقط"),
                        !all_pc,
                        seg_btn_w,
                        24.0,
                        &theme,
                    ) && all_pc
                    {
                        app.state.settings.mirror_all_pc_audio = false;
                        app.engine.set_mirror_all_pc_audio(false);
                        app.state.save();
                    }
                });
            });

        // Live WASAPI Loopback status strip when All PC Audio mode is active with at least 1 mirror
        let (lb_active, lb_src, lb_err) = app.engine.mirror_loopback_info();
        if all_pc && !app.state.settings.extra_mirror_names.is_empty() {
            ui.add_space(8.0);
            let (dot_col, msg) = if lb_active {
                (
                    theme.success,
                    tr(
                        lang,
                        &format!("WASAPI Loopback Active · Capturing: {}", lb_src),
                        &format!("WASAPI Loopback نشط · يلتقط من: {}", lb_src),
                    ),
                )
            } else if let Some(err) = lb_err {
                (
                    theme.warning,
                    tr(
                        lang,
                        &format!("Reconnecting Loopback: {}", err),
                        &format!("إعادة الاتصال بـ Loopback: {}", err),
                    ),
                )
            } else {
                (
                    theme.primary_light,
                    tr(lang, "Starting WASAPI Loopback...", "جارٍ تشغيل WASAPI Loopback..."),
                )
            };
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 22))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 80),
                ))
                .rounding(Rounding::same(DESKTOP_RADIUS))
                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.set_min_width((inner_w - 20.0).max(200.0));
                    ui.horizontal(|ui| {
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 4.0, dot_col);
                        ui.add_space(4.0);
                        ui.label(RichText::new(msg).size(11.5).color(dot_col));
                    });
                });
        }

        ui.add_space(12.0);

        let devices: Vec<_> = app
            .render_devices
            .iter()
            .filter(|d| {
                let is_selected_mon = app.state.settings.selected_monitor_name.as_deref()
                    == Some(d.name.as_str());
                let is_default_mon =
                    app.state.settings.selected_monitor_name.is_none() && d.is_default;
                !is_selected_mon && !is_default_mon
            })
            .cloned()
            .collect();

        if devices.is_empty() {
            ui.label(
                RichText::new(tr(
                    lang,
                    "No additional output devices detected.",
                    "لا توجد سماعات إضافية متصلة حالياً.",
                ))
                .size(12.0)
                .color(theme.text_hint),
            );
            return;
        }

        let mut changed_mirrors = false;
        let total = devices.len();
        for (idx, dev) in devices.into_iter().enumerate() {
            let mut enabled = app
                .state
                .settings
                .extra_mirror_names
                .contains(&dev.name);

            let (row_r, _) = ui.allocate_exact_size(Vec2::new(inner_w, 36.0), Sense::hover());
            let ctrl_w = if enabled { 226.0 } else { 48.0 };
            let left_r = Rect::from_min_size(
                row_r.min,
                Vec2::new((inner_w - ctrl_w - 10.0).max(120.0), 36.0),
            );
            let right_r = Rect::from_min_size(
                Pos2::new(row_r.right() - ctrl_w, row_r.top()),
                Vec2::new(ctrl_w, 36.0),
            );

            ui.painter().with_clip_rect(left_r).text(
                Pos2::new(left_r.left() + 4.0, left_r.center().y),
                egui::Align2::LEFT_CENTER,
                shape_for_egui(&dev.name),
                egui::FontId::proportional(12.5),
                if enabled {
                    theme.text_primary
                } else {
                    theme.text_secondary
                },
            );

            let mut r_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_r)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            r_ui.spacing_mut().item_spacing.x = 8.0;

            if toggle_switch(&mut r_ui, &mut enabled, &theme).changed() {
                changed_mirrors = true;
                if enabled {
                    let g = *app
                        .state
                        .settings
                        .extra_mirror_volumes
                        .entry(dev.name.clone())
                        .or_insert(0.8);
                    if let Err(e) = app.engine.add_mirror_device(&dev.name, g) {
                        app.toast(format!("Mirror failed: {e}"));
                    } else {
                        app.state
                            .settings
                            .extra_mirror_names
                            .push(dev.name.clone());
                    }
                } else {
                    app.engine.remove_mirror_device(&dev.name);
                    app.state
                        .settings
                        .extra_mirror_names
                        .retain(|n| n != &dev.name);
                }
            }

            if enabled {
                let mut vol = *app
                    .state
                    .settings
                    .extra_mirror_volumes
                    .entry(dev.name.clone())
                    .or_insert(0.8);
                r_ui.label(
                    RichText::new(format!("{}%", (vol * 100.0).round() as i32))
                        .monospace()
                        .size(11.0)
                        .color(theme.text_secondary),
                );
                r_ui.spacing_mut().slider_width = 110.0;
                if r_ui
                    .add(egui::Slider::new(&mut vol, 0.0..=1.5).show_value(false))
                    .changed()
                {
                    app.state
                        .settings
                        .extra_mirror_volumes
                        .insert(dev.name.clone(), vol);
                    app.engine.set_mirror_gain(&dev.name, vol);
                    changed_mirrors = true;
                }
            }

            if idx + 1 < total {
                thin_divider(ui, inner_w, &theme);
            }
        }

        if changed_mirrors {
            app.state.save();
        }
    });
}

// ============================================================================
// TAB 2: APPEARANCE & LANGUAGE
// ============================================================================

fn show_tab_appearance(app: &mut SongSpreadApp, ui: &mut Ui, inner_w: f32) {
    let theme = app.theme();
    let lang = app.lang();

    card_frame(&theme).show(ui, |ui| {
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);

        // Language Row right at the top of Appearance!
        let lang_title = tr(lang, "Interface Language", "لغة الواجهة");
        let lang_sub = tr(
            lang,
            "Switch instantly between English and Arabic.",
            "بدّل فوراً بين اللغة العربية والإنجليزية.",
        );
        setting_row(ui, inner_w, 200.0, &lang_title, &lang_sub, &theme, |ui| {
            egui::Frame::none()
                .fill(theme.surface_variant)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(DESKTOP_RADIUS))
                .inner_margin(egui::Margin::same(2.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let is_en = app.lang() == AppLanguage::En;
                        if seg_btn(ui, "English", is_en, 92.0, 24.0, &theme) && !is_en {
                            app.state.settings.language = AppLanguage::En;
                            app.state.settings.language_chosen = true;
                            app.state.save();
                        }
                        let ar_lbl = shape_for_egui("العربية");
                        if seg_btn(ui, &ar_lbl, !is_en, 92.0, 24.0, &theme) && is_en {
                            app.state.settings.language = AppLanguage::Ar;
                            app.state.settings.language_chosen = true;
                            app.state.save();
                        }
                    });
                });
        });

        ui.add_space(10.0);
        thin_divider(ui, inner_w, &theme);
        ui.add_space(12.0);

        ui.label(
            RichText::new(tr(lang, "Color Theme", "ثيم الألوان"))
                .size(14.5)
                .strong()
                .color(theme.text_primary),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new(tr(
                lang,
                "Every control, dropdown, slider, and border adapts to your chosen theme.",
                "يتكيّف كل زر وقائمة ومنزلق وإطار مع الثيم المختار فوراً.",
            ))
            .size(11.5)
            .color(theme.text_secondary),
        );
        ui.add_space(12.0);

        let cols = if inner_w >= 860.0 {
            6usize
        } else if inner_w >= 540.0 {
            4usize
        } else {
            2usize
        };
        let gap = 10.0;
        let card_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(110.0);

        for row in AppThemeType::ALL.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &t_type in row {
                    let td = t_type.data();
                    let selected = app.state.theme == t_type;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(card_w, 76.0), Sense::click());
                    let hov_t = anim_bool(ui.ctx(), resp.id.with("th_hov"), resp.hovered(), 0.14);
                    let draw_r = rect;
                    let p = ui.painter();
                    let stroke = if selected {
                        Stroke::new(2.0_f32, td.primary)
                    } else {
                        Stroke::new(1.0_f32, lerp_color(theme.border, theme.border_active, hov_t))
                    };
                    p.rect(draw_r, Rounding::same(8.0), td.background, stroke);

                    for (i, &c) in td.preview.iter().enumerate() {
                        p.circle_filled(
                            Pos2::new(draw_r.left() + 16.0 + i as f32 * 15.0, draw_r.top() + 18.0),
                            5.5,
                            c,
                        );
                    }
                    if selected {
                        let chk_r = Rect::from_center_size(
                            Pos2::new(draw_r.right() - 16.0, draw_r.top() + 18.0),
                            Vec2::splat(18.0),
                        );
                        p.rect_filled(chk_r, Rounding::same(4.0), td.primary);
                        p.text(
                            chk_r.center(),
                            egui::Align2::CENTER_CENTER,
                            "✓",
                            egui::FontId::proportional(11.5),
                            td.on_primary,
                        );
                    }
                    let tp = p.with_clip_rect(draw_r.shrink2(Vec2::new(10.0, 4.0)));
                    tp.text(
                        Pos2::new(draw_r.left() + 10.0, draw_r.bottom() - 29.0),
                        egui::Align2::LEFT_CENTER,
                        td.name,
                        egui::FontId::proportional(12.5),
                        td.text_primary,
                    );
                    tp.text(
                        Pos2::new(draw_r.left() + 10.0, draw_r.bottom() - 12.0),
                        egui::Align2::LEFT_CENTER,
                        t_type.localized_desc(lang),
                        egui::FontId::proportional(10.0),
                        td.text_secondary,
                    );

                    if resp.clicked() {
                        app.state.theme = t_type;
                        app.state.save();
                    }
                }
            });
            ui.add_space(gap);
        }

        ui.add_space(6.0);
        thin_divider(ui, inner_w, &theme);
        ui.add_space(10.0);

        let op_title = tr(lang, "Floating Mini-HUD Opacity", "شفافية النافذة المصغّرة");
        let op_sub = tr(
            lang,
            "Transparency when using compact always-on-top Mini-Player mode.",
            "درجة الشفافية عند استخدام الوضع المصغّر العائم فوق الألعاب.",
        );
        setting_row(ui, inner_w, 195.0, &op_title, &op_sub, &theme, |ui| {
            let mut op = app.state.settings.mini_player_opacity;
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = 135.0;
                if ui
                    .add(egui::Slider::new(&mut op, 0.35..=1.0).show_value(false))
                    .changed()
                {
                    app.state.settings.mini_player_opacity = op;
                    app.state.save();
                }
                ui.label(
                    RichText::new(format!("{}%", (op * 100.0).round() as i32))
                        .monospace()
                        .size(11.0)
                        .color(theme.text_secondary),
                );
            });
        });
    });
}

// ============================================================================
// TAB 3: ADVANCED
// ============================================================================

fn show_tab_advanced(app: &mut SongSpreadApp, ui: &mut Ui, inner_w: f32) {
    let theme = app.theme();
    let lang = app.lang();
    let selected_id = app.state.settings.selected_mic_id.clone();
    let selected_name = app.state.settings.selected_mic_name.clone();
    let st = app.apo_status.clone();

    card_frame(&theme).show(ui, |ui| {
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);

        ui.label(
            RichText::new(tr(
                lang,
                "Zero-Latency Rust APO Engine",
                "محرك APO الفوري",
            ))
            .size(14.5)
            .strong()
            .color(theme.text_primary),
        );
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new(tr(
                    lang,
                    "100% standalone native Windows engine — no external runtimes or drivers required.",
                    "برنامج مستقل 100% — لا يحتاج إلى أي برامج أو مكتبات خارجية.",
                ))
                .size(11.5)
                .color(theme.text_secondary),
            )
            .wrap(),
        );
        ui.add_space(12.0);

        let stg_title = tr(lang, "APO Pipeline Stage", "مرحلة حقن APO");
        let active_resolved = st
            .attached_stage
            .as_deref()
            .map(|s| s.to_uppercase());
        let stg_sub = if app.state.settings.apo_stage == "auto" {
            if let Some(res) = active_resolved {
                if lang.is_ar() {
                    shape_for_egui(&format!(
                        "تلقائي نشط ({res}): يختار LFX لمايكروفونات USB و MFX للمكسرات الافتراضية."
                    ))
                } else {
                    format!(
                        "Auto active ({res}): picks LFX for USB class mics and MFX for virtual/OEM mics."
                    )
                }
            } else {
                tr(
                    lang,
                    "Auto picks LFX for USB class mics and MFX for virtual/OEM mics.",
                    "الوضع التلقائي يختار LFX لمايكروفونات USB و MFX للمايكروفونات الافتراضية.",
                )
            }
        } else {
            tr(
                lang,
                "Manual override active. Switch back to Auto for automatic mic detection.",
                "التحكم اليدوي مفعل. ارجع إلى Auto للاختيار التلقائي حسب نوع المايك.",
            )
        };
        setting_row(ui, inner_w, 286.0, &stg_title, &stg_sub, &theme, |ui| {
            egui::Frame::none()
                .fill(theme.surface_variant)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(DESKTOP_RADIUS))
                .inner_margin(egui::Margin::same(2.0))
                .show(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (code, label, w) in [
                            ("auto", "Auto", 56.0),
                            ("lfx", "LFX", 52.0),
                            ("mfx", "MFX", 54.0),
                            ("sfx", "SFX", 52.0),
                            ("efx", "EFX", 52.0),
                        ] {
                            let active = app.state.settings.apo_stage == code;
                            if seg_btn(ui, label, active, w, 24.0, &theme) {
                                app.state.settings.apo_stage = code.to_string();
                                app.state.save();
                            }
                        }
                    });
                });
        });

        ui.add_space(10.0);
        let vc_title = tr(lang, "Legacy VB-Cable Mode", "وضع VB-Cable الإضافي");
        let vc_sub = tr(
            lang,
            "Disabled by default. Enable only if you prefer virtual cable routing instead of Native APO.",
            "معطّل افتراضياً. فعّله فقط إذا كنت تفضل التوجيه عبر VB-Cable بدلاً من APO.",
        );
        setting_row(ui, inner_w, 60.0, &vc_title, &vc_sub, &theme, |ui| {
            let mut en = app.state.settings.vb_cable_enabled;
            if toggle_switch(ui, &mut en, &theme).changed() {
                app.state.settings.vb_cable_enabled = en;
                if !en {
                    app.state.settings.injection_mode = InjectionModeSetting::NativeApo;
                    app.engine.stop_virtual_cable_routing();
                    app.engine.set_injection_mode(InjectionMode::NativeApo);
                }
                app.state.save();
            }
        });

        ui.add_space(10.0);
        thin_divider(ui, inner_w, &theme);
        ui.add_space(10.0);

        // Uniform 30px desktop action buttons
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            let lbl_inst = tr(lang, "Install & Attach APO", "تثبيت وربط APO");
            if ui
                .add_enabled(
                    selected_id.is_some(),
                    egui::Button::new(
                        RichText::new(lbl_inst)
                            .size(12.0)
                            .strong()
                            .color(theme.on_primary),
                    )
                    .fill(theme.primary)
                    .rounding(Rounding::same(DESKTOP_RADIUS))
                    .min_size(Vec2::new(150.0, DESKTOP_BTN_H)),
                )
                .clicked()
            {
                if let Some(id) = &selected_id {
                    let stage = &app.state.settings.apo_stage;
                    let args = format!(
                        "install-and-attach --device-id \"{}\" --stage {}",
                        id, stage
                    );
                    match launch_installer_elevated(&args) {
                        Ok(()) => {
                            let m = app.t("APO Installer launched...", "تم تشغيل مثبّت APO...");
                            app.toast(m);
                        }
                        Err(e) => app.toast(format!("APO Install Error: {e}")),
                    }
                }
            }

            if st.attached_stage.is_some() {
                let lbl_test = tr(lang, "Test APO Mic", "اختبار المايك");
                if secondary_btn(ui, &lbl_test, 126.0, &theme).clicked() {
                    app.engine.wake_apo_probe(selected_name);
                    let m = app.t("Probing microphone for 2s...", "جارٍ اختبار المايك...");
                    app.toast(m);
                }

                let lbl_det = tr(lang, "Detach & Restore OEM", "إزالة واستعادة الأصل");
                if danger_btn(ui, &lbl_det, 146.0, &theme).clicked() {
                    if let Some(id) = &selected_id {
                        let args = format!("detach --device-id \"{}\"", id);
                        match launch_installer_elevated(&args) {
                            Ok(()) => {
                                let m = app.t(
                                    "Detaching APO & restoring OEM...",
                                    "جارٍ إزالة APO واستعادة الإعداد الأصلي...",
                                );
                                app.toast(m);
                            }
                            Err(e) => app.toast(format!("Detach failed: {e}")),
                        }
                    }
                }
            }

            let lbl_rst = tr(lang, "Restart Audio", "إعادة تشغيل الصوت");
            if secondary_btn(ui, &lbl_rst, 134.0, &theme).clicked() {
                match launch_installer_elevated("restart-audio") {
                    Ok(()) => {
                        let m = app.t(
                            "Restarting Windows Audio services...",
                            "جارٍ إعادة تشغيل خدمات صوت ويندوز...",
                        );
                        app.toast(m);
                    }
                    Err(e) => app.toast(format!("Audio restart failed: {e}")),
                }
            }
        });

        ui.add_space(12.0);

        // Live Diagnostics
        egui::Frame::none()
            .fill(theme.background)
            .stroke(Stroke::new(1.0_f32, theme.border))
            .rounding(Rounding::same(DESKTOP_RADIUS))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_min_width(inner_w - 20.0);
                ui.set_max_width(inner_w - 20.0);
                ui.label(
                    RichText::new("APO & WASAPI Live Telemetry")
                        .monospace()
                        .strong()
                        .size(11.0)
                        .color(theme.primary),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "COM: {}  |  DLL: {}  |  DisableProtectedAudioDG: {}  |  IPC: {}",
                            st.com_registered,
                            st.dll_exists,
                            st.disable_protected_audiodg,
                            st.ipc_connected
                        ))
                        .monospace()
                        .size(10.5)
                        .color(theme.text_secondary),
                    )
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Calls -> Init: {}  |  IsIn: {}  |  IsOut: {}  |  Lock: {}  |  Format: {}bit {}ch {}Hz",
                            st.diag_init_calls,
                            st.diag_is_in_calls,
                            st.diag_is_out_calls,
                            st.diag_lock_calls,
                            st.diag_last_fmt_bits,
                            st.diag_last_fmt_ch,
                            st.diag_last_fmt_sr,
                        ))
                        .monospace()
                        .size(10.5)
                        .color(if st.ipc_connected {
                            theme.success
                        } else {
                            theme.text_hint
                        }),
                    )
                    .wrap(),
                );
                if let Some(p) = &st.dll_path {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "DLL: {p}  ·  Capture ({}) / Render ({})",
                                app.capture_devices.len(),
                                app.render_devices.len()
                            ))
                            .monospace()
                            .size(10.0)
                            .color(theme.text_hint),
                        )
                        .wrap(),
                    );
                }
            });
    });

    ui.add_space(12.0);

    // ── CARD 2: UPDATES, ABOUT & RESET ──
    card_frame(&theme).show(ui, |ui| {
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);

        let btn_w = 316.0_f32;
        let (row_r, _) = ui.allocate_exact_size(Vec2::new(inner_w, 40.0), Sense::hover());
        let left_r =
            Rect::from_min_size(row_r.min, Vec2::new((inner_w - btn_w - 12.0).max(160.0), 40.0));
        let right_r = Rect::from_min_size(
            Pos2::new(row_r.right() - btn_w, row_r.top()),
            Vec2::new(btn_w, 40.0),
        );

        let upd_state = app.updater.state();

        let mut l_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(left_r)
                .layout(Layout::left_to_right(Align::Center)),
        );
        crate::ui::widgets::draw_logo_icon(&mut l_ui, 24.0, theme.primary);
        l_ui.add_space(8.0);
        l_ui.vertical(|ui| {
            ui.label(
                RichText::new(format!("SongSpread v{CURRENT_VERSION}"))
                    .size(13.5)
                    .strong()
                    .color(theme.text_primary),
            );
            let sub = match &upd_state {
                UpdateState::Checking => tr(lang, "Checking for updates...", "جارٍ البحث عن تحديثات..."),
                UpdateState::UpToDate => tr(lang, "Up to date (latest version)", "التطبيق محدث لآخر إصدار"),
                UpdateState::Available(info) => {
                    if lang.is_ar() {
                        shape_for_egui(&format!("يتوفر تحديث جديد v{}", info.version))
                    } else {
                        format!("Update available: v{}", info.version)
                    }
                }
                UpdateState::Downloading { downloaded, total, .. } => {
                    let dl_mb = *downloaded as f64 / (1024.0 * 1024.0);
                    let tot_mb = *total as f64 / (1024.0 * 1024.0);
                    if lang.is_ar() {
                        shape_for_egui(&format!("جارٍ التنزيل ({:.1} / {:.1} MB)...", dl_mb, tot_mb))
                    } else {
                        format!("Downloading ({:.1} / {:.1} MB)...", dl_mb, tot_mb)
                    }
                }
                UpdateState::Installing { .. } | UpdateState::ReadyToExit => {
                    tr(lang, "Installing update...", "جارٍ تثبيت التحديث...")
                }
                UpdateState::Error(e) => {
                    if lang.is_ar() {
                        shape_for_egui(&format!("تعذر التحقق: {e}"))
                    } else {
                        format!("Update check failed: {e}")
                    }
                }
                UpdateState::Idle => tr(
                    lang,
                    "Lightweight Native Engine · Seamless In-App Updates",
                    "محرك خفيف وأصلي · تحديثات ضمنية تلقائية",
                ),
            };
            let sub_col = match &upd_state {
                UpdateState::UpToDate => theme.success,
                UpdateState::Available(_) => theme.primary_light,
                UpdateState::Error(_) => theme.error,
                _ => theme.text_hint,
            };
            ui.label(RichText::new(sub).size(11.0).color(sub_col));
        });

        let mut r_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(right_r)
                .layout(Layout::right_to_left(Align::Center)),
        );
        r_ui.spacing_mut().item_spacing.x = 8.0;

        let rst_lbl = tr(lang, "Reset defaults", "إعادة الضبط");
        if danger_btn(&mut r_ui, &rst_lbl, 118.0, &theme).clicked() {
            app.reset_settings_to_defaults();
        }

        match upd_state {
            UpdateState::Available(info) => {
                let upd_lbl = tr(lang, "Update now", "تحديث الآن");
                if primary_btn(&mut r_ui, &upd_lbl, 148.0, &theme).clicked() {
                    app.updater.banner_dismissed = false;
                    app.updater.download_and_install(info, ui.ctx().clone());
                }
            }
            UpdateState::Downloading { .. } => {
                let can_lbl = tr(lang, "Cancel", "إلغاء");
                if secondary_btn(&mut r_ui, &can_lbl, 110.0, &theme).clicked() {
                    app.updater.cancel_download();
                }
            }
            UpdateState::Checking | UpdateState::Installing { .. } | UpdateState::ReadyToExit => {
                let busy_lbl = tr(lang, "Working...", "جارٍ العمل...");
                r_ui.add_enabled_ui(false, |ui| {
                    let _ = secondary_btn(ui, &busy_lbl, 148.0, &theme);
                });
            }
            _ => {
                let chk_lbl = tr(lang, "Check for updates", "تحقق من التحديثات");
                if secondary_btn(&mut r_ui, &chk_lbl, 152.0, &theme).clicked() {
                    app.updater.check_for_updates(ui.ctx().clone(), false);
                }
            }
        }
    });
}

// ============================================================================
// Reusable Helpers
// ============================================================================

fn setting_row(
    ui: &mut Ui,
    inner_w: f32,
    right_w: f32,
    title: &str,
    subtitle: &str,
    theme: &AppThemeData,
    right_content: impl FnOnce(&mut Ui),
) {
    let row_h = 44.0_f32;
    let (row_r, _) = ui.allocate_exact_size(Vec2::new(inner_w, row_h), Sense::hover());
    let left_r = Rect::from_min_size(
        row_r.min,
        Vec2::new((inner_w - right_w - 16.0).max(120.0), row_h),
    );
    let right_r = Rect::from_min_size(
        Pos2::new(row_r.right() - right_w, row_r.top()),
        Vec2::new(right_w, row_h),
    );

    let tp = ui.painter().with_clip_rect(left_r);
    tp.text(
        Pos2::new(left_r.left(), left_r.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        theme.text_primary,
    );
    tp.text(
        Pos2::new(left_r.left(), left_r.center().y + 8.5),
        egui::Align2::LEFT_CENTER,
        subtitle,
        egui::FontId::proportional(11.0),
        theme.text_hint,
    );

    let mut r_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_r)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right_content(&mut r_ui);
}

fn thin_divider(ui: &mut Ui, width: f32, theme: &AppThemeData) {
    let (d, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(d, Rounding::ZERO, theme.border);
}

fn elide_to_px(ui: &Ui, text: &str, font: egui::FontId, max_px: f32) -> String {
    let fits = ui.fonts(|f| {
        f.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_px
    });
    if fits {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand: String = chars[..mid].iter().collect::<String>() + "...";
        let w = ui.fonts(|f| {
            f.layout_no_wrap(cand, font.clone(), Color32::WHITE)
                .size()
                .x
        });
        if w <= max_px {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "..."
}

fn return_ch_label(n: u32) -> &'static str {
    match n {
        4 => "4ch",
        6 => "5.1",
        8 => "7.1",
        _ => "Multi-ch",
    }
}
