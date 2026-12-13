//! Sesli yanit: Windows SAPI, macOS `say` veya Linux `spd-say`.
//! Konusma arka planda calisir, REPL'i kilitlemez.

use std::sync::Mutex;

use crate::lang::Lang;

static SPEECH_LOCK: Mutex<()> = Mutex::new(());

pub fn speak(text: &str, lang: Lang, voice_name: Option<&str>) {
    let clean = sanitize(text);
    if clean.is_empty() {
        return;
    }
    let clean: String = clean.chars().take(600).collect();
    let voice = voice_name.map(|name| name.to_string());

    std::thread::spawn(move || {
        let _guard = SPEECH_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use std::process::Command;

            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
if ($env:JARVIS_VOICE_NAME) {
  $s.SelectVoice($env:JARVIS_VOICE_NAME)
} elseif ($env:JARVIS_VOICE_LANG) {
  $voice = $s.GetInstalledVoices() |
    Where-Object { $_.VoiceInfo.Culture.Name -like ($env:JARVIS_VOICE_LANG + '*') } |
    Select-Object -First 1
  if ($voice) { $s.SelectVoice($voice.VoiceInfo.Name) }
}
$s.Speak($env:JARVIS_SPEAK_TEXT)
"#;
            let _ = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    script,
                ])
                .env("JARVIS_SPEAK_TEXT", &clean)
                .env("JARVIS_VOICE_LANG", lang.code())
                .env("JARVIS_VOICE_NAME", voice.as_deref().unwrap_or(""))
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }

        #[cfg(target_os = "macos")]
        {
            use std::process::Command;
            let _ = Command::new("say").arg(&clean).status();
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use std::process::Command;
            let _ = Command::new("spd-say").arg(&clean).status();
        }

        #[cfg(not(windows))]
        let _ = &voice;
    });
}

fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '*' | '`' | '#' | '_' | '>' | '|' => out.push(' '),
            '\n' | '\r' | '\t' => out.push(' '),
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
