use std::path::Path;
use std::ptr::null_mut;

use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL, LUID};
use windows::Win32::Security::Authorization::{
    ConvertStringSidToSidW, SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W,
    GRANT_ACCESS, SE_FILE_OBJECT, SE_REGISTRY_KEY, SET_ACCESS, TRUSTEE_IS_SID, TRUSTEE_W,
};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, ACL, DACL_SECURITY_INFORMATION,
    OWNER_SECURITY_INFORMATION, PSID, SE_PRIVILEGE_ENABLED, SUB_CONTAINERS_AND_OBJECTS_INHERIT,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Registry::KEY_ALL_ACCESS;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const GENERIC_READ_EXEC: u32 = 0x8000_0000 | 0x2000_0000; // GENERIC_READ | GENERIC_EXECUTE

/// Enable a Windows privilege on the current process token (requires Administrator elevation).
pub fn enable_privilege(name: PCWSTR) -> Result<(), String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .map_err(|e| format!("OpenProcessToken failed: {e}"))?;

        let mut luid = LUID::default();
        let lookup = LookupPrivilegeValueW(PCWSTR::null(), name, &mut luid);
        if let Err(e) = lookup {
            let _ = CloseHandle(token);
            return Err(format!("LookupPrivilegeValueW failed: {e}"));
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [windows::Win32::Security::LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };

        let res = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        let _ = CloseHandle(token);
        res.map_err(|e| format!("AdjustTokenPrivileges failed: {e}"))
    }
}

/// Take ownership of a HKLM registry key (commonly owned by TrustedInstaller, e.g. MMDevices FxProperties)
/// and grant BUILTIN\Administrators full access while keeping SYSTEM and LOCAL SERVICE intact.
pub fn take_hklm_registry_ownership(subkey: &str) -> Result<(), String> {
    enable_privilege(w!("SeTakeOwnershipPrivilege"))?;
    enable_privilege(w!("SeRestorePrivilege"))?;
    let _ = enable_privilege(w!("SeBackupPrivilege"));

    // SetNamedSecurityInfoW expects "MACHINE\\..." for HKLM
    let full_name = HSTRING::from(format!("MACHINE\\{subkey}"));

    unsafe {
        // S-1-5-32-544 = BUILTIN\Administrators
        let mut admin_sid = PSID::default();
        ConvertStringSidToSidW(w!("S-1-5-32-544"), &mut admin_sid)
            .map_err(|e| format!("ConvertStringSidToSidW(Admin) failed: {e}"))?;

        // S-1-5-18 = NT AUTHORITY\SYSTEM
        let mut system_sid = PSID::default();
        let _ = ConvertStringSidToSidW(w!("S-1-5-18"), &mut system_sid);

        // S-1-5-19 = NT AUTHORITY\LOCAL SERVICE (audiodg.exe runs as this!)
        let mut ls_sid = PSID::default();
        let _ = ConvertStringSidToSidW(w!("S-1-5-19"), &mut ls_sid);

        // S-1-5-32-545 = BUILTIN\Users
        let mut users_sid = PSID::default();
        let _ = ConvertStringSidToSidW(w!("S-1-5-32-545"), &mut users_sid);

        // Step 1: Take ownership (sets Owner = Administrators)
        let own_err = SetNamedSecurityInfoW(
            &full_name,
            SE_REGISTRY_KEY,
            OWNER_SECURITY_INFORMATION,
            admin_sid,
            PSID::default(),
            None,
            None,
        );
        if own_err.is_err() {
            free_sid(admin_sid);
            free_sid(system_sid);
            free_sid(ls_sid);
            free_sid(users_sid);
            return Err(format!(
                "Failed to take ownership of {subkey}: {:?}",
                own_err
            ));
        }

        // Step 2: Grant Administrators & SYSTEM full access, LOCAL SERVICE & Users read access
        let mut entries = Vec::new();
        entries.push(make_ea(admin_sid, KEY_ALL_ACCESS.0, SET_ACCESS));
        if !system_sid.0.is_null() {
            entries.push(make_ea(system_sid, KEY_ALL_ACCESS.0, GRANT_ACCESS));
        }
        if !ls_sid.0.is_null() {
            entries.push(make_ea(ls_sid, 0x20019, GRANT_ACCESS)); // KEY_READ
        }
        if !users_sid.0.is_null() {
            entries.push(make_ea(users_sid, 0x20019, GRANT_ACCESS)); // KEY_READ
        }

        let mut new_dacl: *mut ACL = null_mut();
        let acl_err = SetEntriesInAclW(Some(&entries), None, &mut new_dacl);
        if acl_err.is_err() {
            free_sid(admin_sid);
            free_sid(system_sid);
            free_sid(ls_sid);
            free_sid(users_sid);
            return Err(format!("SetEntriesInAclW failed: {:?}", acl_err));
        }

        let dacl_err = SetNamedSecurityInfoW(
            &full_name,
            SE_REGISTRY_KEY,
            DACL_SECURITY_INFORMATION,
            PSID::default(),
            PSID::default(),
            Some(new_dacl),
            None,
        );

        if !new_dacl.is_null() {
            let _ = LocalFree(HLOCAL(new_dacl as *mut _));
        }
        free_sid(admin_sid);
        free_sid(system_sid);
        free_sid(ls_sid);
        free_sid(users_sid);

        if dacl_err.is_err() {
            return Err(format!("Failed to set DACL on {subkey}: {:?}", dacl_err));
        }
    }

    Ok(())
}

/// Grant Read & Execute NTFS permissions to LOCAL SERVICE, SYSTEM, Users, and ALL APPLICATION PACKAGES
/// so `audiodg.exe` can always load `songspread_apo.dll` without E_ACCESSDENIED.
pub fn grant_apo_file_permissions(path: &Path) -> Result<(), String> {
    let wide_path = HSTRING::from(path.as_os_str());
    unsafe {
        let sids_to_grant = [
            (w!("S-1-5-18"), 0x1000_0000u32),     // SYSTEM: GENERIC_ALL
            (w!("S-1-5-32-544"), 0x1000_0000u32), // Administrators: GENERIC_ALL
            (w!("S-1-5-19"), GENERIC_READ_EXEC),  // LOCAL SERVICE: RX (audiodg.exe)
            (w!("S-1-5-32-545"), GENERIC_READ_EXEC), // Users: RX
            (w!("S-1-15-2-1"), GENERIC_READ_EXEC),   // ALL APPLICATION PACKAGES: RX
        ];

        let mut raw_sids = Vec::new();
        let mut entries = Vec::new();

        for (sid_str, mask) in sids_to_grant {
            let mut sid = PSID::default();
            if ConvertStringSidToSidW(sid_str, &mut sid).is_ok() && !sid.0.is_null() {
                raw_sids.push(sid);
                entries.push(make_ea(sid, mask, GRANT_ACCESS));
            }
        }

        let mut new_dacl: *mut ACL = null_mut();
        let acl_err = SetEntriesInAclW(Some(&entries), None, &mut new_dacl);
        if acl_err.is_err() {
            for s in raw_sids {
                free_sid(s);
            }
            return Err(format!("SetEntriesInAclW(file) failed: {:?}", acl_err));
        }

        let res = SetNamedSecurityInfoW(
            &wide_path,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            PSID::default(),
            PSID::default(),
            Some(new_dacl),
            None,
        );

        if !new_dacl.is_null() {
            let _ = LocalFree(HLOCAL(new_dacl as *mut _));
        }
        for s in raw_sids {
            free_sid(s);
        }

        if res.is_err() {
            return Err(format!(
                "SetNamedSecurityInfoW({}) failed: {:?}",
                path.display(),
                res
            ));
        }
    }
    Ok(())
}

fn make_ea(
    sid: PSID,
    access_mask: u32,
    mode: windows::Win32::Security::Authorization::ACCESS_MODE,
) -> EXPLICIT_ACCESS_W {
    EXPLICIT_ACCESS_W {
        grfAccessPermissions: access_mask,
        grfAccessMode: mode,
        grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: null_mut(),
            MultipleTrusteeOperation: Default::default(),
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: Default::default(),
            ptstrName: PWSTR(sid.0 as *mut u16),
        },
    }
}

unsafe fn free_sid(sid: PSID) {
    if !sid.0.is_null() {
        let _ = LocalFree(HLOCAL(sid.0));
    }
}
