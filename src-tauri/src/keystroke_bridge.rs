use crate::window::AppControlState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BridgeDiscovery {
    pub version: u32,
    pub port: u16,
    pub pid: u32,
    pub token: String,
}

#[derive(Default)]
pub struct KeystrokeBridgeState {
    pub connected: AtomicBool,
}

pub fn bridge_discovery_path() -> PathBuf {
    let base = dirs::config_dir()
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Keystroke").join("bridge.json")
}

fn read_discovery() -> Option<BridgeDiscovery> {
    let raw = fs::read_to_string(bridge_discovery_path()).ok()?;
    let trimmed = raw.trim_start_matches('\u{FEFF}');
    let info: BridgeDiscovery = serde_json::from_str(trimmed).ok()?;
    if info.port == 0 || info.token.is_empty() {
        return None;
    }
    Some(info)
}

pub fn send_bridge_cmd(mut cmd: Value) -> Result<Value, String> {
    let info = read_discovery().ok_or_else(|| "Keystroke is not running.".to_string())?;
    let addr = SocketAddr::from(([127, 0, 0, 1], info.port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(250))
        .map_err(|_| "Keystroke bridge unreachable.".to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1800)));

    let Some(obj) = cmd.as_object_mut() else {
        return Err("Bridge command must be a JSON object.".to_string());
    };
    obj.insert("token".to_string(), Value::String(info.token));
    let encoded = serde_json::to_string(&cmd).map_err(|e| format!("Encode failed: {e}"))?;
    writeln!(stream, "{encoded}").map_err(|e| format!("Write failed: {e}"))?;
    stream.flush().map_err(|e| format!("Flush failed: {e}"))?;

    let mut line = String::new();
    let mut reader = BufReader::new(stream);
    reader
        .read_line(&mut line)
        .map_err(|e| format!("Read failed: {e}"))?;
    if line.trim().is_empty() {
        return Err("Empty bridge response.".to_string());
    }
    let resp: Value = serde_json::from_str(&line).map_err(|e| format!("Decode failed: {e}"))?;
    if resp.get("ok").and_then(Value::as_bool) != Some(true) {
        let msg = resp
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Keystroke bridge returned an error.");
        return Err(msg.to_string());
    }
    Ok(resp)
}

pub fn is_keystroke_connected() -> bool {
    if read_discovery().is_none() {
        return false;
    }
    send_bridge_cmd(json!({ "cmd": "ping" })).is_ok()
}

pub fn start_keystroke_monitor(app: AppHandle) {
    let initial = is_keystroke_connected();
    app.state::<KeystrokeBridgeState>()
        .connected
        .store(initial, Ordering::Release);
    thread::spawn(move || {
        let mut last = initial;
        loop {
            thread::sleep(Duration::from_millis(1500));
            let ctrl = app.state::<AppControlState>();
            if ctrl.should_quit.load(Ordering::Acquire) {
                break;
            }
            let now = is_keystroke_connected();
            if now != last {
                last = now;
                app.state::<KeystrokeBridgeState>()
                    .connected
                    .store(now, Ordering::Release);
                let _ = app.emit("keystroke:availability", now);
            }
        }
    });
}

pub fn read_preset_json(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    let is_json = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    if !is_json {
        return Err("Only .json preset files are supported.".to_string());
    }
    fs::read_to_string(p).map_err(|e| format!("Failed to read preset JSON: {e}"))
}

pub fn write_preset_json(path: &str, content: &str) -> Result<(), String> {
    let p = Path::new(path);
    let is_json = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    if !is_json {
        return Err("Only .json preset files are supported.".to_string());
    }
    // Validate JSON syntax before writing
    let _: Value = serde_json::from_str(content).map_err(|e| format!("Invalid preset JSON: {e}"))?;
    fs::write(p, content).map_err(|e| format!("Failed to write preset JSON: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_discovery_path_lives_in_keystroke_appdata() {
        let p = bridge_discovery_path().to_string_lossy().to_lowercase();
        assert!(p.contains("keystroke"));
        assert!(p.ends_with("bridge.json"));
    }

    #[test]
    fn preset_json_helpers_reject_non_json_extensions() {
        assert!(read_preset_json("C:\\temp\\bad.exe").is_err());
        assert!(write_preset_json("C:\\temp\\bad.txt", "{}").is_err());
    }
}
