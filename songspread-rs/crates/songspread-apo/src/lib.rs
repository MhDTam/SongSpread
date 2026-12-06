mod apo;

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicI32, Ordering};

use apo::AggregatedApo;
use songspread_ipc::APO_CLSID_GUID;
use windows::core::{implement, Error, IUnknown, Interface, Result, GUID, HRESULT};
use windows::Win32::Foundation::{
    BOOL, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_POINTER, HMODULE, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

static MODULE_REF_COUNT: AtomicI32 = AtomicI32::new(0);

pub fn increment_module_ref() {
    MODULE_REF_COUNT.fetch_add(1, Ordering::Relaxed);
}

pub fn decrement_module_ref() {
    MODULE_REF_COUNT.fetch_sub(1, Ordering::Relaxed);
}

#[implement(IClassFactory)]
struct SongSpreadClassFactory;

impl SongSpreadClassFactory {
    fn new() -> Self {
        increment_module_ref();
        Self
    }
}

impl Drop for SongSpreadClassFactory {
    fn drop(&mut self) {
        decrement_module_ref();
    }
}

impl IClassFactory_Impl for SongSpreadClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Option<&IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        if ppvobject.is_null() || riid.is_null() {
            return Err(Error::from(E_POINTER));
        }
        unsafe {
            *ppvobject = null_mut();
        }

        let outer_raw = match punkouter {
            Some(outer) => {
                // Per COM Aggregation specification: when aggregated (`pUnkOuter != NULL`),
                // caller MUST request `IID_IUnknown` so it receives our non-delegating IUnknown.
                if unsafe { *riid } != IUnknown::IID {
                    return Err(Error::from(CLASS_E_NOAGGREGATION));
                }
                outer.as_raw()
            }
            None => null_mut(),
        };

        unsafe { AggregatedApo::create(outer_raw, riid, ppvobject).ok() }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            increment_module_ref();
        } else {
            decrement_module_ref();
        }
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || rclsid.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();

    if *rclsid != APO_CLSID_GUID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }

    let factory: IUnknown = SongSpreadClassFactory::new().into();
    factory.query(riid, ppv)
}

#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> HRESULT {
    if MODULE_REF_COUNT.load(Ordering::Acquire) <= 0 {
        S_OK
    } else {
        S_FALSE
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hinst_dll: HMODULE,
    fdw_reason: u32,
    _lpv_reserved: *mut c_void,
) -> BOOL {
    if fdw_reason == DLL_PROCESS_ATTACH {
        let _ = DisableThreadLibraryCalls(hinst_dll);
    }
    BOOL(1)
}
