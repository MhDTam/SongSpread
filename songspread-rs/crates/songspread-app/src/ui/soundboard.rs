use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};
use songspread_audio::PlaybackStatus;

use crate::anim::{anim_bool, anim_f32, lerp_color};
use crate::app::{HotkeyTarget, SongSpreadApp};
use crate::arabic::shape_for_egui;
use crate::i18n::{tr, AppLanguage};
use crate::models::{SortMode, SoundClip, ViewMode};
use crate::ui::icons::{paint_icon, ui_icon, Icon};
use crate::ui::widgets::{
    danger_btn, draw_volume_meter, paint_keycap, primary_btn, rtl_text_edit, secondary_btn,
    DESKTOP_BTN_H, DESKTOP_RADIUS,
};

pub fn show_soundboard(app: &mut SongSpreadApp, ui: &mut Ui) {
    let theme = app.theme();
    let lang = app.lang();
    let clips = app.filtered_clips();
    let cur_playing_id = if app.engine.status() == PlaybackStatus::Playing {
        app.engine.current_clip_id()
    } else {
        None
    };

    let (title, subtitle) = if let Some(pl_id) = &app.opened_playlist_id {
        let name = app
            .state
            .boards
            .iter()
            .find(|b| &b.id == pl_id)
            .map(|b| shape_for_egui(&b.name))
            .unwrap_or_else(|| tr(lang, "Playlist", "قائمة تشغيل"));
        (
            name,
            tr(
                lang,
                "Click to play · Use row actions or right-click to manage",
                "انقر للتشغيل · استخدم أزرار الصف أو الزر الأيمن للإدارة",
            ),
        )
    } else {
        (
            tr(lang, "Soundboard", "لوحة الأصوات"),
            tr(
                lang,
                "Click to play · Use row actions or right-click to manage",
                "انقر للتشغيل · استخدم أزرار الصف أو الزر الأيمن للإدارة",
            ),
        )
    };

    let raw_w = ui.available_width().max(380.0);
    // Fill wide & ultrawide screens cleanly (zero 500px dead black voids!), with 2-column list on >= 1500px!
    let max_canvas_w = 1920.0_f32;
    let h_pad = (((raw_w - max_canvas_w) * 0.5).max(28.0)).floor();

    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(h_pad, 16.0))
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(340.0);
            // Shared content width so header, toolbar, table header, and scrollable rows
            // align to the EXACT same right edge!
            let content_w = (avail_w - 14.0).clamp(320.0, max_canvas_w);
            let two_col_list = app.state.view_mode == ViewMode::List && content_w >= 1360.0;

            // Back link when inside a playlist (directional arrow mirrors in Arabic RTL!)
            if app.opened_playlist_id.is_some() {
                let back_lbl = if lang.is_ar() {
                    shape_for_egui("→ العودة لقوائم التشغيل")
                } else {
                    "← Back to playlists".to_string()
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(back_lbl)
                                .size(12.0)
                                .strong()
                                .color(theme.primary),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    app.opened_playlist_id = None;
                    app.nav = crate::app::NavTab::Playlists;
                }
                ui.add_space(4.0);
            }

            // ── ROW 1: Clean Desktop Header (Title + count left | Single-row compact meter pill right) ──
            let meters_w = 248.0_f32;
            let show_meters_inline = content_w >= meters_w + 260.0;

            if show_meters_inline {
                let header_h = 44.0_f32;
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(content_w, header_h), Sense::hover());

                let left_rect = Rect::from_min_size(
                    hdr_rect.min,
                    Vec2::new((content_w - meters_w - 16.0).max(180.0), header_h),
                );
                let right_rect = Rect::from_min_size(
                    Pos2::new(hdr_rect.right() - meters_w, hdr_rect.top() + 8.0),
                    Vec2::new(meters_w, 28.0),
                );

                let lp = ui.painter().with_clip_rect(left_rect);
                lp.text(
                    Pos2::new(left_rect.left(), left_rect.top() + 13.0),
                    egui::Align2::LEFT_CENTER,
                    &title,
                    egui::FontId::proportional(20.0),
                    theme.text_primary,
                );
                lp.text(
                    Pos2::new(left_rect.left(), left_rect.bottom() - 7.0),
                    egui::Align2::LEFT_CENTER,
                    &subtitle,
                    egui::FontId::proportional(11.5),
                    theme.text_secondary,
                );

                let mut right_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(right_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                draw_live_meters_strip(app, &mut right_ui, meters_w);
            } else {
                ui.label(
                    RichText::new(&title)
                        .size(20.0)
                        .strong()
                        .color(theme.text_primary),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(&subtitle)
                            .size(11.5)
                            .color(theme.text_secondary),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                draw_live_meters_strip(app, ui, content_w.min(260.0));
            }

            ui.add_space(12.0);

            // ── ROW 2: Pixel-Aligned 30px Unified Desktop Toolbar ──
            let has_mixer = !app.state.settings.extra_mirror_names.is_empty();
            let controls_w =
                84.0 + 8.0 + 126.0 + 8.0 + 60.0 + if has_mixer { 86.0 } else { 0.0 };
            let inline_toolbar = content_w >= controls_w + 180.0;

            if inline_toolbar {
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(content_w, DESKTOP_BTN_H), Sense::hover());

                // Cap search box width cleanly (max 420px) so it never becomes a gigantic stretched bar on wide screens!
                let search_w = (content_w - controls_w - 16.0).clamp(160.0, 420.0);
                let search_rect =
                    Rect::from_min_size(bar_rect.min, Vec2::new(search_w, DESKTOP_BTN_H));
                let ctrl_rect = Rect::from_min_size(
                    Pos2::new(bar_rect.right() - controls_w, bar_rect.top()),
                    Vec2::new(controls_w, DESKTOP_BTN_H),
                );

                let mut s_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(search_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                draw_filter_search(app, &mut s_ui, search_w);

                let mut c_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(ctrl_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                draw_action_controls_rtl(app, &mut c_ui, &clips, has_mixer);
            } else {
                draw_filter_search(app, ui, content_w);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    draw_action_controls_ltr(app, ui, &clips, has_mixer);
                });
            }

            // ── Batch Selection Bar ──
            if !app.selected_clip_ids.is_empty() {
                ui.add_space(8.0);
                let sel_txt = if lang.is_ar() {
                    shape_for_egui(&format!("تم تحديد {} مقطع", app.selected_clip_ids.len()))
                } else {
                    format!("{} sound(s) selected", app.selected_clip_ids.len())
                };
                let del_lbl = tr(lang, "Delete Selected", "حذف المحدد");
                let ren_lbl = tr(lang, "Rename", "إعادة تسمية");
                let cancel_lbl = tr(lang, "Cancel", "إلغاء");

                egui::Frame::none()
                    .fill(theme.primary_subtle)
                    .stroke(Stroke::new(1.0_f32, theme.primary))
                    .rounding(Rounding::same(DESKTOP_RADIUS))
                    .inner_margin(egui::Margin::symmetric(12.0, 5.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new(sel_txt)
                                    .size(12.0)
                                    .strong()
                                    .color(theme.primary_light),
                            );
                            ui.add_space(8.0);
                            if app.selected_clip_ids.len() == 1
                                && secondary_btn(ui, &ren_lbl, 86.0, &theme).clicked()
                            {
                                if let Some(id) = app.selected_clip_ids.iter().next().cloned() {
                                    app.open_edit_dialog(&id);
                                }
                            }
                            if danger_btn(ui, &del_lbl, 110.0, &theme).clicked() {
                                let ids = app.selected_clip_ids.clone();
                                app.delete_clips(&ids);
                            }
                            if secondary_btn(ui, &cancel_lbl, 72.0, &theme).clicked() {
                                app.selected_clip_ids.clear();
                            }
                        });
                    });
            }

            ui.add_space(10.0);

            // ── MAIN SOUND LIST / GRID ──
            if clips.is_empty() {
                let empty_title = if app.search_query.is_empty() {
                    tr(lang, "No sounds in library", "لا توجد مقاطع صوتية بعد")
                } else {
                    tr(lang, "No matching sounds", "لا توجد نتائج مطابقة")
                };
                let empty_sub = if app.search_query.is_empty() {
                    tr(
                        lang,
                        "Drag & drop MP3 / WAV / FLAC / OGG files here, or click Add Sound.",
                        "اسحب وأفلت ملفات MP3 / WAV / FLAC / OGG هنا، أو اضغط إضافة صوت.",
                    )
                } else {
                    tr(
                        lang,
                        "Try another keyword or clear the search filter.",
                        "جرّب كلمة بحث أخرى أو امسح البحث.",
                    )
                };
                let add_lbl = tr(lang, "+  Add Audio Files", "+  إضافة ملفات صوتية");
                let clr_lbl = tr(lang, "Clear Search", "مسح البحث");

                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(54.0);
                        let (er, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                        paint_icon(ui.painter(), er.center(), 32.0, Icon::Sounds, theme.text_hint);
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(empty_title)
                                .size(17.0)
                                .strong()
                                .color(theme.text_secondary),
                        );
                        ui.add_space(4.0);
                        ui.label(RichText::new(empty_sub).size(12.5).color(theme.text_hint));
                        ui.add_space(14.0);
                        if app.search_query.is_empty() {
                            if primary_btn(ui, &add_lbl, 160.0, &theme).clicked() {
                                app.import_files_via_dialog();
                            }
                        } else if secondary_btn(ui, &clr_lbl, 120.0, &theme).clicked() {
                            app.search_query.clear();
                        }
                    });
                });
            } else {
                let mut action_play: Option<String> = None;
                let mut action_edit: Option<String> = None;
                let mut action_trim: Option<String> = None;
                let mut action_hotkey: Option<String> = None;
                let mut action_delete: Option<String> = None;
                let mut action_add_to_board: Option<(String, String)> = None;
                let mut action_toggle_select: Option<String> = None;

                let boards_snapshot: Vec<(String, String)> = app
                    .state
                    .boards
                    .iter()
                    .map(|b| (b.id.clone(), shape_for_egui(&b.name)))
                    .collect();

                // Subtle Windows Desktop table header in List mode (1-col or balanced 2-col on ultrawide!)
                if app.state.view_mode == ViewMode::List {
                    let (th_r, _) =
                        ui.allocate_exact_size(Vec2::new(content_w, 24.0), Sense::hover());
                    let p = ui.painter();
                    let col_name = tr(lang, "Sound", "المقطع");
                    let col_dur = tr(lang, "Duration", "المدة");
                    let col_act = tr(lang, "Actions", "الإجراءات");
                    let draw_hdr_col = |rect: Rect| {
                        p.text(
                            Pos2::new(rect.left() + 50.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &col_name,
                            egui::FontId::proportional(11.5),
                            theme.text_hint,
                        );
                        p.text(
                            Pos2::new(rect.right() - 138.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            &col_dur,
                            egui::FontId::proportional(11.5),
                            theme.text_hint,
                        );
                        p.text(
                            Pos2::new(rect.right() - 67.0, rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            &col_act,
                            egui::FontId::proportional(11.5),
                            theme.text_hint,
                        );
                        p.line_segment(
                            [Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())],
                            Stroke::new(1.0_f32, theme.border),
                        );
                    };
                    if two_col_list {
                        let gap = 16.0_f32;
                        let col_w = ((content_w - gap) * 0.5).floor();
                        draw_hdr_col(Rect::from_min_size(th_r.min, Vec2::new(col_w, th_r.height())));
                        draw_hdr_col(Rect::from_min_size(
                            Pos2::new(th_r.left() + col_w + gap, th_r.top()),
                            Vec2::new(col_w, th_r.height()),
                        ));
                    } else {
                        draw_hdr_col(th_r);
                    }
                    ui.add_space(4.0);
                }

                egui::ScrollArea::vertical()
                    .id_salt("soundboard_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match app.state.view_mode {
                        ViewMode::List if two_col_list => {
                            let gap = 16.0_f32;
                            let avail_row_w = content_w.min(ui.available_width()).max(600.0);
                            let col_w = ((avail_row_w - gap) * 0.5).floor();
                            for pair in clips.chunks(2) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for clip in pair {
                                        let is_playing =
                                            cur_playing_id.as_deref() == Some(clip.id.as_str());
                                        let is_selected = app.selected_clip_ids.contains(&clip.id);
                                        let row_ev = draw_list_row(
                                            ui,
                                            clip,
                                            col_w,
                                            is_playing,
                                            is_selected,
                                            !app.selected_clip_ids.is_empty(),
                                            lang,
                                            &theme,
                                        );
                                        match row_ev.inline_action {
                                            RowInlineAction::Edit => {
                                                action_edit = Some(clip.id.clone())
                                            }
                                            RowInlineAction::Trim => {
                                                action_trim = Some(clip.id.clone())
                                            }
                                            RowInlineAction::Hotkey => {
                                                action_hotkey = Some(clip.id.clone())
                                            }
                                            RowInlineAction::Delete => {
                                                action_delete = Some(clip.id.clone())
                                            }
                                            RowInlineAction::None => {
                                                if row_ev.row_resp.clicked() {
                                                    if !app.selected_clip_ids.is_empty()
                                                        || ui.input(|i| i.modifiers.ctrl)
                                                    {
                                                        action_toggle_select =
                                                            Some(clip.id.clone());
                                                    } else {
                                                        action_play = Some(clip.id.clone());
                                                    }
                                                }
                                            }
                                        }
                                        attach_clip_context_menu(
                                            &row_ev.row_resp,
                                            clip,
                                            lang,
                                            &boards_snapshot,
                                            &mut action_play,
                                            &mut action_edit,
                                            &mut action_trim,
                                            &mut action_hotkey,
                                            &mut action_add_to_board,
                                            &mut action_delete,
                                        );
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        }
                        ViewMode::List => {
                            let row_w = content_w.min(ui.available_width()).max(260.0);
                            for clip in &clips {
                                let is_playing =
                                    cur_playing_id.as_deref() == Some(clip.id.as_str());
                                let is_selected = app.selected_clip_ids.contains(&clip.id);
                                let row_ev = draw_list_row(
                                    ui,
                                    clip,
                                    row_w,
                                    is_playing,
                                    is_selected,
                                    !app.selected_clip_ids.is_empty(),
                                    lang,
                                    &theme,
                                );
                                match row_ev.inline_action {
                                    RowInlineAction::Edit => action_edit = Some(clip.id.clone()),
                                    RowInlineAction::Trim => action_trim = Some(clip.id.clone()),
                                    RowInlineAction::Hotkey => {
                                        action_hotkey = Some(clip.id.clone())
                                    }
                                    RowInlineAction::Delete => {
                                        action_delete = Some(clip.id.clone())
                                    }
                                    RowInlineAction::None => {
                                        if row_ev.row_resp.clicked() {
                                            if !app.selected_clip_ids.is_empty()
                                                || ui.input(|i| i.modifiers.ctrl)
                                            {
                                                action_toggle_select = Some(clip.id.clone());
                                            } else {
                                                action_play = Some(clip.id.clone());
                                            }
                                        }
                                    }
                                }
                                attach_clip_context_menu(
                                    &row_ev.row_resp,
                                    clip,
                                    lang,
                                    &boards_snapshot,
                                    &mut action_play,
                                    &mut action_edit,
                                    &mut action_trim,
                                    &mut action_hotkey,
                                    &mut action_add_to_board,
                                    &mut action_delete,
                                );
                                ui.add_space(4.0);
                            }
                        }
                        ViewMode::Grid => {
                            let grid_w = content_w.min(ui.available_width() - 8.0).max(240.0);
                            let gap = 12.0_f32;
                            let cols = ((grid_w + gap) / (225.0 + gap)).floor().clamp(2.0, 7.0)
                                as usize;
                            let card_w = (grid_w - gap * (cols as f32 - 1.0)) / cols as f32;

                            for chunk in clips.chunks(cols) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for clip in chunk {
                                        let is_playing =
                                            cur_playing_id.as_deref() == Some(clip.id.as_str());
                                        let is_selected = app.selected_clip_ids.contains(&clip.id);
                                        let resp = draw_grid_card(
                                            ui,
                                            clip,
                                            card_w,
                                            is_playing,
                                            is_selected,
                                            &theme,
                                        );
                                        if resp.clicked() {
                                            if !app.selected_clip_ids.is_empty()
                                                || ui.input(|i| i.modifiers.ctrl)
                                            {
                                                action_toggle_select = Some(clip.id.clone());
                                            } else {
                                                action_play = Some(clip.id.clone());
                                            }
                                        }
                                        attach_clip_context_menu(
                                            &resp,
                                            clip,
                                            lang,
                                            &boards_snapshot,
                                            &mut action_play,
                                            &mut action_edit,
                                            &mut action_trim,
                                            &mut action_hotkey,
                                            &mut action_add_to_board,
                                            &mut action_delete,
                                        );
                                    }
                                });
                                ui.add_space(gap);
                            }
                        }
                    });

                if let Some(id) = action_play {
                    app.play_clip_by_id(&id);
                }
                if let Some(id) = action_edit {
                    app.open_edit_dialog(&id);
                }
                if let Some(id) = action_trim {
                    app.open_trimmer(&id);
                }
                if let Some(id) = action_hotkey {
                    app.hotkey_capture = Some(HotkeyTarget::Clip(id));
                }
                if let Some((clip_id, board_id)) = action_add_to_board {
                    if let Some(board) = app.state.boards.iter_mut().find(|b| b.id == board_id) {
                        if !board.clip_ids.contains(&clip_id) {
                            board.clip_ids.push(clip_id);
                            app.state.save();
                            app.sync_hotkey_nav_queue();
                            let msg = app.t("Added to playlist", "تمت الإضافة إلى قائمة التشغيل");
                            app.toast(msg);
                        }
                    }
                }
                if let Some(id) = action_delete {
                    let mut set = std::collections::HashSet::new();
                    set.insert(id);
                    app.delete_clips(&set);
                }
                if let Some(id) = action_toggle_select {
                    if !app.selected_clip_ids.remove(&id) {
                        app.selected_clip_ids.insert(id);
                    }
                }
            }
        });
}

enum RowInlineAction {
    None,
    Edit,
    Trim,
    Hotkey,
    Delete,
}

struct RowResult {
    row_resp: egui::Response,
    inline_action: RowInlineAction,
}

/// Sleek single-row 28px inline live level meter pill (Mic · Headphones · Injection Stream).
fn draw_live_meters_strip(app: &SongSpreadApp, ui: &mut Ui, width: f32) {
    let theme = app.theme();
    let lang = app.lang();
    let inner_w = (width - 20.0).max(160.0);
    let bar_w = ((inner_w - 66.0) / 3.0).clamp(32.0, 56.0);

    let tip_mic = tr(lang, "Microphone Level", "مستوى المايكروفون");
    let tip_mon = tr(lang, "Headphones Level", "مستوى السماعة");
    let tip_str = tr(lang, "Mic Injection Stream Level", "مستوى البث عبر المايك");

    egui::Frame::none()
        .fill(theme.card)
        .stroke(Stroke::new(1.0_f32, theme.border))
        .rounding(Rounding::same(DESKTOP_RADIUS))
        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_min_height(16.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui_icon(ui, Icon::Mic, 12.0, theme.text_secondary).on_hover_text(tip_mic);
                draw_volume_meter(ui, app.mic_peak, bar_w, 5.0, &theme, None);
                ui.add_space(4.0);
                ui_icon(ui, Icon::Headphones, 12.0, theme.text_secondary).on_hover_text(tip_mon);
                draw_volume_meter(ui, app.monitor_peak, bar_w, 5.0, &theme, None);
                ui.add_space(4.0);
                ui_icon(ui, Icon::Sounds, 12.0, theme.text_secondary).on_hover_text(tip_str);
                draw_volume_meter(ui, app.stream_peak, bar_w, 5.0, &theme, Some(theme.primary));
            });
        });
}

fn draw_filter_search(app: &mut SongSpreadApp, ui: &mut Ui, width: f32) {
    let theme = app.theme();
    let hint = app.t("Search", "بحث");
    let inner = (width - 22.0).max(80.0);
    egui::Frame::none()
        .fill(theme.surface)
        .stroke(Stroke::new(1.0_f32, theme.border))
        .rounding(Rounding::same(DESKTOP_RADIUS))
        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.set_width(inner);
            ui.set_min_height(DESKTOP_BTN_H - 12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui_icon(ui, Icon::Search, 13.0, theme.text_hint);
                let clear_w = if app.search_query.is_empty() { 0.0 } else { 18.0 };
                rtl_text_edit(
                    ui,
                    &mut app.search_query,
                    (inner - 24.0 - clear_w).max(40.0),
                    &hint,
                    12.5,
                    false,
                    &theme,
                );
                if !app.search_query.is_empty() {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    paint_icon(
                        ui.painter(),
                        cr.center(),
                        11.0,
                        Icon::Close,
                        if cresp.hovered() {
                            theme.text_primary
                        } else {
                            theme.text_hint
                        },
                    );
                    if cresp.clicked() {
                        app.search_query.clear();
                    }
                }
            });
        });
}

fn draw_view_toggle(app: &mut SongSpreadApp, ui: &mut Ui) {
    let theme = app.theme();
    let lang = app.lang();
    let is_grid = app.state.view_mode == ViewMode::Grid;

    let (outer, _) = ui.allocate_exact_size(Vec2::new(60.0, DESKTOP_BTN_H), Sense::hover());
    let p = ui.painter().clone();
    p.rect(
        outer,
        Rounding::same(DESKTOP_RADIUS),
        theme.surface_variant,
        Stroke::new(1.0_f32, theme.border),
    );

    let pad = 3.0_f32;
    let btn_w = 26.0_f32;
    let btn_h = DESKTOP_BTN_H - pad * 2.0;
    let r_grid = Rect::from_min_size(Pos2::new(outer.left() + pad, outer.top() + pad), Vec2::new(btn_w, btn_h));
    let r_list = Rect::from_min_size(Pos2::new(r_grid.right() + 2.0, outer.top() + pad), Vec2::new(btn_w, btn_h));

    let target_x = if is_grid { r_grid.left() } else { r_list.left() };
    let pill_x = anim_f32(ui.ctx(), ui.id().with("view_pill_x"), target_x, 0.18);
    p.rect_filled(
        Rect::from_min_size(Pos2::new(pill_x, outer.top() + pad), Vec2::new(btn_w, btn_h)),
        Rounding::same(5.0),
        theme.primary,
    );

    let tip_grid = tr(lang, "Grid view", "عرض الشبكة");
    let tip_list = tr(lang, "List view", "عرض القائمة");

    let resp_g = ui.interact(r_grid, ui.id().with("vt_grid"), Sense::click()).on_hover_text(tip_grid);
    let resp_l = ui.interact(r_list, ui.id().with("vt_list"), Sense::click()).on_hover_text(tip_list);

    let g_act = anim_bool(ui.ctx(), resp_g.id.with("a"), is_grid, 0.15);
    let l_act = anim_bool(ui.ctx(), resp_l.id.with("a"), !is_grid, 0.15);

    paint_icon(
        &p,
        r_grid.center(),
        13.0,
        Icon::Grid,
        lerp_color(theme.text_secondary, theme.on_primary, g_act),
    );
    paint_icon(
        &p,
        r_list.center(),
        13.0,
        Icon::List,
        lerp_color(theme.text_secondary, theme.on_primary, l_act),
    );

    if resp_g.clicked() && !is_grid {
        app.state.view_mode = ViewMode::Grid;
        app.state.save();
    }
    if resp_l.clicked() && is_grid {
        app.state.view_mode = ViewMode::List;
        app.state.save();
    }
}

fn draw_sort_combo(app: &mut SongSpreadApp, ui: &mut Ui) {
    let lang = app.lang();
    // Exact 30px height to align pixel-for-pixel with Select button and View Toggle!
    ui.spacing_mut().interact_size.y = DESKTOP_BTN_H;
    ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
    let cur_sort_txt = app.state.sort_mode.label_i18n(lang);
    egui::ComboBox::from_id_salt("sort_combo")
        .selected_text(cur_sort_txt)
        .width(120.0)
        .show_ui(ui, |ui| {
            for mode in [
                SortMode::NameAsc,
                SortMode::NameDesc,
                SortMode::DurationAsc,
                SortMode::Newest,
            ] {
                if ui
                    .selectable_value(&mut app.state.sort_mode, mode, mode.label_i18n(lang))
                    .changed()
                {
                    app.state.save();
                }
            }
        });
}

fn draw_select_btn(app: &mut SongSpreadApp, ui: &mut Ui, clips: &[SoundClip]) {
    let theme = app.theme();
    let lang = app.lang();
    let all_selected = !clips.is_empty() && app.selected_clip_ids.len() == clips.len();
    let sel_label = if all_selected {
        tr(lang, "Clear", "إلغاء")
    } else {
        tr(lang, "Select", "تحديد")
    };
    if secondary_btn(ui, &sel_label, 84.0, &theme).clicked() {
        if all_selected {
            app.selected_clip_ids.clear();
        } else {
            app.selected_clip_ids = clips.iter().map(|c| c.id.clone()).collect();
        }
    }
}

fn draw_action_controls_rtl(
    app: &mut SongSpreadApp,
    ui: &mut Ui,
    clips: &[SoundClip],
    has_mixer: bool,
) {
    let theme = app.theme();
    let lang = app.lang();
    ui.spacing_mut().item_spacing.x = 8.0;
    // Right-to-left order: [View Toggle] [Sort Combo] [Select] [Mixer?]
    draw_view_toggle(app, ui);
    draw_sort_combo(app, ui);
    draw_select_btn(app, ui, clips);
    if has_mixer {
        let mix_lbl = tr(lang, "Mixer", "مازج");
        if secondary_btn(ui, &mix_lbl, 78.0, &theme).clicked() {
            app.show_mixer_dialog = true;
        }
    }
}

fn draw_action_controls_ltr(
    app: &mut SongSpreadApp,
    ui: &mut Ui,
    clips: &[SoundClip],
    has_mixer: bool,
) {
    let theme = app.theme();
    let lang = app.lang();
    ui.spacing_mut().item_spacing.x = 8.0;
    if has_mixer {
        let mix_lbl = tr(lang, "Mixer", "مازج");
        if secondary_btn(ui, &mix_lbl, 78.0, &theme).clicked() {
            app.show_mixer_dialog = true;
        }
    }
    draw_select_btn(app, ui, clips);
    draw_sort_combo(app, ui);
    draw_view_toggle(app, ui);
}

/// Resolve a clip's badge background and foreground colors:
/// defaults seamlessly to the active theme's primary palette unless the user picked a custom color!
fn clip_badge_colors(
    clip: &SoundClip,
    theme: &crate::theme::AppThemeData,
) -> (Color32, Color32) {
    if clip.use_custom_color {
        let c = Color32::from_rgb(
            ((clip.color_rgb >> 16) & 0xFF) as u8,
            ((clip.color_rgb >> 8) & 0xFF) as u8,
            (clip.color_rgb & 0xFF) as u8,
        );
        (c, Color32::WHITE)
    } else {
        (theme.primary, theme.on_primary)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_list_row(
    ui: &mut Ui,
    clip: &SoundClip,
    width: f32,
    is_playing: bool,
    is_selected: bool,
    multi_select_mode: bool,
    lang: AppLanguage,
    theme: &crate::theme::AppThemeData,
) -> RowResult {
    let (rect, row_resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click());
    let hovered = row_resp.hovered()
        || ui.rect_contains_pointer(rect);
    let hov_t = anim_bool(ui.ctx(), row_resp.id.with("row_hov"), hovered, 0.13);
    let p = ui.painter().clone();

    let bg = if is_selected {
        theme.primary_subtle
    } else if is_playing {
        Color32::from_rgba_unmultiplied(theme.primary.r(), theme.primary.g(), theme.primary.b(), 36)
    } else {
        lerp_color(theme.card, theme.card_hover, hov_t)
    };

    let stroke = if is_playing || is_selected {
        Stroke::new(1.2_f32, theme.primary)
    } else {
        Stroke::new(1.0_f32, lerp_color(theme.border, theme.border_active, hov_t))
    };
    p.rect(rect, Rounding::same(DESKTOP_RADIUS), bg, stroke);

    let mut x = rect.left() + 10.0;

    if multi_select_mode {
        let cb = Rect::from_center_size(Pos2::new(x + 8.0, rect.center().y), Vec2::splat(15.0));
        p.rect(
            cb,
            Rounding::same(3.5),
            if is_selected {
                theme.primary
            } else {
                theme.surface_variant
            },
            Stroke::new(1.0_f32, theme.border_active),
        );
        if is_selected {
            p.text(
                cb.center(),
                egui::Align2::CENTER_CENTER,
                "✓",
                egui::FontId::proportional(10.5),
                theme.on_primary,
            );
        }
        x += 24.0;
    }

    // Compact 28x28 desktop badge — vector icon (or user's custom glyph) matching active theme
    let (badge_col, badge_fg) = clip_badge_colors(clip, theme);
    let icon_rect = Rect::from_min_size(Pos2::new(x, rect.center().y - 14.0), Vec2::splat(28.0));
    p.rect_filled(icon_rect, Rounding::same(6.0), badge_col);
    if is_playing {
        paint_icon(&p, icon_rect.center(), 14.0, Icon::Sounds, badge_fg);
    } else if hovered && !multi_select_mode {
        paint_icon(&p, icon_rect.center(), 12.0, Icon::Play, badge_fg);
    } else if !clip.emoji.is_empty()
        && clip.emoji.chars().all(|c| (c as u32) < 0x2000 && !c.is_control())
    {
        p.text(
            icon_rect.center(),
            egui::Align2::CENTER_CENTER,
            clip.emoji.as_str(),
            egui::FontId::proportional(13.0),
            badge_fg,
        );
    } else {
        paint_icon(&p, icon_rect.center(), 13.0, Icon::Sounds, badge_fg);
    }
    x += 38.0;

    // Right side: 4 crisp vector action icons (Rename, Trim, Hotkey, Delete) — 118px
    let mut inline_action = RowInlineAction::None;
    let act_w = 118.0_f32;
    let act_rect = Rect::from_min_size(
        Pos2::new(rect.right() - act_w - 8.0, rect.top()),
        Vec2::new(act_w, rect.height()),
    );
    let mut act_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(act_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    act_ui.spacing_mut().item_spacing.x = 3.0;
    let tip_edit = tr(lang, "Rename", "إعادة تسمية");
    let tip_trim = tr(lang, "Trim", "قص الصوت");
    let tip_hk = tr(lang, "Hotkey", "اختصار");
    let tip_del = tr(lang, "Delete", "حذف");

    if row_icon_btn(&mut act_ui, Icon::Edit, theme.text_secondary, theme.text_primary, theme)
        .on_hover_text(tip_edit)
        .clicked()
    {
        inline_action = RowInlineAction::Edit;
    }
    if row_icon_btn(&mut act_ui, Icon::Scissors, theme.text_secondary, theme.text_primary, theme)
        .on_hover_text(tip_trim)
        .clicked()
    {
        inline_action = RowInlineAction::Trim;
    }
    if row_icon_btn(&mut act_ui, Icon::Keyboard, theme.text_secondary, theme.text_primary, theme)
        .on_hover_text(tip_hk)
        .clicked()
    {
        inline_action = RowInlineAction::Hotkey;
    }
    if row_icon_btn(&mut act_ui, Icon::Trash, theme.text_hint, theme.error, theme)
        .on_hover_text(tip_del)
        .clicked()
    {
        inline_action = RowInlineAction::Delete;
    }

    let mut rx = act_rect.left() - 12.0;

    // Signature tactile keycap badge
    if let Some(hk) = &clip.hotkey {
        let hk_tw = ui.fonts(|f| {
            f.layout_no_wrap(hk.label.clone(), egui::FontId::monospace(10.0), theme.text_primary)
                .size()
                .x
        });
        let hk_w = (hk_tw + 14.0).clamp(40.0, 130.0);
        let hk_rect = Rect::from_min_max(
            Pos2::new(rx - hk_w, rect.center().y - 10.0),
            Pos2::new(rx, rect.center().y + 10.0),
        );
        paint_keycap(&p, hk_rect, &hk.label, theme);
        rx -= hk_w + 12.0;
    }

    // Duration
    let dur = clip.formatted_duration();
    p.text(
        Pos2::new(rx, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        dur,
        egui::FontId::monospace(11.5),
        theme.text_secondary,
    );
    rx -= 48.0;

    // Mini animated waveform bars
    let bars_rect =
        Rect::from_min_size(Pos2::new(rx - 26.0, rect.center().y - 7.0), Vec2::new(26.0, 14.0));
    let t = if is_playing {
        ui.input(|i| i.time) as f32
    } else {
        0.0
    };
    let base_bars = [0.35f32, 0.75, 0.5, 0.9, 0.4];
    for (i, &b) in base_bars.iter().enumerate() {
        let h_frac = if is_playing {
            0.25 + 0.75 * ((t * 7.0 + i as f32 * 1.4).sin() * 0.5 + 0.5)
        } else {
            b
        };
        let bx = bars_rect.left() + i as f32 * 5.2;
        let bh = bars_rect.height() * h_frac;
        let br = Rect::from_min_max(
            Pos2::new(bx, bars_rect.bottom() - bh),
            Pos2::new(bx + 3.0, bars_rect.bottom()),
        );
        p.rect_filled(
            br,
            Rounding::same(1.5),
            if is_playing {
                theme.primary
            } else {
                theme.text_hint
            },
        );
    }
    rx -= 36.0;

    // Clipped Name + optional Description
    let text_clip_rect = Rect::from_min_max(
        Pos2::new(x, rect.top()),
        Pos2::new(rx.max(x + 40.0), rect.bottom()),
    );
    let tp = p.with_clip_rect(text_clip_rect);
    let shaped_name = shape_for_egui(&clip.name);
    let name_col = if is_playing {
        theme.primary_light
    } else {
        theme.text_primary
    };
    if clip.description.is_empty() {
        tp.text(
            Pos2::new(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &shaped_name,
            egui::FontId::proportional(13.0),
            name_col,
        );
    } else {
        let shaped_desc = shape_for_egui(&clip.description);
        tp.text(
            Pos2::new(x, rect.center().y - 7.5),
            egui::Align2::LEFT_CENTER,
            &shaped_name,
            egui::FontId::proportional(13.0),
            name_col,
        );
        tp.text(
            Pos2::new(x, rect.center().y + 8.5),
            egui::Align2::LEFT_CENTER,
            &shaped_desc,
            egui::FontId::proportional(10.5),
            theme.text_hint,
        );
    }

    RowResult {
        row_resp,
        inline_action,
    }
}

fn row_icon_btn(
    ui: &mut Ui,
    icon: Icon,
    col: Color32,
    hover_col: Color32,
    theme: &crate::theme::AppThemeData,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let hov_t = anim_bool(ui.ctx(), resp.id.with("ri_hov"), resp.hovered(), 0.12);
    if hov_t > 0.01 {
        ui.painter().rect_filled(
            r,
            Rounding::same(6.0),
            lerp_color(Color32::TRANSPARENT, theme.surface_variant, hov_t),
        );
    }
    paint_icon(ui.painter(), r.center(), 13.5, icon, lerp_color(col, hover_col, hov_t));
    resp
}

fn draw_grid_card(
    ui: &mut Ui,
    clip: &SoundClip,
    width: f32,
    is_playing: bool,
    is_selected: bool,
    theme: &crate::theme::AppThemeData,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 108.0), Sense::click());
    let hovered = resp.hovered();
    let hov_t = anim_bool(ui.ctx(), resp.id.with("gc_hov"), hovered, 0.14);
    let p = ui.painter();

    let (clip_col, clip_fg) = clip_badge_colors(clip, theme);

    let bg = if is_selected {
        theme.primary_subtle
    } else {
        lerp_color(theme.card, theme.card_hover, hov_t)
    };
    let border = if is_playing || is_selected {
        Stroke::new(1.5_f32, theme.primary)
    } else {
        Stroke::new(1.0_f32, lerp_color(theme.border, theme.border_active, hov_t))
    };
    p.rect(rect, Rounding::same(12.0), bg, border);

    // Subtle left color accent stripe
    let stripe = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + 10.0),
        Pos2::new(rect.left() + 3.0, rect.bottom() - 10.0),
    );
    p.rect_filled(stripe, Rounding::same(1.5), clip_col);

    // Top-left icon square (nested radius = 12 - 6 = 6px)
    let icon_r =
        Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 12.0), Vec2::splat(28.0));
    p.rect_filled(icon_r, Rounding::same(6.0), clip_col);
    if is_playing {
        paint_icon(p, icon_r.center(), 14.0, Icon::Sounds, clip_fg);
    } else if hovered {
        paint_icon(p, icon_r.center(), 12.0, Icon::Play, clip_fg);
    } else if !clip.emoji.is_empty()
        && clip.emoji.chars().all(|c| (c as u32) < 0x2000 && !c.is_control())
    {
        p.text(
            icon_r.center(),
            egui::Align2::CENTER_CENTER,
            clip.emoji.as_str(),
            egui::FontId::proportional(13.5),
            clip_fg,
        );
    } else {
        paint_icon(p, icon_r.center(), 13.0, Icon::Sounds, clip_fg);
    }

    // Top-right signature tactile keycap
    if let Some(hk) = &clip.hotkey {
        let hk_tw = ui.fonts(|f| {
            f.layout_no_wrap(hk.label.clone(), egui::FontId::monospace(10.0), theme.text_primary)
                .size()
                .x
        });
        let hk_w = (hk_tw + 14.0).clamp(40.0, (width - 68.0).max(40.0));
        let hk_rect = Rect::from_min_max(
            Pos2::new(rect.right() - 12.0 - hk_w, rect.top() + 14.0),
            Pos2::new(rect.right() - 12.0, rect.top() + 34.0),
        );
        paint_keycap(p, hk_rect, &hk.label, theme);
    }

    // Bottom clipped title + duration (NO categories!)
    let inner_clip = Rect::from_min_max(
        Pos2::new(rect.left() + 14.0, rect.top() + 50.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 8.0),
    );
    let tp = p.with_clip_rect(inner_clip);
    let shaped_name = shape_for_egui(&clip.name);
    tp.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 34.0),
        egui::Align2::LEFT_CENTER,
        &shaped_name,
        egui::FontId::proportional(13.0),
        if is_playing {
            theme.primary_light
        } else {
            theme.text_primary
        },
    );
    tp.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 15.0),
        egui::Align2::LEFT_CENTER,
        clip.formatted_duration(),
        egui::FontId::monospace(11.0),
        theme.text_hint,
    );

    resp
}

#[allow(clippy::too_many_arguments)]
fn attach_clip_context_menu(
    resp: &egui::Response,
    clip: &SoundClip,
    lang: AppLanguage,
    boards: &[(String, String)],
    action_play: &mut Option<String>,
    action_edit: &mut Option<String>,
    action_trim: &mut Option<String>,
    action_hotkey: &mut Option<String>,
    action_add_to_board: &mut Option<(String, String)>,
    action_delete: &mut Option<String>,
) {
    resp.context_menu(|ui| {
        if ui.button(tr(lang, "Play", "تشغيل")).clicked() {
            *action_play = Some(clip.id.clone());
            ui.close_menu();
        }
        if ui
            .button(tr(lang, "Rename / Edit", "إعادة تسمية / تعديل"))
            .clicked()
        {
            *action_edit = Some(clip.id.clone());
            ui.close_menu();
        }
        if ui
            .button(tr(lang, "Audio Trimmer", "قص الصوت"))
            .clicked()
        {
            *action_trim = Some(clip.id.clone());
            ui.close_menu();
        }
        if ui
            .button(tr(lang, "Assign Hotkey", "تعيين اختصار"))
            .clicked()
        {
            *action_hotkey = Some(clip.id.clone());
            ui.close_menu();
        }
        if !boards.is_empty() {
            ui.menu_button(
                tr(lang, "Add to Playlist", "إضافة إلى قائمة"),
                |ui| {
                    for (bid, bname) in boards {
                        if ui.button(bname).clicked() {
                            *action_add_to_board = Some((clip.id.clone(), bid.clone()));
                            ui.close_menu();
                        }
                    }
                },
            );
        }
        ui.separator();
        if ui
            .button(
                RichText::new(tr(lang, "Delete", "حذف"))
                    .color(Color32::from_rgb(0xF8, 0x71, 0x71)),
            )
            .clicked()
        {
            *action_delete = Some(clip.id.clone());
            ui.close_menu();
        }
    });
}
