use std::time::Instant;

use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use crate::anim::entrance_transition;
use crate::app::{HotkeyTarget, MediaHotkeyKind, SongSpreadApp};
use crate::arabic::shape_for_egui;
use crate::i18n::tr;
use crate::models::HotkeyCombo;
use crate::ui::widgets::{
    card_frame, secondary_btn, sliding_tab_bar, toggle_switch, DESKTOP_BTN_H, DESKTOP_RADIUS,
};

/// Desktop Global Hotkeys screen with uniform 30px controls, crisp active tabs, and En/Ar i18n.
pub fn show_hotkeys(app: &mut SongSpreadApp, ui: &mut Ui) {
    let theme = app.theme();
    let lang = app.lang();

    let raw_w = ui.available_width().max(360.0);
    let max_content_w = 980.0_f32;
    let h_pad = (((raw_w - max_content_w) * 0.5).max(24.0)).floor();

    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(h_pad, 16.0))
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(320.0);
            let content_w = avail_w.min(max_content_w);
            ui.set_max_width(content_w);

            ui.label(
                RichText::new(tr(lang, "Global Hotkeys", "الاختصارات العامة"))
                    .size(20.0)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(tr(
                        lang,
                        "Trigger sounds and media controls from any app or fullscreen game",
                        "شغّل الأصوات وتحكم بالتشغيل من داخل أي لعبة أو تطبيق",
                    ))
                    .size(11.5)
                    .color(theme.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(14.0);

            let clip_hk_count = app
                .state
                .clips
                .iter()
                .filter(|c| c.hotkey.is_some())
                .count();

            let tab0 = tr(lang, "Media controls", "التحكم بالتشغيل");
            let tab1 = if lang.is_ar() {
                shape_for_egui(&format!("اختصارات المقاطع ({clip_hk_count})"))
            } else {
                format!("Sound clips ({clip_hk_count})")
            };

            let tabs = [tab0, tab1];
            if let Some(new_tab) = sliding_tab_bar(
                ui,
                "hotkeys_tabs",
                &tabs,
                app.hotkeys_tab,
                content_w,
                34.0,
                &theme,
            ) {
                if new_tab != app.hotkeys_tab {
                    app.hotkeys_tab = new_tab;
                    app.hotkeys_tab_changed_at = Instant::now();
                }
            }

            ui.add_space(12.0);

            let (hk_alpha, hk_y) =
                entrance_transition(ui.ctx(), app.hotkeys_tab_changed_at, 0.19, 8.0);
            ui.scope(|ui| {
                ui.multiply_opacity(hk_alpha);
                if hk_y > 0.1 {
                    ui.add_space(hk_y);
                }
                if app.hotkeys_tab == 0 {
                    show_media_controls_tab(app, ui, content_w);
                } else {
                    show_clips_hotkeys_tab(app, ui, content_w);
                }
            });
        });
}

fn show_media_controls_tab(app: &mut SongSpreadApp, ui: &mut Ui, content_w: f32) {
    let theme = app.theme();
    let lang = app.lang();
    let gh = app.state.global_hotkeys.clone();

    let rows: [(crate::ui::icons::Icon, String, MediaHotkeyKind, Option<HotkeyCombo>); 8] = [
        (crate::ui::icons::Icon::Play, tr(lang, "Play / Pause", "تشغيل / إيقاف مؤقت"), MediaHotkeyKind::PlayPause, gh.play_pause),
        (crate::ui::icons::Icon::Stop, tr(lang, "Stop All Sounds", "إيقاف جميع الأصوات"), MediaHotkeyKind::StopAll, gh.stop_all),
        (crate::ui::icons::Icon::Next, tr(lang, "Play Next Sound", "تشغيل المقطع التالي"), MediaHotkeyKind::NextClip, gh.next_clip),
        (crate::ui::icons::Icon::Prev, tr(lang, "Play Previous Sound", "تشغيل المقطع السابق"), MediaHotkeyKind::PreviousClip, gh.previous_clip),
        (crate::ui::icons::Icon::Headphones, tr(lang, "Headset Volume Up (+10%)", "رفع صوت السماعة (+10%)"), MediaHotkeyKind::MonitorVolumeUp, gh.monitor_volume_up),
        (crate::ui::icons::Icon::Headphones, tr(lang, "Headset Volume Down (-10%)", "خفض صوت السماعة (-10%)"), MediaHotkeyKind::MonitorVolumeDown, gh.monitor_volume_down),
        (crate::ui::icons::Icon::Mic, tr(lang, "Mic Stream Volume Up (+10%)", "رفع صوت البث (+10%)"), MediaHotkeyKind::StreamVolumeUp, gh.stream_volume_up),
        (crate::ui::icons::Icon::Mic, tr(lang, "Mic Stream Volume Down (-10%)", "خفض صوت البث (-10%)"), MediaHotkeyKind::StreamVolumeDown, gh.stream_volume_down),
    ];

    let mut clear_kind: Option<MediaHotkeyKind> = None;
    let lbl_change = tr(lang, "Change", "تغيير");
    let lbl_assign = tr(lang, "Assign", "تعيين");
    let lbl_not_set = tr(lang, "Not set", "غير معيّن");

    egui::ScrollArea::vertical()
        .id_salt("media_hotkeys_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Dedicated Hardware Media Keys toggle card (Corsair, Logitech, Razer, etc.)
            card_frame(&theme)
                .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                .show(ui, |ui| {
                    let row_w = (content_w - 36.0).max(260.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(row_w, 38.0), Sense::hover());
                    let left_r =
                        Rect::from_min_size(r.min, Vec2::new((row_w - 56.0).max(160.0), 38.0));
                    let right_r =
                        Rect::from_min_size(Pos2::new(r.right() - 46.0, r.top()), Vec2::new(46.0, 38.0));
                    let tp = ui.painter().with_clip_rect(left_r);
                    tp.text(
                        Pos2::new(left_r.left(), left_r.center().y - 8.0),
                        egui::Align2::LEFT_CENTER,
                        tr(
                            lang,
                            "Keyboard hardware media keys (Play/Pause, Next, Prev, Stop)",
                            "أزرار الوسائط على الكيبورد (تشغيل/إيقاف مؤقت، التالي، السابق، إيقاف)",
                        ),
                        egui::FontId::proportional(12.5),
                        theme.text_primary,
                    );
                    tp.text(
                        Pos2::new(left_r.left(), left_r.center().y + 8.5),
                        egui::Align2::LEFT_CENTER,
                        tr(
                            lang,
                            "Works automatically with dedicated media buttons on Corsair and all Windows keyboards",
                            "تعمل تلقائياً مع أزرار الوسائط المخصصة في كيبوردات كورسير وجميع كيبوردات ويندوز",
                        ),
                        egui::FontId::proportional(11.0),
                        theme.text_hint,
                    );
                    let mut r_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(right_r)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    let mut hw = app.state.settings.hardware_media_keys;
                    if toggle_switch(&mut r_ui, &mut hw, &theme).changed() {
                        app.state.settings.hardware_media_keys = hw;
                        app.resync_hotkeys();
                        app.state.save();
                    }
                });

            ui.add_space(10.0);

            card_frame(&theme)
                .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                .show(ui, |ui| {
                    let row_w = (content_w - 32.0).max(260.0);
                    for (idx, (icon, label, kind, combo)) in rows.into_iter().enumerate() {
                        let (row_rect, row_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 42.0), Sense::hover());

                        if row_resp.hovered() {
                            ui.painter().rect_filled(
                                row_rect,
                                Rounding::same(DESKTOP_RADIUS),
                                theme.card_hover,
                            );
                        }

                        let ctrl_w = 240.0_f32;
                        let left_rect = Rect::from_min_size(
                            Pos2::new(row_rect.left() + 8.0, row_rect.top()),
                            Vec2::new((row_w - ctrl_w - 14.0).max(100.0), row_rect.height()),
                        );
                        let right_rect = Rect::from_min_size(
                            Pos2::new(row_rect.right() - ctrl_w - 4.0, row_rect.top()),
                            Vec2::new(ctrl_w, row_rect.height()),
                        );

                        let lp = ui.painter().with_clip_rect(left_rect);
                        crate::ui::icons::paint_icon(
                            &lp,
                            Pos2::new(left_rect.left() + 8.0, left_rect.center().y),
                            13.5,
                            icon,
                            theme.primary,
                        );
                        lp.text(
                            Pos2::new(left_rect.left() + 26.0, left_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &label,
                            egui::FontId::proportional(12.5),
                            theme.text_primary,
                        );

                        let mut r_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(right_rect)
                                .layout(Layout::right_to_left(Align::Center)),
                        );
                        r_ui.spacing_mut().item_spacing.x = 6.0;

                        if combo.is_some() {
                            let (tr_r, tr_resp) =
                                r_ui.allocate_exact_size(Vec2::new(30.0, DESKTOP_BTN_H), Sense::click());
                            r_ui.painter().rect(
                                tr_r,
                                Rounding::same(DESKTOP_RADIUS),
                                if tr_resp.hovered() { theme.card_hover } else { theme.surface_variant },
                                Stroke::new(1.0_f32, theme.border),
                            );
                            crate::ui::icons::paint_icon(
                                r_ui.painter(),
                                tr_r.center(),
                                13.0,
                                crate::ui::icons::Icon::Trash,
                                theme.error,
                            );
                            if tr_resp.clicked() {
                                clear_kind = Some(kind);
                            }
                        } else {
                            r_ui.add_space(30.0);
                        }

                        let btn_lbl = if combo.is_some() {
                            &lbl_change
                        } else {
                            &lbl_assign
                        };
                        if secondary_btn(&mut r_ui, btn_lbl, 68.0, &theme).clicked() {
                            app.hotkey_capture = Some(HotkeyTarget::Media(kind));
                        }

                        if let Some(c) = &combo {
                            egui::Frame::none()
                                .fill(theme.primary_subtle)
                                .stroke(Stroke::new(1.0_f32, theme.border_active))
                                .rounding(Rounding::same(5.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                                .show(&mut r_ui, |ui| {
                                    ui.label(
                                        RichText::new(&c.label)
                                            .monospace()
                                            .strong()
                                            .size(11.0)
                                            .color(theme.primary_light),
                                    );
                                });
                        } else {
                            r_ui.label(
                                RichText::new(&lbl_not_set)
                                    .size(11.0)
                                    .italics()
                                    .color(theme.text_hint),
                            );
                        }

                        if idx < 7 {
                            let (d, _) =
                                ui.allocate_exact_size(Vec2::new(row_w, 1.0), Sense::hover());
                            ui.painter().rect_filled(d, Rounding::ZERO, theme.border);
                        }
                    }
                });
        });

    if let Some(kind) = clear_kind {
        app.set_media_hotkey(kind, None);
    }
}

fn show_clips_hotkeys_tab(app: &mut SongSpreadApp, ui: &mut Ui, content_w: f32) {
    let theme = app.theme();
    let lang = app.lang();
    let hotkey_clips: Vec<_> = app
        .state
        .clips
        .iter()
        .filter(|c| c.hotkey.is_some())
        .cloned()
        .collect();

    if hotkey_clips.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                let (kr, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                crate::ui::icons::paint_icon(
                    ui.painter(),
                    kr.center(),
                    32.0,
                    crate::ui::icons::Icon::Keyboard,
                    theme.text_hint,
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(tr(
                        lang,
                        "No clip hotkeys assigned",
                        "لا توجد اختصارات معيّنة للمقاطع",
                    ))
                    .size(17.0)
                    .strong()
                    .color(theme.text_secondary),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Click the Hotkey icon on any sound in the Soundboard to bind a key.",
                        "اضغط على أيقونة الاختصار بجانب أي مقطع في لوحة الأصوات لتعيين زر.",
                    ))
                    .size(12.5)
                    .color(theme.text_hint),
                );
            });
        });
        return;
    }

    let mut clear_id: Option<String> = None;
    let lbl_change = tr(lang, "Change", "تغيير");

    egui::ScrollArea::vertical()
        .id_salt("clip_hotkeys_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            card_frame(&theme)
                .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                .show(ui, |ui| {
                    let row_w = (content_w - 32.0).max(260.0);
                    let total = hotkey_clips.len();
                    for (idx, clip) in hotkey_clips.iter().enumerate() {
                        let (row_rect, row_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 44.0), Sense::hover());
                        if row_resp.hovered() {
                            ui.painter().rect_filled(
                                row_rect,
                                Rounding::same(DESKTOP_RADIUS),
                                theme.card_hover,
                            );
                        }

                        let ctrl_w = 240.0_f32;
                        let left_rect = Rect::from_min_size(
                            Pos2::new(row_rect.left() + 8.0, row_rect.top()),
                            Vec2::new((row_w - ctrl_w - 14.0).max(100.0), row_rect.height()),
                        );
                        let right_rect = Rect::from_min_size(
                            Pos2::new(row_rect.right() - ctrl_w - 4.0, row_rect.top()),
                            Vec2::new(ctrl_w, row_rect.height()),
                        );

                        let (col, fg) = if clip.use_custom_color {
                            (
                                Color32::from_rgb(
                                    ((clip.color_rgb >> 16) & 0xFF) as u8,
                                    ((clip.color_rgb >> 8) & 0xFF) as u8,
                                    (clip.color_rgb & 0xFF) as u8,
                                ),
                                Color32::WHITE,
                            )
                        } else {
                            (theme.primary, theme.on_primary)
                        };
                        let icon_r = Rect::from_min_size(
                            Pos2::new(left_rect.left(), left_rect.center().y - 14.0),
                            Vec2::splat(28.0),
                        );
                        ui.painter()
                            .rect_filled(icon_r, Rounding::same(6.0), col);
                        if !clip.emoji.is_empty()
                            && clip.emoji.chars().all(|c| (c as u32) < 0x2000 && !c.is_control())
                        {
                            ui.painter().text(
                                icon_r.center(),
                                egui::Align2::CENTER_CENTER,
                                &clip.emoji,
                                egui::FontId::proportional(13.5),
                                fg,
                            );
                        } else {
                            crate::ui::icons::paint_icon(
                                ui.painter(),
                                icon_r.center(),
                                13.0,
                                crate::ui::icons::Icon::Sounds,
                                fg,
                            );
                        }

                        let text_clip = Rect::from_min_max(
                            Pos2::new(icon_r.right() + 10.0, left_rect.top()),
                            left_rect.max,
                        );
                        ui.painter().with_clip_rect(text_clip).text(
                            Pos2::new(icon_r.right() + 10.0, left_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            shape_for_egui(&clip.name),
                            egui::FontId::proportional(13.0),
                            theme.text_primary,
                        );

                        let mut r_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(right_rect)
                                .layout(Layout::right_to_left(Align::Center)),
                        );
                        r_ui.spacing_mut().item_spacing.x = 6.0;

                        let (tr_r, tr_resp) =
                            r_ui.allocate_exact_size(Vec2::new(30.0, DESKTOP_BTN_H), Sense::click());
                        r_ui.painter().rect(
                            tr_r,
                            Rounding::same(DESKTOP_RADIUS),
                            if tr_resp.hovered() { theme.card_hover } else { theme.surface_variant },
                            Stroke::new(1.0_f32, theme.border),
                        );
                        crate::ui::icons::paint_icon(
                            r_ui.painter(),
                            tr_r.center(),
                            13.0,
                            crate::ui::icons::Icon::Trash,
                            theme.error,
                        );
                        if tr_resp.clicked() {
                            clear_id = Some(clip.id.clone());
                        }
                        if secondary_btn(&mut r_ui, &lbl_change, 68.0, &theme).clicked() {
                            app.hotkey_capture = Some(HotkeyTarget::Clip(clip.id.clone()));
                        }
                        if let Some(hk) = &clip.hotkey {
                            egui::Frame::none()
                                .fill(theme.primary_subtle)
                                .stroke(Stroke::new(1.0_f32, theme.border_active))
                                .rounding(Rounding::same(5.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                                .show(&mut r_ui, |ui| {
                                    ui.label(
                                        RichText::new(&hk.label)
                                            .monospace()
                                            .strong()
                                            .size(11.0)
                                            .color(theme.primary_light),
                                    );
                                });
                        }

                        if idx + 1 < total {
                            let (d, _) =
                                ui.allocate_exact_size(Vec2::new(row_w, 1.0), Sense::hover());
                            ui.painter().rect_filled(d, Rounding::ZERO, theme.border);
                        }
                    }
                });
        });

    if let Some(id) = clear_id {
        app.set_clip_hotkey(&id, None);
    }
}
