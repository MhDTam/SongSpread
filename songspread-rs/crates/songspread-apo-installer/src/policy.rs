//! Targeted per-endpoint Windows Core Audio reload via `IPolicyConfig`.
//!
//! Instead of stopping `Audiosrv` or `AudioEndpointBuilder` (which tears down virtual audio
//! endpoints and causes apps like SteelSeries GG Sonar to drop their saved Mic/Headset bindings),
//! toggling `PKEY_AudioEndpoint_Disable_SysFx` on ONLY the target capture endpoint prompts
//! `audiodg.exe` to rebuild that single microphone's APO pipeline while every other device
//! (headsets, speakers, SteelSeries Sonar virtual devices) stays 100% untouched.

use std::ffi::c_void;
use std::thread;
use std::time::Duration;

use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR};
use windows::Win32::Foundation::BOOL;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

// CPolicyConfigClient {870af99c-171d-4f9e-af0d-e63df40c2bc9}
const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
// IPolicyConfig {f8679f50-850a-41cf-9c72-430f290290c8} (Win7/8/10/11)
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

// PKEY_AudioEndpoint_Disable_SysFx = {1da5d803-d492-4edd-8c23-e0c0ffee7f0e}, 5
const PKEY_AUDIO_ENDPOINT_DISABLE_SYSFX: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
    pid: 5,
};

const VT_UI4: u16 = 19;

/// Exact 24-byte `PROPVARIANT` layout for a `VT_UI4` (`u32`) value on x64 Windows.
#[repr(C)]
struct PropVariantU32 {
    vt: u16,
    reserved1: u16,
    reserved2: u16,
    reserved3: u16,
    val: u32,
    pad: [u32; 3],
}

impl PropVariantU32 {
    fn new(val: u32) -> Self {
        Self {
            vt: VT_UI4,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            val,
            pad: [0; 3],
        }
    }
}

/// Exact COM vtable layout for `IPolicyConfig` (`{f8679f50-850a-41cf-9c72-430f290290c8}`).
#[repr(C)]
struct IPolicyConfigVtbl {
    // IUnknown (slots 0..=2)
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(this: *mut c_void) -> u32,
    // IPolicyConfig (slots 3..=10)
    get_mix_format: *const c_void,
    get_device_format: *const c_void,
    reset_device_format: *const c_void,
    set_device_format: *const c_void,
    get_processing_period: *const c_void,
    set_processing_period: *const c_void,
    get_share_mode: *const c_void,
    set_share_mode: *const c_void,
    // Slot 11: GetPropertyValue(PCWSTR pszDeviceName, BOOL bFxStore, const PROPERTYKEY* pKey, PROPVARIANT* pv)
    get_property_value: unsafe extern "system" fn(
        this: *mut c_void,
        device_id: PCWSTR,
        fx_store: BOOL,
        key: *const PROPERTYKEY,
        value: *mut PropVariantU32,
    ) -> HRESULT,
    // Slot 12: SetPropertyValue(PCWSTR pszDeviceName, BOOL bFxStore, const PROPERTYKEY* pKey, PROPVARIANT* pv)
    set_property_value: unsafe extern "system" fn(
        this: *mut c_void,
        device_id: PCWSTR,
        fx_store: BOOL,
        key: *const PROPERTYKEY,
        value: *mut PropVariantU32,
    ) -> HRESULT,
    // Slot 13: SetDefaultEndpoint(PCWSTR wszDeviceId, ERole eRole)
    set_default_endpoint: *const c_void,
    // Slot 14: SetEndpointVisibility(PCWSTR wszDeviceId, INT bVisible)
    set_endpoint_visibility: unsafe extern "system" fn(
        this: *mut c_void,
        device_id: PCWSTR,
        visible: i32,
    ) -> HRESULT,
}

struct PolicyConfigHandle {
    raw: *mut c_void,
}

impl PolicyConfigHandle {
    fn open() -> Result<Self, String> {
        unsafe {
            // Ignore RPC_E_CHANGED_MODE if COM is already initialized on this thread.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

            let unk: IUnknown =
                CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
                    .map_err(|e| format!("CoCreateInstance(CPolicyConfigClient) failed: {e}"))?;

            let mut raw: *mut c_void = std::ptr::null_mut();
            let hr = unk.query(&IID_IPOLICY_CONFIG, &mut raw);
            if hr.is_err() || raw.is_null() {
                return Err(format!("QueryInterface(IPolicyConfig) failed: {hr:?}"));
            }
            Ok(Self { raw })
        }
    }

    fn vtbl(&self) -> &IPolicyConfigVtbl {
        unsafe { &*(*(self.raw as *const *const IPolicyConfigVtbl)) }
    }

    pub fn get_disable_sysfx(&self, full_endpoint_id: &str) -> Result<u32, String> {
        let wide = HSTRING::from(full_endpoint_id);
        let mut pv = PropVariantU32::new(0);
        let hr = unsafe {
            (self.vtbl().get_property_value)(
                self.raw,
                PCWSTR(wide.as_ptr()),
                BOOL(1),
                &PKEY_AUDIO_ENDPOINT_DISABLE_SYSFX,
                &mut pv,
            )
        };
        if hr.is_err() {
            return Err(format!("GetPropertyValue(Disable_SysFx) failed: {hr:?}"));
        }
        Ok(pv.val)
    }

    pub fn set_disable_sysfx(&self, full_endpoint_id: &str, disabled: bool) -> Result<(), String> {
        let wide = HSTRING::from(full_endpoint_id);
        let mut pv = PropVariantU32::new(if disabled { 1 } else { 0 });
        let hr = unsafe {
            (self.vtbl().set_property_value)(
                self.raw,
                PCWSTR(wide.as_ptr()),
                BOOL(1),
                &PKEY_AUDIO_ENDPOINT_DISABLE_SYSFX,
                &mut pv,
            )
        };
        if hr.is_err() {
            return Err(format!("SetPropertyValue(Disable_SysFx) failed: {hr:?}"));
        }
        Ok(())
    }

    pub fn set_endpoint_visibility(&self, full_endpoint_id: &str, visible: bool) -> Result<(), String> {
        let wide = HSTRING::from(full_endpoint_id);
        let hr = unsafe {
            (self.vtbl().set_endpoint_visibility)(
                self.raw,
                PCWSTR(wide.as_ptr()),
                if visible { 1 } else { 0 },
            )
        };
        if hr.is_err() {
            return Err(format!("SetEndpointVisibility failed: {hr:?}"));
        }
        Ok(())
    }
}

impl Drop for PolicyConfigHandle {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe {
                (self.vtbl().release)(self.raw);
            }
            self.raw = std::ptr::null_mut();
        }
    }
}

/// Normalize a capture endpoint GUID or full ID into the canonical `{0.0.1.00000000}.{GUID}` ID.
pub fn full_capture_endpoint_id(device_id_or_guid: &str) -> String {
    if device_id_or_guid.starts_with("{0.0.") {
        device_id_or_guid.to_string()
    } else {
        let guid = if let Some(idx) = device_id_or_guid.rfind('.') {
            &device_id_or_guid[idx + 1..]
        } else {
            device_id_or_guid
        };
        format!("{{0.0.1.00000000}}.{guid}")
    }
}

/// Reload the APO graph for a single capture endpoint WITHOUT restarting `Audiosrv` or
/// `AudioEndpointBuilder`, keeping every headset & virtual audio mixer 100% untouched!
///
/// Cycles `SetEndpointVisibility` (0 -> 1) on ONLY this single capture endpoint so Windows
/// Audio Engine actually tears down and re-reads newly added/changed `FxProperties` APO CLSIDs
/// (e.g. first-time USB mic attach or stage switch `MFX` -> `LFX`), then ensures `Disable_SysFx = 0`.
pub fn reload_single_capture_endpoint(device_id_or_guid: &str) -> Result<(), String> {
    let full_id = full_capture_endpoint_id(device_id_or_guid);
    let pc = PolicyConfigHandle::open()?;

    // Ensure Audio Enhancements are toggled cleanly first
    let _ = pc.set_disable_sysfx(&full_id, true);
    thread::sleep(Duration::from_millis(80));
    let _ = pc.set_disable_sysfx(&full_id, false);

    // Cycle visibility of ONLY this single capture endpoint so Audiosrv re-scans FxProperties
    // from the registry immediately (zero impact on speakers, headsets, or virtual mixers!).
    pc.set_endpoint_visibility(&full_id, false)?;
    thread::sleep(Duration::from_millis(240));
    pc.set_endpoint_visibility(&full_id, true)?;
    let _ = pc.set_disable_sysfx(&full_id, false);
    Ok(())
}

/// Read-only probe to verify `IPolicyConfig::GetPropertyValue` works on a given capture endpoint.
pub fn probe_disable_sysfx(device_id_or_guid: &str) -> Result<u32, String> {
    let full_id = full_capture_endpoint_id(device_id_or_guid);
    let pc = PolicyConfigHandle::open()?;
    pc.get_disable_sysfx(&full_id)
}
