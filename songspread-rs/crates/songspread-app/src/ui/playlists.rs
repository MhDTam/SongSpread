use egui::{Align, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use crate::anim::{anim_bool, lerp_color};
use crate::app::{NavTab, SongSpreadApp};
use crate::arabic::shape_for_egui;
use crate::i18n::tr;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::widgets::primary_btn;

/// Desktop Playlists screen with crisp 8px cards, localized labels, and strict clipping.
pub fn show_playlists(app: &mut SongSpreadApp, ui: &mut Ui) {
    let theme = app.theme();
    let lang = app.lang();

    let raw_w = ui.available_width().max(360.0);
    let max_canvas_w = 1440.0_f32;
    let h_pad = (((raw_w - max_canvas_w) * 0.5).max(24.0)).floor();

    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(h_pad, 16.0))
        .show(ui, |ui| {
            let avail_w = ui.available_width().clamp(320.0, max_canvas_w);

            let btn_w = 136.0_f32;
            let header_h = 46.0_f32;
            let (hdr_rect, _) =
                ui.allocate_exact_size(Vec2::new(avail_w, header_h), Sense::hover());

            let left_rect = Rect::from_min_size(
                hdr_rect.min,
                Vec2::new((avail_w - btn_w - 16.0).max(160.0), header_h),
            );
            let right_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.right() - btn_w, hdr_rect.top()),
                Vec2::new(btn_w, header_h),
            );

            let lp = ui.painter().with_clip_rect(left_rect);
            lp.text(
                Pos2::new(left_rect.left(), left_rect.top() + 14.0),
                egui::Align2::LEFT_CENTER,
                tr(lang, "Playlists", "قوائم التشغيل"),
                egui::FontId::proportional(20.0),
                theme.text_primary,
            );
            lp.text(
                Pos2::new(left_rect.left(), left_rect.bottom() - 8.0),
                egui::Align2::LEFT_CENTER,
                tr(
                    lang,
                    "Group your sounds into custom playlists for quick access.",
                    "نظّم مقاطعك الصوتية في قوائم تشغيل مخصصة للوصول السريع.",
                ),
                egui::FontId::proportional(11.5),
                theme.text_secondary,
            );

            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let new_lbl = tr(lang, "+  New Playlist", "+  قائمة جديدة");
            if primary_btn(&mut right_ui, &new_lbl, btn_w, &theme).clicked() {
                app.new_playlist_name.clear();
                app.show_new_playlist_dialog = true;
            }

            ui.add_space(16.0);

            if app.state.boards.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        let (er, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                        paint_icon(ui.painter(), er.center(), 32.0, Icon::Playlist, theme.text_hint);
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(tr(lang, "No playlists yet", "لا توجد قوائم تشغيل بعد"))
                                .size(17.0)
                                .strong()
                                .color(theme.text_secondary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Create a playlist to organize your sounds.",
                                "أنشئ قائمة تشغيل لتنظيم أصواتك.",
                            ))
                            .size(12.5)
                            .color(theme.text_hint),
                        );
                    });
                });
            } else {
                let boards = app.state.boards.clone();
                let mut open_id: Option<String> = None;
                let mut delete_id: Option<String> = None;
                let mut set_default_id: Option<String> = None;

                let grid_w = avail_w.min(ui.available_width() - 8.0).max(240.0);
                let gap = 12.0_f32;
                let cols = ((grid_w + gap) / (245.0 + gap)).floor().clamp(1.0, 5.0) as usize;
                let card_w = (grid_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let card_h = 124.0_f32;

                egui::ScrollArea::vertical()
                    .id_salt("playlists_grid_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for chunk in boards.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for b in chunk {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(card_w, card_h),
                                        Sense::click(),
                                    );
                                    let hov_t = anim_bool(
                                        ui.ctx(),
                                        resp.id.with("pl_hov"),
                                        resp.hovered(),
                                        0.14,
                                    );
                                    let p = ui.painter();

                                    let bg = lerp_color(theme.card, theme.card_hover, hov_t);
                                    let border = lerp_color(theme.border, theme.border_active, hov_t);
                                    p.rect(
                                        rect,
                                        Rounding::same(12.0),
                                        bg,
                                        Stroke::new(1.0_f32, border),
                                    );

                                    let icon_r = Rect::from_min_size(
                                        Pos2::new(rect.left() + 14.0, rect.top() + 14.0),
                                        Vec2::splat(32.0),
                                    );
                                    p.rect_filled(
                                        icon_r,
                                        Rounding::same(6.0),
                                        theme.primary_subtle,
                                    );
                                    paint_icon(
                                        p,
                                        icon_r.center(),
                                        15.0,
                                        Icon::Playlist,
                                        theme.primary_light,
                                    );

                                    if b.is_default {
                                        let def_txt = tr(lang, "Default", "افتراضي");
                                        let badge = Rect::from_min_max(
                                            Pos2::new(rect.right() - 72.0, rect.top() + 14.0),
                                            Pos2::new(rect.right() - 12.0, rect.top() + 32.0),
                                        );
                                        p.rect_filled(
                                            badge,
                                            Rounding::same(5.0),
                                            theme.primary,
                                        );
                                        p.text(
                                            badge.center(),
                                            egui::Align2::CENTER_CENTER,
                                            def_txt,
                                            egui::FontId::proportional(10.0),
                                            theme.on_primary,
                                        );
                                    }

                                    let text_clip = Rect::from_min_max(
                                        Pos2::new(rect.left() + 14.0, rect.top() + 56.0),
                                        Pos2::new(rect.right() - 14.0, rect.bottom() - 10.0),
                                    );
                                    let tp = p.with_clip_rect(text_clip);
                                    let shaped_pl = shape_for_egui(&b.name);
                                    tp.text(
                                        Pos2::new(rect.left() + 14.0, rect.bottom() - 36.0),
                                        egui::Align2::LEFT_CENTER,
                                        &shaped_pl,
                                        egui::FontId::proportional(14.5),
                                        theme.text_primary,
                                    );
                                    let cnt_txt = if lang.is_ar() {
                                        shape_for_egui(&format!("{} مقطع", b.clip_ids.len()))
                                    } else {
                                        format!("{} sound(s)", b.clip_ids.len())
                                    };
                                    tp.text(
                                        Pos2::new(rect.left() + 14.0, rect.bottom() - 16.0),
                                        egui::Align2::LEFT_CENTER,
                                        cnt_txt,
                                        egui::FontId::proportional(11.5),
                                        theme.text_hint,
                                    );

                                    if resp.clicked() {
                                        open_id = Some(b.id.clone());
                                    }
                                    resp.context_menu(|ui| {
                                        if ui
                                            .button(tr(lang, "Open Playlist", "فتح القائمة"))
                                            .clicked()
                                        {
                                            open_id = Some(b.id.clone());
                                            ui.close_menu();
                                        }
                                        if !b.is_default
                                            && ui
                                                .button(tr(
                                                    lang,
                                                    "Set as Default",
                                                    "تعيين كافتراضي",
                                                ))
                                                .clicked()
                                        {
                                            set_default_id = Some(b.id.clone());
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if ui
                                            .button(
                                                RichText::new(tr(lang, "Delete", "حذف"))
                                                    .color(theme.error),
                                            )
                                            .clicked()
                                        {
                                            delete_id = Some(b.id.clone());
                                            ui.close_menu();
                                        }
                                    });
                                }
                            });
                            ui.add_space(gap);
                        }
                    });

                if let Some(id) = open_id {
                    app.opened_playlist_id = Some(id);
                    app.nav = NavTab::AllSounds;
                }
                if let Some(id) = set_default_id {
                    for b in &mut app.state.boards {
                        b.is_default = b.id == id;
                    }
                    app.state.save();
                }
                if let Some(id) = delete_id {
                    app.state.boards.retain(|b| b.id != id);
                    app.state.save();
                }
            }
        });
}
