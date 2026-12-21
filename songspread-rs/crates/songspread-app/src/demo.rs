use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use songspread_audio::{ApoSystemStatus, AudioDeviceInfo};

use crate::i18n::AppLanguage;
use crate::models::{
    AudioSettings, GlobalHotkeys, HotkeyCombo, InjectionModeSetting, PersistedState,
    PlaybackModeSetting, SortMode, SoundClip, Soundboard, ViewMode,
};
use crate::theme::AppThemeType;

static DEMO_MODE: AtomicBool = AtomicBool::new(false);
static DEMO_AR: AtomicBool = AtomicBool::new(false);
static DEMO_TAB: AtomicU8 = AtomicU8::new(0); // 0=soundboard, 1=playlists, 2=hotkeys, 3=settings, 4=multi, 5=themes
static DEMO_THEME: AtomicU8 = AtomicU8::new(0); // 0=MidnightAzure, 1=DarkGold, 2=SlateMist, 3=WarmStone

pub fn init_from_args() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--demo") {
        DEMO_MODE.store(true, Ordering::SeqCst);
    }
    if let Some(pos) = args.iter().position(|a| a == "--lang") {
        if let Some(val) = args.get(pos + 1) {
            if val.eq_ignore_ascii_case("ar") {
                DEMO_AR.store(true, Ordering::SeqCst);
            }
        }
    }
    if let Some(pos) = args.iter().position(|a| a == "--tab") {
        if let Some(val) = args.get(pos + 1) {
            let code = match val.to_ascii_lowercase().as_str() {
                "playlists" => 1,
                "hotkeys" => 2,
                "settings" => 3,
                "multi" => 4,
                "themes" => 5,
                _ => 0,
            };
            DEMO_TAB.store(code, Ordering::SeqCst);
        }
    }
    if let Some(pos) = args.iter().position(|a| a == "--theme") {
        if let Some(val) = args.get(pos + 1) {
            let code = match val.to_ascii_lowercase().as_str() {
                "gold" => 1,
                "slate" => 2,
                "warm" => 3,
                _ => 0,
            };
            DEMO_THEME.store(code, Ordering::SeqCst);
        }
    }
}

#[inline]
pub fn is_demo() -> bool {
    DEMO_MODE.load(Ordering::Relaxed)
}

pub fn demo_tab_code() -> u8 {
    DEMO_TAB.load(Ordering::Relaxed)
}

pub fn demo_capture_devices() -> Vec<AudioDeviceInfo> {
    vec![
        AudioDeviceInfo {
            id: "demo-mic-1".into(),
            guid: "{DEMO-MIC-0001}".into(),
            name: "USB Studio Microphone".into(),
            is_default: true,
            is_virtual_cable: false,
            apo_attached_stage: Some("mfx".into()),
        },
        AudioDeviceInfo {
            id: "demo-mic-2".into(),
            guid: "{DEMO-MIC-0002}".into(),
            name: "Headset Boom Mic".into(),
            is_default: false,
            is_virtual_cable: false,
            apo_attached_stage: None,
        },
    ]
}

pub fn demo_render_devices() -> Vec<AudioDeviceInfo> {
    vec![
        AudioDeviceInfo {
            id: "demo-out-1".into(),
            guid: "{DEMO-OUT-0001}".into(),
            name: "Wireless Gaming Headset".into(),
            is_default: true,
            is_virtual_cable: false,
            apo_attached_stage: None,
        },
        AudioDeviceInfo {
            id: "demo-out-2".into(),
            guid: "{DEMO-OUT-0002}".into(),
            name: "Studio Headphones (USB DAC)".into(),
            is_default: false,
            is_virtual_cable: false,
            apo_attached_stage: None,
        },
        AudioDeviceInfo {
            id: "demo-out-3".into(),
            guid: "{DEMO-OUT-0003}".into(),
            name: "Desktop Studio Monitors".into(),
            is_default: false,
            is_virtual_cable: false,
            apo_attached_stage: None,
        },
        AudioDeviceInfo {
            id: "demo-out-4".into(),
            guid: "{DEMO-OUT-0004}".into(),
            name: "Virtual Audio Cable (Optional)".into(),
            is_default: false,
            is_virtual_cable: true,
            apo_attached_stage: None,
        },
    ]
}

pub fn demo_apo_status() -> ApoSystemStatus {
    ApoSystemStatus {
        com_registered: true,
        dll_path: Some(r"C:\ProgramData\SongSpread\songspread_apo.dll".into()),
        dll_exists: true,
        dll_update_available: false,
        extra_attached_mics: 0,
        disable_protected_audiodg: false,
        attached_stage: Some("mfx".into()),
        ipc_connected: true,
        apo_live: true,
        apo_sample_rate: 48_000,
        apo_channels: 2,
        apo_active_instances: 1,
        ..Default::default()
    }
}

pub fn build_demo_state() -> PersistedState {
    let ar = DEMO_AR.load(Ordering::Relaxed);
    let theme = match DEMO_THEME.load(Ordering::Relaxed) {
        1 => AppThemeType::DarkGold,
        2 => AppThemeType::SlateMist,
        3 => AppThemeType::WarmStone,
        _ => AppThemeType::MidnightAzure,
    };

    let hk = |vk: u32, key: &str, ctrl: bool, alt: bool| {
        Some(HotkeyCombo {
            ctrl,
            alt,
            shift: false,
            win: false,
            vk_code: vk,
            label: HotkeyCombo::format_label(ctrl, alt, false, false, key),
        })
    };

    let rows: Vec<(&str, &str, u64, u32, Option<HotkeyCombo>)> = if ar {
        vec![
            ("مقدمة البث المباشر", r"D:\Studio\Audio\Intro_Theme.mp3", 12_400, 0x38BDF8, hk(0x61, "Num 1", false, false)),
            ("تصفيق الجمهور", r"D:\Studio\Audio\Crowd_Applause.wav", 4_800, 0x22C55E, hk(0x62, "Num 2", false, false)),
            ("نغمة الفوز", r"D:\Studio\Audio\Victory_Fanfare.wav", 3_200, 0xF59E0B, hk(0x63, "Num 3", false, false)),
            ("تنبيه لطيف", r"D:\Studio\Audio\Soft_Chime.wav", 1_600, 0xA855F7, hk(0x64, "Num 4", false, false)),
            ("قرع الطبول", r"D:\Studio\Audio\Drumroll_Build.mp3", 5_500, 0xEF4444, hk(0x65, "Num 5", false, false)),
            ("فاصل موسيقي هادئ", r"D:\Studio\Audio\LoFi_Break.flac", 48_000, 0x14B8A6, hk(0x66, "Num 6", false, false)),
            ("مؤثر انتقال سريع", r"D:\Studio\Audio\Whoosh_Transition.wav", 1_100, 0x6366F1, None),
            ("خاتمة البودكاست", r"D:\Studio\Audio\Outro_Loop.mp3", 18_200, 0xEC4899, None),
        ]
    } else {
        vec![
            ("Stream Intro Theme", r"D:\Studio\Audio\Intro_Theme.mp3", 12_400, 0x38BDF8, hk(0x61, "Num 1", false, false)),
            ("Crowd Applause", r"D:\Studio\Audio\Crowd_Applause.wav", 4_800, 0x22C55E, hk(0x62, "Num 2", false, false)),
            ("Victory Fanfare", r"D:\Studio\Audio\Victory_Fanfare.wav", 3_200, 0xF59E0B, hk(0x63, "Num 3", false, false)),
            ("Notification Chime", r"D:\Studio\Audio\Soft_Chime.wav", 1_600, 0xA855F7, hk(0x64, "Num 4", false, false)),
            ("Drumroll Build", r"D:\Studio\Audio\Drumroll_Build.mp3", 5_500, 0xEF4444, hk(0x65, "Num 5", false, false)),
            ("Lo-Fi Break Loop", r"D:\Studio\Audio\LoFi_Break.flac", 48_000, 0x14B8A6, hk(0x66, "Num 6", false, false)),
            ("Whoosh Transition", r"D:\Studio\Audio\Whoosh_Transition.wav", 1_100, 0x6366F1, None),
            ("Podcast Outro", r"D:\Studio\Audio\Outro_Loop.mp3", 18_200, 0xEC4899, None),
        ]
    };

    let mut clips = Vec::new();
    for (i, (name, path, dur, col, combo)) in rows.into_iter().enumerate() {
        let mut c = SoundClip::new(name.to_string(), path.to_string(), Some(dur), col);
        c.id = format!("demo-clip-{i}");
        c.hotkey = combo;
        c.created_unix = 1_766_200_000 - (i as u64) * 120;
        clips.push(c);
    }

    let mut b1 = Soundboard::new(
        if ar { "بث الألعاب" } else { "Gaming & Streams" }.into(),
        true,
    );
    b1.clip_ids = clips[..5].iter().map(|c| c.id.clone()).collect();

    let mut b2 = Soundboard::new(
        if ar { "مؤثرات البودكاست" } else { "Podcast Stingers" }.into(),
        false,
    );
    b2.clip_ids = clips[5..].iter().map(|c| c.id.clone()).collect();

    let mut b3 = Soundboard::new(
        if ar { "فواصل هادئة" } else { "Ambient & Breaks" }.into(),
        false,
    );
    b3.clip_ids = vec![clips[5].id.clone(), clips[7].id.clone()];

    let mut mirror_vols = HashMap::new();
    mirror_vols.insert("Studio Headphones (USB DAC)".to_string(), 0.82);

    PersistedState {
        theme,
        view_mode: ViewMode::List,
        sort_mode: SortMode::Newest,
        settings: AudioSettings {
            stream_volume: 0.72,
            monitor_volume: 0.58,
            mic_gain: 1.0,
            monitor_enabled: true,
            injection_enabled: true,
            injection_mode: InjectionModeSetting::NativeApo,
            apo_stage: "mfx".into(),
            selected_mic_id: Some("demo-mic-1".into()),
            selected_mic_name: Some("USB Studio Microphone".into()),
            selected_monitor_name: Some("Wireless Gaming Headset".into()),
            selected_vb_cable_name: None,
            extra_mirror_names: vec!["Studio Headphones (USB DAC)".into()],
            extra_mirror_volumes: mirror_vols,
            mirror_all_pc_audio: true,
            playback_mode: PlaybackModeSetting::Interrupt,
            normalization_enabled: false,
            loop_single: false,
            mini_player_opacity: 0.92,
            setup_completed: true,
            quick_setup_done: true,
            language: if ar { AppLanguage::Ar } else { AppLanguage::En },
            language_chosen: true,
            hardware_media_keys: true,
            vb_cable_enabled: false,
        },
        global_hotkeys: GlobalHotkeys {
            play_pause: hk(0x77, "F8", true, false),
            stop_all: hk(0x78, "F9", true, false),
            next_clip: hk(0x27, "Right", true, true),
            previous_clip: hk(0x25, "Left", true, true),
            monitor_volume_up: None,
            monitor_volume_down: None,
            stream_volume_up: None,
            stream_volume_down: None,
        },
        clips,
        boards: vec![b1, b2, b3],
    }
}
