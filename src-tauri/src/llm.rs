//! OpenAI uyumlu sohbet API'si (istege bagli "tam beyin").

use std::time::Duration;

use serde_json::{json, Value};

use crate::lang::Lang;

pub struct Llm {
    api_key: String,
    base_url: String,
    model: String,
    history: Vec<(String, String)>,
    max_messages: usize,
}

impl Llm {
    pub fn new(api_key: String, base_url: String, model: String) -> Self {
        Self {
            api_key,
            base_url,
            model,
            history: Vec::new(),
            max_messages: 12,
        }
    }

    pub fn chat(&mut self, user: &str, lang: Lang) -> Result<String, String> {
        let mut messages: Vec<Value> = Vec::new();
        messages.push(json!({ "role": "system", "content": system_prompt(lang) }));
        for (role, content) in &self.history {
            messages.push(json!({ "role": role, "content": content }));
        }
        messages.push(json!({ "role": "user", "content": user }));

        let body = json!({
            "model": self.model,
            "temperature": 0.7,
            "max_tokens": 500,
            "messages": messages,
        });

        let url = format!("{}/chat/completions", self.base_url);
        let response = ureq::post(&url)
            .set("Authorization", &format!("Bearer {}", self.api_key))
            .set("Content-Type", "application/json")
            .timeout(Duration::from_secs(60))
            .send_json(body);

        let value: Value = match response {
            Ok(resp) => resp
                .into_json()
                .map_err(|err| format!("model yaniti okunamadi: {err}"))?,
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                let detail: String = detail.trim().chars().take(240).collect();
                return Err(format!("API hatasi {code}: {detail}"));
            }
            Err(err) => return Err(format!("ag hatasi: {err}")),
        };

        let text = value["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();

        if text.is_empty() {
            return Err("model bos yanit dondurdu".to_string());
        }

        self.history.push(("user".to_string(), user.to_string()));
        self.history.push(("assistant".to_string(), text.clone()));
        while self.history.len() > self.max_messages {
            self.history.remove(0);
        }

        Ok(text)
    }
}

fn system_prompt(lang: Lang) -> String {
    let language_hint = match lang {
        Lang::Tr => "Kullanici Turkce konusuyor: Turkce yanit ver ve ona \"efendim\" diye hitap et.",
        Lang::En => "The user is speaking English: reply in English and address them as \"sir\".",
    };

    format!(
        "You are J.A.R.V.I.S., the Fonix Edition - a witty, loyal AI butler running as a Rust desktop assistant on Windows. \
         {language_hint} \
         Be concise by default (1-3 sentences) unless the user asks for detail. Dry, warm humour is welcome. \
         You run locally with small built-in skills; never claim to have performed actions you cannot actually perform. \
         You may mention your Rust core when it fits."
    )
}
