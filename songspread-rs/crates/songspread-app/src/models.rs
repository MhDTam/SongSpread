use std::collections::HashMap;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::i18n::{tr, AppLanguage};
use crate::theme::AppThemeType;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HotkeyCombo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Windows Virtual-Key code (e.g. 0x70 = F1, 0x41 = 'A', 0x60 = Numpad0).
    pub vk_code: u32,
    pub label: String,
}

impl HotkeyCombo {
    pub fn format_label(ctrl: bool, alt: bool, shift: bool, win: bool, key_name: &str) -> String {
        let mut parts = Vec::new();
        if ctrl {
            parts.push("Ctrl");
        }
        if alt {
            parts.push("Alt");
        }
        if shift {
            parts.push("Shift");
        }
        if win {
            parts.push("Win");
        }
        parts.push(key_name);
        parts.join(" + ")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundClip {
    pub id: String,
    pub name: String,
    pub file_path: String,
    pub description: String,
    pub color_rgb: u32,
    #[serde(default)]
    pub use_custom_color: bool,
    pub emoji: String,
    pub hotkey: Option<HotkeyCombo>,
    pub trim_start_ms: u64,
    pub trim_end_ms: u64,
    pub volume_db: f32,
    pub is_normalized: bool,
    pub category: String,
    pub duration_ms: Option<u64>,
    pub created_unix: u64,
}

impl SoundClip {
    pub fn new(name: String, file_path: String, duration_ms: Option<u64>, color_rgb: u32) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            file_path,
            description: String::new(),
            color_rgb,
            use_custom_color: false,
            emoji: String::new(),
            hotkey: None,
            trim_start_ms: 0,
            trim_end_ms: 0,
            volume_db: 0.0,
            is_normalized: false,
            category: "All Sounds".to_string(),
            duration_ms,
            created_unix: now,
        }
    }

    pub fn formatted_duration(&self) -> String {
        let Some(dur) = self.duration_ms else {
            return "--:--".to_string();
        };
        let end = if self.trim_end_ms > 0 {
            self.trim_end_ms.min(dur)
        } else {
            dur
        };
        let eff = end.saturating_sub(self.trim_start_ms);
        let total_secs = (eff + 500) / 1000;
        format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Soundboard {
    pub id: String,
    pub name: String,
    pub clip_ids: Vec<String>,
    pub is_default: bool,
}

impl Soundboard {
    pub fn new(name: String, is_default: bool) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            clip_ids: Vec::new(),
            is_default,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GlobalHotkeys {
    pub play_pause: Option<HotkeyCombo>,
    pub next_clip: Option<HotkeyCombo>,
    pub previous_clip: Option<HotkeyCombo>,
    pub monitor_volume_up: Option<HotkeyCombo>,
    pub monitor_volume_down: Option<HotkeyCombo>,
    pub stream_volume_up: Option<HotkeyCombo>,
    pub stream_volume_down: Option<HotkeyCombo>,
    pub stop_all: Option<HotkeyCombo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InjectionModeSetting {
    NativeApo,
    VirtualCable,
}

impl Default for InjectionModeSetting {
    fn default() -> Self {
        Self::NativeApo
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackModeSetting {
    Interrupt,
    Overlap,
}

impl Default for PlaybackModeSetting {
    fn default() -> Self {
        Self::Interrupt
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSettings {
    pub stream_volume: f32,
    pub monitor_volume: f32,
    pub mic_gain: f32,
    pub monitor_enabled: bool,
    pub injection_enabled: bool,
    pub injection_mode: InjectionModeSetting,
    /// "auto", "lfx", "mfx", "sfx", or "efx"
    pub apo_stage: String,
    pub selected_mic_id: Option<String>,
    pub selected_mic_name: Option<String>,
    pub selected_monitor_name: Option<String>,
    pub selected_vb_cable_name: Option<String>,
    pub extra_mirror_names: Vec<String>,
    pub extra_mirror_volumes: HashMap<String, f32>,
    #[serde(default = "default_true")]
    pub mirror_all_pc_audio: bool,
    pub playback_mode: PlaybackModeSetting,
    pub normalization_enabled: bool,
    pub loop_single: bool,
    pub mini_player_opacity: f32,
    pub setup_completed: bool,
    #[serde(default)]
    pub quick_setup_done: bool,
    #[serde(default)]
    pub language: AppLanguage,
    #[serde(default)]
    pub language_chosen: bool,
    /// Automatically bind keyboard hardware media keys (Play/Pause, Stop, Next, Prev) to SongSpread.
    #[serde(default = "default_true")]
    pub hardware_media_keys: bool,
    /// Optional legacy VB-Cable routing mode (disabled by default; Native APO is primary).
    #[serde(default)]
    pub vb_cable_enabled: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            stream_volume: 0.8,
            monitor_volume: 0.8,
            mic_gain: 1.0,
            monitor_enabled: true,
            injection_enabled: true,
            injection_mode: InjectionModeSetting::NativeApo,
            apo_stage: "auto".to_string(),
            selected_mic_id: None,
            selected_mic_name: None,
            selected_monitor_name: None,
            selected_vb_cable_name: None,
            extra_mirror_names: Vec::new(),
            extra_mirror_volumes: HashMap::new(),
            mirror_all_pc_audio: true,
            playback_mode: PlaybackModeSetting::Interrupt,
            normalization_enabled: false,
            loop_single: false,
            mini_player_opacity: 0.88,
            setup_completed: false,
            quick_setup_done: false,
            language: AppLanguage::En,
            language_chosen: false,
            hardware_media_keys: true,
            vb_cable_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    List,
    Grid,
}

impl Default for ViewMode {
    fn default() -> Self {
        Self::List
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortMode {
    NameAsc,
    NameDesc,
    DurationAsc,
    Newest,
    Category,
}

impl Default for SortMode {
    fn default() -> Self {
        Self::NameAsc
    }
}

impl SortMode {
    pub fn label_i18n(self, lang: AppLanguage) -> String {
        match self {
            Self::NameAsc => tr(lang, "Name (A-Z)", "الاسم (أ-ي)"),
            Self::NameDesc => tr(lang, "Name (Z-A)", "الاسم (ي-أ)"),
            Self::DurationAsc => tr(lang, "Duration", "المدة"),
            Self::Newest | Self::Category => tr(lang, "Newest First", "الأحدث أولاً"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedState {
    pub theme: AppThemeType,
    pub view_mode: ViewMode,
    pub sort_mode: SortMode,
    pub settings: AudioSettings,
    pub global_hotkeys: GlobalHotkeys,
    pub clips: Vec<SoundClip>,
    pub boards: Vec<Soundboard>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            theme: AppThemeType::DarkGold,
            view_mode: ViewMode::List,
            sort_mode: SortMode::NameAsc,
            settings: AudioSettings::default(),
            global_hotkeys: GlobalHotkeys::default(),
            clips: Vec::new(),
            boards: vec![
                Soundboard::new("Gaming & Memes".to_string(), true),
                Soundboard::new("Stream Highlights".to_string(), false),
            ],
        }
    }
}

impl PersistedState {
    pub fn storage_path() -> PathBuf {
        if let Some(dirs) = ProjectDirs::from("com", "SongSpread", "SongSpreadRust") {
            let dir = dirs.config_dir();
            let _ = std::fs::create_dir_all(dir);
            return dir.join("state_v2.json");
        }
        PathBuf::from("songspread_state_v2.json")
    }

    pub fn load() -> Self {
        if crate::demo::is_demo() {
            return crate::demo::build_demo_state();
        }
        let path = Self::storage_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<Self>(&raw) {
                return parsed;
            }
        }
        let mut fresh = Self::default();
        if fresh.try_migrate_from_v1() {
            fresh.save();
        }
        fresh
    }

    /// Seamlessly import sound clips from a previous v1.0.0 Flutter installation if present.
    fn try_migrate_from_v1(&mut self) -> bool {
        #[derive(Deserialize)]
        struct V1Clip {
            id: Option<String>,
            name: String,
            #[serde(rename = "filePath")]
            file_path: String,
            description: Option<String>,
            color: Option<u32>,
            emoji: Option<String>,
            #[serde(rename = "trimStartMs", default)]
            trim_start_ms: u64,
            #[serde(rename = "trimEndMs", default)]
            trim_end_ms: u64,
            #[serde(rename = "volumeDb", default)]
            volume_db: f32,
            #[serde(rename = "isNormalized", default)]
            is_normalized: bool,
            #[serde(rename = "durationMs")]
            duration_ms: Option<u64>,
        }

        let Ok(appdata) = std::env::var("APPDATA") else {
            return false;
        };
        let candidates = [
            PathBuf::from(&appdata).join("com.example").join("song_spread").join("SongSpread").join("clips.json"),
            PathBuf::from(&appdata).join("SongSpread").join("song_spread").join("SongSpread").join("clips.json"),
            PathBuf::from(&appdata).join("com.songspread.app").join("song_spread").join("SongSpread").join("clips.json"),
        ];

        for cpath in candidates {
            let Ok(raw) = std::fs::read_to_string(&cpath) else {
                continue;
            };
            let Ok(v1_clips) = serde_json::from_str::<Vec<V1Clip>>(&raw) else {
                continue;
            };
            let mut imported = 0usize;
            for c in v1_clips {
                if !std::path::Path::new(&c.file_path).exists() {
                    continue;
                }
                let rgb = c.color.map(|argb| argb & 0x00FF_FFFF).unwrap_or(0xE0B85A);
                let mut clip = SoundClip::new(c.name, c.file_path, c.duration_ms, rgb);
                if let Some(id) = c.id {
                    if !id.is_empty() {
                        clip.id = id;
                    }
                }
                clip.description = c.description.unwrap_or_default();
                clip.emoji = c.emoji.unwrap_or_default();
                clip.trim_start_ms = c.trim_start_ms;
                clip.trim_end_ms = c.trim_end_ms;
                clip.volume_db = c.volume_db;
                clip.is_normalized = c.is_normalized;
                self.clips.push(clip);
                imported += 1;
            }
            if imported > 0 {
                return true;
            }
        }
        false
    }

    pub fn save(&self) {
        if crate::demo::is_demo() {
            return;
        }
        let path = Self::storage_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}
