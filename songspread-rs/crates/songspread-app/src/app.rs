use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

use egui::{Color32, RichText, Rounding, Stroke, Vec2, ViewportCommand};
use songspread_audio::{
    enumerate_capture_devices, enumerate_render_devices, launch_installer_elevated,
    probe_duration_ms, ApoSystemStatus, AudioDeviceInfo, AudioEngine, InjectionMode, PlayRequest,
    PlaybackMode, PlaybackStatus,
};

use crate::anim::{entrance_transition, toast_transition};
use crate::hotkeys::{GlobalHotkeyManager, HotkeyAction};
use crate::i18n::{tr, AppLanguage};
use crate::models::{
    AudioSettings, HotkeyCombo, InjectionModeSetting, PersistedState, PlaybackModeSetting,
    SortMode, SoundClip,
};
use crate::theme::{AppThemeData, AppThemeType, CLIP_COLOR_PRESETS};
use crate::ui::dialogs::{show_modals, EditClipModal};
use crate::ui::hotkeys_view::show_hotkeys;
use crate::ui::mini_player::{show_bottom_player, show_floating_mini_player};
use crate::ui::playlists::show_playlists;
use crate::ui::settings::show_settings;
use crate::ui::sidebar::show_sidebar;
use crate::ui::soundboard::show_soundboard;
use crate::ui::title_bar::show_title_bar;
use crate::ui::trimmer::{show_trimmer_modal, TrimmerModal};
use crate::updater::{AppUpdater, UpdateState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    AllSounds,
    Playlists,
    Hotkeys,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaHotkeyKind {
    PlayPause,
    StopAll,
    NextClip,
    PreviousClip,
    MonitorVolumeUp,
    MonitorVolumeDown,
    StreamVolumeUp,
    StreamVolumeDown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyTarget {
    Clip(String),
    Media(MediaHotkeyKind),
}

pub struct SongSpreadApp {
    pub state: PersistedState,
    pub engine: AudioEngine,
    pub hotkeys: GlobalHotkeyManager,

    // Navigation & Filtering
    pub nav: NavTab,
    pub opened_playlist_id: Option<String>,
    pub search_query: String,
    pub hotkeys_tab: usize,
    pub settings_tab: usize,
    pub selected_clip_ids: HashSet<String>,

    // Window mode (Full vs Pro Floating Mini-Player Deck HUD)
    pub is_mini_mode: bool,
    pub mini_deck_expanded: bool,
    pub mini_show_opacity: bool,
    pub mini_always_on_top: bool,

    // Live audio devices & telemetry
    pub capture_devices: Vec<AudioDeviceInfo>,
    pub render_devices: Vec<AudioDeviceInfo>,
    pub apo_status: ApoSystemStatus,
    pub last_status_poll: Instant,

    // Smoothed live peak meters (0.0..1.0)
    pub mic_peak: f32,
    pub monitor_peak: f32,
    pub stream_peak: f32,

    // Modals
    pub show_new_playlist_dialog: bool,
    pub new_playlist_name: String,
    pub show_mixer_dialog: bool,
    pub edit_clip: Option<EditClipModal>,
    pub trimmer: Option<TrimmerModal>,
    pub hotkey_capture: Option<HotkeyTarget>,

    // Toast notification
    toast_msg: Option<(String, Instant)>,

    // Soft micro-animation transition clocks
    pub nav_changed_at: Instant,
    last_nav_key: (NavTab, Option<String>),
    last_nav_queue_key: (Option<String>, SortMode, String),
    pub settings_tab_changed_at: Instant,
    pub hotkeys_tab_changed_at: Instant,
    pub modal_opened_at: Instant,
    was_modal_open: bool,
    applied_theme: Option<AppThemeType>,
    started_at: Instant,
    startup_mem_trimmed: bool,
    was_playing: bool,
    last_mem_trim: Instant,
    pub updater: AppUpdater,
    last_update_check: Option<Instant>,
    apo_dll_banner_dismissed: bool,
}

impl SongSpreadApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let is_demo = crate::demo::is_demo();
        let mut state = PersistedState::load();
        let engine = AudioEngine::new();
        let hotkeys = GlobalHotkeyManager::new(engine.controller(), cc.egui_ctx.clone());

        let (capture_devices, render_devices) = if is_demo {
            (
                crate::demo::demo_capture_devices(),
                crate::demo::demo_render_devices(),
            )
        } else {
            (enumerate_capture_devices(), enumerate_render_devices())
        };

        // Auto-select default microphone if none chosen yet
        if state.settings.selected_mic_id.is_none() {
            if let Some(def_mic) = capture_devices
                .iter()
                .find(|d| d.is_default && !d.is_virtual_cable)
                .or_else(|| capture_devices.first())
            {
                state.settings.selected_mic_id = Some(def_mic.id.clone());
                state.settings.selected_mic_name = Some(def_mic.name.clone());
            }
        }

        // Apply saved engine parameters
        engine.set_stream_volume(state.settings.stream_volume);
        engine.set_monitor_volume(state.settings.monitor_volume);
        engine.set_mic_gain(state.settings.mic_gain);
        engine.set_monitor_enabled(state.settings.monitor_enabled);
        engine.set_injection_enabled(state.settings.injection_enabled);
        engine.set_loop_single(state.settings.loop_single);
        engine.set_playback_mode(match state.settings.playback_mode {
            PlaybackModeSetting::Interrupt => PlaybackMode::Interrupt,
            PlaybackModeSetting::Overlap => PlaybackMode::Overlap,
        });
        if !state.settings.vb_cable_enabled {
            state.settings.injection_mode = InjectionModeSetting::NativeApo;
        }
        engine.set_injection_mode(match state.settings.injection_mode {
            InjectionModeSetting::NativeApo => InjectionMode::NativeApo,
            InjectionModeSetting::VirtualCable => InjectionMode::VirtualCable,
        });

        if !is_demo {
            if let Some(ref mon) = state.settings.selected_monitor_name {
                let _ = engine.start_monitor_stream(Some(mon));
            }
        }

        // Configure mirror source mode (All PC Audio via WASAPI Loopback vs Soundboard Only)
        engine.set_mirror_all_pc_audio(state.settings.mirror_all_pc_audio);

        if !is_demo {
            // Restore extra mirror headsets
            for mirror_name in &state.settings.extra_mirror_names {
                let g = *state
                    .settings
                    .extra_mirror_volumes
                    .get(mirror_name)
                    .unwrap_or(&0.8);
                let _ = engine.add_mirror_device(mirror_name, g);
            }
        }

        let apo_status = if is_demo {
            crate::demo::demo_apo_status()
        } else {
            engine.poll_apo_status(state.settings.selected_mic_id.as_deref())
        };
        let initial_sort = state.sort_mode;
        let (init_nav, init_settings_tab) = if is_demo {
            match crate::demo::demo_tab_code() {
                1 => (NavTab::Playlists, 0),
                2 => (NavTab::Hotkeys, 0),
                3 => (NavTab::Settings, 0),
                4 => (NavTab::Settings, 1),
                5 => (NavTab::Settings, 2),
                _ => (NavTab::AllSounds, 0),
            }
        } else {
            (NavTab::AllSounds, 0)
        };

        let mut app = Self {
            state,
            engine,
            hotkeys,
            nav: init_nav,
            opened_playlist_id: None,
            search_query: String::new(),
            hotkeys_tab: 0,
            settings_tab: init_settings_tab,
            selected_clip_ids: HashSet::new(),
            is_mini_mode: false,
            mini_deck_expanded: false,
            mini_show_opacity: false,
            mini_always_on_top: true,
            capture_devices,
            render_devices,
            apo_status,
            last_status_poll: Instant::now(),
            mic_peak: 0.0,
            monitor_peak: 0.0,
            stream_peak: 0.0,
            show_new_playlist_dialog: false,
            new_playlist_name: String::new(),
            show_mixer_dialog: false,
            edit_clip: None,
            trimmer: None,
            hotkey_capture: None,
            toast_msg: None,
            nav_changed_at: Instant::now() - Duration::from_secs(2),
            last_nav_key: (NavTab::AllSounds, None),
            last_nav_queue_key: (None, initial_sort, String::new()),
            settings_tab_changed_at: Instant::now() - Duration::from_secs(2),
            hotkeys_tab_changed_at: Instant::now() - Duration::from_secs(2),
            modal_opened_at: Instant::now() - Duration::from_secs(2),
            was_modal_open: false,
            applied_theme: None,
            started_at: Instant::now(),
            startup_mem_trimmed: false,
            was_playing: false,
            last_mem_trim: Instant::now(),
            updater: AppUpdater::new(),
            last_update_check: None,
            apo_dll_banner_dismissed: false,
        };

        // Sync global hotkeys + ordered visible navigation queue (Newest / SortMode / Playlist)
        if !is_demo {
            app.resync_hotkeys();

            // Pre-warm 128 KiB head prefixes (~3 MB max RAM) on a single background thread so clips
            // start in <2ms even when stored on a spun-down HDD!
            let warm_paths: Vec<String> = app
                .filtered_clips()
                .into_iter()
                .map(|c| c.file_path)
                .collect();
            app.engine.warm_clip_prefixes(warm_paths);
        }

        if app.state.settings.injection_mode == InjectionModeSetting::VirtualCable {
            app.apply_vc_routing();
        }

        app.theme().apply_to_ctx(&cc.egui_ctx);
        app.applied_theme = Some(app.state.theme);
        app
    }

    pub fn theme(&self) -> AppThemeData {
        self.state.theme.data()
    }

    #[inline]
    pub fn lang(&self) -> AppLanguage {
        self.state.settings.language
    }

    #[inline]
    pub fn t(&self, en: &str, ar: &str) -> String {
        tr(self.state.settings.language, en, ar)
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = Some((msg.into(), Instant::now()));
    }

    pub fn refresh_devices(&mut self) {
        self.capture_devices = enumerate_capture_devices();
        self.render_devices = enumerate_render_devices();
        self.refresh_apo_status();
    }

    pub fn refresh_apo_status(&mut self) {
        self.apo_status = self
            .engine
            .poll_apo_status(self.state.settings.selected_mic_id.as_deref());
    }

    /// True 1-Click Mic Activation: ensures default mic is selected, switches to Native APO,
    /// launches the elevated installer for that mic (`--stage mfx`), and notifies the user.
    pub fn activate_selected_mic_one_click(&mut self) {
        if self.state.settings.selected_mic_id.is_none() {
            if let Some(def_mic) = self
                .capture_devices
                .iter()
                .find(|d| d.is_default && !d.is_virtual_cable)
                .or_else(|| self.capture_devices.first())
                .cloned()
            {
                self.state.settings.selected_mic_id = Some(def_mic.id);
                self.state.settings.selected_mic_name = Some(def_mic.name);
            }
        }
        let Some(mic_id) = self.state.settings.selected_mic_id.clone() else {
            let msg = self.t("No microphone detected", "لم يتم العثور على مايكروفون");
            self.toast(msg);
            return;
        };

        self.state.settings.injection_mode = InjectionModeSetting::NativeApo;
        self.state.settings.injection_enabled = true;
        self.engine.set_injection_mode(InjectionMode::NativeApo);
        self.engine.set_injection_enabled(true);
        self.engine.stop_virtual_cable_routing();

        let stage = if self.state.settings.apo_stage.is_empty() {
            "auto".to_string()
        } else {
            self.state.settings.apo_stage.clone()
        };

        let args = format!("install-and-attach --device-id \"{}\" --stage {}", mic_id, stage);
        match launch_installer_elevated(&args) {
            Ok(()) => {
                self.state.settings.setup_completed = true;
                self.state.settings.quick_setup_done = true;
                self.state.save();
                let msg = self.t(
                    "Activating mic APO — accept the Windows prompt",
                    "جارٍ تفعيل المايك — وافق على نافذة الصلاحية",
                );
                self.toast(msg);
                self.refresh_apo_status();
            }
            Err(e) => {
                self.toast(format!("APO activation failed: {e}"));
            }
        }
    }

    pub fn apply_vc_routing(&mut self) {
        if self.state.settings.injection_mode == InjectionModeSetting::VirtualCable
            && self.state.settings.injection_enabled
        {
            if let Err(e) = self.engine.start_virtual_cable_routing(
                self.state.settings.selected_mic_name.as_deref(),
                self.state.settings.selected_vb_cable_name.as_deref(),
            ) {
                self.toast(format!("VB-Cable error: {e}"));
            }
        } else {
            self.engine.stop_virtual_cable_routing();
        }
    }

    pub fn filtered_clips(&self) -> Vec<SoundClip> {
        let q = self.search_query.trim().to_ascii_lowercase();
        let playlist_ids: Option<&Vec<String>> = self.opened_playlist_id.as_ref().and_then(|pid| {
            self.state
                .boards
                .iter()
                .find(|b| &b.id == pid)
                .map(|b| &b.clip_ids)
        });

        let mut list: Vec<SoundClip> = self
            .state
            .clips
            .iter()
            .filter(|c| {
                if let Some(ids) = playlist_ids {
                    if !ids.contains(&c.id) {
                        return false;
                    }
                }

                if !q.is_empty() {
                    let in_name = c.name.to_ascii_lowercase().contains(&q);
                    let in_desc = c.description.to_ascii_lowercase().contains(&q);
                    let in_hk = c
                        .hotkey
                        .as_ref()
                        .map(|h| h.label.to_ascii_lowercase().contains(&q))
                        .unwrap_or(false);
                    if !in_name && !in_desc && !in_hk {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        match self.state.sort_mode {
            SortMode::NameAsc => {
                list.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            }
            SortMode::NameDesc => {
                list.sort_by(|a, b| b.name.to_ascii_lowercase().cmp(&a.name.to_ascii_lowercase()))
            }
            SortMode::DurationAsc => {
                list.sort_by_key(|c| c.duration_ms.unwrap_or(u64::MAX))
            }
            SortMode::Newest | SortMode::Category => {
                list.sort_by(|a, b| b.created_unix.cmp(&a.created_unix))
            }
        }
        list
    }

    pub fn play_clip_by_id(&mut self, id: &str) {
        let Some(clip) = self.state.clips.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        let req = PlayRequest {
            clip_id: clip.id.clone(),
            file_path: clip.file_path.clone(),
            trim_start_ms: clip.trim_start_ms,
            trim_end_ms: clip.trim_end_ms,
            volume_db: clip.volume_db,
            normalize: clip.is_normalized || self.state.settings.normalization_enabled,
            loop_single: self.state.settings.loop_single,
        };
        if let Err(e) = self.engine.play(req) {
            self.toast(format!("Playback failed: {e}"));
        }
    }

    pub fn toggle_play_pause(&mut self) {
        match self.engine.status() {
            PlaybackStatus::Playing | PlaybackStatus::Paused => self.engine.toggle_pause(),
            PlaybackStatus::Idle => {
                let clips = self.filtered_clips();
                if let Some(first) = clips.first() {
                    self.play_clip_by_id(&first.id);
                }
            }
        }
    }

    pub fn play_next_clip(&mut self) {
        let clips = self.filtered_clips();
        if clips.is_empty() {
            return;
        }
        let cur = self.engine.current_clip_id();
        let next_idx = match cur.and_then(|id| clips.iter().position(|c| c.id == id)) {
            Some(i) => (i + 1) % clips.len(),
            None => 0,
        };
        self.play_clip_by_id(&clips[next_idx].id);
    }

    pub fn play_previous_clip(&mut self) {
        let clips = self.filtered_clips();
        if clips.is_empty() {
            return;
        }
        let cur = self.engine.current_clip_id();
        let prev_idx = match cur.and_then(|id| clips.iter().position(|c| c.id == id)) {
            Some(0) | None => clips.len() - 1,
            Some(i) => i - 1,
        };
        self.play_clip_by_id(&clips[prev_idx].id);
    }

    pub fn import_files_via_dialog(&mut self) {
        let files = rfd::FileDialog::new()
            .add_filter(
                "Audio Files",
                &["mp3", "wav", "flac", "ogg", "m4a", "aac", "opus"],
            )
            .pick_files();
        if let Some(paths) = files {
            let count = self.import_paths(&paths);
            if count > 0 {
                self.toast(format!("Added {count} sound(s)"));
            }
        }
    }

    pub fn import_paths(&mut self, paths: &[std::path::PathBuf]) -> usize {
        let mut added = 0;
        let allowed = ["mp3", "wav", "flac", "ogg", "m4a", "aac"];
        for p in paths {
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !allowed.iter().any(|a| a.eq_ignore_ascii_case(ext)) {
                continue;
            }
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .to_string();
            let dur = probe_duration_ms(Path::new(p));
            let color_idx = (self.state.clips.len() + added) % CLIP_COLOR_PRESETS.len();
            let clip = SoundClip::new(
                name,
                p.to_string_lossy().to_string(),
                dur,
                CLIP_COLOR_PRESETS[color_idx],
            );
            let clip_id = clip.id.clone();
            self.state.clips.push(clip);

            // If viewing a playlist, add directly to it too
            if let Some(pl_id) = &self.opened_playlist_id {
                if let Some(b) = self.state.boards.iter_mut().find(|b| &b.id == pl_id) {
                    b.clip_ids.push(clip_id);
                }
            }
            added += 1;
        }
        if added > 0 {
            let new_paths: Vec<String> = paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            self.engine.warm_clip_prefixes(new_paths);
            self.resync_hotkeys();
            self.state.save();
        }
        added
    }

    pub fn resync_hotkeys(&self) {
        self.hotkeys.sync_bindings(
            &self.state.global_hotkeys,
            &self.state.clips,
            &self.state.settings,
        );
        self.sync_hotkey_nav_queue();
    }

    pub fn sync_hotkey_nav_queue(&self) {
        let ordered = self.filtered_clips();
        self.hotkeys.sync_nav_queue(&ordered, &self.state.settings);
    }

    pub fn delete_clips(&mut self, ids: &HashSet<String>) {
        if let Some(cur) = self.engine.current_clip_id() {
            if ids.contains(&cur) {
                self.engine.stop();
            }
        }
        self.state.clips.retain(|c| !ids.contains(&c.id));
        for b in &mut self.state.boards {
            b.clip_ids.retain(|id| !ids.contains(id));
        }
        self.selected_clip_ids.retain(|id| !ids.contains(id));
        self.resync_hotkeys();
        self.state.save();
        let msg = if self.lang().is_ar() {
            crate::arabic::shape_for_egui(&format!("تم حذف {} مقطع صوتي", ids.len()))
        } else {
            format!("Deleted {} sound(s)", ids.len())
        };
        self.toast(msg);
    }

    pub fn open_edit_dialog(&mut self, id: &str) {
        if let Some(c) = self.state.clips.iter().find(|c| c.id == id) {
            self.edit_clip = Some(EditClipModal {
                clip_id: c.id.clone(),
                name: c.name.clone(),
                description: c.description.clone(),
                emoji: c.emoji.clone(),
                color_rgb: c.color_rgb,
                use_custom_color: c.use_custom_color,
                volume_db: c.volume_db,
                is_normalized: c.is_normalized,
            });
        }
    }

    pub fn open_trimmer(&mut self, id: &str) {
        let Some(c) = self.state.clips.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        match self.engine.probe_waveform(&c.file_path, 180) {
            Ok((duration_ms, waveform_peaks)) => {
                let dur = duration_ms.max(1);
                let start = (c.trim_start_ms as f32 / dur as f32).clamp(0.0, 0.96);
                let end = if c.trim_end_ms > 0 {
                    (c.trim_end_ms as f32 / dur as f32).clamp((start + 0.02).min(0.99), 1.0)
                } else {
                    1.0
                };
                self.trimmer = Some(TrimmerModal {
                    clip_id: c.id,
                    clip_name: c.name,
                    file_path: c.file_path,
                    duration_ms,
                    waveform: waveform_peaks,
                    trim_start: start,
                    trim_end: end,
                    previewing: false,
                    error: None,
                });
            }
            Err(e) => {
                self.trimmer = Some(TrimmerModal {
                    clip_id: c.id,
                    clip_name: c.name,
                    file_path: c.file_path,
                    duration_ms: 0,
                    waveform: Vec::new(),
                    trim_start: 0.0,
                    trim_end: 1.0,
                    previewing: false,
                    error: Some(format!("Could not decode audio: {e}")),
                });
            }
        }
    }

    pub fn set_clip_hotkey(&mut self, clip_id: &str, combo: Option<HotkeyCombo>) {
        if let Some(c) = self.state.clips.iter_mut().find(|c| c.id == clip_id) {
            c.hotkey = combo;
        }
        self.resync_hotkeys();
        self.state.save();
    }

    pub fn set_media_hotkey(&mut self, kind: MediaHotkeyKind, combo: Option<HotkeyCombo>) {
        match kind {
            MediaHotkeyKind::PlayPause => self.state.global_hotkeys.play_pause = combo,
            MediaHotkeyKind::StopAll => self.state.global_hotkeys.stop_all = combo,
            MediaHotkeyKind::NextClip => self.state.global_hotkeys.next_clip = combo,
            MediaHotkeyKind::PreviousClip => self.state.global_hotkeys.previous_clip = combo,
            MediaHotkeyKind::MonitorVolumeUp => self.state.global_hotkeys.monitor_volume_up = combo,
            MediaHotkeyKind::MonitorVolumeDown => {
                self.state.global_hotkeys.monitor_volume_down = combo
            }
            MediaHotkeyKind::StreamVolumeUp => self.state.global_hotkeys.stream_volume_up = combo,
            MediaHotkeyKind::StreamVolumeDown => {
                self.state.global_hotkeys.stream_volume_down = combo
            }
        }
        self.resync_hotkeys();
        self.state.save();
    }

    pub fn toggle_mini_mode(&mut self, ctx: &egui::Context) {
        self.is_mini_mode = !self.is_mini_mode;
        if self.is_mini_mode {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(320.0, 118.0)));
            self.apply_mini_window_size(ctx);
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.mini_always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }));
        } else {
            self.mini_show_opacity = false;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(860.0, 560.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1120.0, 720.0)));
        }
    }

    pub fn apply_mini_window_size(&self, ctx: &egui::Context) {
        let mut h = 128.0_f32;
        if self.mini_show_opacity {
            h += 28.0;
        }
        if self.mini_deck_expanded {
            let rows = ((self.state.clips.len() + 1) / 2).clamp(1, 4) as f32;
            h += 44.0 + rows * 34.0;
        }
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(344.0, h)));
    }

    pub fn reset_settings_to_defaults(&mut self) {
        let old_mirrors = self.state.settings.extra_mirror_names.clone();
        for name in &old_mirrors {
            self.engine.remove_mirror_device(name);
        }
        let lang = self.state.settings.language;
        let chosen = self.state.settings.language_chosen;
        let qs_done = self.state.settings.quick_setup_done;
        self.state.settings = AudioSettings::default();
        self.state.settings.language = lang;
        self.state.settings.language_chosen = chosen;
        self.state.settings.quick_setup_done = qs_done;
        self.engine.set_stream_volume(self.state.settings.stream_volume);
        self.engine.set_monitor_volume(self.state.settings.monitor_volume);
        self.engine.set_mic_gain(self.state.settings.mic_gain);
        self.engine.set_injection_mode(InjectionMode::NativeApo);
        self.engine.set_mirror_all_pc_audio(true);
        self.engine.stop_virtual_cable_routing();
        self.state.save();
        let msg = self.t("Settings reset to defaults", "تمت إعادة الإعدادات للوضع الافتراضي");
        self.toast(msg);
    }

    fn process_global_hotkeys(&mut self) {
        // Pause Win32 RegisterHotKey registrations while capturing a new shortcut so
        // pressing an existing shortcut captures cleanly instead of triggering playback.
        self.hotkeys.set_paused(self.hotkey_capture.is_some());

        let failed = self.hotkeys.take_failed_registrations();
        if !failed.is_empty() {
            let joined = failed.join(", ");
            let msg = if self.lang().is_ar() {
                crate::arabic::shape_for_egui(&format!(
                    "تعذر تسجيل الاختصار (مستخدم من نظام أو برنامج آخر): {}",
                    joined
                ))
            } else {
                format!("Hotkey already in use by Windows or another app: {}", joined)
            };
            self.toast(msg);
        }

        // Playback/stop/next/prev actions ALREADY executed directly on the audio engine inside
        // WM_HOTKEY (<1ms even when minimized!). Here we persist volume hotkey adjustments.
        for action in self.hotkeys.poll_actions() {
            match action {
                HotkeyAction::MonitorVolumeUp => {
                    self.state.settings.monitor_volume =
                        (self.state.settings.monitor_volume + 0.1).min(1.5);
                    self.engine
                        .set_monitor_volume(self.state.settings.monitor_volume);
                    self.state.save();
                }
                HotkeyAction::MonitorVolumeDown => {
                    self.state.settings.monitor_volume =
                        (self.state.settings.monitor_volume - 0.1).max(0.0);
                    self.engine
                        .set_monitor_volume(self.state.settings.monitor_volume);
                    self.state.save();
                }
                HotkeyAction::StreamVolumeUp => {
                    self.state.settings.stream_volume =
                        (self.state.settings.stream_volume + 0.1).min(1.5);
                    self.engine
                        .set_stream_volume(self.state.settings.stream_volume);
                    self.state.save();
                }
                HotkeyAction::StreamVolumeDown => {
                    self.state.settings.stream_volume =
                        (self.state.settings.stream_volume - 0.1).max(0.0);
                    self.engine
                        .set_stream_volume(self.state.settings.stream_volume);
                    self.state.save();
                }
                HotkeyAction::PlayPause
                | HotkeyAction::StopAll
                | HotkeyAction::NextClip
                | HotkeyAction::PreviousClip
                | HotkeyAction::TriggerClip(_) => {}
            }
        }
    }
}

impl eframe::App for SongSpreadApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.is_mini_mode {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            let bg = self.theme().background;
            [
                bg.r() as f32 / 255.0,
                bg.g() as f32 / 255.0,
                bg.b() as f32 / 255.0,
                1.0,
            ]
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply theme visuals ONLY when theme changes (never dirty egui every frame!)
        if self.applied_theme != Some(self.state.theme) {
            self.theme().apply_to_ctx(ctx);
            self.applied_theme = Some(self.state.theme);
        }

        // 1. Handle global hotkey events & long-track seamless loop restarts
        if self.last_nav_queue_key.0 != self.opened_playlist_id
            || self.last_nav_queue_key.1 != self.state.sort_mode
            || self.last_nav_queue_key.2 != self.search_query
        {
            self.last_nav_queue_key = (
                self.opened_playlist_id.clone(),
                self.state.sort_mode,
                self.search_query.clone(),
            );
            self.sync_hotkey_nav_queue();
        }
        self.process_global_hotkeys();
        self.engine.service_background_tasks();

        // 2. Handle drag-and-drop audio files
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            let n = self.import_paths(&dropped);
            if n > 0 {
                self.toast(format!("Dropped & added {n} sound(s)"));
            }
        }

        // 3. Smooth live audio peak metering (fast attack, exponential decay with clean zero snap)
        let (mic_raw, mon_raw, st_raw) = self.engine.take_peaks();
        let decay = |cur: f32, raw: f32| -> f32 {
            if raw > cur {
                raw
            } else {
                let d = cur * 0.84;
                if d < 0.002 { 0.0 } else { d }
            }
        };
        self.mic_peak = decay(self.mic_peak, mic_raw);
        self.monitor_peak = decay(self.monitor_peak, mon_raw);
        self.stream_peak = decay(self.stream_peak, st_raw);

        // 4. Refresh APO heartbeat status + monitor stream watchdog every 2 seconds
        if !crate::demo::is_demo() && self.last_status_poll.elapsed() >= Duration::from_secs(2) {
            self.last_status_poll = Instant::now();
            self.engine.ensure_monitor_stream_alive();
            self.refresh_apo_status();

            // Reclaim one-time OpenGL shader-compiler startup pages (e.g. NVIDIA nvgpucomp64.dll)
            // 2 seconds after launch so resident RAM stays ultra-lean (<35 MB)!
            if !self.startup_mem_trimmed && self.started_at.elapsed() >= Duration::from_secs(2) {
                self.startup_mem_trimmed = true;
                trim_process_working_set();
            }

            // Automatic background update checks:
            // - First check 3s after launch
            // - Retry after 60s if offline/failed on boot
            // - Periodic re-check every 15 minutes while open so long sessions get notified promptly!
            let should_check = match self.last_update_check {
                None => self.started_at.elapsed() >= Duration::from_secs(3),
                Some(t) => {
                    let interval = if self
                        .updater
                        .last_check_failed
                        .load(std::sync::atomic::Ordering::Relaxed)
                    {
                        Duration::from_secs(60)
                    } else {
                        Duration::from_secs(15 * 60)
                    };
                    t.elapsed() >= interval
                }
            };
            if should_check && !self.updater.is_busy() {
                self.last_update_check = Some(Instant::now());
                self.updater.check_for_updates(ctx.clone(), true);
            }
        }

        // If the downloaded installer has launched in silent /AUTOUPDATE mode, close cleanly now
        if matches!(self.updater.state(), UpdateState::ReadyToExit) {
            self.state.save();
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if let Some(err) = self.engine.take_last_error() {
            self.toast(err);
        }

        // 5. Render Mini-Mode or Full Desktop UI
        if self.is_mini_mode {
            show_floating_mini_player(self, ctx);
        } else {
            show_title_bar(self, ctx);
            show_bottom_player(self, ctx);
            show_sidebar(self, ctx);

            // Detect navigation changes and trigger soft page entrance animation
            let cur_nav_key = (self.nav, self.opened_playlist_id.clone());
            if cur_nav_key != self.last_nav_key {
                self.last_nav_key = cur_nav_key;
                self.nav_changed_at = Instant::now();
            }
            let (page_alpha, page_y_slide) =
                entrance_transition(ctx, self.nav_changed_at, 0.21, 10.0);

            // Track modal open edge for soft modal fade + glide entrance
            let any_modal_now = !self.state.settings.language_chosen
                || !self.state.settings.quick_setup_done
                || self.edit_clip.is_some()
                || self.show_new_playlist_dialog
                || self.hotkey_capture.is_some()
                || self.show_mixer_dialog
                || self.trimmer.is_some();
            if any_modal_now && !self.was_modal_open {
                self.modal_opened_at = Instant::now();
            }
            self.was_modal_open = any_modal_now;

            let bg = self.theme().background;
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(bg))
                .show(ctx, |ui| {
                    show_update_banner(self, ui, ctx);
                    ui.multiply_opacity(page_alpha);
                    if page_y_slide > 0.1 {
                        ui.add_space(page_y_slide);
                    }
                    match self.nav {
                        NavTab::AllSounds => show_soundboard(self, ui),
                        NavTab::Playlists => show_playlists(self, ui),
                        NavTab::Hotkeys => show_hotkeys(self, ui),
                        NavTab::Settings => show_settings(self, ui),
                    }
                });

            // Global Fullscreen toggle (F11) & Esc to exit fullscreen when no modal is open
            if !ctx.wants_keyboard_input() && self.hotkey_capture.is_none() {
                let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_fs));
                } else if is_fs
                    && !any_modal_now
                    && ctx.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                }
            }

            // Keyboard shortcuts (Delete selected clips, F2 to rename selected clip)
            if !ctx.wants_keyboard_input()
                && self.edit_clip.is_none()
                && self.trimmer.is_none()
                && self.hotkey_capture.is_none()
                && !self.show_new_playlist_dialog
                && self.state.settings.language_chosen
                && self.nav == NavTab::AllSounds
            {
                if !self.selected_clip_ids.is_empty() && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
                    let ids = self.selected_clip_ids.clone();
                    self.delete_clips(&ids);
                } else if self.selected_clip_ids.len() == 1
                    && ctx.input(|i| i.key_pressed(egui::Key::F2))
                {
                    if let Some(id) = self.selected_clip_ids.iter().next().cloned() {
                        self.open_edit_dialog(&id);
                    }
                }
            }

            // Modals (backdrop scrim renders in show_modals at Order::Middle; windows at Order::Foreground)
            show_modals(self, ctx);
            show_trimmer_modal(self, ctx);
            if self.state.settings.language_chosen
                && self.state.settings.quick_setup_done
                && self.updater.should_show_modal()
            {
                show_update_notification_modal(self, ctx);
            }

            // Drag-over visual hint
            let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
            if hovering_files {
                let theme = self.theme();
                let drop_txt = self.t(
                    "Drop audio files to add to SongSpread",
                    "أفلت الملفات الصوتية هنا لإضافتها إلى البرنامج",
                );
                egui::Area::new(egui::Id::new("drop_overlay"))
                    .order(egui::Order::Tooltip)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(15, 15, 26, 228))
                            .stroke(Stroke::new(2.0_f32, theme.primary))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(egui::Margin::same(28.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(drop_txt)
                                        .size(18.0)
                                        .strong()
                                        .color(theme.primary),
                                );
                            });
                    });
            }

            // Floating Confirmation Toast (soft slide-up fade-in & slide-down fade-out!)
            if let Some((msg, at)) = self.toast_msg.clone() {
                let total_s = 3.0_f32;
                let elapsed_s = at.elapsed().as_secs_f32();
                if elapsed_s < total_s {
                    let theme = self.theme();
                    let (t_alpha, t_y) = toast_transition(ctx, elapsed_s, total_s);
                    egui::Area::new(egui::Id::new("toast_area"))
                        .order(egui::Order::Tooltip)
                        .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -82.0 + t_y))
                        .show(ctx, |ui| {
                            ui.multiply_opacity(t_alpha);
                            egui::Frame::none()
                                .fill(theme.surface)
                                .stroke(Stroke::new(1.0_f32, theme.border_active))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let (dr, _) = ui.allocate_exact_size(
                                            Vec2::splat(16.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            dr.center(),
                                            8.0,
                                            theme.primary_subtle,
                                        );
                                        ui.painter().text(
                                            dr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "✓",
                                            egui::FontId::proportional(10.0),
                                            theme.primary_light,
                                        );
                                        ui.label(
                                            RichText::new(msg)
                                                .size(12.5)
                                                .color(theme.text_primary),
                                        );
                                    });
                                });
                        });
                } else {
                    self.toast_msg = None;
                }
            }
        }

        // Adaptive ultra-low-power repaint cadence:
        // - Minimized: 0.5 Hz (2000ms) -> 0.0% CPU even while playing audio (WASAPI runs independently!)
        // - Active page/modal/toast transition: 60 FPS (16ms) for ~220ms only
        // - Playing / visible audio meters: smooth 20 FPS (50ms) -> 3x lower CPU & GPU vs 60 FPS!
        // - Idle: 0.67 Hz (1500ms) -> 0.0% CPU (wakes instantaneously on any mouse/keyboard input!)
        let is_minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        let is_playing_or_loading =
            self.engine.status() == PlaybackStatus::Playing || self.engine.is_loading();

        // When playback finishes/stops, reclaim temporary heap working set cleanly (throttled)
        if self.was_playing && !is_playing_or_loading {
            if self.last_mem_trim.elapsed() >= Duration::from_secs(5) {
                self.last_mem_trim = Instant::now();
                trim_process_working_set();
            }
        }
        self.was_playing = is_playing_or_loading;

        let meters_visible = self.show_mixer_dialog
            || (!self.is_mini_mode
                && self.nav == NavTab::Settings
                && self.settings_tab == 0);
        let meters_active = meters_visible
            && (self.mic_peak > 0.008 || self.monitor_peak > 0.008 || self.stream_peak > 0.008);
        let anim_in_flight = self.nav_changed_at.elapsed() < Duration::from_millis(280)
            || self.settings_tab_changed_at.elapsed() < Duration::from_millis(280)
            || self.hotkeys_tab_changed_at.elapsed() < Duration::from_millis(280)
            || self.modal_opened_at.elapsed() < Duration::from_millis(280);

        let updater_active = self.updater.is_busy();
        if is_minimized {
            ctx.request_repaint_after(Duration::from_millis(2000));
        } else if anim_in_flight || self.toast_msg.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if is_playing_or_loading || meters_active || updater_active {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else {
            ctx.request_repaint_after(Duration::from_millis(1500));
        }
    }
}

/// Non-intrusive top strip shown when a newer GitHub release is available or downloading.
fn show_update_banner(app: &mut SongSpreadApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    if app.updater.banner_dismissed {
        return;
    }
    let state = app.updater.state();
    match state {
        UpdateState::Available(info) => {
            let theme = app.theme();
            let lang = app.lang();
            egui::Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0_f32, theme.primary))
                .inner_margin(egui::Margin::symmetric(16.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let msg = if lang.is_ar() {
                            crate::arabic::shape_for_egui(&format!(
                                "يتوفر تحديث جديد SongSpread v{} — تثبيت فوري داخل التطبيق",
                                info.version
                            ))
                        } else {
                            format!(
                                "Update available: SongSpread v{} — Seamless in-app install",
                                info.version
                            )
                        };
                        ui.label(
                            RichText::new(msg)
                                .size(12.5)
                                .strong()
                                .color(theme.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let later = tr(lang, "Later", "لاحقاً");
                            if crate::ui::widgets::secondary_btn(ui, &later, 68.0, &theme).clicked()
                            {
                                app.updater.banner_dismissed = true;
                            }
                            let now_lbl = tr(lang, "Update now", "تحديث الآن");
                            if crate::ui::widgets::primary_btn(ui, &now_lbl, 108.0, &theme)
                                .clicked()
                            {
                                app.updater.download_and_install(info.clone(), ctx.clone());
                            }
                        });
                    });
                });
        }
        UpdateState::Downloading {
            info,
            downloaded,
            total,
        } => {
            let theme = app.theme();
            let lang = app.lang();
            let frac = if total > 0 {
                (downloaded as f32 / total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
            let tot_mb = total as f64 / (1024.0 * 1024.0);
            egui::Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0_f32, theme.primary))
                .inner_margin(egui::Margin::symmetric(16.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let lbl = if lang.is_ar() {
                            crate::arabic::shape_for_egui(&format!(
                                "جارٍ تنزيل التحديث v{} ({:.1} / {:.1} MB)...",
                                info.version, dl_mb, tot_mb
                            ))
                        } else {
                            format!(
                                "Downloading v{} ({:.1} / {:.1} MB)...",
                                info.version, dl_mb, tot_mb
                            )
                        };
                        ui.label(RichText::new(lbl).size(12.0).color(theme.text_primary));
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(180.0)
                                .show_percentage(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let cancel_lbl = tr(lang, "Cancel", "إلغاء");
                            if crate::ui::widgets::secondary_btn(ui, &cancel_lbl, 70.0, &theme)
                                .clicked()
                            {
                                app.updater.cancel_download();
                            }
                        });
                    });
                });
        }
        UpdateState::Installing { version } => {
            let theme = app.theme();
            let lang = app.lang();
            egui::Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0_f32, theme.success))
                .inner_margin(egui::Margin::symmetric(16.0, 8.0))
                .show(ui, |ui| {
                    let lbl = if lang.is_ar() {
                        crate::arabic::shape_for_egui(&format!(
                            "جارٍ تثبيت الإصدار v{} وإعادة التشغيل تلقائياً...",
                            version
                        ))
                    } else {
                        format!("Installing v{version} and restarting automatically...")
                    };
                    ui.label(RichText::new(lbl).size(12.5).strong().color(theme.success));
                });
        }
        _ => {
            // If APO is attached to multiple mics simultaneously (causes muffled/comb-filtered audio!)
            // or a newer songspread_apo.dll is ready, offer a 1-click fix/upgrade banner.
            let has_dup_mic = app.apo_status.extra_attached_mics > 0;
            if (has_dup_mic || app.apo_status.dll_update_available) && !app.apo_dll_banner_dismissed
            {
                let theme = app.theme();
                let lang = app.lang();
                let border_col = if has_dup_mic {
                    theme.warning
                } else {
                    theme.primary
                };
                egui::Frame::none()
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, border_col))
                    .inner_margin(egui::Margin::symmetric(16.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let msg = if has_dup_mic {
                                tr(
                                    lang,
                                    "Duplicate APO detected on another mic (causes muffled audio) — click Fix to clean it up",
                                    "تم اكتشاف تفعيل مزدوج على مايك آخر (يسبب كتم/خنق الصوت) — اضغط إصلاح للتنظيف فوراً",
                                )
                            } else {
                                tr(
                                    lang,
                                    "Audio engine quality upgrade ready — click Apply to update the mic driver",
                                    "يتوفر تحديث لتحسين جودة محرك الصوت — اضغط تطبيق لتحديث محرك المايك",
                                )
                            };
                            ui.label(
                                RichText::new(msg)
                                    .size(12.5)
                                    .strong()
                                    .color(theme.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let later = tr(lang, "Later", "لاحقاً");
                                if crate::ui::widgets::secondary_btn(ui, &later, 68.0, &theme)
                                    .clicked()
                                {
                                    app.apo_dll_banner_dismissed = true;
                                }
                                let apply_lbl = if has_dup_mic {
                                    tr(lang, "Fix now", "إصلاح الآن")
                                } else {
                                    tr(lang, "Apply", "تطبيق")
                                };
                                if crate::ui::widgets::primary_btn(ui, &apply_lbl, 96.0, &theme)
                                    .clicked()
                                {
                                    app.activate_selected_mic_one_click();
                                }
                            });
                        });
                    });
            }
        }
    }
}

/// Prominent in-app update notification modal shown automatically whenever a newer release
/// is published on GitHub (includes version badge, changelog excerpt, live progress bar,
/// and 1-click seamless silent install + relaunch).
fn show_update_notification_modal(app: &mut SongSpreadApp, ctx: &egui::Context) {
    let theme = app.theme();
    let lang = app.lang();
    let state = app.updater.state();

    // Backdrop scrim
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("update_modal_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(150));
        });

    egui::Window::new("Update Available")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(440.0, 250.0))
        .title_bar(false)
        .frame(
            egui::Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.5_f32, theme.primary))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::same(22.0)),
        )
        .show(ctx, |ui| match state {
            UpdateState::Available(info) => {
                ui.horizontal(|ui| {
                    crate::ui::widgets::draw_logo_icon(ui, 26.0, theme.primary);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        let title = tr(lang, "Update available", "يتوفر تحديث جديد");
                        ui.label(
                            RichText::new(title)
                                .size(16.0)
                                .strong()
                                .color(theme.text_primary),
                        );
                        let size_mb = info.size_bytes as f64 / (1024.0 * 1024.0);
                        let sub = format!(
                            "SongSpread v{}  ->  v{}  ({:.1} MB)",
                            crate::updater::CURRENT_VERSION,
                            info.version,
                            size_mb
                        );
                        ui.label(RichText::new(sub).size(11.5).color(theme.primary_light));
                    });
                });

                ui.add_space(12.0);

                // Clean concise release-notes excerpt
                let excerpt = extract_short_notes(&info.notes, lang.is_ar());
                egui::Frame::none()
                    .fill(theme.background)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(376.0);
                        ui.set_min_height(86.0);
                        egui::ScrollArea::vertical()
                            .max_height(104.0)
                            .show(ui, |ui| {
                                let txt = if lang.is_ar() {
                                    crate::arabic::shape_for_egui(&excerpt)
                                } else {
                                    excerpt
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(txt).size(11.5).color(theme.text_secondary),
                                    )
                                    .wrap(),
                                );
                            });
                    });

                ui.add_space(14.0);

                ui.horizontal(|ui| {
                    let hint = tr(
                        lang,
                        "Installs automatically and restarts.",
                        "يثبت تلقائياً ويعيد تشغيل البرنامج.",
                    );
                    ui.label(RichText::new(hint).size(10.5).color(theme.text_hint));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let now_lbl = tr(lang, "Update now", "تحديث الآن");
                        if crate::ui::widgets::primary_btn(ui, &now_lbl, 118.0, &theme).clicked() {
                            app.updater.download_and_install(info.clone(), ctx.clone());
                        }
                        ui.add_space(6.0);
                        let later_lbl = tr(lang, "Later", "لاحقاً");
                        if crate::ui::widgets::secondary_btn(ui, &later_lbl, 76.0, &theme).clicked()
                        {
                            app.updater.dismiss_modal();
                        }
                    });
                });
            }
            UpdateState::Downloading {
                info,
                downloaded,
                total,
            } => {
                let frac = if total > 0 {
                    (downloaded as f32 / total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
                let tot_mb = total as f64 / (1024.0 * 1024.0);

                ui.horizontal(|ui| {
                    crate::ui::widgets::draw_logo_icon(ui, 26.0, theme.primary);
                    ui.add_space(10.0);
                    let title = if lang.is_ar() {
                        crate::arabic::shape_for_egui(&format!(
                            "جارٍ تنزيل التحديث v{}...",
                            info.version
                        ))
                    } else {
                        format!("Downloading SongSpread v{}...", info.version)
                    };
                    ui.label(
                        RichText::new(title)
                            .size(15.0)
                            .strong()
                            .color(theme.text_primary),
                    );
                });

                ui.add_space(22.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_width(396.0)
                        .desired_height(20.0)
                        .show_percentage(),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{:.2} / {:.2} MB", dl_mb, tot_mb))
                        .monospace()
                        .size(11.5)
                        .color(theme.text_secondary),
                );
                ui.add_space(18.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let cancel_lbl = tr(lang, "Cancel", "إلغاء");
                    if crate::ui::widgets::secondary_btn(ui, &cancel_lbl, 86.0, &theme).clicked() {
                        app.updater.cancel_download();
                    }
                });
            }
            UpdateState::Installing { version } => {
                ui.vertical_centered(|ui| {
                    ui.add_space(28.0);
                    crate::ui::widgets::draw_logo_icon(ui, 32.0, theme.success);
                    ui.add_space(14.0);
                    let lbl = if lang.is_ar() {
                        crate::arabic::shape_for_egui(&format!(
                            "جارٍ تثبيت الإصدار v{} وإعادة التشغيل تلقائياً...",
                            version
                        ))
                    } else {
                        format!("Installing v{version} and restarting automatically...")
                    };
                    ui.label(RichText::new(lbl).size(14.0).strong().color(theme.success));
                });
            }
            _ => {}
        });
}

fn extract_short_notes(body: &str, prefer_ar: bool) -> String {
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("- ") || l.starts_with("* "))
        .collect();
    let has_arabic = |s: &str| s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
    let picked: Vec<String> = lines
        .iter()
        .copied()
        .filter(|l| if prefer_ar { has_arabic(l) } else { !has_arabic(l) })
        .take(4)
        .map(|l| l.replace("**", ""))
        .collect();
    if !picked.is_empty() {
        return picked.join("\n");
    }
    if prefer_ar {
        "تحسينات في الأداء وجودة الصوت وإصلاحات عامة.".to_string()
    } else {
        "Performance improvements, audio quality upgrades, and bug fixes.".to_string()
    }
}

/// Ask Windows to reclaim cold one-time startup pages (such as OpenGL shader compiler DLLs)
/// from the working set without affecting active audio or UI responsiveness.
fn trim_process_working_set() {
    unsafe {
        let proc = windows::Win32::System::Threading::GetCurrentProcess();
        let _ = windows::Win32::System::ProcessStatus::K32EmptyWorkingSet(proc);
    }
}
