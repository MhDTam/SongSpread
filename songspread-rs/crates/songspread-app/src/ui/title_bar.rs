use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2, ViewportCommand};

use crate::anim::{anim_bool, lerp_color};
use crate::app::{NavTab, SongSpreadApp};
use crate::models::InjectionModeSetting;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::widgets::draw_logo_icon;

/// Clean, uncluttered Windows desktop title bar (single brand mark left,
/// draggable center, 1-Click APO Activate / Status pill + native window controls right).
pub fn show_title_bar(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let theme = app.theme();

    egui::TopBottomPanel::top("custom_title_bar")
        .exact_height(42.0)
        .frame(
            egui::Frame::none()
                .fill(theme.sidebar_bg)
                .inner_margin(egui::Margin::ZERO),
        )
        .show(ctx, |ui| {
            let full = ui.max_rect();

            ui.painter().line_segment(
                [Pos2::new(full.left(), full.bottom()), Pos2::new(full.right(), full.bottom())],
                Stroke::new(1.0_f32, theme.border),
            );

            // Drag window from empty title bar space
            let drag_resp = ui.interact(full, ui.id().with("title_drag"), Sense::click_and_drag());
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked() {
                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
            }

            // Live APO Status or 1-Click Activate Pill
            let needs_activate = app.state.settings.injection_mode == InjectionModeSetting::NativeApo
                && app.apo_status.attached_stage.is_none()
                && !app.apo_status.apo_live;

            let (dot_col, pill_text, pill_bg, pill_fg) = if app.apo_status.apo_live
                && app.state.settings.injection_mode == InjectionModeSetting::NativeApo
            {
                let txt = if app.lang().is_ar() {
                    crate::arabic::shape_for_egui(&format!(
                        "APO نشط · {}Hz",
                        app.apo_status.apo_sample_rate
                    ))
                } else {
                    format!("APO live · {}Hz", app.apo_status.apo_sample_rate)
                };
                (
                    theme.success,
                    txt,
                    Color32::from_rgba_unmultiplied(
                        theme.success.r(),
                        theme.success.g(),
                        theme.success.b(),
                        24,
                    ),
                    theme.text_primary,
                )
            } else if app.apo_status.attached_stage.is_some()
                && app.state.settings.injection_mode == InjectionModeSetting::NativeApo
            {
                (
                    theme.primary,
                    app.t("APO ready", "APO جاهز"),
                    theme.primary_subtle,
                    theme.text_primary,
                )
            } else if app.engine.is_vc_routing_active() {
                (
                    theme.success,
                    app.t("VB-Cable live", "VB-Cable نشط"),
                    Color32::from_rgba_unmultiplied(
                        theme.success.r(),
                        theme.success.g(),
                        theme.success.b(),
                        24,
                    ),
                    theme.text_primary,
                )
            } else if needs_activate {
                (
                    theme.on_primary,
                    app.t("Activate mic", "تفعيل المايك"),
                    theme.primary,
                    theme.on_primary,
                )
            } else {
                (
                    theme.text_hint,
                    app.t("Injection off", "الحقن متوقف"),
                    theme.surface_variant,
                    theme.text_secondary,
                )
            };

            let pill_text_w = ui.fonts(|f| {
                f.layout_no_wrap(
                    pill_text.clone(),
                    egui::FontId::proportional(11.5),
                    pill_fg,
                )
                .size()
                .x
            });
            let pill_w = (pill_text_w + 34.0).clamp(96.0, 210.0);
            let win_btns_w = 40.0 * 4.0;
            let right_w = pill_w + 12.0 + win_btns_w;
            let left_w = 220.0_f32;

            let left_rect = Rect::from_min_size(
                Pos2::new(full.left() + 16.0, full.top()),
                Vec2::new(left_w - 16.0, full.height()),
            );
            let right_rect = Rect::from_min_size(
                Pos2::new(full.right() - right_w, full.top()),
                Vec2::new(right_w, full.height()),
            );

            // 1. LEFT: Brand Mark + Name
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            draw_logo_icon(&mut left_ui, 20.0, theme.primary);
            left_ui.add_space(8.0);
            left_ui.label(
                RichText::new("SongSpread")
                    .size(14.5)
                    .strong()
                    .color(theme.text_primary),
            );

            // 2. RIGHT: 1-Click Activate / Status Pill + Native Windows Controls
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            right_ui.spacing_mut().item_spacing.x = 0.0;

            let (p_rect, p_resp) =
                right_ui.allocate_exact_size(Vec2::new(pill_w, 26.0), Sense::click());
            let p_hov = anim_bool(right_ui.ctx(), p_resp.id.with("ph"), p_resp.hovered(), 0.12);
            let p_border = if needs_activate {
                theme.primary_light
            } else {
                lerp_color(theme.border, dot_col, p_hov)
            };
            let bg_draw = if needs_activate {
                lerp_color(theme.primary, theme.primary_light, p_hov)
            } else {
                pill_bg
            };
            right_ui.painter().rect(
                p_rect,
                Rounding::same(6.0),
                bg_draw,
                Stroke::new(1.0_f32, p_border),
            );
            right_ui.painter().circle_filled(
                Pos2::new(p_rect.left() + 12.0, p_rect.center().y),
                3.5,
                dot_col,
            );
            right_ui.painter().text(
                Pos2::new(p_rect.left() + 22.0, p_rect.center().y),
                egui::Align2::LEFT_CENTER,
                &pill_text,
                egui::FontId::proportional(11.5),
                pill_fg,
            );

            let hover_tip = if needs_activate {
                app.t(
                    "One-click install & activate mic APO (0 ms)",
                    "تثبيت وتفعيل المايك بضغطة واحدة (0 ms)",
                )
            } else {
                app.t("Audio & APO settings", "إعدادات الصوت والـ APO")
            };
            if p_resp.on_hover_text(hover_tip).clicked() {
                if needs_activate {
                    app.activate_selected_mic_one_click();
                } else {
                    app.nav = NavTab::Settings;
                    app.settings_tab = 0;
                }
            }

            right_ui.add_space(12.0);

            let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

            let fs_icon = if is_fs {
                Icon::ExitFullscreen
            } else {
                Icon::Fullscreen
            };
            let fs_tip = if is_fs {
                app.t("Exit Fullscreen (F11)", "الخروج من ملء الشاشة (F11)")
            } else {
                app.t("Fullscreen (F11)", "ملء الشاشة (F11)")
            };
            if window_ctrl_btn(&mut right_ui, fs_icon, false, &theme)
                .on_hover_text(fs_tip)
                .clicked()
            {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_fs));
            }
            if window_ctrl_btn(&mut right_ui, Icon::Minimize, false, &theme).clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            let max_icon = if is_max { Icon::Restore } else { Icon::Maximize };
            if window_ctrl_btn(&mut right_ui, max_icon, false, &theme).clicked() {
                if is_fs {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                }
            }
            if window_ctrl_btn(&mut right_ui, Icon::Close, true, &theme).clicked() {
                app.state.save();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        });
}

fn window_ctrl_btn(
    ui: &mut Ui,
    icon: Icon,
    is_close: bool,
    theme: &crate::theme::AppThemeData,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 41.0), Sense::click());
    let hov = anim_bool(ui.ctx(), resp.id.with("wc"), resp.hovered(), 0.11);
    if hov > 0.01 {
        let target_bg = if is_close {
            theme.error
        } else {
            theme.card_hover
        };
        ui.painter().rect_filled(
            rect,
            Rounding::ZERO,
            lerp_color(Color32::TRANSPARENT, target_bg, hov),
        );
    }
    let target_fg = if is_close {
        Color32::WHITE
    } else {
        theme.text_primary
    };
    let col = lerp_color(theme.text_secondary, target_fg, hov);
    paint_icon(ui.painter(), rect.center(), 11.5, icon, col);
    resp
}
