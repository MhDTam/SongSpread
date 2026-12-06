use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(status) = Command::new("rc.exe").arg("/?").output() {
        if status.status.success() || !status.stdout.is_empty() || !status.stderr.is_empty() {
            return Some(PathBuf::from("rc.exe"));
        }
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits_bin) {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        if let Some(best) = candidates.pop() {
            return Some(best);
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app_icon.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("..").join("..").join("assets").join("app_icon.ico");
    let ico_abs = fs::canonicalize(&ico_path).unwrap_or(ico_path);
    // Strip extended-length \\?\ prefix which rc.exe does not accept in string literals
    let ico_str = ico_abs
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "\\\\");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("songspread_app.rc");
    let res_path = out_dir.join("songspread_app.res");

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "2.0.0".to_string());
    let parts: Vec<u16> = version
        .split('.')
        .filter_map(|s| s.parse::<u16>().ok())
        .collect();
    let maj = parts.first().copied().unwrap_or(2);
    let min = parts.get(1).copied().unwrap_or(0);
    let pat = parts.get(2).copied().unwrap_or(0);

    let rc_content = format!(
        r#"1 ICON "{ico_str}"

1 VERSIONINFO
FILEVERSION {maj},{min},{pat},0
PRODUCTVERSION {maj},{min},{pat},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "MhDTam"
            VALUE "FileDescription", "SongSpread - Low-Latency Windows Soundpad"
            VALUE "FileVersion", "{maj}.{min}.{pat}.0"
            VALUE "InternalName", "songspread.exe"
            VALUE "LegalCopyright", "Copyright (c) 2026 MhDTam"
            VALUE "OriginalFilename", "songspread.exe"
            VALUE "ProductName", "SongSpread"
            VALUE "ProductVersion", "{maj}.{min}.{pat}.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    fs::write(&rc_path, rc_content).expect("Failed to write .rc file");

    let rc_exe = find_rc_exe().expect("Windows SDK rc.exe not found");
    let output = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .output()
        .expect("Failed to invoke rc.exe");

    if !output.status.success() {
        panic!(
            "rc.exe failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
