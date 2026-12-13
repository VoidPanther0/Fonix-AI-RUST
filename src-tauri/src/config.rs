//! Ortam degiskenlerinden gelen yapilandirma (.env destekli).

use crate::lang::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangMode {
    Auto,
    Fixed(Lang),
}

impl LangMode {
    pub fn label(self) -> &'static str {
        match self {
            LangMode::Auto => "auto",
            LangMode::Fixed(Lang::Tr) => "tr",
            LangMode::Fixed(Lang::En) => "en",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub api_key: Option<String>,
    pub base_url: String,
    pub model: String,
    pub lang_mode: LangMode,
    pub voice: bool,
    pub voice_name: Option<String>,
    /// Fonix website Worker (Neon Auth + device token ucu).
    pub api_base: String,
}

impl Config {
    pub fn from_env() -> Self {
        let api_key = env_nonempty("JARVIS_API_KEY")
            .or_else(|| env_nonempty("OPENAI_API_KEY"));

        let base_url = env_nonempty("JARVIS_BASE_URL")
            .unwrap_or_else(|| "https://api.openai.com/v1".to_string())
            .trim_end_matches('/')
            .to_string();

        let model = env_nonempty("JARVIS_MODEL").unwrap_or_else(|| "gpt-4o-mini".to_string());

        // Bu proje Turkce onceliklidir: varsayilan dil Turkce.
        let lang_mode = match env_nonempty("JARVIS_LANG")
            .unwrap_or_else(|| "tr".to_string())
            .to_lowercase()
            .as_str()
        {
            "auto" => LangMode::Auto,
            "en" | "english" => LangMode::Fixed(Lang::En),
            _ => LangMode::Fixed(Lang::Tr),
        };

        let voice = matches!(
            env_nonempty("JARVIS_VOICE")
                .unwrap_or_default()
                .to_lowercase()
                .as_str(),
            "1" | "true" | "on" | "yes"
        );

        let api_base = env_nonempty("STONIC_API_BASE")
            .or_else(|| env_nonempty("FONIX_API_BASE"))
            .unwrap_or_else(|| {
                "https://fonix-ai-webside.sachin-sapkota-dev.workers.dev".to_string()
            })
            .trim_end_matches('/')
            .to_string();

        Self {
            api_key,
            base_url,
            model,
            lang_mode,
            voice,
            voice_name: env_nonempty("JARVIS_VOICE_NAME"),
            api_base,
        }
    }

    pub fn ai_online(&self) -> bool {
        self.api_key.is_some()
    }

    pub fn brain_label(&self) -> String {
        match &self.api_key {
            Some(_) => format!("{} (AI cevrimici)", self.model),
            None => "cevrimdisi yetenekler (AI kapali)".to_string(),
        }
    }
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}
