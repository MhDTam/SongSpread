use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use parking_lot::Mutex;
use songspread_audio::{PlayRequest, PlaybackController, PlaybackStatus};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL,
    MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_HOTKEY, WM_QUIT, WM_USER,
};

use crate::models::{AudioSettings, GlobalHotkeys, HotkeyCombo, SoundClip};

const WM_RELOAD_HOTKEYS: u32 = WM_USER + 42;

#[derive(Debug, Clone)]
pub enum HotkeyAction {
    PlayPause,
    StopAll,
    NextClip,
    PreviousClip,
    MonitorVolumeUp,
    MonitorVolumeDown,
    StreamVolumeUp,
    StreamVolumeDown,
    TriggerClip(String),
}

#[derive(Clone)]
struct HotkeyBinding {
    id: i32,
    combo: HotkeyCombo,
    action: HotkeyAction,
}

#[derive(Clone)]
struct SyncPayload {
    bindings: Vec<HotkeyBinding>,
    clip_requests: Vec<PlayRequest>,
    paused: bool,
}

/// Native Windows Global Hotkey Manager running on a dedicated Win32 message thread.
///
/// Key guarantees:
/// - Uses standard Win32 `RegisterHotKey` (zero anti-cheat conflicts, works in fullscreen games).
/// - Executes audio commands DIRECTLY on `Arc<AudioEngine>` inside `WM_HOTKEY` so hotkeys fire
///   in <1ms even when SongSpread is minimized to the taskbar (where eframe skips UI repaints).
/// - Supports pausing registrations while the Hotkey Capture modal is open so existing combos can
///   be cleanly reassigned without triggering playback.
/// - Reports any failed registrations (e.g. combos reserved by Windows or another app).
pub struct GlobalHotkeyManager {
    thread_id: u32,
    update_tx: Sender<SyncPayload>,
    event_rx: Receiver<HotkeyAction>,
    failed_labels: Arc<Mutex<Vec<String>>>,
    nav_queue: Arc<Mutex<Vec<PlayRequest>>>,
    last_payload: Mutex<Option<SyncPayload>>,
    paused: AtomicBool,
}

impl GlobalHotkeyManager {
    pub fn new(controller: PlaybackController, ctx: egui::Context) -> Self {
        let (update_tx, update_rx) = mpsc::channel::<SyncPayload>();
        let (event_tx, event_rx) = mpsc::channel::<HotkeyAction>();
        let (tid_tx, tid_rx) = mpsc::channel::<u32>();
        let failed_labels = Arc::new(Mutex::new(Vec::<String>::new()));
        let failed_t = Arc::clone(&failed_labels);
        let nav_queue = Arc::new(Mutex::new(Vec::<PlayRequest>::new()));
        let nav_queue_t = Arc::clone(&nav_queue);

        thread::spawn(move || unsafe {
            let tid = windows::Win32::System::Threading::GetCurrentThreadId();
            // Force creation of a Win32 message queue before sending tid
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);
            let _ = tid_tx.send(tid);

            let mut active: HashMap<i32, HotkeyAction> = HashMap::new();
            let mut clip_requests: Vec<PlayRequest> = Vec::new();

            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                if msg.message == WM_RELOAD_HOTKEYS {
                    // Drain to latest payload
                    let mut latest = None;
                    while let Ok(p) = update_rx.try_recv() {
                        latest = Some(p);
                    }
                    if let Some(payload) = latest {
                        for &id in active.keys() {
                            let _ = UnregisterHotKey(HWND::default(), id);
                        }
                        active.clear();
                        clip_requests = payload.clip_requests;

                        if !payload.paused {
                            let mut failed = Vec::new();
                            for b in payload.bindings {
                                let mut mods = MOD_NOREPEAT;
                                if b.combo.ctrl {
                                    mods |= MOD_CONTROL;
                                }
                                if b.combo.alt {
                                    mods |= MOD_ALT;
                                }
                                if b.combo.shift {
                                    mods |= MOD_SHIFT;
                                }
                                if b.combo.win {
                                    mods |= MOD_WIN;
                                }
                                if RegisterHotKey(
                                    HWND::default(),
                                    b.id,
                                    HOT_KEY_MODIFIERS(mods.0),
                                    b.combo.vk_code,
                                )
                                .is_ok()
                                {
                                    active.insert(b.id, b.action);
                                } else {
                                    failed.push(b.combo.label.clone());
                                }
                            }
                            if !failed.is_empty() {
                                *failed_t.lock() = failed;
                                ctx.request_repaint();
                            }
                        }
                    }
                } else if msg.message == WM_HOTKEY {
                    let id = msg.wParam.0 as i32;
                    if let Some(action) = active.get(&id).cloned() {
                        // Execute audio action IMMEDIATELY even if window is minimized!
                        // Use the visible sorted/filtered queue for Next/Prev/PlayPause so
                        // hardware media keys (Corsair, etc.) & hotkeys match the UI 1:1.
                        let nav_snapshot = nav_queue_t.lock().clone();
                        let nav_slice: &[PlayRequest] = if nav_snapshot.is_empty() {
                            &clip_requests
                        } else {
                            &nav_snapshot
                        };
                        execute_action_direct(&controller, &clip_requests, nav_slice, &action);
                        // Also notify UI thread for volume persistence & visual feedback
                        let _ = event_tx.send(action);
                        ctx.request_repaint();
                    }
                }
            }

            for &id in active.keys() {
                let _ = UnregisterHotKey(HWND::default(), id);
            }
        });

        let thread_id = tid_rx.recv().unwrap_or(0);
        Self {
            thread_id,
            update_tx,
            event_rx,
            failed_labels,
            nav_queue,
            last_payload: Mutex::new(None),
            paused: AtomicBool::new(false),
        }
    }

    /// Update the ordered playback queue used by Next/Previous/PlayPause hotkeys so it always
    /// matches the visible UI sort order, active playlist, and search filter — without needing
    /// to unregister/re-register Win32 hotkeys.
    pub fn sync_nav_queue(&self, ordered_clips: &[SoundClip], settings: &AudioSettings) {
        let queue: Vec<PlayRequest> = ordered_clips
            .iter()
            .map(|clip| clip_to_play_request(clip, settings))
            .collect();
        *self.nav_queue.lock() = queue;
    }

    pub fn sync_bindings(
        &self,
        global: &GlobalHotkeys,
        clips: &[SoundClip],
        settings: &AudioSettings,
    ) {
        let mut bindings = Vec::new();
        let mut next_id = 100i32;

        let mut push = |combo: Option<&HotkeyCombo>, action: HotkeyAction| {
            if let Some(c) = combo {
                bindings.push(HotkeyBinding {
                    id: next_id,
                    combo: c.clone(),
                    action,
                });
                next_id += 1;
            }
        };

        push(global.play_pause.as_ref(), HotkeyAction::PlayPause);
        push(global.stop_all.as_ref(), HotkeyAction::StopAll);
        push(global.next_clip.as_ref(), HotkeyAction::NextClip);
        push(global.previous_clip.as_ref(), HotkeyAction::PreviousClip);
        push(
            global.monitor_volume_up.as_ref(),
            HotkeyAction::MonitorVolumeUp,
        );
        push(
            global.monitor_volume_down.as_ref(),
            HotkeyAction::MonitorVolumeDown,
        );
        push(
            global.stream_volume_up.as_ref(),
            HotkeyAction::StreamVolumeUp,
        );
        push(
            global.stream_volume_down.as_ref(),
            HotkeyAction::StreamVolumeDown,
        );

        // Built-in support for dedicated keyboard hardware media keys (Corsair, Logitech, Razer, etc.)
        if settings.hardware_media_keys {
            let media_defaults: &[(u32, &str, HotkeyAction)] = &[
                (0xB3, "Media Play/Pause", HotkeyAction::PlayPause),
                (0xB2, "Media Stop", HotkeyAction::StopAll),
                (0xB0, "Media Next", HotkeyAction::NextClip),
                (0xB1, "Media Prev", HotkeyAction::PreviousClip),
            ];
            for (vk, label, action) in media_defaults {
                let already_bound = bindings.iter().any(|b| {
                    b.combo.vk_code == *vk
                        && !b.combo.ctrl
                        && !b.combo.alt
                        && !b.combo.shift
                        && !b.combo.win
                });
                if !already_bound {
                    bindings.push(HotkeyBinding {
                        id: next_id,
                        combo: HotkeyCombo {
                            ctrl: false,
                            alt: false,
                            shift: false,
                            win: false,
                            vk_code: *vk,
                            label: (*label).to_string(),
                        },
                        action: action.clone(),
                    });
                    next_id += 1;
                }
            }
        }

        let mut clip_requests = Vec::with_capacity(clips.len());
        for clip in clips {
            clip_requests.push(clip_to_play_request(clip, settings));
            if let Some(ref c) = clip.hotkey {
                bindings.push(HotkeyBinding {
                    id: next_id,
                    combo: c.clone(),
                    action: HotkeyAction::TriggerClip(clip.id.clone()),
                });
                next_id += 1;
            }
        }

        let payload = SyncPayload {
            bindings,
            clip_requests,
            paused: self.paused.load(Ordering::Relaxed),
        };
        *self.last_payload.lock() = Some(payload.clone());
        self.send_payload(payload);
    }

    /// Temporarily suspend/resume global Win32 hotkey registrations (used while the
    /// Hotkey Capture modal is open so pressing an already-bound shortcut captures cleanly).
    pub fn set_paused(&self, paused: bool) {
        let prev = self.paused.swap(paused, Ordering::AcqRel);
        if prev == paused {
            return;
        }
        if let Some(mut payload) = self.last_payload.lock().clone() {
            payload.paused = paused;
            self.send_payload(payload);
        }
    }

    fn send_payload(&self, payload: SyncPayload) {
        let _ = self.update_tx.send(payload);
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(
                    self.thread_id,
                    WM_RELOAD_HOTKEYS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn poll_actions(&self) -> Vec<HotkeyAction> {
        let mut out = Vec::new();
        while let Ok(a) = self.event_rx.try_recv() {
            out.push(a);
        }
        out
    }

    pub fn take_failed_registrations(&self) -> Vec<String> {
        let mut guard = self.failed_labels.lock();
        std::mem::take(&mut *guard)
    }
}

impl Drop for GlobalHotkeyManager {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn clip_to_play_request(clip: &SoundClip, settings: &AudioSettings) -> PlayRequest {
    PlayRequest {
        clip_id: clip.id.clone(),
        file_path: clip.file_path.clone(),
        trim_start_ms: clip.trim_start_ms,
        trim_end_ms: clip.trim_end_ms,
        volume_db: clip.volume_db,
        normalize: clip.is_normalized || settings.normalization_enabled,
        loop_single: settings.loop_single,
    }
}

fn next_index_in_queue(queue: &[PlayRequest], current_id: Option<&str>) -> Option<usize> {
    if queue.is_empty() {
        return None;
    }
    Some(
        current_id
            .and_then(|id| queue.iter().position(|r| r.clip_id == id))
            .map(|i| (i + 1) % queue.len())
            .unwrap_or(0),
    )
}

fn prev_index_in_queue(queue: &[PlayRequest], current_id: Option<&str>) -> Option<usize> {
    if queue.is_empty() {
        return None;
    }
    Some(
        match current_id.and_then(|id| queue.iter().position(|r| r.clip_id == id)) {
            Some(0) | None => queue.len() - 1,
            Some(i) => i - 1,
        },
    )
}

fn execute_action_direct(
    controller: &PlaybackController,
    clip_requests: &[PlayRequest],
    nav_requests: &[PlayRequest],
    action: &HotkeyAction,
) {
    match action {
        HotkeyAction::TriggerClip(id) => {
            if let Some(req) = clip_requests.iter().find(|r| &r.clip_id == id) {
                controller.play(req.clone());
            }
        }
        HotkeyAction::StopAll => {
            controller.stop();
        }
        HotkeyAction::PlayPause => match controller.status() {
            PlaybackStatus::Playing | PlaybackStatus::Paused => controller.toggle_pause(),
            PlaybackStatus::Idle => {
                if let Some(first) = nav_requests.first() {
                    controller.play(first.clone());
                }
            }
        },
        HotkeyAction::NextClip => {
            let cur = controller.current_clip_id();
            if let Some(idx) = next_index_in_queue(nav_requests, cur.as_deref()) {
                controller.play(nav_requests[idx].clone());
            }
        }
        HotkeyAction::PreviousClip => {
            let cur = controller.current_clip_id();
            if let Some(idx) = prev_index_in_queue(nav_requests, cur.as_deref()) {
                controller.play(nav_requests[idx].clone());
            }
        }
        // Volume updates are applied & persisted on the UI thread (and we wake UI via repaint)
        HotkeyAction::MonitorVolumeUp
        | HotkeyAction::MonitorVolumeDown
        | HotkeyAction::StreamVolumeUp
        | HotkeyAction::StreamVolumeDown => {}
    }
}

/// Detect physical Numpad & dedicated hardware media keys (Corsair, Logitech, Razer, etc.)
/// via Win32 `GetAsyncKeyState` during hotkey capture, because egui/winit either maps Numpad
/// to top-row numbers or drops hardware media key events completely.
pub fn detect_pressed_numpad_vk() -> Option<(u32, &'static str)> {
    const SPECIAL_KEYS: &[(i32, u32, &str)] = &[
        (0xB3, 0xB3, "Media Play/Pause"),
        (0xB2, 0xB2, "Media Stop"),
        (0xB0, 0xB0, "Media Next"),
        (0xB1, 0xB1, "Media Prev"),
        (0x60, 0x60, "Num0"),
        (0x61, 0x61, "Num1"),
        (0x62, 0x62, "Num2"),
        (0x63, 0x63, "Num3"),
        (0x64, 0x64, "Num4"),
        (0x65, 0x65, "Num5"),
        (0x66, 0x66, "Num6"),
        (0x67, 0x67, "Num7"),
        (0x68, 0x68, "Num8"),
        (0x69, 0x69, "Num9"),
        (0x6A, 0x6A, "Num*"),
        (0x6B, 0x6B, "Num+"),
        (0x6D, 0x6D, "Num-"),
        (0x6E, 0x6E, "Num."),
        (0x6F, 0x6F, "Num/"),
    ];
    unsafe {
        for &(vk_i32, vk_u32, name) in SPECIAL_KEYS {
            if (GetAsyncKeyState(vk_i32) as u16 & 0x8000) != 0 {
                return Some((vk_u32, name));
            }
        }
    }
    None
}

/// Detect dedicated hardware media keys independently of egui events (since winit does not emit
/// `egui::Event::Key` for `VK_MEDIA_*`).
pub fn detect_pressed_media_vk() -> Option<(u32, &'static str)> {
    const MEDIA_KEYS: &[(i32, u32, &str)] = &[
        (0xB3, 0xB3, "Media Play/Pause"),
        (0xB2, 0xB2, "Media Stop"),
        (0xB0, 0xB0, "Media Next"),
        (0xB1, 0xB1, "Media Prev"),
    ];
    unsafe {
        for &(vk_i32, vk_u32, name) in MEDIA_KEYS {
            if (GetAsyncKeyState(vk_i32) as u16 & 0x8000) != 0 {
                return Some((vk_u32, name));
            }
        }
    }
    None
}

/// Convert an `egui::Key` to a Windows Virtual-Key code + human-readable key name.
pub fn egui_key_to_vk(key: egui::Key) -> Option<(u32, &'static str)> {
    use egui::Key::*;
    Some(match key {
        A => (0x41, "A"),
        B => (0x42, "B"),
        C => (0x43, "C"),
        D => (0x44, "D"),
        E => (0x45, "E"),
        F => (0x46, "F"),
        G => (0x47, "G"),
        H => (0x48, "H"),
        I => (0x49, "I"),
        J => (0x4A, "J"),
        K => (0x4B, "K"),
        L => (0x4C, "L"),
        M => (0x4D, "M"),
        N => (0x4E, "N"),
        O => (0x4F, "O"),
        P => (0x50, "P"),
        Q => (0x51, "Q"),
        R => (0x52, "R"),
        S => (0x53, "S"),
        T => (0x54, "T"),
        U => (0x55, "U"),
        V => (0x56, "V"),
        W => (0x57, "W"),
        X => (0x58, "X"),
        Y => (0x59, "Y"),
        Z => (0x5A, "Z"),
        Num0 => (0x30, "0"),
        Num1 => (0x31, "1"),
        Num2 => (0x32, "2"),
        Num3 => (0x33, "3"),
        Num4 => (0x34, "4"),
        Num5 => (0x35, "5"),
        Num6 => (0x36, "6"),
        Num7 => (0x37, "7"),
        Num8 => (0x38, "8"),
        Num9 => (0x39, "9"),
        F1 => (0x70, "F1"),
        F2 => (0x71, "F2"),
        F3 => (0x72, "F3"),
        F4 => (0x73, "F4"),
        F5 => (0x74, "F5"),
        F6 => (0x75, "F6"),
        F7 => (0x76, "F7"),
        F8 => (0x77, "F8"),
        F9 => (0x78, "F9"),
        F10 => (0x79, "F10"),
        F11 => (0x7A, "F11"),
        F12 => (0x7B, "F12"),
        F13 => (0x7C, "F13"),
        F14 => (0x7D, "F14"),
        F15 => (0x7E, "F15"),
        F16 => (0x7F, "F16"),
        F17 => (0x80, "F17"),
        F18 => (0x81, "F18"),
        F19 => (0x82, "F19"),
        F20 => (0x83, "F20"),
        Space => (0x20, "Space"),
        Tab => (0x09, "Tab"),
        Backspace => (0x08, "Backspace"),
        ArrowUp => (0x26, "Up"),
        ArrowDown => (0x28, "Down"),
        ArrowLeft => (0x25, "Left"),
        ArrowRight => (0x27, "Right"),
        Home => (0x24, "Home"),
        End => (0x23, "End"),
        PageUp => (0x21, "PgUp"),
        PageDown => (0x22, "PgDn"),
        Insert => (0x2D, "Ins"),
        Delete => (0x2E, "Del"),
        Plus | Equals => (0xBB, "+"),
        Minus => (0xBD, "-"),
        OpenBracket => (0xDB, "["),
        CloseBracket => (0xDD, "]"),
        Backtick => (0xC0, "`"),
        Semicolon => (0xBA, ";"),
        Quote => (0xDE, "'"),
        Comma => (0xBC, ","),
        Period => (0xBE, "."),
        Slash => (0xBF, "/"),
        Backslash => (0xDC, "\\"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_egui_key_to_vk_mappings() {
        assert_eq!(egui_key_to_vk(egui::Key::A), Some((0x41, "A")));
        assert_eq!(egui_key_to_vk(egui::Key::F9), Some((0x78, "F9")));
        assert_eq!(egui_key_to_vk(egui::Key::Backtick), Some((0xC0, "`")));
        assert_eq!(egui_key_to_vk(egui::Key::Space), Some((0x20, "Space")));
    }

    #[test]
    fn test_win32_register_and_unregister_hotkey() {
        // Verify real Windows RegisterHotKey & UnregisterHotKey succeed on a non-conflicting combo
        // (Ctrl + Alt + Shift + F19, VK = 0x82)
        unsafe {
            let mods = HOT_KEY_MODIFIERS((MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT).0);
            let reg = RegisterHotKey(HWND::default(), 9991, mods, 0x82);
            assert!(reg.is_ok(), "RegisterHotKey failed: {:?}", reg);
            let unreg = UnregisterHotKey(HWND::default(), 9991);
            assert!(unreg.is_ok(), "UnregisterHotKey failed: {:?}", unreg);
        }
    }

    #[test]
    fn test_win32_register_hardware_media_keys() {
        // Verify Corsair/Windows hardware media keys (Play/Pause, Stop, Next, Prev) register cleanly
        unsafe {
            let mods = HOT_KEY_MODIFIERS(MOD_NOREPEAT.0);
            for (i, &vk) in [0xB3u32, 0xB2, 0xB0, 0xB1].iter().enumerate() {
                let id = 9992 + i as i32;
                let reg = RegisterHotKey(HWND::default(), id, mods, vk);
                if reg.is_ok() {
                    let _ = UnregisterHotKey(HWND::default(), id);
                } else if let Err(e) = reg {
                    // 0x80070581 (ERROR_HOTKEY_ALREADY_REGISTERED) is expected if SongSpread itself is open
                    assert_eq!(
                        e.code().0 as u32,
                        0x8007_0581,
                        "RegisterHotKey(VK 0x{vk:X}) unexpected error: {e:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_nav_queue_next_prev_matches_sorted_order() {
        let mk = |id: &str| PlayRequest {
            clip_id: id.to_string(),
            file_path: format!("{id}.mp3"),
            trim_start_ms: 0,
            trim_end_ms: 0,
            volume_db: 0.0,
            normalize: false,
            loop_single: false,
        };
        // UI displays newest-first: top = newest, middle, bottom = oldest
        let ui_queue = vec![mk("newest"), mk("middle"), mk("oldest")];
        assert_eq!(next_index_in_queue(&ui_queue, Some("newest")), Some(1)); // moves DOWN to middle
        assert_eq!(next_index_in_queue(&ui_queue, Some("middle")), Some(2)); // moves DOWN to oldest
        assert_eq!(next_index_in_queue(&ui_queue, Some("oldest")), Some(0)); // wraps to top
        assert_eq!(prev_index_in_queue(&ui_queue, Some("middle")), Some(0)); // moves UP to newest
        assert_eq!(prev_index_in_queue(&ui_queue, Some("newest")), Some(2)); // wraps to bottom
        assert_eq!(prev_index_in_queue(&ui_queue, None), Some(2));
    }
}
