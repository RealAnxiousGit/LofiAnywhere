use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

pub const GITHUB_OWNER: &str = "RealAnxiousGit";
pub const GITHUB_REPO: &str = "LofiAnywhere";
pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/RealAnxiousGit/LofiAnywhere/releases/latest";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_RELEASE_JSON_BYTES: usize = 512 * 1024;
const MAX_DOWNLOAD_BYTES: usize = 120 * 1024 * 1024;
const MIN_ASSET_BYTES: usize = 500_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub changelog: String,
    pub release_url: String,
    pub asset_name: String,
    pub download_url: String,
    pub install_kind: String,
}

#[derive(Default)]
pub struct UpdateState(pub Mutex<Option<UpdateInfo>>);

#[derive(Debug, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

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

fn to_wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Only HTTPS URLs are allowed.".to_string())?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return Err("Missing URL host.".to_string());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && !p.is_empty() => {
            let parsed_port = p
                .parse::<u16>()
                .map_err(|_| "Invalid port in URL.".to_string())?;
            (h.to_string(), parsed_port)
        }
        _ => (authority.to_string(), 443),
    };
    Ok((host, port, path.to_string()))
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed
        .split(['-', '+'])
        .next()
        .unwrap_or("")
        .trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn is_allowed_download_url(url: &str) -> bool {
    url.starts_with("https://github.com/RealAnxiousGit/LofiAnywhere/")
        || url.starts_with("https://objects.githubusercontent.com/")
}

pub fn detect_installed_mode(exe_path: &Path) -> bool {
    if let Some(dir) = exe_path.parent() {
        if dir.join("uninstall.exe").exists() {
            return true;
        }
    }
    if let Some(local_app_data) = dirs::data_local_dir() {
        let install_root = local_app_data.join("LofiAnywhere");
        if exe_path.starts_with(&install_root) {
            return true;
        }
    }
    false
}

pub fn select_update_asset(
    assets: &[GitHubAsset],
    is_installed: bool,
) -> Option<(String, String, &'static str)> {
    let find_matching = |pred: &dyn Fn(&str) -> bool| -> Option<&GitHubAsset> {
        assets
            .iter()
            .find(|a| pred(&a.name.to_ascii_lowercase()) && is_allowed_download_url(&a.browser_download_url))
    };

    if is_installed {
        if let Some(a) = find_matching(&|n| n.ends_with("-setup.exe")) {
            return Some((a.name.clone(), a.browser_download_url.clone(), "installer"));
        }
        if let Some(a) = find_matching(&|n| n == "lofianywhere.exe") {
            return Some((a.name.clone(), a.browser_download_url.clone(), "portable_exe"));
        }
    } else {
        if let Some(a) = find_matching(&|n| n == "lofianywhere.exe" && !n.contains("setup")) {
            return Some((a.name.clone(), a.browser_download_url.clone(), "portable_exe"));
        }
        if let Some(a) = find_matching(&|n| n.ends_with(".zip") && (n.contains("portable") || n.contains("windows"))) {
            return Some((a.name.clone(), a.browser_download_url.clone(), "portable_zip"));
        }
        if let Some(a) = find_matching(&|n| n.ends_with("-setup.exe")) {
            return Some((a.name.clone(), a.browser_download_url.clone(), "installer"));
        }
    }
    None
}

pub fn parse_release_json(
    current_version: &str,
    body: &str,
    is_installed: bool,
) -> Result<Option<UpdateInfo>, String> {
    let release: GitHubRelease =
        serde_json::from_str(body).map_err(|e| format!("Invalid GitHub release payload: {e}"))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    if !is_newer_version(current_version, &release.tag_name) {
        return Ok(None);
    }
    if !is_allowed_download_url(&release.html_url) {
        return Err("Release URL failed origin check.".to_string());
    }
    let Some((asset_name, download_url, install_kind)) =
        select_update_asset(&release.assets, is_installed)
    else {
        return Ok(None);
    };
    if !is_allowed_download_url(&download_url) {
        return Err("Download URL failed origin check.".to_string());
    }

    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let release_name = release
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("LofiAnywhere v{latest_version}"));
    let changelog = release.body.unwrap_or_default();

    Ok(Some(UpdateInfo {
        current_version: current_version.to_string(),
        latest_version,
        release_name,
        changelog,
        release_url: release.html_url,
        asset_name,
        download_url,
        install_kind: install_kind.to_string(),
    }))
}

fn winhttp_get_bytes(url: &str, accept: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let (host, port, path) = parse_https_url(url)?;
    let user_agent = to_wide_z(&format!("LofiAnywhere/{}", env!("CARGO_PKG_VERSION")));
    let host_w = to_wide_z(&host);
    let method_w = to_wide_z("GET");
    let path_w = to_wide_z(&path);
    let headers_w: Vec<u16> = format!("Accept: {accept}\r\nUser-Agent: LofiAnywhere/{}\r\n", env!("CARGO_PKG_VERSION"))
        .encode_utf16()
        .collect();

    unsafe {
        let mut raw_session = WinHttpOpen(
            PCWSTR::from_raw(user_agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if raw_session.is_null() {
            raw_session = WinHttpOpen(
                PCWSTR::from_raw(user_agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
        }
        if raw_session.is_null() {
            return Err("Failed to initialize WinHTTP session.".to_string());
        }
        let session = WinHttpHandle(raw_session);

        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 60_000);

        let raw_conn = WinHttpConnect(session.0, PCWSTR::from_raw(host_w.as_ptr()), port, 0);
        if raw_conn.is_null() {
            return Err(format!("Failed to connect to {host}."));
        }
        let conn = WinHttpHandle(raw_conn);

        let raw_req = WinHttpOpenRequest(
            conn.0,
            PCWSTR::from_raw(method_w.as_ptr()),
            PCWSTR::from_raw(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if raw_req.is_null() {
            return Err("Failed to create HTTPS request.".to_string());
        }
        let req = WinHttpHandle(raw_req);

        WinHttpSendRequest(req.0, Some(&headers_w), None, 0, 0, 0)
            .map_err(|e| format!("HTTPS send failed: {e}"))?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())
            .map_err(|e| format!("HTTPS response failed: {e}"))?;

        let mut status_code: u32 = 0;
        let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
        let mut header_index: u32 = 0;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut c_void),
            &mut status_size,
            &mut header_index,
        )
        .map_err(|e| format!("Failed reading HTTP status: {e}"))?;

        if status_code != 200 {
            return Err(format!("GitHub returned HTTP {status_code}."));
        }

        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut bytes_read: u32 = 0;
            WinHttpReadData(
                req.0,
                buf.as_mut_ptr() as *mut c_void,
                buf.len() as u32,
                &mut bytes_read,
            )
            .map_err(|e| format!("HTTPS stream read failed: {e}"))?;
            if bytes_read == 0 {
                break;
            }
            if out.len() + bytes_read as usize > max_bytes {
                return Err("Download exceeded safety size limit.".to_string());
            }
            out.extend_from_slice(&buf[..bytes_read as usize]);
        }

        Ok(out)
    }
}

pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let bytes = winhttp_get_bytes(
        LATEST_RELEASE_API,
        "application/vnd.github+json",
        MAX_RELEASE_JSON_BYTES,
    )?;
    let body = String::from_utf8(bytes)
        .map_err(|_| "GitHub response was not valid UTF-8.".to_string())?;
    let exe_path = std::env::current_exe().unwrap_or_default();
    let is_installed = detect_installed_mode(&exe_path);
    parse_release_json(env!("CARGO_PKG_VERSION"), &body, is_installed)
}

fn sanitize_asset_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("LofiAnywhere-update.bin");
    base.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

pub fn download_and_stage_update(info: &UpdateInfo) -> Result<PathBuf, String> {
    if !is_allowed_download_url(&info.download_url) {
        return Err("Refusing update download from untrusted URL.".to_string());
    }

    let payload = winhttp_get_bytes(
        &info.download_url,
        "application/octet-stream",
        MAX_DOWNLOAD_BYTES,
    )?;
    if payload.len() < MIN_ASSET_BYTES {
        return Err("Downloaded update payload is unexpectedly small.".to_string());
    }

    match info.install_kind.as_str() {
        "installer" | "portable_exe" => {
            if !payload.starts_with(b"MZ") {
                return Err("Downloaded executable failed MZ signature check.".to_string());
            }
        }
        "portable_zip" => {
            if !payload.starts_with(b"PK") {
                return Err("Downloaded zip archive failed PK signature check.".to_string());
            }
        }
        _ => return Err("Unsupported update package type.".to_string()),
    }

    let stage_dir = std::env::temp_dir().join("LofiAnywhere-update");
    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed creating update staging folder: {e}"))?;

    let safe_name = sanitize_asset_filename(&info.asset_name);
    let dl_path = stage_dir.join(safe_name);
    {
        let mut f =
            File::create(&dl_path).map_err(|e| format!("Failed writing update file: {e}"))?;
        f.write_all(&payload)
            .map_err(|e| format!("Failed flushing update file: {e}"))?;
    }

    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Failed locating current executable: {e}"))?;
    let pid = std::process::id();

    let script_path = stage_dir.join("apply_update.ps1");
    let dl_esc = ps_escape(&dl_path.to_string_lossy());
    let exe_esc = ps_escape(&exe_path.to_string_lossy());
    let stage_esc = ps_escape(&stage_dir.to_string_lossy());
    let kind_esc = ps_escape(&info.install_kind);

    let script_body = format!(
        "$ErrorActionPreference = 'Stop'\n\
         $pidToWait = {pid}\n\
         $dl = '{dl_esc}'\n\
         $exe = '{exe_esc}'\n\
         $stage = '{stage_esc}'\n\
         $kind = '{kind_esc}'\n\
         $logPath = Join-Path $stage 'updater.log'\n\
         try {{\n\
           for ($i = 0; $i -lt 80; $i++) {{\n\
             if (-not (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue)) {{ break }}\n\
             Start-Sleep -Milliseconds 250\n\
           }}\n\
           Start-Sleep -Milliseconds 400\n\
           if ($kind -eq 'installer') {{\n\
             Start-Process -FilePath $dl -ArgumentList '/S','/UPDATE' -Wait\n\
             Start-Sleep -Milliseconds 350\n\
             $launch = $exe\n\
             if (-not (Test-Path -LiteralPath $launch)) {{\n\
               $fallback = Join-Path $env:LOCALAPPDATA 'LofiAnywhere\\LofiAnywhere.exe'\n\
               if (Test-Path -LiteralPath $fallback) {{ $launch = $fallback }}\n\
             }}\n\
             if (Test-Path -LiteralPath $launch) {{\n\
               Start-Process -FilePath $launch -WorkingDirectory (Split-Path -Parent $launch)\n\
             }}\n\
           }} elseif ($kind -eq 'portable_exe') {{\n\
             $bak = $exe + '.bak'\n\
             if (Test-Path -LiteralPath $bak) {{ Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue }}\n\
             if (Test-Path -LiteralPath $exe) {{ Move-Item -LiteralPath $exe -Destination $bak -Force }}\n\
             $moved = $false\n\
             for ($r = 0; $r -lt 12; $r++) {{\n\
               try {{\n\
                 Move-Item -LiteralPath $dl -Destination $exe -Force\n\
                 $moved = $true\n\
                 break\n\
               }} catch {{\n\
                 Start-Sleep -Milliseconds 250\n\
               }}\n\
             }}\n\
             if (-not $moved) {{\n\
               if (Test-Path -LiteralPath $bak) {{ Move-Item -LiteralPath $bak -Destination $exe -Force -ErrorAction SilentlyContinue }}\n\
               throw 'Could not replace LofiAnywhere executable.'\n\
             }}\n\
             Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe)\n\
             Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue\n\
           }} elseif ($kind -eq 'portable_zip') {{\n\
             $extractDir = Join-Path $stage 'extracted'\n\
             Expand-Archive -LiteralPath $dl -DestinationPath $extractDir -Force\n\
             $newExe = Get-ChildItem -Path $extractDir -Recurse -Filter 'LofiAnywhere.exe' | Select-Object -First 1\n\
             if (-not $newExe) {{ throw 'Updated LofiAnywhere.exe missing in archive.' }}\n\
             $bak = $exe + '.bak'\n\
             if (Test-Path -LiteralPath $bak) {{ Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue }}\n\
             if (Test-Path -LiteralPath $exe) {{ Move-Item -LiteralPath $exe -Destination $bak -Force }}\n\
             $moved = $false\n\
             for ($r = 0; $r -lt 12; $r++) {{\n\
               try {{\n\
                 Copy-Item -LiteralPath $newExe.FullName -Destination $exe -Force\n\
                 $moved = $true\n\
                 break\n\
               }} catch {{\n\
                 Start-Sleep -Milliseconds 250\n\
               }}\n\
             }}\n\
             if (-not $moved) {{\n\
               if (Test-Path -LiteralPath $bak) {{ Move-Item -LiteralPath $bak -Destination $exe -Force -ErrorAction SilentlyContinue }}\n\
               throw 'Could not copy updated LofiAnywhere executable.'\n\
             }}\n\
             Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe)\n\
             Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue\n\
           }}\n\
           Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue\n\
         }} catch {{\n\
           Set-Content -LiteralPath $logPath -Value ($_ | Out-String) -ErrorAction SilentlyContinue\n\
           throw\n\
         }}\n"
    );

    fs::write(&script_path, script_body)
        .map_err(|e| format!("Failed writing updater helper script: {e}"))?;

    Ok(script_path)
}

pub fn spawn_updater_helper(script_path: &Path) -> Result<(), String> {
    // Use CREATE_NO_WINDOW without DETACHED_PROCESS so powershell.exe reliably executes after exit
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed launching updater process: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_assets() -> Vec<GitHubAsset> {
        vec![
            GitHubAsset {
                name: "LofiAnywhere_1.3.0_x64-setup.exe".to_string(),
                browser_download_url:
                    "https://github.com/RealAnxiousGit/LofiAnywhere/releases/download/v1.3.0/LofiAnywhere_1.3.0_x64-setup.exe"
                        .to_string(),
            },
            GitHubAsset {
                name: "LofiAnywhere-v1.3.0-windows-x64-portable.zip".to_string(),
                browser_download_url:
                    "https://github.com/RealAnxiousGit/LofiAnywhere/releases/download/v1.3.0/LofiAnywhere-v1.3.0-windows-x64-portable.zip"
                        .to_string(),
            },
            GitHubAsset {
                name: "LofiAnywhere.exe".to_string(),
                browser_download_url:
                    "https://github.com/RealAnxiousGit/LofiAnywhere/releases/download/v1.3.0/LofiAnywhere.exe"
                        .to_string(),
            },
        ]
    }

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert_eq!(parse_semver("1.2.0"), Some((1, 2, 0)));
        assert_eq!(parse_semver("v1.3.0"), Some((1, 3, 0)));
        assert_eq!(parse_semver("V2.0.1-rc.1"), Some((2, 0, 1)));
        assert!(is_newer_version("1.2.0", "v1.2.1"));
        assert!(is_newer_version("1.2.0", "v1.3.0"));
        assert!(!is_newer_version("1.2.0", "v1.2.0"));
        assert!(!is_newer_version("1.2.0", "v1.1.9"));
    }

    #[test]
    fn select_asset_prefers_installer_or_portable_correctly() {
        let assets = sample_assets();
        let installed = select_update_asset(&assets, true).expect("installer match");
        assert_eq!(installed.0, "LofiAnywhere_1.3.0_x64-setup.exe");
        assert_eq!(installed.2, "installer");

        let portable = select_update_asset(&assets, false).expect("portable exe match");
        assert_eq!(portable.0, "LofiAnywhere.exe");
        assert_eq!(portable.2, "portable_exe");
    }

    #[test]
    fn parse_release_json_detects_newer_release_and_blocks_untrusted_urls() {
        let good_json = r###"{
            "tag_name": "v1.3.0",
            "name": "LofiAnywhere v1.3.0",
            "body": "## Changes\n- Added smooth oscilloscope",
            "html_url": "https://github.com/RealAnxiousGit/LofiAnywhere/releases/tag/v1.3.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "LofiAnywhere.exe",
                    "browser_download_url": "https://github.com/RealAnxiousGit/LofiAnywhere/releases/download/v1.3.0/LofiAnywhere.exe"
                }
            ]
        }"###;

        let parsed = parse_release_json("1.2.0", good_json, false)
            .expect("valid json")
            .expect("newer release found");
        assert_eq!(parsed.latest_version, "1.3.0");
        assert_eq!(parsed.install_kind, "portable_exe");
        assert!(parsed.changelog.contains("Added smooth oscilloscope"));

        let untrusted_json = good_json.replace(
            "https://github.com/RealAnxiousGit/LofiAnywhere/releases/download/v1.3.0/LofiAnywhere.exe",
            "https://evil.example.com/payload.exe",
        );
        assert!(parse_release_json("1.2.0", &untrusted_json, false)
            .expect("parses without panic")
            .is_none());
    }

    #[test]
    fn parse_release_json_returns_none_for_same_or_older_version() {
        let same_json = r#"{
            "tag_name": "v1.2.0",
            "name": "LofiAnywhere v1.2.0",
            "body": "Notes",
            "html_url": "https://github.com/RealAnxiousGit/LofiAnywhere/releases/tag/v1.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "LofiAnywhere.exe",
                    "browser_download_url": "https://github.com/RealAnxiousGit/LofiAnywhere/releases/download/v1.2.0/LofiAnywhere.exe"
                }
            ]
        }"#;

        assert!(parse_release_json("1.2.0", same_json, false)
            .expect("valid")
            .is_none());
        assert!(parse_release_json("1.3.0", same_json, false)
            .expect("valid")
            .is_none());
    }

    #[test]
    fn spawn_updater_helper_executes_powershell_script_on_windows() {
        let dir = std::env::temp_dir().join("lofianywhere_spawn_updater_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let script = dir.join("test_marker.ps1");
        let marker = dir.join("done.txt");
        let marker_esc = ps_escape(&marker.to_string_lossy());
        fs::write(&script, format!("Set-Content -LiteralPath '{marker_esc}' -Value 'UPDATED_OK' -NoNewline\n")).unwrap();

        spawn_updater_helper(&script).expect("spawn powershell helper");

        let mut content = None;
        for _ in 0..60 {
            if let Ok(text) = fs::read_to_string(&marker) {
                if !text.is_empty() {
                    content = Some(text);
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        let _ = fs::remove_dir_all(&dir);
        assert_eq!(content.as_deref(), Some("UPDATED_OK"));
    }
}
