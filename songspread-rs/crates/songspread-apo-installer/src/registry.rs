use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use songspread_ipc::{is_any_songspread_clsid, APO_CLSID_STR, LEGACY_V1_APO_CLSID_STR};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Media::Audio::Apo::IAudioProcessingObject;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS,
    KEY_READ, KEY_WRITE, REG_DWORD, REG_MULTI_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::core::Interface;

use crate::acl::{grant_apo_file_permissions, take_hklm_registry_ownership};
use crate::policy::reload_single_capture_endpoint;

// Property keys under MMDevices\Audio\Capture\{GUID}\FxProperties
const PKEY_FX_ASSOCIATION: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},0";
const PKEY_FX_LFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},1";
const PKEY_FX_GFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},2";
const PKEY_FX_UI: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},3";
const PKEY_FX_SFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},5";
const PKEY_FX_MFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},6";
const PKEY_FX_EFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},7";

const PKEY_COMP_SFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},13";
const PKEY_COMP_MFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},14";
const PKEY_COMP_EFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},15";

const PKEY_MODES_SFX: &str = "{d3993a3f-99c2-4402-b5ec-a92a0367664b},5";
const PKEY_MODES_MFX: &str = "{d3993a3f-99c2-4402-b5ec-a92a0367664b},6";
const PKEY_MODES_EFX: &str = "{d3993a3f-99c2-4402-b5ec-a92a0367664b},7";

// Disable SysFx flag under ...\FxProperties (0 = Audio Enhancements ON)
const PKEY_DISABLE_SYSFX: &str = "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5";
const KSNODETYPE_ANY_GUID: &str = "{00000000-0000-0000-0000-000000000000}";
/// Standard Windows Audio Enhancements Property Page CLSID (required so AudioEndpointBuilder
/// exposes and activates legacy LFX/GFX APOs on endpoints without an OEM UI property page).
const WINDOWS_FX_UI_CLSID: &str = "{5860E1C5-F95C-4a7a-8EC8-8AEF24F379A1}";

// Signal processing modes supported for capture streaming
const CAPTURE_MODES: &[&str] = &[
    "{C18E2F7E-933D-4965-B7D1-1EEF228D2AF3}", // DEFAULT
    "{98951333-B9CD-48B1-A0A3-FF40682D73F7}", // COMMUNICATIONS
    "{FC1CFC9B-B9D6-4CFA-B5E0-4BB2166878B2}", // SPEECH
    "{9E90EA20-B493-4FD1-A1A8-7E1361A956CF}", // RAW
];

const BACKUP_ROOT: &str = "SOFTWARE\\SongSpread\\Backup";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApoStage {
    Auto,
    Lfx,
    Mfx,
    Sfx,
    Efx,
}

impl ApoStage {
    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "lfx" => Self::Lfx,
            "sfx" => Self::Sfx,
            "efx" => Self::Efx,
            _ => Self::Mfx,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Lfx => "lfx",
            Self::Mfx => "mfx",
            Self::Sfx => "sfx",
            Self::Efx => "efx",
        }
    }

    pub fn keys(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Lfx => (PKEY_FX_LFX, "", ""),
            Self::Efx => (PKEY_FX_EFX, PKEY_COMP_EFX, PKEY_MODES_EFX),
            Self::Auto | Self::Mfx => (PKEY_FX_MFX, PKEY_COMP_MFX, PKEY_MODES_MFX),
            Self::Sfx => (PKEY_FX_SFX, PKEY_COMP_SFX, PKEY_MODES_SFX),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ApoDeviceStatus {
    pub device_guid: String,
    pub com_registered: bool,
    pub dll_path: Option<String>,
    pub dll_exists: bool,
    pub disable_protected_audiodg: bool,
    pub attached_stage: Option<String>,
    pub has_oem_backup: bool,
    pub enhancements_enabled: bool,
}

fn system32_dir() -> PathBuf {
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    PathBuf::from(windir).join("System32")
}

/// Deterministic FNV-1a 32-bit hash of DLL bytes so each new APO build gets a unique filename
/// (`songspread_apo_<8hex>.dll`) in System32. That lets `audiodg.exe` hot-load updated APO DLLs
/// via per-endpoint `IPolicyConfig` reload WITHOUT EVER stopping `Audiosrv` (which would wipe
/// virtual audio mixer selections like SteelSeries GG Sonar!).
fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u32 = 0x811C_9DC5;
    for &b in bytes {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// Remove any stale SongSpread v1/v2 COM & AudioEngine registrations (except `keep_clsid`)
/// so `audiodg.exe` and Windows Audio Endpoint Builder never see overlapping/legacy entries.
fn cleanup_legacy_clsid_registrations(keep_clsid: Option<&str>) {
    let should_remove = |clsid: &str| -> bool {
        if !is_any_songspread_clsid(clsid) {
            return false;
        }
        if let Some(keep) = keep_clsid {
            if clsid.eq_ignore_ascii_case(keep) {
                return false;
            }
        }
        true
    };

    // Scan AudioEngine\AudioProcessingObjects (small key, <50 subkeys) for any old SongSpread CLSIDs
    for sub in list_subkeys("SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects") {
        if should_remove(&sub) {
            let _ = delete_tree(&format!(
                "SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\{sub}"
            ));
            let _ = delete_tree(&format!("SOFTWARE\\Classes\\CLSID\\{sub}"));
        }
    }
    // Always ensure known legacy v1 & original v2.0.0-v2.0.8 CLSIDs are cleaned from CLSID too
    for legacy in [
        LEGACY_V1_APO_CLSID_STR,
        "{7C4E91B2-5D3A-4E8F-9A1C-3F8B6D2E4A91}",
    ] {
        if should_remove(legacy) {
            let _ = delete_tree(&format!("SOFTWARE\\Classes\\CLSID\\{legacy}"));
            let _ = delete_tree(&format!(
                "SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\{legacy}"
            ));
        }
    }
}

/// Best-effort cleanup of old unlocked `songspread_apo*.dll` files in System32.
fn cleanup_old_apo_dlls(keep_path: &Path) {
    let sys32 = system32_dir();
    if let Ok(entries) = std::fs::read_dir(&sys32) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p == keep_path {
                continue;
            }
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_ascii_lowercase();
                if lower.starts_with("songspread_apo")
                    && (lower.ends_with(".dll") || lower.ends_with(".dll.old"))
                {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }
}

/// Extract `{GUID}` from a full Windows MMDevice endpoint ID like `{0.0.1.00000000}.{GUID}`.
pub fn extract_endpoint_guid(endpoint_id: &str) -> String {
    if let Some(idx) = endpoint_id.rfind('.') {
        endpoint_id[idx + 1..].to_string()
    } else {
        endpoint_id.to_string()
    }
}

/// Result of installing/registering the APO DLL and COM metadata.
pub struct InstallOutcome {
    /// `true` ONLY if `DisableProtectedAudioDG` changed `0 -> 1` (first-time setup on a fresh PC).
    /// DLL upgrades NEVER need an `Audiosrv` restart thanks to content-hashed DLL paths!
    pub needs_audiosrv_restart: bool,
    /// `true` if a newer APO DLL was written & registered in `InprocServer32` (needs single-mic hot reload).
    pub dll_updated: bool,
}

/// Install `songspread_apo_<hash>.dll` into `C:\Windows\System32\` with proper ACLs,
/// enable `DisableProtectedAudioDG`, and register COM + AudioEngine APO metadata.
pub fn install_and_register_com(source_dll: &Path) -> Result<InstallOutcome, String> {
    let src_bytes = std::fs::read(source_dll)
        .map_err(|e| format!("Failed to read source APO DLL {}: {e}", source_dll.display()))?;
    let hash = fnv1a_hex(&src_bytes);
    let dest = system32_dir().join(format!("songspread_apo_{hash}.dll"));

    let prev_disable_protected = query_dword(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Audio",
        "DisableProtectedAudioDG",
    )
    .unwrap_or(0)
        != 0;

    let inproc_key = format!("SOFTWARE\\Classes\\CLSID\\{APO_CLSID_STR}\\InprocServer32");
    let prev_inproc = query_sz(&inproc_key, "");
    let dest_str = dest.to_string_lossy().to_string();

    let dll_already_current = dest.exists()
        && prev_inproc
            .as_deref()
            .map(|p| p.eq_ignore_ascii_case(&dest_str))
            .unwrap_or(false)
        && std::fs::read(&dest).map(|b| b == src_bytes).unwrap_or(false);

    let mut dll_updated = false;
    if !dll_already_current {
        if !dest.exists() || std::fs::read(&dest).map(|b| b != src_bytes).unwrap_or(true) {
            std::fs::write(&dest, &src_bytes)
                .map_err(|e| format!("Failed to write APO DLL to {}: {e}", dest.display()))?;
        }
        dll_updated = true;
    }

    // Grant Read & Execute permissions to LOCAL SERVICE, SYSTEM, Users, ALL APPLICATION PACKAGES
    let _ = grant_apo_file_permissions(&dest);

    // 1. Set DisableProtectedAudioDG = 1 (standard mechanism for unsigned user-mode APO)
    if !prev_disable_protected {
        set_dword(
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Audio",
            "DisableProtectedAudioDG",
            1,
        )?;
    }

    // 2. Register COM CLSID -> content-hashed DLL path
    let clsid_key = format!("SOFTWARE\\Classes\\CLSID\\{APO_CLSID_STR}");
    set_sz(&clsid_key, "", "SongSpread Zero-Latency APO")?;
    set_sz(&inproc_key, "", &dest_str)?;
    set_sz(&inproc_key, "ThreadingModel", "Both")?;

    // Clean up any legacy v1/v2 COM CLSID registrations & old unlocked songspread_apo*.dll files
    cleanup_legacy_clsid_registrations(Some(APO_CLSID_STR));
    cleanup_old_apo_dlls(&dest);

    // 3. Register under AudioEngine\AudioProcessingObjects matching Soundpad (UniteFx) bit-for-bit
    let ae_key = format!("SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\{APO_CLSID_STR}");
    // Clear any stale APOInterface1..4 from older builds
    for old_i in 1..5 {
        let _ = delete_value(&ae_key, &format!("APOInterface{old_i}"));
    }
    set_sz(&ae_key, "FriendlyName", "SongSpread Zero-Latency Rust APO")?;
    set_sz(&ae_key, "Copyright", "Copyright (c) 2026 SongSpread")?;
    // Flags = 0x0E (14) — exact same as Soundpad UniteFx!
    set_dword(&ae_key, "Flags", 0x0E)?;
    set_dword(&ae_key, "MajorVersion", 2)?;
    set_dword(&ae_key, "MinorVersion", 0)?;
    set_dword(&ae_key, "MinInputConnections", 1)?;
    set_dword(&ae_key, "MaxInputConnections", 1)?;
    set_dword(&ae_key, "MinOutputConnections", 1)?;
    set_dword(&ae_key, "MaxOutputConnections", 1)?;
    set_dword(&ae_key, "MaxInstances", u32::MAX)?;
    set_dword(&ae_key, "NumAPOInterfaces", 1)?;
    set_sz(
        &ae_key,
        "APOInterface0",
        &format_guid(&IAudioProcessingObject::IID),
    )?;

    Ok(InstallOutcome {
        needs_audiosrv_restart: !prev_disable_protected,
        dll_updated,
    })
}

/// Attach our APO to a single stage (`EFX`, `MFX`, `SFX`, or `LFX`) of a Capture endpoint.
/// Automatically detaches any other capture endpoints, takes TrustedInstaller ownership,
/// backs up OEM values once, enables enhancements, sets PKEY_FX_Association & ProcessingModes,
/// and hot-reloads ONLY the target mic via `IPolicyConfig` (never restarting `Audiosrv` after
/// initial `DisableProtectedAudioDG` setup!).
pub fn attach_to_capture_device(
    device_guid: &str,
    stage: ApoStage,
    force_audiosrv_restart: bool,
    dll_updated: bool,
) -> Result<(), String> {
    let guid = extract_endpoint_guid(device_guid);
    let dev_path = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture\\{guid}"
    );
    let fx_path = format!("{dev_path}\\FxProperties");

    // CRITICAL: Enforce single-mic exclusivity!
    // If our APO is also attached to another capture device (e.g. both a physical USB mic AND
    // a virtual mixer mic like SteelSeries Sonar / Voicemeeter), audio gets injected TWICE with
    // ~25ms delay + voice-AI filtering -> severe comb-filtering ("muffled / choked" sound!).
    detach_other_capture_devices(&guid);

    // Fast no-op check: ONLY skip reload if the EXACT CURRENT CLSID is already attached at this stage
    let prev_exact_stage = detect_exact_current_stage(&fx_path);
    let prev_status = query_device_status(device_guid);

    // Take ownership of the endpoint key first so we can create FxProperties if missing!
    take_hklm_registry_ownership(&dev_path)?;
    if key_exists(&fx_path) {
        take_hklm_registry_ownership(&fx_path)?;
    } else {
        create_key(&fx_path)?;
        let _ = take_hklm_registry_ownership(&fx_path);
    }

    // Backup original OEM FxProperties ONCE before modifying anything
    backup_fx_properties_if_missing(&guid, &fx_path)?;

    // Resolve effective APO stage:
    // Generic Windows USB Audio Class mics (`usbaudio.sys`, e.g. Fifine/Yeti/HyperX) do NOT
    // advertise KSPROPERTY_AUDIOSIGNALPROCESSING_MODES and silently ignore MFX — they require LFX!
    // Virtual mixers & OEM drivers (SteelSeries Sonar, Realtek HD) with modern FX use MFX.
    let effective_stage = resolve_effective_stage(&guid, &dev_path, stage);
    let already_attached_same_stage = prev_status.disable_protected_audiodg
        && prev_exact_stage
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case(effective_stage.name()))
            .unwrap_or(false);

    // First clean any previous SongSpread attachment from all stages so we NEVER run twice
    // or mix legacy LFX with modern SFX/MFX/EFX keys!
    remove_our_clsid_from_fx(&fx_path)?;

    // Ensure Audio Enhancements are enabled (PKEY_AudioEndpoint_Disable_SysFx lives in FxProperties!)
    let _ = set_dword(&fx_path, PKEY_DISABLE_SYSFX, 0);

    // Ensure PKEY_FX_Association and PKEY_FX_UserInterfaceClsid are present
    // (required by Windows AudioEndpointBuilder to enable effects on bare USB/virtual endpoints)
    if query_sz(&fx_path, PKEY_FX_ASSOCIATION).is_none() {
        let _ = set_sz(&fx_path, PKEY_FX_ASSOCIATION, KSNODETYPE_ANY_GUID);
    }
    if query_sz(&fx_path, PKEY_FX_UI).is_none() {
        let _ = set_sz(&fx_path, PKEY_FX_UI, WINDOWS_FX_UI_CLSID);
    }

    if effective_stage == ApoStage::Lfx {
        // Pure Legacy LFX mode (Equalizer APO LFX/GFX style): works on 100% of bare USB class mics!
        // Must NOT have conflicting modern ProcessingModes keys alongside LFX.
        let _ = delete_value(&fx_path, PKEY_MODES_SFX);
        let _ = delete_value(&fx_path, PKEY_MODES_MFX);
        let _ = delete_value(&fx_path, PKEY_MODES_EFX);
        set_sz(&fx_path, PKEY_FX_LFX, APO_CLSID_STR)?;
    } else {
        // Modern SFX / MFX / EFX stage
        let (single_key, comp_key, modes_key) = effective_stage.keys();

        if let Some(mut existing_multi) = query_multi_sz(&fx_path, comp_key) {
            if !existing_multi
                .iter()
                .any(|s| s.eq_ignore_ascii_case(APO_CLSID_STR))
            {
                existing_multi.push(APO_CLSID_STR.to_string());
            }
            set_multi_sz(&fx_path, comp_key, &existing_multi)?;
        } else if let Some(existing_single) = query_sz(&fx_path, single_key) {
            if !existing_single.is_empty() && !existing_single.eq_ignore_ascii_case(APO_CLSID_STR) {
                let _ = delete_value(&fx_path, single_key);
                set_multi_sz(
                    &fx_path,
                    comp_key,
                    &[existing_single, APO_CLSID_STR.to_string()],
                )?;
            } else {
                set_sz(&fx_path, single_key, APO_CLSID_STR)?;
            }
        } else {
            set_sz(&fx_path, single_key, APO_CLSID_STR)?;
        }

        // Ensure ALL capture processing modes (DEFAULT, COMMUNICATIONS, SPEECH, RAW) are registered
        let mut modes = query_multi_sz(&fx_path, modes_key).unwrap_or_default();
        for m in CAPTURE_MODES {
            if !modes.iter().any(|x| x.eq_ignore_ascii_case(m)) {
                modes.push((*m).to_string());
            }
        }
        set_multi_sz(&fx_path, modes_key, &modes)?;
    }

    // Reload strategy (zero disruption to SteelSeries GG Sonar & playback devices):
    // 1. If already attached at this exact stage AND no DLL/ProtectedAudioDG change happened -> no reload!
    // 2. If only FxProperties changed (DisableProtectedAudioDG already 1, DLL unchanged) ->
    //    hot-reload ONLY this single mic via `IPolicyConfig::SetPropertyValue(Disable_SysFx 1->0)`!
    //    Zero Audiosrv restart, zero AudioEndpointBuilder restart, zero headset/mic drops!
    // 3. Only if first-time ProtectedAudioDG toggle or DLL binary changed (or per-endpoint reload fails) ->
    //    gracefully restart ONLY `Audiosrv` (NEVER stop `AudioEndpointBuilder`!).
    if force_audiosrv_restart {
        restart_audio_engine();
    } else if dll_updated || !already_attached_same_stage {
        if let Err(e) = reload_single_capture_endpoint(device_guid) {
            eprintln!("Single-endpoint hot reload fallback ({e}); reloading Audiosrv only...");
            restart_audio_engine();
        }
    }

    Ok(())
}

/// Decide whether a capture endpoint should use Legacy `LFX` or Modern `MFX` in `Auto` mode:
/// Generic Windows USB Audio Class (`usbaudio.sys`) mics without OEM modern FX keys in their
/// original backup silently ignore `MFX` on Windows 10/11 — `Auto` picks `LFX` for them, and
/// `MFX` for virtual mixers & OEM drivers! Explicit manual stages always honor the user's choice.
fn resolve_effective_stage(guid: &str, dev_path: &str, requested: ApoStage) -> ApoStage {
    match requested {
        ApoStage::Lfx | ApoStage::Mfx | ApoStage::Sfx | ApoStage::Efx => requested,
        ApoStage::Auto => {
            let props_path = format!("{dev_path}\\Properties");
            let enumerator = query_sz(&props_path, "{a45c254e-df1c-4efd-8020-67d146a850e0},24")
                .unwrap_or_default();
            let is_usb = enumerator.eq_ignore_ascii_case("USB");

            let backup_path = format!("{BACKUP_ROOT}\\{guid}");
            let oem_has_modern_fx = [
                PKEY_FX_SFX,
                PKEY_FX_MFX,
                PKEY_FX_EFX,
                PKEY_COMP_SFX,
                PKEY_COMP_MFX,
                PKEY_COMP_EFX,
                PKEY_MODES_SFX,
                PKEY_MODES_MFX,
                PKEY_MODES_EFX,
            ]
            .iter()
            .any(|k| query_raw_value(&backup_path, k).is_some());

            if is_usb && !oem_has_modern_fx {
                ApoStage::Lfx
            } else {
                ApoStage::Mfx
            }
        }
    }
}

/// Automatically detach SongSpread APO from every OTHER capture endpoint besides `keep_guid`
/// so double-injection (physical mic + virtual mic chain) can NEVER happen!
fn detach_other_capture_devices(keep_guid: &str) {
    const CAPTURE_ROOT: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture";
    for other_guid in list_subkeys(CAPTURE_ROOT) {
        if other_guid.eq_ignore_ascii_case(keep_guid) {
            continue;
        }
        let other_fx = format!("{CAPTURE_ROOT}\\{other_guid}\\FxProperties");
        if detect_attached_stage(&other_fx).is_some() {
            if take_hklm_registry_ownership(&other_fx).is_ok() {
                let restored = restore_fx_properties_backup(&other_guid, &other_fx).unwrap_or(false);
                if !restored {
                    let _ = remove_our_clsid_from_fx(&other_fx);
                }
                let _ = reload_single_capture_endpoint(&other_guid);
            }
        }
    }
}

/// Detach our APO from a Capture endpoint and restore its original OEM FxProperties backup.
pub fn detach_from_capture_device(device_guid: &str) -> Result<(), String> {
    let guid = extract_endpoint_guid(device_guid);
    let fx_path = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture\\{guid}\\FxProperties"
    );

    take_hklm_registry_ownership(&fx_path)?;

    if !restore_fx_properties_backup(&guid, &fx_path)? {
        remove_our_clsid_from_fx(&fx_path)?;
    }

    if let Err(e) = reload_single_capture_endpoint(device_guid) {
        eprintln!("Single-endpoint hot reload fallback ({e}); reloading Audiosrv only...");
        restart_audio_engine();
    }
    Ok(())
}

/// Uninstall SongSpread APO completely: restore all backed-up capture devices, unregister COM & AudioEngine.
pub fn uninstall_all() -> Result<(), String> {
    // Restore every backed-up device (each uses targeted per-endpoint reload without touching headsets)
    for guid in list_subkeys(BACKUP_ROOT) {
        let _ = detach_from_capture_device(&guid);
    }

    let clsid_key = format!("SOFTWARE\\Classes\\CLSID\\{APO_CLSID_STR}");
    let ae_key = format!("SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\{APO_CLSID_STR}");
    let _ = delete_tree(&clsid_key);
    let _ = delete_tree(&ae_key);
    cleanup_legacy_clsid_registrations(None);
    let _ = delete_tree(BACKUP_ROOT);

    Ok(())
}

/// Inspect current installation & attachment status for a capture endpoint (read-only, no admin required!).
pub fn query_device_status(device_guid: &str) -> ApoDeviceStatus {
    let guid = extract_endpoint_guid(device_guid);
    let inproc_key = format!("SOFTWARE\\Classes\\CLSID\\{APO_CLSID_STR}\\InprocServer32");
    let dll_path = query_sz(&inproc_key, "");
    let com_registered = dll_path.is_some();
    let dll_exists = dll_path
        .as_ref()
        .map(|p| Path::new(p).exists())
        .unwrap_or(false);

    let disable_protected_audiodg = query_dword(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Audio",
        "DisableProtectedAudioDG",
    )
    .unwrap_or(0)
        != 0;

    let fx_path = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture\\{guid}\\FxProperties"
    );

    let attached_stage = detect_attached_stage(&fx_path);
    let backup_path = format!("{BACKUP_ROOT}\\{guid}");
    let has_oem_backup = key_exists(&backup_path);
    let enhancements_enabled = query_dword(&fx_path, PKEY_DISABLE_SYSFX).unwrap_or(0) == 0;

    ApoDeviceStatus {
        device_guid: guid,
        com_registered,
        dll_path,
        dll_exists,
        disable_protected_audiodg,
        attached_stage,
        has_oem_backup,
        enhancements_enabled,
    }
}

fn detect_exact_current_stage(fx_path: &str) -> Option<String> {
    if let Some(s) = query_sz(fx_path, PKEY_FX_LFX) {
        if s.eq_ignore_ascii_case(APO_CLSID_STR) {
            return Some("lfx".to_string());
        }
    }
    for (name, stage) in [
        ("mfx", ApoStage::Mfx),
        ("sfx", ApoStage::Sfx),
        ("efx", ApoStage::Efx),
    ] {
        let (single, comp, _) = stage.keys();
        if let Some(s) = query_sz(fx_path, single) {
            if s.eq_ignore_ascii_case(APO_CLSID_STR) {
                return Some(name.to_string());
            }
        }
        if let Some(list) = query_multi_sz(fx_path, comp) {
            if list.iter().any(|s| s.eq_ignore_ascii_case(APO_CLSID_STR)) {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn detect_attached_stage(fx_path: &str) -> Option<String> {
    if let Some(s) = query_sz(fx_path, PKEY_FX_LFX) {
        if is_any_songspread_clsid(&s) {
            return Some("lfx".to_string());
        }
    }
    for (name, stage) in [
        ("mfx", ApoStage::Mfx),
        ("sfx", ApoStage::Sfx),
        ("efx", ApoStage::Efx),
    ] {
        let (single, comp, _) = stage.keys();
        if let Some(s) = query_sz(fx_path, single) {
            if is_any_songspread_clsid(&s) {
                return Some(name.to_string());
            }
        }
        if let Some(list) = query_multi_sz(fx_path, comp) {
            if list.iter().any(|s| is_any_songspread_clsid(s)) {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn remove_our_clsid_from_fx(fx_path: &str) -> Result<(), String> {
    for legacy in [PKEY_FX_LFX, PKEY_FX_GFX] {
        if let Some(s) = query_sz(fx_path, legacy) {
            if is_any_songspread_clsid(&s) {
                let _ = delete_value(fx_path, legacy);
            }
        }
    }
    for stage in [ApoStage::Efx, ApoStage::Mfx, ApoStage::Sfx] {
        let (single, comp, _) = stage.keys();
        if let Some(s) = query_sz(fx_path, single) {
            if is_any_songspread_clsid(&s) {
                let _ = delete_value(fx_path, single);
            }
        }
        if let Some(list) = query_multi_sz(fx_path, comp) {
            let filtered: Vec<String> = list
                .into_iter()
                .filter(|s| !is_any_songspread_clsid(s))
                .collect();
            if filtered.is_empty() {
                let _ = delete_value(fx_path, comp);
            } else {
                set_multi_sz(fx_path, comp, &filtered)?;
            }
        }
    }
    Ok(())
}

fn backup_fx_properties_if_missing(guid: &str, fx_path: &str) -> Result<(), String> {
    let backup_path = format!("{BACKUP_ROOT}\\{guid}");
    if key_exists(&backup_path) {
        return Ok(());
    }

    let keys_to_save = [
        PKEY_FX_ASSOCIATION,
        PKEY_DISABLE_SYSFX,
        PKEY_FX_LFX,
        PKEY_FX_GFX,
        PKEY_FX_UI,
        PKEY_FX_SFX,
        PKEY_FX_MFX,
        PKEY_FX_EFX,
        PKEY_COMP_SFX,
        PKEY_COMP_MFX,
        PKEY_COMP_EFX,
        PKEY_MODES_SFX,
        PKEY_MODES_MFX,
        PKEY_MODES_EFX,
    ];

    // Create backup key marker even if OEM had no prior values
    set_dword(&backup_path, "_BackedUp", 1)?;

    for k in keys_to_save {
        if let Some((val_type, data)) = query_raw_value(fx_path, k) {
            let _ = set_raw_value(&backup_path, k, val_type, &data);
        }
    }
    Ok(())
}

fn restore_fx_properties_backup(guid: &str, fx_path: &str) -> Result<bool, String> {
    let backup_path = format!("{BACKUP_ROOT}\\{guid}");
    if !key_exists(&backup_path) {
        return Ok(false);
    }

    let keys_to_restore = [
        PKEY_FX_ASSOCIATION,
        PKEY_DISABLE_SYSFX,
        PKEY_FX_LFX,
        PKEY_FX_GFX,
        PKEY_FX_UI,
        PKEY_FX_SFX,
        PKEY_FX_MFX,
        PKEY_FX_EFX,
        PKEY_COMP_SFX,
        PKEY_COMP_MFX,
        PKEY_COMP_EFX,
        PKEY_MODES_SFX,
        PKEY_MODES_MFX,
        PKEY_MODES_EFX,
    ];

    for k in keys_to_restore {
        if let Some((val_type, data)) = query_raw_value(&backup_path, k) {
            set_raw_value(fx_path, k, val_type, &data)?;
        } else {
            let _ = delete_value(fx_path, k);
        }
    }

    let _ = delete_tree(&backup_path);
    Ok(true)
}

pub fn restart_audio_engine() {
    // Gracefully restart ONLY `Audiosrv` — NEVER stop `AudioEndpointBuilder`!
    // Stopping `AudioEndpointBuilder` destroys & recreates all virtual audio endpoints
    // (causing SteelSeries GG Sonar, Voicemeeter, etc. to lose their saved Mic & Headset selections).
    // Restarting `Audiosrv` alone cleanly exits & respawns `audiodg.exe` and reloads FxProperties
    // while keeping every virtual endpoint alive and intact!
    let _ = Command::new("net")
        .args(["stop", "Audiosrv", "/y"])
        .output();
    let _ = Command::new("net").args(["start", "Audiosrv"]).output();
}

// ---------------------------------------------------------------------------
// Low-level HKLM Registry helpers
// ---------------------------------------------------------------------------

fn format_guid(g: &windows::core::GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

fn create_key(subkey: &str) -> Result<(), String> {
    unsafe {
        let mut hk = HKEY::default();
        let w_sub = HSTRING::from(subkey);
        let st = RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            &w_sub,
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hk,
            None,
        );
        if st != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyExW({subkey}) failed: {:?}", st));
        }
        let _ = RegCloseKey(hk);
        Ok(())
    }
}

fn key_exists(subkey: &str) -> bool {
    unsafe {
        let mut hk = HKEY::default();
        let w = HSTRING::from(subkey);
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &w, 0, KEY_READ, &mut hk) == ERROR_SUCCESS {
            let _ = RegCloseKey(hk);
            true
        } else {
            false
        }
    }
}

fn set_sz(subkey: &str, name: &str, value: &str) -> Result<(), String> {
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    wide.push(0);
    let bytes = unsafe {
        std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2)
    };
    set_raw_value(subkey, name, REG_SZ, bytes)
}

fn set_multi_sz(subkey: &str, name: &str, values: &[String]) -> Result<(), String> {
    let mut wide: Vec<u16> = Vec::new();
    for v in values {
        if !v.is_empty() {
            wide.extend(v.encode_utf16());
            wide.push(0);
        }
    }
    wide.push(0); // double null terminator
    let bytes = unsafe {
        std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2)
    };
    set_raw_value(subkey, name, REG_MULTI_SZ, bytes)
}

fn set_dword(subkey: &str, name: &str, value: u32) -> Result<(), String> {
    set_raw_value(subkey, name, REG_DWORD, &value.to_le_bytes())
}

fn set_raw_value(
    subkey: &str,
    name: &str,
    val_type: REG_VALUE_TYPE,
    data: &[u8],
) -> Result<(), String> {
    unsafe {
        let mut hk = HKEY::default();
        let w_sub = HSTRING::from(subkey);
        let status = RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            &w_sub,
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hk,
            None,
        );
        if status != ERROR_SUCCESS {
            return Err(format!(
                "RegCreateKeyExW({subkey}) failed: {:?}",
                status
            ));
        }

        let w_name = HSTRING::from(name);
        let name_ptr = if name.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(w_name.as_ptr())
        };
        let status2 = RegSetValueExW(hk, name_ptr, 0, val_type, Some(data));
        let _ = RegCloseKey(hk);
        if status2 != ERROR_SUCCESS {
            return Err(format!(
                "RegSetValueExW({subkey}\\{name}) failed: {:?}",
                status2
            ));
        }
        Ok(())
    }
}

fn query_raw_value(subkey: &str, name: &str) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
    unsafe {
        let mut hk = HKEY::default();
        let w_sub = HSTRING::from(subkey);
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &w_sub, 0, KEY_READ, &mut hk) != ERROR_SUCCESS {
            return None;
        }
        let w_name = HSTRING::from(name);
        let name_ptr = if name.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(w_name.as_ptr())
        };

        let mut val_type = REG_VALUE_TYPE(0);
        let mut size: u32 = 0;
        let s1 = RegQueryValueExW(hk, name_ptr, None, Some(&mut val_type), None, Some(&mut size));
        if s1 != ERROR_SUCCESS || size == 0 {
            let _ = RegCloseKey(hk);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let s2 = RegQueryValueExW(
            hk,
            name_ptr,
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(hk);
        if s2 == ERROR_SUCCESS {
            buf.truncate(size as usize);
            Some((val_type, buf))
        } else {
            None
        }
    }
}

fn query_sz(subkey: &str, name: &str) -> Option<String> {
    let (ty, buf) = query_raw_value(subkey, name)?;
    if ty != REG_SZ {
        return None;
    }
    let u16s: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
    Some(String::from_utf16_lossy(&u16s[..end]))
}

fn query_multi_sz(subkey: &str, name: &str) -> Option<Vec<String>> {
    let (ty, buf) = query_raw_value(subkey, name)?;
    if ty != REG_MULTI_SZ {
        return None;
    }
    let u16s: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &ch) in u16s.iter().enumerate() {
        if ch == 0 {
            if i > start {
                out.push(String::from_utf16_lossy(&u16s[start..i]));
            }
            start = i + 1;
        }
    }
    Some(out)
}

fn query_dword(subkey: &str, name: &str) -> Option<u32> {
    let (ty, buf) = query_raw_value(subkey, name)?;
    if ty != REG_DWORD || buf.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]))
}

fn delete_value(subkey: &str, name: &str) -> Result<(), String> {
    unsafe {
        let mut hk = HKEY::default();
        let w_sub = HSTRING::from(subkey);
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &w_sub, 0, KEY_WRITE, &mut hk) != ERROR_SUCCESS {
            return Ok(());
        }
        let w_name = HSTRING::from(name);
        let _ = RegDeleteValueW(hk, &w_name);
        let _ = RegCloseKey(hk);
        Ok(())
    }
}

fn delete_tree(subkey: &str) -> Result<(), String> {
    unsafe {
        let w_sub = HSTRING::from(subkey);
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, &w_sub);
        Ok(())
    }
}

fn list_subkeys(subkey: &str) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let mut hk = HKEY::default();
        let w_sub = HSTRING::from(subkey);
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &w_sub, 0, KEY_ENUMERATE_SUB_KEYS, &mut hk)
            != ERROR_SUCCESS
        {
            return out;
        }
        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut len = name_buf.len() as u32;
            let status = RegEnumKeyExW(
                hk,
                idx,
                windows::core::PWSTR(name_buf.as_mut_ptr()),
                &mut len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            );
            if status != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name_buf[..len as usize]));
            idx += 1;
        }
        let _ = RegCloseKey(hk);
    }
    out
}


