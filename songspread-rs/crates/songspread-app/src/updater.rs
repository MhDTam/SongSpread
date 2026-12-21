//! Native Windows WinHTTP in-app auto-updater for SongSpread (zero OpenSSL/rustls bloat).
//!
//! Checks `https://api.github.com/repos/MhDTam/SongSpread/releases/latest`, downloads the
//! Inno Setup installer (`SongSpread_Setup.exe`) directly inside the app with live progress,
//! verifies the downloaded PE binary, launches it silently with `/AUTOUPDATE`, and triggers
//! a clean app exit so Inno Setup replaces the files and auto-relaunches the new version.

use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use parking_lot::Mutex;
use serde::Deserialize;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/MhDTam/SongSpread/releases/latest";

/// Returns `true` when running inside a Microsoft Store MSIX package.
/// Store builds disable in-app GitHub self-updating to comply with Store policies.
#[cfg(windows)]
pub fn is_msix_packaged() -> bool {
    use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    let mut len = 0u32;
    let rc = unsafe { GetCurrentPackageFullName(&mut len, windows::core::PWSTR::null()) };
    rc != APPMODEL_ERROR_NO_PACKAGE
}

#[cfg(not(windows))]
pub fn is_msix_packaged() -> bool {
    false
}

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    #[allow(dead_code)]
    pub notes: String,
    #[allow(dead_code)]
    pub asset_name: String,
    pub download_url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading {
        info: ReleaseInfo,
        downloaded: u64,
        total: u64,
    },
    Installing {
        version: String,
    },
    ReadyToExit,
    Error(String),
}

pub struct AppUpdater {
    state: Arc<Mutex<UpdateState>>,
    cancel_flag: Arc<AtomicBool>,
    pub banner_dismissed: bool,
    pub modal_dismissed_tag: Option<String>,
    pub last_check_failed: Arc<AtomicBool>,
}

impl AppUpdater {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateState::Idle)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            banner_dismissed: false,
            modal_dismissed_tag: None,
            last_check_failed: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn should_show_modal(&self) -> bool {
        match &*self.state.lock() {
            UpdateState::Available(info) => {
                self.modal_dismissed_tag.as_deref() != Some(info.tag.as_str())
            }
            UpdateState::Downloading { .. } | UpdateState::Installing { .. } => true,
            _ => false,
        }
    }

    pub fn dismiss_modal(&mut self) {
        if let UpdateState::Available(info) = &*self.state.lock() {
            self.modal_dismissed_tag = Some(info.tag.clone());
        }
    }

    pub fn state(&self) -> UpdateState {
        self.state.lock().clone()
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            *self.state.lock(),
            UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing { .. }
        )
    }

    /// Trigger a non-blocking background check against GitHub Releases.
    /// When `silent` is true (startup check), network errors silently revert to `Idle`.
    pub fn check_for_updates(&mut self, ctx: egui::Context, silent: bool) {
        if is_msix_packaged() || self.is_busy() {
            return;
        }
        *self.state.lock() = UpdateState::Checking;
        if !silent {
            self.banner_dismissed = false;
            self.modal_dismissed_tag = None;
        }

        let state = Arc::clone(&self.state);
        let failed = Arc::clone(&self.last_check_failed);
        thread::spawn(move || {
            match fetch_latest_release() {
                Ok(Some(info)) => {
                    failed.store(false, Ordering::Relaxed);
                    *state.lock() = UpdateState::Available(info);
                }
                Ok(None) => {
                    failed.store(false, Ordering::Relaxed);
                    *state.lock() = if silent {
                        UpdateState::Idle
                    } else {
                        UpdateState::UpToDate
                    };
                }
                Err(e) => {
                    failed.store(true, Ordering::Relaxed);
                    *state.lock() = if silent {
                        UpdateState::Idle
                    } else {
                        UpdateState::Error(e)
                    };
                }
            }
            ctx.request_repaint();
        });
    }

    /// Download the release installer directly in-app and run silent self-update.
    pub fn download_and_install(&mut self, info: ReleaseInfo, ctx: egui::Context) {
        if is_msix_packaged()
            || matches!(
                *self.state.lock(),
                UpdateState::Downloading { .. } | UpdateState::Installing { .. }
            )
        {
            return;
        }
        self.cancel_flag.store(false, Ordering::Relaxed);
        let initial_total = info.size_bytes;
        *self.state.lock() = UpdateState::Downloading {
            info: info.clone(),
            downloaded: 0,
            total: initial_total,
        };

        let state = Arc::clone(&self.state);
        let cancel = Arc::clone(&self.cancel_flag);
        thread::spawn(move || {
            let safe_tag: String = info
                .tag
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
                .collect();
            let dest_path: PathBuf =
                std::env::temp_dir().join(format!("SongSpread_Update_{safe_tag}.exe"));

            let dl_res = download_file_winhttp(
                &info.download_url,
                &dest_path,
                &cancel,
                |downloaded, total| {
                    let effective_total = if total > 0 { total } else { info.size_bytes };
                    *state.lock() = UpdateState::Downloading {
                        info: info.clone(),
                        downloaded,
                        total: effective_total,
                    };
                    ctx.request_repaint();
                },
            );

            if cancel.load(Ordering::Relaxed) {
                let _ = std::fs::remove_file(&dest_path);
                *state.lock() = UpdateState::Available(info);
                ctx.request_repaint();
                return;
            }

            match dl_res {
                Ok(()) => {
                    // Verify PE magic header ("MZ") and reasonable installer size (>100 KB)
                    if let Err(e) = verify_downloaded_installer(&dest_path) {
                        let _ = std::fs::remove_file(&dest_path);
                        *state.lock() = UpdateState::Error(e);
                        ctx.request_repaint();
                        return;
                    }

                    *state.lock() = UpdateState::Installing {
                        version: info.version.clone(),
                    };
                    ctx.request_repaint();

                    // Launch Inno Setup in silent auto-update mode (kills/waits for app, replaces files,
                    // and automatically relaunches the new songspread.exe via /AUTOUPDATE!).
                    match Command::new(&dest_path)
                        .args([
                            "/SP-",
                            "/SILENT",
                            "/SUPPRESSMSGBOXES",
                            "/NORESTART",
                            "/CLOSEAPPLICATIONS",
                            "/AUTOUPDATE",
                        ])
                        .spawn()
                    {
                        Ok(_) => {
                            *state.lock() = UpdateState::ReadyToExit;
                        }
                        Err(e) => {
                            *state.lock() = UpdateState::Error(format!(
                                "Failed to launch installer: {e}"
                            ));
                        }
                    }
                    ctx.request_repaint();
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&dest_path);
                    *state.lock() = UpdateState::Error(e);
                    ctx.request_repaint();
                }
            }
        });
    }

    pub fn cancel_download(&mut self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

fn verify_downloaded_installer(path: &PathBuf) -> Result<(), String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Downloaded installer missing: {e}"))?;
    if meta.len() < 100_000 {
        return Err("Downloaded file is too small to be a valid installer".to_string());
    }
    let mut f = File::open(path).map_err(|e| format!("Cannot read downloaded installer: {e}"))?;
    let mut magic = [0u8; 2];
    use std::io::Read;
    f.read_exact(&mut magic)
        .map_err(|e| format!("Failed reading installer header: {e}"))?;
    if &magic != b"MZ" {
        return Err("Downloaded file is not a valid Windows executable".to_string());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// GitHub Release JSON & Semver Parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

fn parse_release_json(json_str: &str, current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let rel: GithubRelease =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid GitHub JSON: {e}"))?;
    if rel.draft || rel.prerelease {
        return Ok(None);
    }
    if !is_newer_version(current_version, &rel.tag_name) {
        return Ok(None);
    }

    // Prefer SongSpread_Setup*.exe, then any *setup*.exe, then any .exe asset
    let asset = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SongSpread_Setup.exe"))
        .or_else(|| {
            rel.assets.iter().find(|a| {
                let lower = a.name.to_ascii_lowercase();
                lower.ends_with(".exe") && (lower.contains("setup") || lower.contains("installer"))
            })
        })
        .or_else(|| {
            rel.assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .ok_or_else(|| "Release has no Windows .exe installer asset".to_string())?;

    let clean_ver = rel.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    Ok(Some(ReleaseInfo {
        tag: rel.tag_name,
        version: clean_ver,
        notes: rel.body,
        asset_name: asset.name.clone(),
        download_url: asset.browser_download_url.clone(),
        size_bytes: asset.size,
    }))
}

fn fetch_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let bytes = http_get_bytes_winhttp(GITHUB_LATEST_RELEASE_URL)?;
    let text = String::from_utf8(bytes)
        .map_err(|e| format!("Invalid UTF-8 from GitHub API: {e}"))?;
    parse_release_json(&text, CURRENT_VERSION)
}

// ---------------------------------------------------------------------------
// Native Windows WinHTTP Client (TLS 1.3 + automatic proxy + redirects)
// ---------------------------------------------------------------------------

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct ParsedUrl {
    host: String,
    port: u16,
    path_and_query: String,
    is_https: bool,
}

fn crack_url(url: &str) -> Result<ParsedUrl, String> {
    let wide = HSTRING::from(url);
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut extra_buf = vec![0u16; 1024];

    let mut comps = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: windows::core::PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: windows::core::PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        lpszExtraInfo: windows::core::PWSTR(extra_buf.as_mut_ptr()),
        dwExtraInfoLength: extra_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(wide.as_wide(), 0, &mut comps)
            .map_err(|e| format!("Invalid URL '{url}': {e}"))?;
    }

    let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
    let path = String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
    let extra = String::from_utf16_lossy(&extra_buf[..comps.dwExtraInfoLength as usize]);
    let path_and_query = if path.is_empty() {
        format!("/{extra}")
    } else {
        format!("{path}{extra}")
    };
    let is_https = comps.nScheme == windows::Win32::Networking::WinHttp::WINHTTP_INTERNET_SCHEME(2); // INTERNET_SCHEME_HTTPS = 2
    Ok(ParsedUrl {
        host,
        port: comps.nPort,
        path_and_query,
        is_https,
    })
}

fn open_winhttp_request(url: &str) -> Result<(WinHttpHandle, WinHttpHandle, WinHttpHandle, u64), String> {
    let parsed = crack_url(url)?;
    let ua = HSTRING::from(format!("SongSpread/{CURRENT_VERSION}"));
    let host_w = HSTRING::from(&parsed.host);
    let path_w = HSTRING::from(&parsed.path_and_query);
    let method_w = HSTRING::from("GET");
    let headers_w = HSTRING::from("Accept: application/vnd.github+json, application/octet-stream\r\n");

    unsafe {
        let session = WinHttpOpen(
            &ua,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let session = WinHttpHandle(session);

        let connect = WinHttpConnect(session.0, &host_w, parsed.port, 0);
        if connect.is_null() {
            return Err(format!("WinHttpConnect({}) failed", parsed.host));
        }
        let connect = WinHttpHandle(connect);

        let flags = if parsed.is_https {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpOpenRequest(
            connect.0,
            &method_w,
            &path_w,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if request.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let request = WinHttpHandle(request);

        WinHttpSendRequest(
            request.0,
            Some(headers_w.as_wide()),
            None,
            0,
            0,
            0,
        )
        .map_err(|e| format!("Network request failed: {e}"))?;

        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("Network response failed: {e}"))?;

        // Check HTTP status code
        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast()),
            &mut status_len,
            std::ptr::null_mut(),
        );
        if status_code < 200 || status_code >= 300 {
            return Err(format!("HTTP error {status_code}"));
        }

        // Read Content-Length if available
        let mut content_len_u32: u32 = 0;
        let mut cl_size = std::mem::size_of::<u32>() as u32;
        let total = if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut content_len_u32 as *mut u32).cast()),
            &mut cl_size,
            std::ptr::null_mut(),
        )
        .is_ok()
        {
            content_len_u32 as u64
        } else {
            0
        };

        Ok((session, connect, request, total))
    }
}

fn http_get_bytes_winhttp(url: &str) -> Result<Vec<u8>, String> {
    let (_s, _c, req, _total) = open_winhttp_request(url)?;
    let mut out = Vec::with_capacity(8192);
    let mut buf = [0u8; 8192];
    unsafe {
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("WinHttpQueryDataAvailable failed: {e}"))?;
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(buf.len()) as u32;
            let mut read_now: u32 = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), to_read, &mut read_now)
                .map_err(|e| format!("WinHttpReadData failed: {e}"))?;
            if read_now == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read_now as usize]);
            if out.len() > 2 * 1024 * 1024 {
                return Err("API response exceeded 2 MB safety limit".to_string());
            }
        }
    }
    Ok(out)
}

fn download_file_winhttp(
    url: &str,
    dest: &PathBuf,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    let (_s, _c, req, total) = open_winhttp_request(url)?;
    let mut file =
        File::create(dest).map_err(|e| format!("Failed creating {}: {e}", dest.display()))?;
    let mut buf = vec![0u8; 65536];
    let mut downloaded: u64 = 0;
    let mut last_reported: u64 = 0;

    unsafe {
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("Download interrupted: {e}"))?;
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(buf.len()) as u32;
            let mut read_now: u32 = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), to_read, &mut read_now)
                .map_err(|e| format!("Download read failed: {e}"))?;
            if read_now == 0 {
                break;
            }
            file.write_all(&buf[..read_now as usize])
                .map_err(|e| format!("Disk write failed: {e}"))?;
            downloaded += read_now as u64;
            if downloaded - last_reported >= 65536 || downloaded == total {
                last_reported = downloaded;
                on_progress(downloaded, total);
            }
        }
    }
    file.flush()
        .map_err(|e| format!("Failed flushing installer file: {e}"))?;
    on_progress(downloaded, total.max(downloaded));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_comparison() {
        assert_eq!(parse_semver("v2.0.0"), Some((2, 0, 0)));
        assert_eq!(parse_semver("2.1.3-beta.1"), Some((2, 1, 3)));
        assert!(is_newer_version("2.0.0", "v2.0.1"));
        assert!(is_newer_version("2.0.0", "v2.1.0"));
        assert!(is_newer_version("2.0.0", "v3.0.0"));
        assert!(!is_newer_version("2.0.0", "v2.0.0"));
        assert!(!is_newer_version("2.0.0", "v1.0.0"));
    }

    #[test]
    fn test_github_release_json_parsing() {
        let sample = r#"{
            "tag_name": "v2.1.0",
            "body": "Bug fixes and faster startup.",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "SongSpread_Setup.exe",
                    "browser_download_url": "https://github.com/MhDTam/SongSpread/releases/download/v2.1.0/SongSpread_Setup.exe",
                    "size": 4500000
                }
            ]
        }"#;
        let info = parse_release_json(sample, "2.0.0").unwrap().unwrap();
        assert_eq!(info.version, "2.1.0");
        assert_eq!(info.asset_name, "SongSpread_Setup.exe");
        assert_eq!(info.size_bytes, 4_500_000);

        // Same or older version should return None
        assert!(parse_release_json(sample, "2.1.0").unwrap().is_none());
        assert!(parse_release_json(sample, "2.2.0").unwrap().is_none());
    }

    #[test]
    fn test_winhttp_github_latest_release_probe() {
        let bytes = http_get_bytes_winhttp(GITHUB_LATEST_RELEASE_URL)
            .expect("WinHTTP GET to GitHub releases API failed");
        let text = String::from_utf8(bytes).expect("UTF-8");
        let rel: GithubRelease = serde_json::from_str(&text).expect("JSON parse");
        println!(
            "Live GitHub latest release via WinHTTP: tag={} assets={}",
            rel.tag_name,
            rel.assets.len()
        );
        assert!(!rel.tag_name.is_empty());

        // Also verify real CDN 302 redirect download + PE header validation!
        if let Some(asset) = rel
            .assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        {
            let tmp = std::env::temp_dir().join("songspread_winhttp_dl_verify.exe");
            let cancel = AtomicBool::new(false);
            let mut max_dl = 0u64;
            download_file_winhttp(&asset.browser_download_url, &tmp, &cancel, |dl, _tot| {
                max_dl = dl;
            })
            .expect("WinHTTP redirect download of GitHub release asset failed");
            verify_downloaded_installer(&tmp).expect("Downloaded installer failed PE verification");
            let _ = std::fs::remove_file(&tmp);
            println!(
                "Live GitHub WinHTTP download verified: {} ({:.2} MB, MZ valid)",
                asset.name,
                max_dl as f64 / (1024.0 * 1024.0)
            );
        }
    }
}
