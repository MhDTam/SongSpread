use std::time::Instant;

use egui::{Color32, Pos2, RichText, Rounding, Sense, Stroke, Vec2};

use crate::anim::{anim_bool, entrance_transition, lerp_color, with_alpha_mul};
use crate::app::{HotkeyTarget, SongSpreadApp};
use crate::arabic::shape_for_egui;
use crate::hotkeys::{detect_pressed_media_vk, detect_pressed_numpad_vk, egui_key_to_vk};
use crate::i18n::{tr, AppLanguage};
use crate::models::{HotkeyCombo, Soundboard};
use crate::theme::CLIP_COLOR_PRESETS;
use crate::ui::icons::{paint_icon, ui_icon, Icon};
use crate::ui::widgets::{
    draw_logo_icon, draw_volume_meter, primary_btn, rtl_text_edit, secondary_btn, toggle_switch,
    DESKTOP_BTN_H, DESKTOP_RADIUS,
};

#[derive(Debug, Clone)]
pub struct EditClipModal {
    pub clip_id: String,
    pub name: String,
    pub description: String,
    pub emoji: String,
    pub color_rgb: u32,
    pub use_custom_color: bool,
    pub volume_db: f32,
    pub is_normalized: bool,
}

pub fn show_modals(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let needs_lang_picker = !app.state.settings.language_chosen;
    let needs_quick_setup = !needs_lang_picker && !app.state.settings.quick_setup_done;
    let any_open = needs_lang_picker
        || needs_quick_setup
        || app.edit_clip.is_some()
        || app.show_new_playlist_dialog
        || app.hotkey_capture.is_some()
        || app.show_mixer_dialog
        || app.trimmer.is_some();

    if any_open {
        let (scrim_alpha, _) = entrance_transition(ctx, app.modal_opened_at, 0.20, 0.0);
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("modal_backdrop_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                let a = (150.0 * scrim_alpha).round() as u8;
                ui.painter()
                    .rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(a));
            });
    }

    if needs_lang_picker {
        show_language_welcome_modal(app, ctx);
        return;
    }

    if needs_quick_setup {
        show_quick_setup_modal(app, ctx);
        return;
    }

    show_edit_clip_modal(app, ctx);
    show_new_playlist_modal(app, ctx);
    show_hotkey_capture_modal(app, ctx);
    show_volume_mixer_modal(app, ctx);
}

/// First-launch language chooser (English / العربية).
fn show_language_welcome_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let theme = app.theme();

    let (m_alpha, m_y) = entrance_transition(ctx, app.modal_opened_at, 0.22, 14.0);

    egui::Window::new("Choose Language")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, m_y))
        .fixed_size(Vec2::new(430.0, 260.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(with_alpha_mul(theme.surface, m_alpha))
                .stroke(Stroke::new(1.4_f32, with_alpha_mul(theme.primary, m_alpha)))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(24.0)),
        )
        .show(ctx, |ui| {
            ui.multiply_opacity(m_alpha);
            ui.vertical_centered(|ui| {
                draw_logo_icon(ui, 30.0, theme.primary);
                ui.add_space(10.0);
                ui.label(
                    RichText::new("SongSpread")
                        .size(18.0)
                        .strong()
                        .color(theme.text_primary),
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new(shape_for_egui("اختر اللغة · Choose language"))
                        .size(12.5)
                        .color(theme.text_secondary),
                );
                ui.add_space(20.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let card_w = 185.0_f32;
                    let card_h = 84.0_f32;

                    // English card
                    if lang_card(ui, "EN", "English", "Desktop interface", card_w, card_h, &theme) {
                        app.state.settings.language = AppLanguage::En;
                        app.state.settings.language_chosen = true;
                        app.modal_opened_at = Instant::now();
                        app.state.save();
                    }

                    // Arabic card
                    let ar_title = shape_for_egui("العربية");
                    let ar_sub = shape_for_egui("الواجهة باللغة العربية");
                    if lang_card(ui, "ع", &ar_title, &ar_sub, card_w, card_h, &theme) {
                        app.state.settings.language = AppLanguage::Ar;
                        app.state.settings.language_chosen = true;
                        app.modal_opened_at = Instant::now();
                        app.state.save();
                    }
                });

                ui.add_space(14.0);
                ui.label(
                    RichText::new(shape_for_egui(
                        "يمكنك تغيير اللغة لاحقاً من الإعدادات · Change anytime in Settings",
                    ))
                    .size(10.5)
                    .color(theme.text_hint),
                );
            });
        });
}

fn lang_card(
    ui: &mut egui::Ui,
    badge: &str,
    title: &str,
    subtitle: &str,
    width: f32,
    height: f32,
    theme: &crate::theme::AppThemeData,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hov_t = anim_bool(ui.ctx(), resp.id.with("lc_hov"), resp.hovered(), 0.14);
    let draw_r = rect;
    let p = ui.painter();

    let bg = lerp_color(theme.card, theme.card_hover, hov_t);
    let border = lerp_color(theme.border, theme.primary, hov_t);
    p.rect(draw_r, Rounding::same(8.0), bg, Stroke::new(1.2_f32, border));

    let badge_r = egui::Rect::from_center_size(
        Pos2::new(draw_r.center().x, draw_r.top() + 24.0),
        Vec2::new(34.0, 22.0),
    );
    p.rect_filled(
        badge_r,
        Rounding::same(5.0),
        lerp_color(theme.primary_subtle, theme.primary, hov_t),
    );
    p.text(
        badge_r.center(),
        egui::Align2::CENTER_CENTER,
        badge,
        egui::FontId::proportional(12.0),
        lerp_color(theme.primary_light, theme.on_primary, hov_t),
    );
    p.text(
        Pos2::new(draw_r.center().x, draw_r.bottom() - 30.0),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(14.5),
        theme.text_primary,
    );
    p.text(
        Pos2::new(draw_r.center().x, draw_r.bottom() - 13.0),
        egui::Align2::CENTER_CENTER,
        subtitle,
        egui::FontId::proportional(10.5),
        theme.text_secondary,
    );

    resp.clicked()
}

/// Step 2 of First-Launch Onboarding: Pre-filled default Mic + Headphones + 1-Click Activate APO.
fn show_quick_setup_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let theme = app.theme();
    let lang = app.lang();
    let (m_alpha, m_y) = entrance_transition(ctx, app.modal_opened_at, 0.22, 14.0);
    let win_w = (ctx.screen_rect().width() - 48.0).clamp(380.0, 468.0);

    // Ensure default physical microphone is pre-selected if none chosen yet
    if app.state.settings.selected_mic_id.is_none() {
        if let Some(def_mic) = app
            .capture_devices
            .iter()
            .find(|d| d.is_default && !d.is_virtual_cable)
            .or_else(|| app.capture_devices.first())
            .cloned()
        {
            app.state.settings.selected_mic_id = Some(def_mic.id);
            app.state.settings.selected_mic_name = Some(def_mic.name);
            app.refresh_apo_status();
        }
    }

    let apo_already_attached =
        app.apo_status.attached_stage.is_some() || app.apo_status.apo_live;

    egui::Window::new("Quick Audio Setup")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, m_y))
        .fixed_size(Vec2::new(win_w, 344.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(with_alpha_mul(theme.surface, m_alpha))
                .stroke(Stroke::new(1.2_f32, with_alpha_mul(theme.border_active, m_alpha)))
                .rounding(Rounding::same(14.0))
                .inner_margin(egui::Margin::same(24.0)),
        )
        .show(ctx, |ui| {
            ui.multiply_opacity(m_alpha);
            let inner_w = win_w - 48.0;
            ui.set_max_width(inner_w);

            // Header: Logo + Title left | Step indicator + Change Language right
            ui.horizontal(|ui| {
                draw_logo_icon(ui, 20.0, theme.primary);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(lang, "Quick audio setup", "إعداد الصوت السريع"))
                        .size(16.5)
                        .strong()
                        .color(theme.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let lang_btn = tr(lang, "Language", "اللغة");
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(lang_btn)
                                    .size(11.5)
                                    .color(theme.text_secondary),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        app.state.settings.language_chosen = false;
                        app.modal_opened_at = Instant::now();
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("2 / 2")
                            .monospace()
                            .size(11.0)
                            .color(theme.text_hint),
                    );
                });
            });

            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(tr(
                        lang,
                        "Your default devices are pre-selected. Apply to activate zero-latency mic injection",
                        "تم اختيار أجهزتك الافتراضية تلقائياً. اضغط تطبيق لتفعيل حقن المايكروفون",
                    ))
                    .size(12.0)
                    .color(theme.text_secondary),
                )
                .wrap(),
            );

            ui.add_space(16.0);

            // 1. MICROPHONE SELECTOR
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui_icon(ui, Icon::Mic, 13.0, theme.text_secondary);
                ui.label(
                    RichText::new(tr(lang, "Microphone", "المايكروفون"))
                        .size(12.0)
                        .strong()
                        .color(theme.text_primary),
                );
            });
            ui.add_space(5.0);

            let mics: Vec<_> = app
                .capture_devices
                .iter()
                .filter(|d| !d.is_virtual_cable)
                .cloned()
                .collect();
            let cur_mic_label = app
                .state
                .settings
                .selected_mic_name
                .as_deref()
                .map(shape_for_egui)
                .unwrap_or_else(|| tr(lang, "Default microphone", "المايكروفون الافتراضي"));

            ui.spacing_mut().interact_size.y = DESKTOP_BTN_H;
            let mut mic_changed = false;
            egui::ComboBox::from_id_salt("quick_setup_mic_combo")
                .selected_text(cur_mic_label)
                .width(inner_w)
                .show_ui(ui, |ui| {
                    for mic in &mics {
                        let sel = app.state.settings.selected_mic_id.as_deref()
                            == Some(mic.id.as_str());
                        let lbl = if mic.is_default {
                            format!(
                                "{} ({})",
                                shape_for_egui(&mic.name),
                                tr(lang, "Default", "افتراضي")
                            )
                        } else {
                            shape_for_egui(&mic.name)
                        };
                        if ui.selectable_label(sel, lbl).clicked() {
                            app.state.settings.selected_mic_id = Some(mic.id.clone());
                            app.state.settings.selected_mic_name = Some(mic.name.clone());
                            mic_changed = true;
                        }
                    }
                });
            if mic_changed {
                app.refresh_apo_status();
                app.state.save();
            }

            ui.add_space(14.0);

            // 2. HEADPHONES / MONITOR SELECTOR
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui_icon(ui, Icon::Headphones, 13.0, theme.text_secondary);
                ui.label(
                    RichText::new(tr(lang, "Headphones", "السماعة"))
                        .size(12.0)
                        .strong()
                        .color(theme.text_primary),
                );
            });
            ui.add_space(5.0);

            let renders = app.render_devices.clone();
            let def_mon_lbl = tr(lang, "System default output", "السماعة الافتراضية للنظام");
            let cur_mon_label = app
                .state
                .settings
                .selected_monitor_name
                .as_deref()
                .map(shape_for_egui)
                .unwrap_or_else(|| def_mon_lbl.clone());

            let mut mon_changed: Option<Option<String>> = None;
            egui::ComboBox::from_id_salt("quick_setup_mon_combo")
                .selected_text(cur_mon_label)
                .width(inner_w)
                .show_ui(ui, |ui| {
                    let is_def = app.state.settings.selected_monitor_name.is_none();
                    if ui.selectable_label(is_def, &def_mon_lbl).clicked() {
                        mon_changed = Some(None);
                    }
                    for dev in &renders {
                        let sel = app.state.settings.selected_monitor_name.as_deref()
                            == Some(dev.name.as_str());
                        let lbl = if dev.is_default {
                            format!(
                                "{} ({})",
                                shape_for_egui(&dev.name),
                                tr(lang, "Default", "افتراضي")
                            )
                        } else {
                            shape_for_egui(&dev.name)
                        };
                        if ui.selectable_label(sel, lbl).clicked() {
                            mon_changed = Some(Some(dev.name.clone()));
                        }
                    }
                });
            if let Some(new_mon) = mon_changed {
                app.state.settings.selected_monitor_name = new_mon.clone();
                let _ = app.engine.start_monitor_stream(new_mon.as_deref());
                app.state.save();
            }

            ui.add_space(16.0);

            // 3. LIVE APO STATUS STRIP FOR CHOSEN MIC
            let (dot_col, status_line) = if apo_already_attached {
                (
                    theme.success,
                    tr(
                        lang,
                        "APO already installed on this microphone",
                        "محرك APO مثبّت وجاهز بالفعل على هذا المايكروفون",
                    ),
                )
            } else {
                (
                    theme.primary,
                    tr(
                        lang,
                        "One click installs the 0 ms Rust APO — no virtual cable needed",
                        "نقرة واحدة لتثبيت وتفعيل محرك APO بدون أي كابل افتراضي",
                    ),
                )
            };

            egui::Frame::none()
                .fill(theme.card)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(DESKTOP_RADIUS))
                .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 24.0).max(200.0));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 4.0, dot_col);
                        ui.add(
                            egui::Label::new(
                                RichText::new(status_line)
                                    .size(11.5)
                                    .color(theme.text_secondary),
                            )
                            .wrap(),
                        );
                    });
                });

            ui.add_space(20.0);

            // 4. FOOTER ACTIONS (Skip left | Apply & Activate Mic right)
            ui.horizontal(|ui| {
                let skip_lbl = tr(lang, "Skip for now", "تخطي الآن");
                if secondary_btn(ui, &skip_lbl, 106.0, &theme).clicked() {
                    app.state.settings.quick_setup_done = true;
                    app.state.settings.setup_completed = true;
                    app.state.save();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if apo_already_attached {
                        let ok_lbl = tr(lang, "Apply & start", "تطبيق والبدء");
                        if primary_btn(ui, &ok_lbl, 148.0, &theme).clicked() {
                            let mon = app.state.settings.selected_monitor_name.clone();
                            let _ = app.engine.start_monitor_stream(mon.as_deref());
                            app.engine
                                .wake_apo_probe(app.state.settings.selected_mic_name.clone());
                            app.state.settings.quick_setup_done = true;
                            app.state.settings.setup_completed = true;
                            app.state.save();
                            let msg = app.t("Audio setup applied", "تم تطبيق إعدادات الصوت");
                            app.toast(msg);
                        }
                    } else {
                        let act_lbl = tr(lang, "Apply & activate mic", "تطبيق وتفعيل المايك");
                        if primary_btn(ui, &act_lbl, 178.0, &theme).clicked() {
                            let mon = app.state.settings.selected_monitor_name.clone();
                            let _ = app.engine.start_monitor_stream(mon.as_deref());
                            app.activate_selected_mic_one_click();
                        }
                    }
                });
            });
        });
}

fn show_edit_clip_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let Some(mut modal) = app.edit_clip.clone() else {
        return;
    };
    let theme = app.theme();
    let lang = app.lang();
    let mut keep_open = true;
    let mut save = false;
    let win_w = (ctx.screen_rect().width() - 48.0).clamp(360.0, 460.0);

    let (m_alpha, m_y) = entrance_transition(ctx, app.modal_opened_at, 0.21, 12.0);

    egui::Window::new("Edit Sound")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, m_y))
        .fixed_size(Vec2::new(win_w, 415.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(with_alpha_mul(theme.surface, m_alpha))
                .stroke(Stroke::new(1.2_f32, with_alpha_mul(theme.border_active, m_alpha)))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(20.0)),
        )
        .show(ctx, |ui| {
            ui.multiply_opacity(m_alpha);
            let inner_w = win_w - 40.0;
            ui.set_max_width(inner_w);

            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                paint_icon(ui.painter(), ir.center(), 14.0, Icon::Edit, theme.primary);
                ui.label(
                    RichText::new(tr(lang, "Rename / Edit Sound", "إعادة تسمية وتعديل المقطع"))
                        .size(16.5)
                        .strong()
                        .color(theme.text_primary),
                );
            });
            ui.add_space(12.0);

            ui.label(
                RichText::new(tr(lang, "Sound Name", "اسم المقطع"))
                    .size(11.5)
                    .color(theme.text_secondary),
            );
            ui.add_space(2.0);
            let name_resp = rtl_text_edit(ui, &mut modal.name, inner_w, "", 13.0, true, &theme);
            if name_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                save = true;
                keep_open = false;
            }
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                let desc_w = (inner_w - 122.0).max(160.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr(lang, "Note / Description", "ملاحظة (اختياري)"))
                            .size(11.5)
                            .color(theme.text_secondary),
                    );
                    ui.add_space(2.0);
                    rtl_text_edit(ui, &mut modal.description, desc_w, "", 12.5, true, &theme);
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr(lang, "Short Tag", "رمز مختصر"))
                            .size(11.5)
                            .color(theme.text_secondary),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut modal.emoji)
                            .desired_width(104.0)
                            .hint_text("A1 / FX"),
                    );
                });
            });

            ui.add_space(12.0);
            ui.label(
                RichText::new(tr(lang, "Badge Color", "لون الشارة"))
                    .size(11.5)
                    .color(theme.text_secondary),
            );
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                // First swatch: Auto Theme Color (follows active theme seamlessly!)
                let (tr_r, tr_resp) = ui.allocate_exact_size(Vec2::new(68.0, 25.0), Sense::click());
                let tr_stroke = if !modal.use_custom_color {
                    Stroke::new(2.0_f32, theme.text_primary)
                } else {
                    Stroke::new(1.0_f32, theme.border)
                };
                ui.painter()
                    .rect(tr_r, Rounding::same(5.0), theme.primary, tr_stroke);
                ui.painter().text(
                    tr_r.center(),
                    egui::Align2::CENTER_CENTER,
                    tr(lang, "Theme", "الثيم"),
                    egui::FontId::proportional(11.0),
                    theme.on_primary,
                );
                if tr_resp.clicked() {
                    modal.use_custom_color = false;
                }

                for &rgb in &CLIP_COLOR_PRESETS {
                    let c = Color32::from_rgb(
                        ((rgb >> 16) & 0xFF) as u8,
                        ((rgb >> 8) & 0xFF) as u8,
                        (rgb & 0xFF) as u8,
                    );
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(25.0), Sense::click());
                    let stroke = if modal.use_custom_color && modal.color_rgb == rgb {
                        Stroke::new(2.0_f32, theme.text_primary)
                    } else {
                        Stroke::new(1.0_f32, theme.border)
                    };
                    ui.painter().rect(r, Rounding::same(5.0), c, stroke);
                    if resp.clicked() {
                        modal.color_rgb = rgb;
                        modal.use_custom_color = true;
                    }
                }
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}: {:+.1} dB",
                        tr(lang, "Gain", "مستوى الصوت"),
                        modal.volume_db
                    ))
                    .monospace()
                    .size(11.5)
                    .color(theme.text_secondary),
                );
                ui.add_space(8.0);
                ui.spacing_mut().slider_width = (inner_w - 170.0).max(110.0);
                ui.add(egui::Slider::new(&mut modal.volume_db, -18.0..=12.0).show_value(false));
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                toggle_switch(ui, &mut modal.is_normalized, &theme);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Normalize this clip loudness",
                        "توحيد مستوى صوت هذا المقطع",
                    ))
                    .size(12.0)
                    .color(theme.text_primary),
                );
            });

            ui.add_space(18.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let lbl_save = tr(lang, "Save Changes", "حفظ التغييرات");
                let lbl_cancel = tr(lang, "Cancel", "إلغاء");
                if primary_btn(ui, &lbl_save, 114.0, &theme).clicked() {
                    save = true;
                    keep_open = false;
                }
                ui.add_space(8.0);
                if secondary_btn(ui, &lbl_cancel, 80.0, &theme).clicked() {
                    keep_open = false;
                }
            });
        });

    if save {
        if let Some(c) = app.state.clips.iter_mut().find(|c| c.id == modal.clip_id) {
            if !modal.name.trim().is_empty() {
                c.name = modal.name.trim().to_string();
            }
            c.description = modal.description.trim().to_string();
            c.emoji = modal.emoji.trim().to_string();
            c.color_rgb = modal.color_rgb;
            c.use_custom_color = modal.use_custom_color;
            c.volume_db = modal.volume_db;
            c.is_normalized = modal.is_normalized;
        }
        app.resync_hotkeys();
        app.state.save();
        let msg = app.t("Sound updated", "تم تحديث المقطع الصوتي");
        app.toast(msg);
    }

    app.edit_clip = if keep_open { Some(modal) } else { None };
}

fn show_new_playlist_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    if !app.show_new_playlist_dialog {
        return;
    }
    let theme = app.theme();
    let lang = app.lang();
    let mut keep_open = true;
    let mut create = false;

    let (m_alpha, m_y) = entrance_transition(ctx, app.modal_opened_at, 0.21, 12.0);

    egui::Window::new("Create Playlist")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, m_y))
        .fixed_size(Vec2::new(380.0, 162.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(with_alpha_mul(theme.surface, m_alpha))
                .stroke(Stroke::new(1.2_f32, with_alpha_mul(theme.border_active, m_alpha)))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(20.0)),
        )
        .show(ctx, |ui| {
            ui.multiply_opacity(m_alpha);
            ui.label(
                RichText::new(tr(lang, "Create Playlist", "إنشاء قائمة تشغيل"))
                    .size(16.5)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(10.0);
            let hint = tr(lang, "Playlist Name...", "اسم قائمة التشغيل...");
            let w = ui.available_width();
            let resp = rtl_text_edit(ui, &mut app.new_playlist_name, w, &hint, 13.0, true, &theme);
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                create = true;
                keep_open = false;
            }
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let lbl_ok = tr(lang, "Create", "إنشاء");
                let lbl_cancel = tr(lang, "Cancel", "إلغاء");
                if primary_btn(ui, &lbl_ok, 92.0, &theme).clicked() {
                    create = true;
                    keep_open = false;
                }
                ui.add_space(8.0);
                if secondary_btn(ui, &lbl_cancel, 80.0, &theme).clicked() {
                    keep_open = false;
                }
            });
        });

    if create && !app.new_playlist_name.trim().is_empty() {
        let is_first = app.state.boards.is_empty();
        app.state
            .boards
            .push(Soundboard::new(app.new_playlist_name.trim().to_string(), is_first));
        app.state.save();
        let msg = app.t("Playlist created", "تم إنشاء قائمة التشغيل");
        app.toast(msg);
    }
    if !keep_open {
        app.show_new_playlist_dialog = false;
    }
}

fn show_hotkey_capture_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let Some(target) = app.hotkey_capture.clone() else {
        return;
    };
    let theme = app.theme();
    let lang = app.lang();
    let mut captured: Option<HotkeyCombo> = None;
    let mut cancelled = false;

    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            cancelled = true;
            return;
        }
        // Poll dedicated hardware media keys (Corsair / Logitech / Razer Play/Pause, Next, Prev, Stop)
        // directly via Win32 because winit drops them before creating egui::Event::Key.
        if let Some((vk, name)) = detect_pressed_media_vk() {
            let label = HotkeyCombo::format_label(
                i.modifiers.ctrl,
                i.modifiers.alt,
                i.modifiers.shift,
                false,
                name,
            );
            captured = Some(HotkeyCombo {
                ctrl: i.modifiers.ctrl,
                alt: i.modifiers.alt,
                shift: i.modifiers.shift,
                win: false,
                vk_code: vk,
                label,
            });
            return;
        }
        for ev in &i.events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = ev
            {
                let key_vk = detect_pressed_numpad_vk().or_else(|| egui_key_to_vk(*key));
                if let Some((vk, name)) = key_vk {
                    let label = HotkeyCombo::format_label(
                        modifiers.ctrl,
                        modifiers.alt,
                        modifiers.shift,
                        false,
                        name,
                    );
                    captured = Some(HotkeyCombo {
                        ctrl: modifiers.ctrl,
                        alt: modifiers.alt,
                        shift: modifiers.shift,
                        win: false,
                        vk_code: vk,
                        label,
                    });
                    break;
                }
            }
        }
    });

    // Keep polling smoothly while capture dialog is open so hardware media keys register instantly
    ctx.request_repaint_after(std::time::Duration::from_millis(25));

    let (m_alpha, m_y) = entrance_transition(ctx, app.modal_opened_at, 0.20, 12.0);

    egui::Window::new("Assign Global Hotkey")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, m_y))
        .fixed_size(Vec2::new(390.0, 190.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(with_alpha_mul(theme.surface, m_alpha))
                .stroke(Stroke::new(1.5_f32, with_alpha_mul(theme.primary, m_alpha)))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(22.0)),
        )
        .show(ctx, |ui| {
            ui.multiply_opacity(m_alpha);
            ui.vertical_centered(|ui| {
                let (kr, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                paint_icon(ui.painter(), kr.center(), 24.0, Icon::Keyboard, theme.primary);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Press any key combination...",
                        "اضغط أي زر أو اختصار من لوحة المفاتيح...",
                    ))
                    .size(15.5)
                    .strong()
                    .color(theme.text_primary),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Examples: Ctrl + F1, Alt + 1, or F9  ·  Press ESC to cancel",
                        "أمثلة: Ctrl + F1 أو Alt + 1 أو F9  ·  اضغط ESC للإلغاء",
                    ))
                    .size(11.5)
                    .color(theme.text_secondary),
                );
                ui.add_space(16.0);
                let lbl_cancel = tr(lang, "Cancel", "إلغاء");
                if secondary_btn(ui, &lbl_cancel, 92.0, &theme).clicked() {
                    cancelled = true;
                }
            });
        });

    if let Some(combo) = captured {
        let lbl = combo.label.clone();
        match target {
            HotkeyTarget::Clip(id) => app.set_clip_hotkey(&id, Some(combo)),
            HotkeyTarget::Media(kind) => app.set_media_hotkey(kind, Some(combo)),
        }
        app.hotkey_capture = None;
        let msg = if lang.is_ar() {
            shape_for_egui(&format!("تم تعيين الاختصار: {lbl}"))
        } else {
            format!("Hotkey bound: {lbl}")
        };
        app.toast(msg);
    } else if cancelled {
        app.hotkey_capture = None;
    }
}

fn show_volume_mixer_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    if !app.show_mixer_dialog {
        return;
    }
    let theme = app.theme();
    let lang = app.lang();
    let mut open = true;

    egui::Window::new("Audio Mirror Mixer")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(440.0, 320.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.2_f32, theme.border_active))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(20.0)),
        )
        .show(ctx, |ui| {
            let inner_w = 400.0_f32;
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Audio Mirror Mixer",
                        "مازج السماعات الإضافية",
                    ))
                    .size(16.5)
                    .strong()
                    .color(theme.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let lbl_close = tr(lang, "Close", "إغلاق");
                    if secondary_btn(ui, &lbl_close, 76.0, &theme).clicked() {
                        open = false;
                    }
                });
            });
            ui.add_space(12.0);
            let names = app.state.settings.extra_mirror_names.clone();
            egui::ScrollArea::vertical()
                .id_salt("mixer_modal_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().slider_width = (inner_w - 72.0).max(180.0);
                    for name in names {
                        let peak = app.engine.take_mirror_peak(&name);
                        ui.label(
                            RichText::new(shape_for_egui(&name))
                                .size(12.5)
                                .strong()
                                .color(theme.text_primary),
                        );
                        ui.add_space(4.0);
                        let mut vol = *app
                            .state
                            .settings
                            .extra_mirror_volumes
                            .entry(name.clone())
                            .or_insert(0.8);
                        ui.horizontal(|ui| {
                            if ui
                                .add(egui::Slider::new(&mut vol, 0.0..=1.5).show_value(false))
                                .changed()
                            {
                                app.state
                                    .settings
                                    .extra_mirror_volumes
                                    .insert(name.clone(), vol);
                                app.engine.set_mirror_gain(&name, vol);
                                app.state.save();
                            }
                            ui.label(
                                RichText::new(format!("{}%", (vol * 100.0).round() as i32))
                                    .monospace()
                                    .size(11.0)
                                    .color(theme.text_secondary),
                            );
                        });
                        ui.add_space(3.0);
                        draw_volume_meter(ui, peak, inner_w - 14.0, 5.0, &theme, None);
                        ui.add_space(12.0);
                    }
                });
        });

    if !open {
        app.show_mixer_dialog = false;
    }
}

#[allow(dead_code)]
const _UNUSED_RADIUS: f32 = DESKTOP_RADIUS;
