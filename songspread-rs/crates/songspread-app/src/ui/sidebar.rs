use egui::{Color32, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2};

use crate::anim::{anim_bool, anim_f32, lerp_color};
use crate::app::{NavTab, SongSpreadApp};
use crate::theme::AppThemeData;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::widgets::primary_btn;

/// Unslopped studio navigation rail (`220px` on 4px grid, mirrors to Right in Arabic RTL,
/// vector `1.5px` icons in one aligned column, quiet mono counts, smoothly gliding active indicator).
pub fn show_sidebar(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let theme = app.theme();
    let is_ar = app.lang().is_ar();
    let side = if is_ar {
        egui::panel::Side::Right
    } else {
        egui::panel::Side::Left
    };

    let screen_w = ctx.screen_rect().width();
    let sidebar_w = if screen_w >= 1600.0 { 252.0_f32 } else { 220.0_f32 };
    let rail_w = sidebar_w - 24.0;

    egui::SidePanel::new(side, "sidebar_nav")
        .exact_width(sidebar_w)
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(theme.sidebar_bg)
                .inner_margin(egui::Margin::symmetric(0.0, 16.0)),
        )
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            let div_x = if is_ar {
                panel_rect.left()
            } else {
                panel_rect.right()
            };
            ui.painter().line_segment(
                [
                    Pos2::new(div_x, panel_rect.top() - 16.0),
                    Pos2::new(div_x, panel_rect.bottom() + 16.0),
                ],
                Stroke::new(1.0_f32, theme.border),
            );

            let total_clips = app.state.clips.len();
            let total_boards = app.state.boards.len();
            let hotkey_clips = app
                .state
                .clips
                .iter()
                .filter(|c| c.hotkey.is_some())
                .count();

            // Sentence-case section label (zero uppercase tracking slop)
            let sec_lib = app.t("Library", "المكتبة");
            section_label(ui, &sec_lib, sidebar_w, is_ar, &theme);

            let items = [
                (
                    Icon::Sounds,
                    app.t("All sounds", "كل الأصوات"),
                    Some(total_clips),
                    app.nav == NavTab::AllSounds && app.opened_playlist_id.is_none(),
                    0usize,
                ),
                (
                    Icon::Playlist,
                    app.t("Playlists", "قوائم التشغيل"),
                    Some(total_boards),
                    app.nav == NavTab::Playlists || app.opened_playlist_id.is_some(),
                    1usize,
                ),
                (
                    Icon::Keyboard,
                    app.t("Hotkeys", "الاختصارات"),
                    Some(hotkey_clips),
                    app.nav == NavTab::Hotkeys,
                    2usize,
                ),
                (
                    Icon::Settings,
                    app.t("Settings", "الإعدادات"),
                    None,
                    app.nav == NavTab::Settings,
                    3usize,
                ),
            ];

            let active_idx = items.iter().position(|it| it.3).unwrap_or(0);
            let row_h = 36.0_f32;
            let row_gap = 4.0_f32;
            let list_h = items.len() as f32 * row_h + (items.len() - 1) as f32 * row_gap;

            let (block_rect, _) = ui.allocate_exact_size(Vec2::new(sidebar_w, list_h), Sense::hover());
            let p = ui.painter().clone();

            // Single gliding active rail indicator (cubic-bezier(0.22, 1, 0.36, 1))
            let target_y = block_rect.top() + active_idx as f32 * (row_h + row_gap);
            let anim_y = anim_f32(ctx, ui.id().with("sidebar_active_y"), target_y, 0.20);
            let active_rect = Rect::from_min_size(
                Pos2::new(block_rect.left() + 12.0, anim_y),
                Vec2::new(rail_w, row_h),
            );
            p.rect(
                active_rect,
                Rounding::same(8.0),
                theme.sidebar_active,
                Stroke::new(1.0_f32, theme.border),
            );
            let accent = if is_ar {
                Rect::from_min_max(
                    Pos2::new(active_rect.right() - 2.5, active_rect.top() + 8.0),
                    Pos2::new(active_rect.right(), active_rect.bottom() - 8.0),
                )
            } else {
                Rect::from_min_max(
                    Pos2::new(active_rect.left(), active_rect.top() + 8.0),
                    Pos2::new(active_rect.left() + 2.5, active_rect.bottom() - 8.0),
                )
            };
            p.rect_filled(accent, Rounding::same(1.25), theme.primary);

            let mut clicked_idx: Option<usize> = None;
            for (icon, label, badge, selected, idx) in items {
                let y = block_rect.top() + idx as f32 * (row_h + row_gap);
                let rect = Rect::from_min_size(
                    Pos2::new(block_rect.left() + 12.0, y),
                    Vec2::new(rail_w, row_h),
                );
                let resp = ui.interact(rect, ui.id().with("nav_row").with(idx), Sense::click());

                let sel_t = anim_bool(ctx, resp.id.with("sel"), selected, 0.16);
                let hov_t = anim_bool(ctx, resp.id.with("hov"), resp.hovered() && !selected, 0.13);

                if hov_t > 0.01 && !selected {
                    p.rect_filled(
                        rect,
                        Rounding::same(8.0),
                        lerp_color(Color32::TRANSPARENT, theme.card_hover, hov_t),
                    );
                }

                let idle_fg = lerp_color(theme.text_secondary, theme.text_primary, hov_t);
                let fg = lerp_color(idle_fg, theme.text_primary, sel_t);
                let icon_col = lerp_color(idle_fg, theme.primary_light, sel_t);

                if is_ar {
                    // RTL alignment: icon right, label right-aligned, quiet mono count left
                    paint_icon(
                        &p,
                        Pos2::new(rect.right() - 20.0, rect.center().y),
                        15.0,
                        icon,
                        icon_col,
                    );
                    let text_clip = Rect::from_min_max(
                        Pos2::new(rect.left() + 34.0, rect.top()),
                        Pos2::new(rect.right() - 36.0, rect.bottom()),
                    );
                    p.with_clip_rect(text_clip).text(
                        Pos2::new(rect.right() - 36.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        label,
                        egui::FontId::proportional(13.5),
                        fg,
                    );
                    if let Some(count) = badge {
                        if count > 0 {
                            p.text(
                                Pos2::new(rect.left() + 14.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                count.to_string(),
                                egui::FontId::monospace(11.0),
                                lerp_color(theme.text_hint, theme.text_secondary, sel_t),
                            );
                        }
                    }
                } else {
                    // LTR alignment: icon left, label left-aligned, quiet mono count right
                    paint_icon(
                        &p,
                        Pos2::new(rect.left() + 20.0, rect.center().y),
                        15.0,
                        icon,
                        icon_col,
                    );
                    let text_clip = Rect::from_min_max(
                        Pos2::new(rect.left() + 36.0, rect.top()),
                        Pos2::new(rect.right() - 34.0, rect.bottom()),
                    );
                    p.with_clip_rect(text_clip).text(
                        Pos2::new(rect.left() + 36.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(13.5),
                        fg,
                    );
                    if let Some(count) = badge {
                        if count > 0 {
                            p.text(
                                Pos2::new(rect.right() - 14.0, rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                count.to_string(),
                                egui::FontId::monospace(11.0),
                                lerp_color(theme.text_hint, theme.text_secondary, sel_t),
                            );
                        }
                    }
                }

                if resp.clicked() {
                    clicked_idx = Some(idx);
                }
            }

            if let Some(idx) = clicked_idx {
                match idx {
                    0 => {
                        app.nav = NavTab::AllSounds;
                        app.opened_playlist_id = None;
                    }
                    1 => app.nav = NavTab::Playlists,
                    2 => app.nav = NavTab::Hotkeys,
                    3 => app.nav = NavTab::Settings,
                    _ => {}
                }
            }

            // Footer aligned to 4px grid
            let footer_h = 56.0_f32;
            let spacer_h = (ui.available_height() - footer_h).max(16.0);
            ui.add_space(spacer_h);

            let (div, _) = ui.allocate_exact_size(Vec2::new(sidebar_w, 1.0), Sense::hover());
            ui.painter().line_segment(
                [
                    Pos2::new(div.left() + 16.0, div.center().y),
                    Pos2::new(div.right() - 16.0, div.center().y),
                ],
                Stroke::new(1.0_f32, theme.border),
            );
            ui.add_space(12.0);

            let add_lbl = app.t("+  Add sound", "+  إضافة صوت");
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                if primary_btn(ui, &add_lbl, rail_w, &theme).clicked() {
                    app.import_files_via_dialog();
                }
            });
        });
}

fn section_label(ui: &mut Ui, title: &str, width: f32, is_ar: bool, theme: &AppThemeData) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    if is_ar {
        ui.painter().text(
            Pos2::new(r.right() - 20.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            title,
            egui::FontId::proportional(11.5),
            theme.text_hint,
        );
    } else {
        ui.painter().text(
            Pos2::new(r.left() + 20.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(11.5),
            theme.text_hint,
        );
    }
    ui.add_space(8.0);
}
