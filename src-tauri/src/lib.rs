mod config;
mod ipc;
mod lang;
mod llm;
mod skills;
mod voice;

use std::sync::Mutex;
use std::time::Instant;

use serde_json::{json, Value};
use tauri::Manager;

use crate::config::{Config, LangMode};
use crate::lang::Lang;
use crate::llm::Llm;

/// `auth-start-callback-server` ile baslayan masaustu giris denemesi.
/// Verifier yalnizca bellekte tutulur; ticket geldiginde Worker'a gonderilir.
pub struct PendingLogin {
    pub verifier: String,
    pub state: String,
    pub expires: Instant,
}

pub struct AppState {
    pub config: Config,
    pub llm: Mutex<Option<Llm>>,
    pub pending_login: Mutex<Option<PendingLogin>>,
}

#[tauri::command]
fn jarvis_ask(
    state: tauri::State<'_, AppState>,
    text: String,
    lang: Option<String>,
) -> Result<String, String> {
    let input = text.trim();
    if input.is_empty() {
        return Err("Bos mesaj".to_string());
    }

    let selected = match lang.as_deref().map(str::to_lowercase).as_deref() {
        Some("tr") => Lang::Tr,
        Some("en") => Lang::En,
        _ => match state.config.lang_mode {
            LangMode::Fixed(value) => value,
            LangMode::Auto => lang::detect(input),
        },
    };

    let folded = lang::fold(input);
    let brain = state.config.brain_label();
    let ctx = skills::Context {
        lang: selected,
        brain: &brain,
    };
    if let Some(reply) = skills::handle(input, &folded, &ctx) {
        return Ok(reply);
    }

    if state.config.ai_online() {
        let mut guard = state
            .llm
            .lock()
            .map_err(|_| "LLM durumu kilitli".to_string())?;
        if guard.is_none() {
            let api_key = state
                .config
                .api_key
                .clone()
                .ok_or_else(|| "API anahtari yok".to_string())?;
            *guard = Some(Llm::new(
                api_key,
                state.config.base_url.clone(),
                state.config.model.clone(),
            ));
        }
        if let Some(llm) = guard.as_mut() {
            return llm.chat(input, selected);
        }
    }

    Ok(offline_fallback(selected))
}

#[tauri::command]
fn jarvis_config(state: tauri::State<'_, AppState>) -> Value {
    json!({
        "name": "Fonix J.A.R.V.I.S.",
        "version": env!("CARGO_PKG_VERSION"),
        "lang": state.config.lang_mode.label(),
        "aiOnline": state.config.ai_online(),
        "model": state.config.model,
        "voice": state.config.voice,
    })
}

#[tauri::command]
fn jarvis_speak(state: tauri::State<'_, AppState>, text: String, lang: Option<String>) -> bool {
    let selected = match lang.as_deref() {
        Some("en") => Lang::En,
        _ => match state.config.lang_mode {
            LangMode::Fixed(value) => value,
            LangMode::Auto => lang::detect(&text),
        },
    };
    voice::speak(&text, selected, state.config.voice_name.as_deref());
    true
}

#[tauri::command]
fn ipc_invoke(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    channel: String,
    args: Vec<Value>,
) -> Result<Value, String> {
    ipc::dispatch(&app, state.inner(), &channel, &args)
}

fn offline_fallback(lang: Lang) -> String {
    match lang {
        Lang::En => "My offline circuits can handle time, date, weather, apps, web search, math, jokes, coins, dice and system status, sir. For open-ended conversation add JARVIS_API_KEY to .env and restart me.".to_string(),
        Lang::Tr => "Cevrimdisi devrelerim saat, tarih, hava durumu, uygulama acma, web aramasi, matematik, saka, yazi-tura, zar ve sistem bilgisiyle ilgilenir efendim. Serbest sohbet icin .env dosyasina JARVIS_API_KEY ekleyip beni yeniden baslatin.".to_string(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    dotenvy::dotenv().ok();

    let mut builder = tauri::Builder::default();

    // Tek ornek + derin baglanti. Single-instance ilk plugin olmali.
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(
            |app, _argv, _cwd| {
                // Derin baglanti URL'i single-instance'in deep-link ozelligince
                // zaten `on_open_url` olayina donusuyor; burada tekrar islenmez.
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            },
        ));
    }

    builder = builder.plugin(tauri_plugin_deep_link::init());

    builder
        .setup(|app| {
            let config = Config::from_env();
            let llm = if config.ai_online() {
                Some(Llm::new(
                    config.api_key.clone().unwrap_or_default(),
                    config.base_url.clone(),
                    config.model.clone(),
                ))
            } else {
                None
            };

            app.manage(AppState {
                config,
                llm: Mutex::new(llm),
                pending_login: Mutex::new(None),
            });

            ipc::purge_legacy_mock_session(app.handle());

            #[cfg(desktop)]
            {
                use tauri_plugin_deep_link::DeepLinkExt;

                #[cfg(any(windows, target_os = "linux"))]
                if let Err(error) = app.deep_link().register("fonix") {
                    eprintln!("[auth] fonix:// kaydi yapilamadi: {error}");
                }

                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    for url in event.urls() {
                        ipc::handle_auth_url(&handle, url.as_str());
                    }
                });

                // Uygulama kapaliyken gelen baglanti: plugin URL'i baslangicta verir.
                if let Ok(Some(urls)) = app.deep_link().get_current() {
                    for url in urls {
                        ipc::handle_auth_url(app.handle(), url.as_str());
                    }
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            jarvis_ask,
            jarvis_config,
            jarvis_speak,
            ipc_invoke
        ])
        .run(tauri::generate_context!())
        .expect("Fonix Jarvis calistirilamadi");
}
