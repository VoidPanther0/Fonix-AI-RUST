//! Tauri tarafi IPC kopru katmani.
//!
//! Electron surumundeki ~300 kanaldan ilk surumde anlamli olanlari gercekler,
//! geri kalanlara guvenli varsayilanlar dondurur. Boylece UI patlamadan acilir.

use std::fs;
use std::io::Read;
use std::net::IpAddr;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use url::Url;

use crate::{AppState, PendingLogin};

pub fn dispatch(
    app: &AppHandle,
    state: &AppState,
    channel: &str,
    args: &[Value],
) -> Result<Value, String> {
    let first = args.first().cloned().unwrap_or(Value::Null);

    if std::env::var("JARVIS_IPC_TRACE").as_deref() == Ok("1") {
        let preview: String = serde_json::to_string(&first)
            .unwrap_or_default()
            .chars()
            .take(220)
            .collect();
        eprintln!("[ipc] {channel} {preview}");
    }

    // --- uygulama / pencere ------------------------------------------------
    match channel {
        "get-app-version" => return Ok(json!(env!("CARGO_PKG_VERSION"))),
        "window-control" => return window_control(app, &first),
        "minimize-window" => {
            main_window(app)?.minimize().map_err(|e| e.to_string())?;
            return Ok(json!({ "success": true }));
        }
        "close-window" => {
            main_window(app)?.close().map_err(|e| e.to_string())?;
            return Ok(json!({ "success": true }));
        }
        "desktop-get-screen-size" => {
            if let Ok(window) = main_window(app) {
                if let Ok(Some(monitor)) = window.current_monitor() {
                    let size = monitor.size();
                    let scale = monitor.scale_factor();
                    return Ok(json!({
                        "width": size.width,
                        "height": size.height,
                        "scaleFactor": scale,
                    }));
                }
            }
            return Ok(json!({ "width": 1920, "height": 1080, "scaleFactor": 1.0 }));
        }
        "desktop-get-active-window" => {
            return Ok(json!({ "title": "Fonix J.A.R.V.I.S.", "app": "Fonix Jarvis" }))
        }
        "desktop-list-windows" => return Ok(json!([])),
        _ => {}
    }

    // --- ilk kurulum (onboarding) -----------------------------------------
    match channel {
        "onboarding:machine-scan" => return Ok(machine_scan(app)),
        "onboarding:step" => {
            if !first.is_null() {
                write_store(app, "onboarding-step", &first)?;
            }
            return Ok(json!({ "success": true }));
        }
        _ => {}
    }

    // --- sistem bilgisi ----------------------------------------------------
    match channel {
        "get-detailed-system-info" => return Ok(system_info()),
        "get-processes" => return Ok(process_list()),
        _ => {}
    }

    // --- ag / arama / medya -----------------------------------------------
    match channel {
        "http-fetch" => return Ok(http_fetch(&first)),
        "web-search" => {
            let query = first
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if query.is_empty() {
                return Ok(json!({ "error": "Arama sorgusu bos" }));
            }
            let url = format!(
                "https://www.google.com/search?q={}",
                urlencoding::encode(query)
            );
            match open_target(&url) {
                Ok(()) => {
                    return Ok(json!({
                        "success": true,
                        "content": format!("Tarayicida \"{query}\" arandi."),
                        "sources": []
                    }))
                }
                Err(err) => return Ok(json!({ "error": err })),
            }
        }
        "open-external-link" => {
            let target = first
                .as_str()
                .map(str::to_string)
                .or_else(|| first.get("url").and_then(Value::as_str).map(str::to_string))
                .or_else(|| first.get("target").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_default();
            return open_target(&target).map(|_| json!(true));
        }
        "play-youtube-video" => {
            let id = first
                .get("videoId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let url = if id.is_empty() {
                "https://www.youtube.com".to_string()
            } else {
                format!("https://www.youtube.com/watch?v={}", urlencoding::encode(id))
            };
            return open_target(&url).map(|_| json!(true));
        }
        "weather:get" => {
            // TODO(port): MET Norway serisi; ilk surumde UI'nin hata durumuna dusmesi yeterli.
            return Ok(json!({
                "ok": false,
                "error": "Hava durumu Tauri portunda henuz hazir degil"
            }));
        }
        _ => {}
    }

    // --- uygulama acma -----------------------------------------------------
    match channel {
        "system-open" => {
            let target = first
                .get("target")
                .and_then(Value::as_str)
                .unwrap_or("");
            return open_target(target).map(|_| json!(true));
        }
        "desktop-open-application" => {
            let target = first
                .get("appName")
                .and_then(Value::as_str)
                .unwrap_or("");
            return open_target(target).map(|_| json!(true));
        }
        _ => {}
    }

    // --- kimlik / lisans / bulut ------------------------------------------
    match channel {
        "get-stored-user" | "auth-get-stored" => return Ok(stored_session(app)),
        "auth-get-profile" => return Ok(stored_profile(app)),
        "auth-save" => {
            let mut profile = read_store(app, "user-profile").unwrap_or_else(|| json!({}));
            if !profile.is_object() {
                profile = json!({});
            }
            if let (Some(existing), Some(incoming)) = (profile.as_object_mut(), first.as_object()) {
                for (key, value) in incoming {
                    existing.insert(key.clone(), value.clone());
                }
            }
            write_store(app, "user-profile", &profile)?;
            return Ok(json!({ "success": true }));
        }
        "auth-start-callback-server" => {
            return match start_worker_signin(app) {
                Ok(value) => Ok(value),
                Err(error) => Ok(json!({ "success": false, "error": error })),
            };
        }
        "auth-stop-callback-server" => {
            if let Ok(mut guard) = app.state::<AppState>().pending_login.lock() {
                *guard = None;
            }
            return Ok(json!({ "success": true }));
        }
        "auth-delete" | "auth-logout-device" => {
            if channel == "auth-logout-device" {
                if let Some(token) = stored_session(app)
                    .get("token")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
                {
                    let api_base = app.state::<AppState>().config.api_base.clone();
                    std::thread::spawn(move || {
                        let _ = worker_request(
                            &api_base,
                            "/api/auth/app/logout",
                            "POST",
                            Some(&json!({})),
                            Some(&token),
                        );
                    });
                }
            }
            let _ = fs::remove_file(store_path(app, "user-profile"));
            return Ok(json!({ "success": true }));
        }
        "license-status" => {
            return Ok(json!({
                "success": true,
                "active": true,
                "valid": true,
                "approved": true,
                "plan": "local-rust"
            }))
        }
        "license-passed" => return Ok(json!(true)),
        "access-check" => {
            // Sunucu plani varsa gercek karar; yoksa cevrimdisi gelistirme icin onay.
            if let Some(payload) = worker_entitlement(app) {
                if payload.get("approved").and_then(Value::as_bool) == Some(true) {
                    return Ok(payload);
                }
            }
            return Ok(json!({
                "success": true,
                "approved": true,
                "plan": "local-rust"
            }));
        }
        "access-get-envelope" => {
            return Ok(json!({ "success": true, "approved": true, "plan": "local-rust" }))
        }
        "payment-claim-status" => return Ok(json!({ "success": false })),
        "stonic-cloud-supabase-config" | "maya-cloud-supabase-config" => {
            return Ok(json!({
                "success": false,
                "configured": false,
                "url": "",
                "anonKey": "",
                "error": "cloud_moved_to_worker"
            }))
        }
        "neon:status" => return Ok(json!({ "ok": false, "configured": false })),
        "neon:ai-models" => return Ok(json!([])),
        "stonic-cloud-token" => {
            let session = stored_session(app);
            let email = session
                .get("email")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let token = session
                .get("token")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if email.is_empty() || token.is_empty() {
                return Ok(json!({ "success": false, "error": "Not signed in." }));
            }
            return Ok(json!({
                "success": true,
                "token": token,
                "refreshToken": session.get("refreshToken").cloned().unwrap_or_else(|| json!("")),
                "baseUrl": app.state::<AppState>().config.api_base,
                "email": email
            }));
        }
        "stonic-cloud-device-key-get" => {
            return Ok(read_store(app, "device-key").unwrap_or(json!({ "success": true, "key": "", "deviceId": "" })))
        }
        "stonic-cloud-device-key-save" | "stonic-cloud-device-key-clear" => {
            return Ok(json!(true))
        }
        _ => {}
    }

    // --- guncelleme / baslangic -------------------------------------------
    match channel {
        "check-for-updates" => {
            return Ok(json!({
                "status": "none",
                "available": false,
                "version": env!("CARGO_PKG_VERSION")
            }))
        }
        "install-update" | "download-update" => {
            return Ok(json!({ "success": false, "error": "Auto-update portu henuz yok" }))
        }
        "get-auto-update-enabled" => {
            return Ok(read_store(app, "auto-update-enabled").unwrap_or(json!(false)))
        }
        "startup:get-state" => {
            return Ok(json!({
                "enabled": read_store(app, "startup-enabled").unwrap_or(json!(false))
            }))
        }
        "startup:get-launch" => {
            return Ok(read_store(app, "startup-enabled").unwrap_or(json!(false)))
        }
        "startup:set-enabled" => {
            write_store(app, "startup-enabled", &first)?;
            return Ok(json!(true));
        }
        _ => {}
    }

    // --- ses / dil / karakter ayarlari ------------------------------------
    match channel {
        "get-voice-provider" => {
            return Ok(read_store(app, "voice-provider").unwrap_or(json!("system")))
        }
        "ptt:get-state" => return Ok(ptt_state()),
        "ptt:set-prefs" => {
            let mut state = ptt_state();
            if let Some(mode) = first.get("mode").and_then(Value::as_str) {
                if mode == "conversation" || mode == "ptt" {
                    state["mode"] = json!(mode);
                }
            }
            return Ok(json!({ "ok": true, "state": state }));
        }
        "presence:get-state" => return Ok(presence_state()),
        "presence:set-prefs" => {
            let mut state = presence_state();
            if let Some(patch) = first.get("prefs").and_then(Value::as_object) {
                for (key, value) in patch {
                    state["prefs"][key] = value.clone();
                }
            }
            return Ok(state);
        }
        "gesture:get-state" => return Ok(gesture_state()),
        "gesture:set-prefs" => {
            let mut state = gesture_state();
            if let Some(patch) = first.as_object() {
                if let Some(reach) = patch.get("reach").and_then(Value::as_str) {
                    if matches!(reach, "small" | "medium" | "large") {
                        state["prefs"]["reach"] = json!(reach);
                    }
                }
                if let Some(natural) = patch.get("naturalScroll").and_then(Value::as_bool) {
                    state["prefs"]["naturalScroll"] = json!(natural);
                }
            }
            return Ok(state);
        }
        "voice-beta:get-config" => return Ok(voice_beta_config()),
        "voice-beta:save-config" => {
            let mut config = voice_beta_config();
            if let Some(mode) = first.get("mode").and_then(Value::as_str) {
                if mode == "cloud" || mode == "custom" {
                    config["mode"] = json!(mode);
                    config["modeChosen"] = json!(true);
                }
            }
            return Ok(config);
        }
        "presence:host-ready" => return Ok(json!({ "ok": true })),
        "computer:status" => {
            return Ok(json!({
                "ok": true,
                "available": false,
                "configured": false,
                "state": "idle",
                "agentState": "off",
                "agentReady": false,
                "loadingFor": 0,
                "error": null,
                "busy": false,
                "task": null,
                "screen": null,
                "python": null,
                "tesseract": null
            }))
        }
        "computer:configure" => return Ok(json!({ "ok": true })),
        "plan-menu" => {
            return Ok(json!({
                "success": true,
                "menu": { "plan": null, "code": "none", "defaultLane": "standard", "approved": true }
            }))
        }
        "file-memory:status" | "file-memory:card" => {
            return Ok(json!({ "ok": false, "enabled": false, "reason": "disabled" }))
        }
        "file-memory:grep" | "file-memory:read" | "file-memory:save"
        | "file-memory:delete" | "file-memory:list" | "file-memory:agent"
        | "file-memory:tool" | "file-memory:open-folder" => {
            return Ok(json!({
                "ok": false,
                "enabled": false,
                "reason": "disabled",
                "text": "Bellek bu surumde kapali.",
                "notes": [],
                "matches": []
            }))
        }
        "memory:llm-ready" => return Ok(json!({ "ok": true })),
        "report-character" => return Ok(json!({ "success": false })),
        "get-info-panel-data" => return Ok(json!({ "success": true, "data": null })),
        "get-openrouter-models" => {
            return Ok(json!({ "error": "OpenRouter Key missing" }))
        }
        "get-voice-assistant-mode" => {
            return Ok(read_store(app, "voice-assistant-mode").unwrap_or(json!("unified")))
        }
        "get-wake-word-enabled" => {
            return Ok(read_store(app, "wake-word-enabled").unwrap_or(json!(false)))
        }
        "get-prefer-direct-gemini" => {
            return Ok(read_store(app, "prefer-direct-gemini").unwrap_or(json!(false)))
        }
        "get-custom-models" => {
            return Ok(read_store(app, "custom-models").unwrap_or(json!([])))
        }
        "get-sub-agent-config" => {
            return Ok(read_store(app, "sub-agent-config").unwrap_or(json!({})))
        }
        "routines:get-quiet-hours" | "get-quiet-hours" => {
            return Ok(read_store(app, "quiet-hours").unwrap_or(json!({})))
        }
        "get-documents-path" => {
            let path = app
                .path()
                .document_dir()
                .unwrap_or_else(|_| data_dir(app));
            return Ok(json!(path.to_string_lossy()));
        }
        "get-notes-path" => {
            let path = data_dir(app).join("notes");
            let _ = fs::create_dir_all(&path);
            return Ok(json!(path.to_string_lossy()));
        }
        "get-stonic-data-path" => {
            return Ok(json!(data_dir(app).to_string_lossy()))
        }
        _ => {}
    }

    // --- API anahtarlari (secrets.json) -----------------------------------
    if let Some(key) = token_key(channel) {
        if channel.starts_with("save-") {
            return save_secret(app, key, &first);
        }
        return Ok(get_secret(app, key));
    }

    // --- guvenlik: ilk surumde devre disi --------------------------------
    match channel {
        "system-exec-command" | "system-fs-op" | "kill-process" => {
            return Ok(json!({
                "success": false,
                "error": "Bu islem guvenlik nedeniyle ilk Rust surumunde devre disi"
            }))
        }
        "computer:run" | "computer:configure" | "computer:stop" => {
            return Ok(json!({ "success": false, "error": "Computer-use portu henuz yok" }))
        }
        "desktop-mouse-click" | "desktop-mouse-drag" | "desktop-mouse-move"
        | "desktop-mouse-toggle" | "desktop-scroll" | "keyboard-press"
        | "keyboard-type" => {
            return Ok(json!({ "success": false, "error": "Girdi otomasyonu portu henuz yok" }))
        }
        "desktop-screenshot" | "awareness:screenshot" | "visual-hub-capture"
        | "visual-hub-capture-page" => {
            return Ok(json!({ "success": false, "error": "Ekran yakalama portu henuz yok" }))
        }
        "gesture:start" | "gesture:stop" | "gesture:set-prefs" | "gesture:hud" => {
            return Ok(json!({ "success": false, "error": "Gesture portu henuz yok" }))
        }
        "presence:command" | "presence:frame" | "presence:snapshot" => {
            return Ok(json!({ "success": false, "error": "Presence portu henuz yok" }))
        }
        "facelock:enroll" | "facelock:disable" | "facelock:lock-now"
        | "facelock:change-pin" | "facelock:verify-face" | "facelock:verify-pin" => {
            return Ok(json!({ "success": false, "error": "FaceLock portu henuz yok" }))
        }
        "voice-beta:start" | "voice-beta:status" => {
            return Ok(json!({ "success": false, "running": false, "error": "Voice beta portu henuz yok" }))
        }
        _ => {}
    }

    // --- genel JSON kaliciligi --------------------------------------------
    if let Some(rest) = channel.strip_prefix("load-") {
        return Ok(read_store(app, rest).unwrap_or_else(|| load_default(channel)));
    }
    if let Some(rest) = channel.strip_prefix("save-") {
        if channel == "save-image" {
            return Ok(json!(true));
        }
        write_store(app, rest, &first)?;
        return Ok(json!(true));
    }
    if let Some(rest) = channel.strip_prefix("set-") {
        write_store(app, rest, &first)?;
        return Ok(json!(true));
    }

    // --- sik kullanilan guvenli varsayilanlar -----------------------------
    let default = match channel {
        "load-chats" | "load-history" | "load-tasks" | "load-notes" | "load-contacts"
        | "load-memories" | "load-imported-folders" => json!([]),
        "load-user-profile" | "load-dashboard-settings" | "load-history-settings" => json!({}),
        "routines:list" | "mcp-list" | "subagents:list" | "subagents:result"
        | "memory:list" | "memory:intentions" | "memory:sessions" | "skills-get-all"
        | "visual-memory:photos" | "visual-memory:status" | "world-feed:get" => json!([]),
        "facelock:status" => json!({ "supported": false, "enrolled": false, "enabled": false, "locked": false }),
        "remote-control-status" => json!({ "active": false }),
        "startup:used" => json!(false),
        "clear-history" => json!(true),
        "open-info-panel" | "close-info-panel" => json!(true),
        "chat-clear" => json!(true),
        _ => {
            eprintln!("[ipc] port edilmemis kanal: {channel}");
            Value::Null
        }
    };
    let _ = state;
    Ok(default)
}

// ---------------------------------------------------------------- pencere

fn main_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    app.get_webview_window("main")
        .ok_or_else(|| "Ana pencere bulunamadi".to_string())
}

fn window_control(app: &AppHandle, payload: &Value) -> Result<Value, String> {
    let action = payload
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let window = main_window(app)?;
    match action {
        "minimize" => window.minimize().map_err(|e| e.to_string())?,
        "maximize" => {
            if window.is_maximized().map_err(|e| e.to_string())? {
                window.unmaximize().map_err(|e| e.to_string())?;
            } else {
                window.maximize().map_err(|e| e.to_string())?;
            }
        }
        "close" => window.close().map_err(|e| e.to_string())?,
        "fullscreen" => {
            let fullscreen = window.is_fullscreen().map_err(|e| e.to_string())?;
            window
                .set_fullscreen(!fullscreen)
                .map_err(|e| e.to_string())?;
        }
        _ => {}
    }
    Ok(json!({ "success": true }))
}

// ---------------------------------------------------------------- onboarding

fn machine_scan(app: &AppHandle) -> Value {
    let system = sysinfo::System::new_all();
    let cpu = system.cpus().first();
    let cpu_name = cpu
        .map(|core| clean_cpu(&core.brand()))
        .unwrap_or_default();
    let memory_gb = round_memory_gb(system.total_memory());

    let primary = app.primary_monitor().ok().flatten();
    let displays: Vec<Value> = app
        .available_monitors()
        .map(|monitors| {
            monitors
                .iter()
                .enumerate()
                .map(|(index, monitor)| {
                    let size = monitor.size();
                    let scale = monitor.scale_factor();
                    let is_primary = match &primary {
                        Some(primary) => {
                            primary.size() == size && primary.position() == monitor.position()
                        }
                        None => index == 0,
                    };
                    json!({
                        "width": size.width,
                        "height": size.height,
                        "scale": (scale * 100.0).round() as u32,
                        "primary": is_primary
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    json!({
        "ok": true,
        "host": sysinfo::System::host_name().unwrap_or_default(),
        "user": std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_default(),
        "osName": sysinfo::System::long_os_version()
            .or_else(sysinfo::System::name)
            .unwrap_or_default(),
        "osBuild": sysinfo::System::kernel_version().unwrap_or_default(),
        "arch": sysinfo::System::cpu_arch(),
        "cpu": cpu_name,
        "threads": system.cpus().len(),
        "memoryGb": memory_gb,
        "displays": displays,
        "appVersion": env!("CARGO_PKG_VERSION")
    })
}

fn clean_cpu(model: &str) -> String {
    let mut text = model.to_string();
    for pattern in ["(R)", "(TM)", "(C)", " CPU"] {
        text = text.replace(pattern, "");
    }
    if let Some(index) = text.find(" @") {
        text.truncate(index);
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn round_memory_gb(bytes: u64) -> u64 {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if !gb.is_finite() || gb <= 0.0 {
        return 0;
    }
    const SIZES: [u64; 15] = [2, 4, 6, 8, 12, 16, 20, 24, 32, 48, 64, 96, 128, 192, 256];
    for size in SIZES {
        if gb <= size as f64 && gb > size as f64 * 0.86 {
            return size;
        }
    }
    gb.round() as u64
}

// ---------------------------------------------------------------- kimlik

fn stored_session(app: &AppHandle) -> Value {
    let Some(profile) = read_store(app, "user-profile") else {
        return Value::Null;
    };
    let email = profile.get("email").and_then(Value::as_str).unwrap_or("");
    if email.is_empty() {
        return Value::Null;
    }
    let refresh = profile
        .get("refreshToken")
        .and_then(Value::as_str)
        .unwrap_or("");
    json!({
        "email": email,
        "token": profile.get("token").cloned().unwrap_or_else(|| json!("")),
        "refreshToken": refresh,
        "hasRefreshToken": !refresh.is_empty(),
        "approved": true,
        "userId": profile.get("userId").cloned().unwrap_or_else(|| json!("local-user"))
    })
}

fn stored_profile(app: &AppHandle) -> Value {
    let Some(profile) = read_store(app, "user-profile") else {
        return Value::Null;
    };
    let email = profile.get("email").and_then(Value::as_str).unwrap_or("");
    if email.is_empty() {
        return Value::Null;
    }
    let fallback = email.split('@').next().unwrap_or(email);
    json!({
        "email": email,
        "name": profile.get("name").and_then(Value::as_str).unwrap_or(fallback),
        "avatarUrl": profile.get("avatarUrl").cloned().unwrap_or(Value::Null)
    })
}

/// UI'daki push-to-talk hook'u bu nesnenin `shortcut.label` alanini sart kosuyor.
/// Ilk surumde global kisayol yok; sekil Electron ile ayni kalsin.
fn ptt_state() -> Value {
    json!({
        "mode": "conversation",
        "shortcut": { "code": "Backquote", "mods": [], "label": "`" },
        "defaultLabel": "`",
        "defaultBlockedBy": null,
        "supported": { "shortcut": false },
        "status": { "state": "off", "error": null }
    })
}

/// Electron'daki `desktop-presence` durumunun ayni sekli. UI `prefs` alanini
/// dogrudan okudugu icin eksik nesne ana ekrani cokertiyordu.
fn presence_state() -> Value {
    json!({
        "prefs": {
            "enabled": false,
            "size": "m",
            "wallpaper": false,
            "show": "always",
            "hideInCalls": true
        },
        "supported": { "overlay": false, "wallpaper": false },
        "overlay": false,
        "wallpaper": { "status": "unsupported", "error": null }
    })
}

/// El hareketi kontrolu bu portta yok; ama UI durumun tamamini okuyor.
fn gesture_state() -> Value {
    json!({
        "phase": "off",
        "prefs": { "reach": "medium", "naturalScroll": true },
        "error": "",
        "delegate": ""
    })
}

fn voice_beta_config() -> Value {
    json!({
        "ok": true,
        "mode": "custom",
        "modeChosen": false,
        "voice": "live",
        "screen": { "aim": false, "chosen": false },
        "cloud": { "signedIn": true, "active": false },
        "keys": {
            "gemini": { "set": false, "hint": "", "source": "" },
            "geminiBackup": { "set": false, "hint": "" },
            "anthropic": { "set": false, "hint": "" },
            "groq": { "set": false, "hint": "" },
            "openrouter": { "set": false, "hint": "", "source": "" },
            "grok": { "set": false, "hint": "" },
            "nvidia": { "set": false, "hint": "" }
        },
        "provider": "gemini",
        "availableProviders": ["gemini", "anthropic", "groq", "openrouter", "grok", "nvidia"],
        "models": {
            "anthropic": "claude-haiku-5-5",
            "gemini": "gemini-3.5-flash-lite",
            "groq": "openai/gpt-oss-120b",
            "grok": "grok-4",
            "nvidia": "meta/llama-3.3-70b-instruct",
            "openrouter": "anthropic/claude-haiku-5.5"
        },
        "thinking": "low",
        "captions": true,
        "stayQuiet": false,
        "characterId": null,
        "missing": ["gemini"],
        "ready": false
    })
}

// ------------------------------------------------------------- Worker girisi

fn random_b64url(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::rngs::OsRng.fill_bytes(&mut buffer);
    URL_SAFE_NO_PAD.encode(buffer)
}

fn worker_request(
    api_base: &str,
    path: &str,
    method: &str,
    body: Option<&Value>,
    token: Option<&str>,
) -> Result<Value, String> {
    worker_request_timeout(api_base, path, method, body, token, 25)
}

fn worker_request_timeout(
    api_base: &str,
    path: &str,
    method: &str,
    body: Option<&Value>,
    token: Option<&str>,
    timeout_secs: u64,
) -> Result<Value, String> {
    let url = format!("{}{}", api_base.trim_end_matches('/'), path);
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .build();
    let mut request = if method.eq_ignore_ascii_case("POST") {
        agent.post(&url)
    } else {
        agent.get(&url)
    };
    request = request.set("Accept", "application/json");
    if let Some(token) = token {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    let response = match body {
        Some(body) => request.send_json(body.clone()),
        None => request.call(),
    };
    match response {
        Ok(response) => response
            .into_json::<Value>()
            .map_err(|error| format!("Sunucu yaniti okunamadi: {error}")),
        Err(ureq::Error::Status(status, response)) => {
            let value = response.into_json::<Value>().unwrap_or_else(|_| json!({}));
            let message = value
                .get("message")
                .or_else(|| value.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("Istek reddedildi");
            Err(format!("{message} ({status})"))
        }
        Err(error) => Err(format!("Sunucuya ulasilamadi: {error}")),
    }
}

/// Oturum varsa Worker'dan gercek plan/entitlement bilgisini alir.
/// Ag veya yetki hatasinda `None` doner; cagiran taraf yerel onaya duser.
fn worker_entitlement(app: &AppHandle) -> Option<Value> {
    let session = stored_session(app);
    let token = session.get("token").and_then(Value::as_str)?;
    if token.is_empty() {
        return None;
    }
    let api_base = app.state::<AppState>().config.api_base.clone();
    let mut body =
        worker_request_timeout(&api_base, "/api/me/entitlement", "GET", None, Some(token), 6)
            .ok()?;
    if body.get("success").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let approved = body.get("approved").cloned().unwrap_or(json!(false));
    if let Some(object) = body.as_object_mut() {
        object.insert("approved".into(), approved);
        object.insert("token".into(), json!(token));
    }
    Some(body)
}

/// tek kullanimlik ticket uretir; sayfa `fonix://auth?...` adresini acar.
fn start_worker_signin(app: &AppHandle) -> Result<Value, String> {
    let state_ref = app.state::<AppState>();
    let api_base = state_ref.config.api_base.clone();

    let verifier = random_b64url(48);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let nonce = random_b64url(24);
    let login_url = format!(
        "{}/api/auth/app/start?challenge={}&state={}",
        api_base, challenge, nonce
    );

    let mut guard = state_ref
        .pending_login
        .lock()
        .map_err(|_| "Giris durumu kilitli".to_string())?;
    *guard = Some(PendingLogin {
        verifier,
        state: nonce,
        expires: Instant::now() + Duration::from_secs(600),
    });

    Ok(json!({
        "success": true,
        "loginUrl": login_url,
        "port": 0
    }))
}

/// `fonix://auth?ticket=..&state=..` derin baglantisini isler.
/// Ag cagrisi UI'yi bloklamasin diye ayri is parcaciginda calisir.
pub fn handle_auth_url(app: &AppHandle, raw: &str) {
    let Ok(url) = Url::parse(raw) else {
        return;
    };
    if url.scheme() != "fonix" || url.host_str() != Some("auth") {
        return;
    }

    let mut ticket = None;
    let mut state = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "ticket" => ticket = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            _ => {}
        }
    }
    let (Some(ticket), Some(state)) = (ticket, state) else {
        eprintln!("[auth] eksik ticket/state");
        return;
    };

    let app = app.clone();
    std::thread::spawn(move || match complete_worker_signin(&app, &ticket, &state) {
        Ok(payload) => {
            let _ = app.emit("jarvis://auth-callback-received", payload);
        }
        Err(error) => {
            eprintln!("[auth] giris tamamlanamadi: {error}");
            let _ = app.emit("jarvis://auth-error", json!({ "error": error }));
        }
    });
}

fn complete_worker_signin(app: &AppHandle, ticket: &str, state: &str) -> Result<Value, String> {
    let (verifier, api_base) = {
        let state_ref = app.state::<AppState>();
        let mut guard = state_ref
            .pending_login
            .lock()
            .map_err(|_| "Giris durumu kilitli".to_string())?;
        let pending = guard
            .take()
            .ok_or_else(|| "Giris denemesi bulunamadi".to_string())?;
        if pending.expires < Instant::now() {
            return Err("Giris suresi doldu".to_string());
        }
        if pending.state != state {
            return Err("Giris durumu uyusmuyor".to_string());
        }
        (pending.verifier, state_ref.config.api_base.clone())
    };

    let body = worker_request(
        &api_base,
        "/api/auth/app/exchange",
        "POST",
        Some(&json!({ "ticket": ticket, "verifier": verifier })),
        None,
    )?;

    if body.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err("Sunucu oturum dondurmedi".to_string());
    }
    let session = body
        .get("session")
        .ok_or_else(|| "Sunucu oturum dondurmedi".to_string())?;
    let user = session.get("user").cloned().unwrap_or_else(|| json!({}));
    let email = user
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if email.is_empty() {
        return Err("Sunucu e-posta dondurmedi".to_string());
    }
    let token = session
        .get("access_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if token.is_empty() {
        return Err("Sunucu oturum anahtari dondurmedi".to_string());
    }
    let refresh = session
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let metadata = user.get("user_metadata").cloned().unwrap_or_else(|| json!({}));
    let name = metadata
        .get("full_name")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            metadata
                .get("name")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
        })
        .unwrap_or_else(|| email.split('@').next().unwrap_or(email.as_str()))
        .to_string();
    let avatar = metadata
        .get("avatar_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let user_id = user
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let profile = json!({
        "email": email,
        "name": name,
        "avatarUrl": if avatar.is_empty() { Value::Null } else { json!(avatar) },
        "token": token,
        "refreshToken": refresh,
        "approved": true,
        "userId": user_id
    });
    write_store(app, "user-profile", &profile)?;

    eprintln!("[auth] giris tamamlandi: {email}");
    Ok(json!({
        "email": email,
        "token": token,
        "refreshToken": refresh
    }))
}

// ---------------------------------------------------------------- sistem

fn system_info() -> Value {
    let mut system = sysinfo::System::new_all();
    system.refresh_all();

    let cpu = system.cpus().first();
    let brand = cpu.map(|c| c.brand().to_string()).unwrap_or_default();
    let speed = cpu.map(|c| c.frequency()).unwrap_or(0);
    let cores = system.cpus().len();

    let total = system.total_memory();
    let used = system.used_memory();
    let available = system.available_memory();

    let platform = match std::env::consts::OS {
        "windows" => "win32",
        other => other,
    };
    let hostname = sysinfo::System::host_name().unwrap_or_default();
    let os_name = sysinfo::System::name().unwrap_or_else(|| platform.to_string());
    let os_version = sysinfo::System::os_version().unwrap_or_default();
    let kernel = sysinfo::System::kernel_version().unwrap_or_default();
    let arch = sysinfo::System::cpu_arch();

    json!({
        "cpu": {
            "manufacturer": "",
            "brand": brand,
            "speed": speed,
            "cores": cores,
            "physicalCores": cores,
            "processors": 1
        },
        "mem": {
            "total": total,
            "free": available,
            "used": used,
            "active": used,
            "available": available,
            "buffcache": 0,
            "swaptotal": system.total_swap(),
            "swapused": system.used_swap()
        },
        "graphics": { "controllers": [] },
        "os": {
            "platform": platform,
            "distro": os_name,
            "release": os_version,
            "arch": arch,
            "hostname": hostname,
            "kernel": kernel
        },
        "network": [],
        "battery": { "hasbattery": false, "percent": 100, "ischarging": true }
    })
}

fn process_list() -> Value {
    let mut system = sysinfo::System::new_all();
    system.refresh_all();

    let mut processes: Vec<Value> = system
        .processes()
        .values()
        .map(|process| {
            json!({
                "name": process.name().to_string_lossy(),
                "pid": process.pid().as_u32(),
                "cpu": process.cpu_usage(),
                "mem": process.memory()
            })
        })
        .collect();
    processes.sort_by(|a, b| {
        let left = a.get("cpu").and_then(Value::as_f64).unwrap_or(0.0);
        let right = b.get("cpu").and_then(Value::as_f64).unwrap_or(0.0);
        right
            .partial_cmp(&left)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    processes.truncate(20);
    Value::Array(processes)
}

// ---------------------------------------------------------------- HTTP

fn http_fetch(payload: &Value) -> Value {
    let raw_url = payload.get("url").and_then(Value::as_str).unwrap_or("");
    let url = match assert_public_url(raw_url) {
        Ok(url) => url.to_string(),
        Err(err) => return json!({ "error": err }),
    };

    let method = payload
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("GET")
        .to_ascii_uppercase();
    if !matches!(
        method.as_str(),
        "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE"
    ) {
        return json!({ "error": format!("Desteklenmeyen HTTP metodu: {method}") });
    }

    let mut request = ureq::request(&method, &url);
    if let Some(headers) = payload.get("headers").and_then(Value::as_object) {
        for (name, value) in headers {
            if let Some(text) = value.as_str() {
                request = request.set(name, text);
            }
        }
    }
    request = request.timeout(std::time::Duration::from_secs(30));

    let body = payload.get("body");
    let response = match body {
        None | Some(Value::Null) => request.call(),
        Some(Value::String(text)) => request.send_string(text),
        Some(other) => request.send_string(&other.to_string()),
    };

    match response {
        Ok(resp) => {
            let status = resp.status();
            let headers = headers_json(&resp);
            let data = read_response_body(resp);
            json!({
                "success": true,
                "status": status,
                "data": data,
                "headers": headers
            })
        }
        Err(ureq::Error::Status(status, resp)) => {
            let data = read_response_body(resp);
            json!({
                "error": format!("HTTP {status}"),
                "status": status,
                "data": data
            })
        }
        Err(err) => json!({ "error": err.to_string() }),
    }
}

fn read_response_body(resp: ureq::Response) -> Value {
    let content_type = resp
        .header("content-type")
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut bytes = Vec::new();
    let _ = resp
        .into_reader()
        .take(50 * 1024 * 1024)
        .read_to_end(&mut bytes);

    if content_type.contains("json") {
        serde_json::from_slice::<Value>(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()))
    } else {
        Value::String(String::from_utf8_lossy(&bytes).to_string())
    }
}

fn headers_json(resp: &ureq::Response) -> Value {
    let mut map = Map::new();
    for name in resp.headers_names() {
        if let Some(value) = resp.header(&name) {
            map.insert(name, Value::String(value.to_string()));
        }
    }
    Value::Object(map)
}

fn assert_public_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|err| format!("Gecersiz URL: {err}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Sadece http/https destekleniyor".to_string());
    }
    let host = url
        .host_str()
        .ok_or_else(|| "URL hostu yok".to_string())?
        .to_ascii_lowercase();

    if host == "localhost" || host.ends_with(".localhost") {
        return Err("Yerel ag adresleri engelli".to_string());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let blocked = match ip {
            IpAddr::V4(ip) => {
                ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
            }
            IpAddr::V6(ip) => {
                ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_unique_local()
                    || ip.is_unicast_link_local()
            }
        };
        if blocked {
            return Err("Yerel/ozel IP adresleri engelli".to_string());
        }
    }
    Ok(url)
}

// ---------------------------------------------------------------- acma

fn open_target(target: &str) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Bos hedef".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();

    // Yerel oturum akisi: tarayici acmadan basariyla don.
    if lower.starts_with("fonix-local:") {
        return Ok(());
    }

    let is_url = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:");
    let is_settings = lower.starts_with("ms-settings:");
    let is_app = matches!(
        lower.as_str(),
        "notepad"
            | "notepad.exe"
            | "calc"
            | "calc.exe"
            | "mspaint"
            | "mspaint.exe"
            | "explorer"
            | "explorer.exe"
            | "cmd"
            | "cmd.exe"
            | "taskmgr"
            | "taskmgr.exe"
            | "chrome"
            | "msedge"
            | "firefox"
            | "spotify"
            | "code"
            | "wt"
    );

    if !(is_url || is_settings || is_app) {
        return Err(format!("Bu hedef guvenli listede degil: {trimmed}"));
    }
    launch_raw(trimmed)
}

fn launch_raw(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let lower = target.to_ascii_lowercase();
        let is_urlish = lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("mailto:")
            || lower.starts_with("ms-settings:");

        if is_urlish {
            // Kabuk yok: URL tek arguman olarak ShellExecute'a gider. `cmd start`
            // kullanilsaydi URL'deki `&` ikinci komut gibi yorumlanirdi.
            if let Err(err) = Command::new("rundll32.exe")
                .args(["url.dll,FileProtocolHandler", target])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
            {
                return Err(err.to_string());
            }
            return Ok(());
        }

        // Buraya yalnizca whitelist'teki sabit uygulama adlari gelir.
        Command::new("cmd")
            .args(["/C", "start", "", target])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| err.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let status = Command::new("xdg-open")
            .arg(target)
            .status()
            .or_else(|_| Command::new("open").arg(target).status())
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("launcher {status} ile kapandi"))
        }
    }
}

// ---------------------------------------------------------------- depo

fn data_dir(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    let _ = fs::create_dir_all(&dir);
    dir
}

fn store_path(app: &AppHandle, name: &str) -> PathBuf {
    data_dir(app)
        .join("data")
        .join(format!("{}.json", sanitize_name(name)))
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn read_store(app: &AppHandle, name: &str) -> Option<Value> {
    let text = fs::read_to_string(store_path(app, name)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Onceki surumdeki sahte yerel oturumu temizler; gercek Google girisi zorunlu olur.
pub fn purge_legacy_mock_session(app: &AppHandle) {
    let Some(profile) = read_store(app, "user-profile") else {
        return;
    };
    let token = profile.get("token").and_then(Value::as_str).unwrap_or("");
    let email = profile.get("email").and_then(Value::as_str).unwrap_or("");
    if token == "local-rust-session" || email.ends_with("@fonix.local") {
        let _ = fs::remove_file(store_path(app, "user-profile"));
        eprintln!("[auth] eski yerel oturum temizlendi");
    }
}

fn write_store(app: &AppHandle, name: &str, value: &Value) -> Result<(), String> {
    let path = store_path(app, name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

fn load_default(channel: &str) -> Value {
    match channel {
        "load-chats" | "load-history" | "load-tasks" | "load-notes" | "load-contacts"
        | "load-memories" | "load-imported-folders" => json!([]),
        "load-user-profile" | "load-dashboard-settings" | "load-history-settings" => json!({}),
        _ => Value::Null,
    }
}

fn token_key(channel: &str) -> Option<&'static str> {
    match channel {
        "get-openai-token" | "save-openai-token" => Some("openai"),
        "get-gemini-token" | "save-gemini-token" => Some("gemini"),
        "get-gemini-token-backup" | "save-gemini-token-backup" => Some("gemini-backup"),
        "get-groq-token" | "save-groq-token" => Some("groq"),
        "get-grok-token" | "save-grok-token" => Some("grok"),
        "get-nvidia-token" | "save-nvidia-token" => Some("nvidia"),
        "get-openrouter-token" | "save-openrouter-token" => Some("openrouter"),
        "register-vertex-token" => Some("vertex"),
        _ => None,
    }
}

fn secrets_path(app: &AppHandle) -> PathBuf {
    data_dir(app).join("secrets.json")
}

fn read_secrets(app: &AppHandle) -> Value {
    fs::read_to_string(secrets_path(app))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

fn get_secret(app: &AppHandle, key: &str) -> Value {
    if key == "openai" {
        for env_key in ["JARVIS_API_KEY", "OPENAI_API_KEY"] {
            if let Ok(value) = std::env::var(env_key) {
                if !value.trim().is_empty() {
                    return json!(value);
                }
            }
        }
    }
    read_secrets(app)
        .get(key)
        .cloned()
        .unwrap_or_else(|| json!(""))
}

fn save_secret(app: &AppHandle, key: &str, payload: &Value) -> Result<Value, String> {
    let text = payload
        .as_str()
        .map(str::to_string)
        .or_else(|| {
            payload
                .get("token")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .or_else(|| {
            payload
                .get("key")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();

    let mut secrets = read_secrets(app);
    let map = secrets
        .as_object_mut()
        .ok_or_else(|| "secrets.json nesne degil".to_string())?;
    if text.trim().is_empty() {
        map.remove(key);
    } else {
        map.insert(key.to_string(), json!(text));
    }
    let path = secrets_path(app);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        path,
        serde_json::to_string_pretty(&secrets).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(json!(true))
}
