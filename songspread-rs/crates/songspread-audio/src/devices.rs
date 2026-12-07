use std::path::Path;

use serde::{Deserialize, Serialize};
use songspread_ipc::{is_any_songspread_clsid, APO_CLSID_STR};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    REG_MULTI_SZ, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const PKEY_FX_LFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},1";
const PKEY_FX_SFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},5";
const PKEY_FX_MFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},6";
const PKEY_FX_EFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},7";
const PKEY_COMP_SFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},13";
const PKEY_COMP_MFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},14";
const PKEY_COMP_EFX: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},15";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub guid: String,
    pub name: String,
    pub is_default: bool,
    pub is_virtual_cable: bool,
    pub apo_attached_stage: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ApoSystemStatus {
    pub com_registered: bool,
    pub dll_path: Option<String>,
    pub dll_exists: bool,
    /// `true` when an updated `songspread_apo.dll` sits next to `songspread.exe` and differs
    /// from the currently installed `C:\Windows\System32\songspread_apo.dll`.
    pub dll_update_available: bool,
    /// Number of OTHER active capture microphones that also have SongSpread APO attached
    /// (can cause double-injection comb-filtering / muffled audio if > 0!).
    pub extra_attached_mics: usize,
    pub disable_protected_audiodg: bool,
    pub attached_stage: Option<String>,
    pub ipc_connected: bool,
    pub apo_live: bool,
    pub apo_sample_rate: u32,
    pub apo_channels: u32,
    pub apo_active_instances: u32,
    pub diag_init_calls: u32,
    pub diag_is_in_calls: u32,
    pub diag_is_out_calls: u32,
    pub diag_lock_calls: u32,
    pub diag_last_fmt_tag: u16,
    pub diag_last_fmt_bits: u16,
    pub diag_last_fmt_ch: u8,
    pub diag_last_fmt_sr: u32,
}

pub fn extract_guid(endpoint_id: &str) -> String {
    if let Some(pos) = endpoint_id.rfind('.') {
        endpoint_id[pos + 1..].to_string()
    } else {
        endpoint_id.to_string()
    }
}

pub fn enumerate_capture_devices() -> Vec<AudioDeviceInfo> {
    enumerate_endpoints(true)
}

pub fn enumerate_render_devices() -> Vec<AudioDeviceInfo> {
    enumerate_endpoints(false)
}

fn enumerate_endpoints(is_capture: bool) -> Vec<AudioDeviceInfo> {
    let mut result = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            match CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                Ok(e) => e,
                Err(_) => return result,
            };

        let flow = if is_capture { eCapture } else { eRender };
        let default_id = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .ok()
            .and_then(|d| get_device_id(&d));

        let collection = match enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) {
            Ok(c) => c,
            Err(_) => return result,
        };

        let count = collection.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(dev) = collection.Item(i) {
                let id = match get_device_id(&dev) {
                    Some(id) => id,
                    None => continue,
                };
                let name = get_device_name(&dev).unwrap_or_else(|| id.clone());
                let guid = extract_guid(&id);
                let is_default = default_id.as_deref() == Some(id.as_str());
                let lower = name.to_ascii_lowercase();
                // Only classify actual VB-Cable / Virtual Audio Cable loopback devices as virtual cables;
                // virtual mixer microphones (e.g. SteelSeries Sonar, Voicemeeter, Wave Link) are real
                // Native APO targets and MUST remain visible even when Legacy VB-Cable Mode is off!
                let is_virtual_cable = lower.contains("vb-audio")
                    || lower.contains("cable input")
                    || lower.contains("cable output")
                    || lower.contains("virtual audio cable");
                let apo_attached_stage = if is_capture {
                    detect_attached_stage(&guid)
                } else {
                    None
                };

                result.push(AudioDeviceInfo {
                    id,
                    guid,
                    name,
                    is_default,
                    is_virtual_cable,
                    apo_attached_stage,
                });
            }
        }
    }
    result
}

unsafe fn get_device_id(dev: &IMMDevice) -> Option<String> {
    let pwstr = dev.GetId().ok()?;
    let s = pwstr.to_string().ok();
    CoTaskMemFree(Some(pwstr.0 as *const _));
    s
}

unsafe fn get_device_name(dev: &IMMDevice) -> Option<String> {
    let store = dev.OpenPropertyStore(STGM_READ).ok()?;
    let prop = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
    let s = prop.to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

pub fn query_registry_apo_status(device_guid: Option<&str>) -> ApoSystemStatus {
    let inproc = format!("SOFTWARE\\Classes\\CLSID\\{APO_CLSID_STR}\\InprocServer32");
    let dll_path = query_sz(&inproc, "");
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
    let (attached_stage, outdated_clsid) = device_guid
        .map(|g| detect_attached_stage_info(&extract_guid(g)))
        .unwrap_or((None, false));
    let target_guid = device_guid.map(extract_guid);
    let extra_attached_mics = count_other_attached_capture_devices(target_guid.as_deref());
    // Generic USB class mics (usbaudio.sys) with no OEM modern FX silently ignore MFX and need LFX!
    let bare_usb_needs_lfx = target_guid
        .as_deref()
        .map(|g| attached_stage.as_deref() == Some("mfx") && is_bare_usb_mic_without_modern_fx(g))
        .unwrap_or(false);
    let dll_update_available = if attached_stage.is_some() {
        outdated_clsid
            || bare_usb_needs_lfx
            || !dll_exists
            || check_sibling_apo_dll_differs(dll_path.as_deref())
    } else {
        false
    };

    ApoSystemStatus {
        com_registered,
        dll_path,
        dll_exists,
        dll_update_available,
        extra_attached_mics,
        disable_protected_audiodg,
        attached_stage,
        ..Default::default()
    }
}

fn count_other_attached_capture_devices(selected_guid: Option<&str>) -> usize {
    let caps = enumerate_capture_devices();
    caps.iter()
        .filter(|d| {
            d.apo_attached_stage.is_some()
                && selected_guid
                    .map(|g| !d.guid.eq_ignore_ascii_case(g))
                    .unwrap_or(false)
        })
        .count()
}

fn fnv1a_file(path: &Path) -> Option<(u64, u64)> {
    let bytes = std::fs::read(path).ok()?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in &bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    Some((bytes.len() as u64, h))
}

fn check_sibling_apo_dll_differs(installed_path: Option<&str>) -> bool {
    use std::sync::{Mutex, OnceLock};
    static SIBLING_SIG: OnceLock<Option<(u64, u64)>> = OnceLock::new();
    static INST_CACHE: OnceLock<Mutex<(String, u64, bool)>> = OnceLock::new();

    let Some(inst) = installed_path else {
        return false;
    };
    let Some(sib_sig) = *SIBLING_SIG.get_or_init(|| {
        let sibling = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("songspread_apo.dll")))?;
        fnv1a_file(&sibling)
    }) else {
        return false;
    };

    let inst_path = Path::new(inst);
    let Ok(meta) = std::fs::metadata(inst_path) else {
        return false;
    };
    let inst_len = meta.len();

    // Fast path: cached result when installed path + file size haven't changed (ZERO disk reads!)
    let cache_lock = INST_CACHE.get_or_init(|| Mutex::new((String::new(), 0, false)));
    if let Ok(g) = cache_lock.lock() {
        if g.0 == inst && g.1 == inst_len {
            return g.2;
        }
    }

    let differs = if inst_len != sib_sig.0 {
        true
    } else {
        fnv1a_file(inst_path).map(|sig| sig != sib_sig).unwrap_or(false)
    };
    if let Ok(mut g) = cache_lock.lock() {
        *g = (inst.to_string(), inst_len, differs);
    }
    differs
}

fn is_bare_usb_mic_without_modern_fx(guid: &str) -> bool {
    let props_path = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture\\{guid}\\Properties"
    );
    let enumerator =
        query_sz(&props_path, "{a45c254e-df1c-4efd-8020-67d146a850e0},24").unwrap_or_default();
    if !enumerator.eq_ignore_ascii_case("USB") {
        return false;
    }
    let backup_path = format!("SOFTWARE\\SongSpread\\Backup\\{guid}");
    let oem_has_modern = [
        PKEY_FX_SFX,
        PKEY_FX_MFX,
        PKEY_FX_EFX,
        PKEY_COMP_SFX,
        PKEY_COMP_MFX,
        PKEY_COMP_EFX,
        "{d3993a3f-99c2-4402-b5ec-a92a0367664b},5",
        "{d3993a3f-99c2-4402-b5ec-a92a0367664b},6",
        "{d3993a3f-99c2-4402-b5ec-a92a0367664b},7",
    ]
    .iter()
    .any(|k| query_raw_value(&backup_path, k).is_some());
    !oem_has_modern
}

pub fn detect_attached_stage(guid: &str) -> Option<String> {
    detect_attached_stage_info(guid).0
}

fn detect_attached_stage_info(guid: &str) -> (Option<String>, bool) {
    let fx_path = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture\\{guid}\\FxProperties"
    );
    if let Some(s) = query_sz(&fx_path, PKEY_FX_LFX) {
        if is_any_songspread_clsid(&s) {
            return (Some("lfx".to_string()), !s.eq_ignore_ascii_case(APO_CLSID_STR));
        }
    }
    for (stage_name, single, comp) in [
        ("mfx", PKEY_FX_MFX, PKEY_COMP_MFX),
        ("sfx", PKEY_FX_SFX, PKEY_COMP_SFX),
        ("efx", PKEY_FX_EFX, PKEY_COMP_EFX),
    ] {
        if let Some(s) = query_sz(&fx_path, single) {
            if is_any_songspread_clsid(&s) {
                return (
                    Some(stage_name.to_string()),
                    !s.eq_ignore_ascii_case(APO_CLSID_STR),
                );
            }
        }
        if let Some(list) = query_multi_sz(&fx_path, comp) {
            if let Some(found) = list.iter().find(|s| is_any_songspread_clsid(s)) {
                return (
                    Some(stage_name.to_string()),
                    !found.eq_ignore_ascii_case(APO_CLSID_STR),
                );
            }
        }
    }
    (None, false)
}

/// Launch `songspread-apo-installer.exe` with UAC elevation (`runas`).
pub fn launch_installer_elevated(args: &str) -> Result<(), String> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .ok_or_else(|| "Cannot resolve executable directory".to_string())?;

    let installer = exe_dir.join("songspread-apo-installer.exe");
    if !installer.exists() {
        return Err(format!(
            "Installer not found at {}",
            installer.display()
        ));
    }

    let file_w = HSTRING::from(installer.as_os_str());
    let params_w = HSTRING::from(args);
    let dir_w = HSTRING::from(exe_dir.as_os_str());

    unsafe {
        let hinst = ShellExecuteW(
            None,
            w!("runas"),
            &file_w,
            &params_w,
            &dir_w,
            SW_HIDE,
        );
        if (hinst.0 as isize) <= 32 {
            return Err(format!(
                "UAC elevation cancelled or ShellExecuteW failed (code {})",
                hinst.0 as isize
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Read-only HKLM helpers
// ---------------------------------------------------------------------------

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
        let mut ty = REG_VALUE_TYPE(0);
        let mut size = 0u32;
        if RegQueryValueExW(hk, name_ptr, None, Some(&mut ty), None, Some(&mut size))
            != ERROR_SUCCESS
            || size == 0
        {
            let _ = RegCloseKey(hk);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let st = RegQueryValueExW(
            hk,
            name_ptr,
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(hk);
        if st == ERROR_SUCCESS {
            buf.truncate(size as usize);
            Some((ty, buf))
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
    for (i, &c) in u16s.iter().enumerate() {
        if c == 0 {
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
