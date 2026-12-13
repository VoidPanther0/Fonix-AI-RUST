//! Cevrimdisi yetenekler: saat, tarih, hava durumu, uygulama acma,
//! web aramasi, matematik, saka, yazi-tura, zar, sistem bilgisi.

use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local, Timelike};
use serde_json::Value;

use crate::lang::{self, Lang};

pub struct Context<'a> {
    pub lang: Lang,
    pub brain: &'a str,
}

/// Bilinen bir yetenek eslesirse yaniti dondurur, yoksa `None`.
pub fn handle(input: &str, folded: &str, ctx: &Context) -> Option<String> {
    if let Some(reply) = help_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = identity_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = how_are_you_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = thanks_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = time_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = date_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = open_reply(input, folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = weather_reply(input, folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = search_reply(input, folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = math_reply(input, folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = joke_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = coin_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = dice_reply(folded, ctx.lang) {
        return Some(reply);
    }
    if let Some(reply) = system_reply(folded, ctx) {
        return Some(reply);
    }
    if let Some(reply) = greeting_reply(folded, ctx.lang) {
        return Some(reply);
    }
    None
}

fn pick(lang: Lang, en: &str, tr: &str) -> String {
    match lang {
        Lang::En => en.to_string(),
        Lang::Tr => tr.to_string(),
    }
}

// ---------------------------------------------------------------- help

fn help_reply(folded: &str, lang: Lang) -> Option<String> {
    let f = folded
        .trim()
        .trim_matches(|c: char| c.is_ascii_punctuation());
    let wants = matches!(f, "help" | "yardim" | "komutlar" | "commands" | "?")
        || f.contains("what can you do")
        || f.contains("neler yapabilirsin")
        || f.contains("abilities");
    if !wants {
        return None;
    }
    Some(match lang {
        Lang::En => "\
Commands I handle offline, sir:
  help                          this panel
  time / date                   clock and calendar
  weather in Ankara             live weather via wttr.in
  open notepad                  launch a whitelisted app or site
  search for Rust tutorials     Google in your browser
  calculate 12 * 8 + 3          mental arithmetic
  tell me a joke                stand-up routine, mostly
  flip a coin / roll a dice     decisions and chaos
  system info                   status of this machine
  voice on / off                spoken replies
  lang en / tr / auto           language control
  clear / exit                  housekeeping
Anything else goes to my AI brain when JARVIS_API_KEY is configured."
            .to_string(),
        Lang::Tr => "\
Cevrimdisi yeteneklerim, efendim:
  yardim                        bu panel
  saat / tarih                  saat ve takvim
  hava durumu Ankara            wttr.in uzerinden canli hava
  not defterini ac              izinli bir uygulama veya site baslat
  rust egitimi ara              tarayicida Google aramasi
  hesapla 12 * 8 + 3            zihinsel matematik
  saka yap                      stand-up, cogunlukla
  yazi tura / zar at            karar ve kaos
  sistem bilgisi                bu makinenin durumu
  ses ac / kapat                sesli yanitlar
  dil tr / en / auto            dil kontrolu
  temizle / cikis               ev isleri
Bunlarin disindaki her sey, JARVIS_API_KEY tanimliysa yapay zeka beynime gider."
            .to_string(),
    })
}

// ------------------------------------------------------------- kimlik

fn identity_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = ["who are you", "sen kimsin", "adin ne", "ismin ne", "kendini tanit",
        "whats your name", "what is your name", "your name"]
        .iter()
        .any(|phrase| folded.contains(phrase));
    if !wants {
        return None;
    }
    Some(pick(
        lang,
        "I am J.A.R.V.I.S. - Fonix Edition, a bilingual butler compiled in Rust. \
         No garbage collector, no nonsense, entirely at your service, sir.",
        "Ben J.A.R.V.I.S. - Fonix Surumu. Rust ile derlenmis, iki dilli bir usagim. \
         Garbage collector yok, gereksiz laf yok; tamamen emrinizdeyim efendim.",
    ))
}

fn how_are_you_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = ["how are you", "nasilsin", "naber", "nasil gidiyor", "how is it going",
        "hows it going"]
        .iter()
        .any(|phrase| folded.contains(phrase));
    if !wants {
        return None;
    }
    Some(pick(
        lang,
        "Operating at optimal efficiency, sir - Rust core warm, memory safe, mood excellent. And you?",
        "Optimum verimle calisiyorum efendim - Rust cekirdegi sicak, bellek guvenli, keyfim yerinde. Siz nasilsiniz?",
    ))
}

fn thanks_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = lang::has_word(folded, "thanks")
        || lang::has_word(folded, "thank")
        || lang::has_word(folded, "tesekkur")
        || lang::has_word(folded, "sagol")
        || folded.contains("sag ol");
    if !wants {
        return None;
    }
    Some(pick(lang, "Always a pleasure, sir.", "Rica ederim efendim, her zaman."))
}

// ---------------------------------------------------------- saat/tarih

fn time_reply(folded: &str, lang: Lang) -> Option<String> {
    if !(lang::has_word(folded, "saat")
        || lang::has_word(folded, "time")
        || folded.contains("what time"))
    {
        return None;
    }
    let now = Local::now();
    Some(match lang {
        Lang::En => {
            let hour = now.hour() % 12;
            let hour = if hour == 0 { 12 } else { hour };
            let meridiem = if now.hour() < 12 { "AM" } else { "PM" };
            format!("It's {hour}:{:02} {meridiem}, sir.", now.minute())
        }
        Lang::Tr => format!("Saat {:02}:{:02} efendim.", now.hour(), now.minute()),
    })
}

const TR_MONTHS: [&str; 12] = [
    "Ocak", "Subat", "Mart", "Nisan", "Mayis", "Haziran", "Temmuz", "Agustos",
    "Eylul", "Ekim", "Kasim", "Aralik",
];
const TR_DAYS: [&str; 7] = [
    "Pazartesi", "Sali", "Carsamba", "Persembe", "Cuma", "Cumartesi", "Pazar",
];

fn date_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = lang::has_word(folded, "tarih")
        || lang::has_word(folded, "date")
        || lang::has_word(folded, "gunlerden")
        || folded.contains("what day")
        || folded.contains("hangi gun");
    if !wants {
        return None;
    }
    let now = Local::now();
    Some(match lang {
        Lang::En => format!(
            "Today is {}, {} {}, {}.",
            now.format("%A"),
            now.format("%B"),
            now.day(),
            now.year()
        ),
        Lang::Tr => format!(
            "Bugun {} {} {}, gunlerden {} efendim.",
            now.day(),
            TR_MONTHS[now.month0() as usize],
            now.year(),
            TR_DAYS[(now.weekday().number_from_monday() - 1) as usize]
        ),
    })
}

// ----------------------------------------------------------- uygulama

enum Target {
    Command(&'static str),
    Url(String),
}

fn open_reply(input: &str, folded: &str, lang: Lang) -> Option<String> {
    let _ = folded;
    let triggers = ["open", "launch", "start", "ac", "baslat", "calistir"];
    let mut trigger_index = None;
    for (index, token) in input.split_whitespace().enumerate() {
        let key = trim_key(token);
        if triggers.contains(&key.as_str()) {
            trigger_index = Some(index);
            break;
        }
    }
    let start = trigger_index?;

    const FILLER: &[&str] = &[
        "the", "app", "application", "uygulamasini", "uygulama", "program", "programini",
        "please", "lutfen", "for", "me", "bana", "bir", "bir", "jarvis", "efendim",
    ];
    let mut target_tokens = Vec::new();
    for token in input.split_whitespace().skip(start + 1) {
        let key = trim_key(token);
        if key.is_empty() || FILLER.contains(&key.as_str()) {
            continue;
        }
        target_tokens.push(strip_punctuation(token));
        if target_tokens.len() >= 4 {
            break;
        }
    }
    let target = target_tokens.join(" ");
    if target.is_empty() {
        return None;
    }
    let target_key = lang::fold(&target);
    let resolved = resolve_target(&target_key)?;

    match resolved {
        Target::Command(command) => match launch(command) {
            Ok(()) => Some(match lang {
                Lang::En => format!("Opening {target} for you, sir."),
                Lang::Tr => format!("{target} uygulamasini aciyorum efendim."),
            }),
            Err(err) => Some(match lang {
                Lang::En => format!("I couldn't launch that, sir ({err})."),
                Lang::Tr => format!("Baslatamadim efendim ({err})."),
            }),
        },
        Target::Url(url) => match launch(&url) {
            Ok(()) => Some(match lang {
                Lang::En => format!("Opening {url} in your browser, sir."),
                Lang::Tr => format!("Tarayicida {url} adresini aciyorum efendim."),
            }),
            Err(err) => Some(match lang {
                Lang::En => format!("I couldn't open that link, sir ({err})."),
                Lang::Tr => format!("Baglantiyi acamadim efendim ({err})."),
            }),
        },
    }
}

fn resolve_target(key: &str) -> Option<Target> {
    if key.contains("notepad") || key.contains("not defteri") {
        return Some(Target::Command("notepad.exe"));
    }
    if key.contains("hesap makinesi") || key.contains("calculator") || key.contains("calc") {
        return Some(Target::Command("calc.exe"));
    }
    if key.contains("paint") || key.contains("boya") {
        return Some(Target::Command("mspaint.exe"));
    }
    if key.contains("terminal") || key.contains("cmd") || key.contains("komut")
        || key.contains("powershell")
    {
        return Some(Target::Command("cmd.exe"));
    }
    if key.contains("ayar") || key.contains("settings") {
        return Some(Target::Command("ms-settings:"));
    }
    if key.contains("gorev yoneticisi") || key.contains("task manager") {
        return Some(Target::Command("taskmgr.exe"));
    }
    if key.contains("explorer") || key.contains("dosya") || key.contains("files") {
        return Some(Target::Command("explorer.exe"));
    }
    if let Some(url) = site_url(key) {
        return Some(Target::Url(url.to_string()));
    }
    if key.contains("browser") || key.contains("tarayici") || key.contains("internet")
        || key.contains("web")
    {
        return Some(Target::Url("https://www.google.com".to_string()));
    }
    if !key.contains(' ') && key.contains('.') && key.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '/' | ':' | '?')
    }) {
        let url = if key.starts_with("http") {
            key.to_string()
        } else {
            format!("https://{key}")
        };
        return Some(Target::Url(url));
    }
    None
}

fn site_url(key: &str) -> Option<&'static str> {
    let sites = [
        ("youtube", "https://www.youtube.com"),
        ("google", "https://www.google.com"),
        ("github", "https://github.com"),
        ("spotify", "https://open.spotify.com"),
        ("netflix", "https://www.netflix.com"),
        ("chatgpt", "https://chatgpt.com"),
        ("whatsapp", "https://web.whatsapp.com"),
        ("gmail", "https://mail.google.com"),
        ("instagram", "https://www.instagram.com"),
        ("twitter", "https://x.com"),
    ];
    sites
        .iter()
        .find(|(name, _)| key.contains(name))
        .map(|(_, url)| *url)
}

fn launch(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = Command::new("cmd")
            .args(["/C", "start", "", target])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("start {status} ile kapandi"))
        }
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

// ------------------------------------------------------------- hava

fn weather_reply(input: &str, folded: &str, lang: Lang) -> Option<String> {
    let wants = ["hava", "weather", "temperature", "sicaklik", "forecast", "tahmin"]
        .iter()
        .any(|word| lang::has_word(folded, word));
    if !wants {
        return None;
    }

    let city = extract_city(input);
    Some(match fetch_weather(&city, lang) {
        Ok(text) => text,
        Err(err) => match lang {
            Lang::En => format!("My weather feed is unreachable right now, sir ({err})."),
            Lang::Tr => format!("Hava durumu servisine su anda ulasamiyorum efendim ({err})."),
        },
    })
}

fn extract_city(input: &str) -> String {
    const FILLER: &[&str] = &[
        "hava", "havasi", "durumu", "durum", "weather", "temperature", "sicaklik",
        "forecast", "tahmin", "tahmini", "bugun", "today", "yarin", "tomorrow", "the",
        "is", "what", "whats", "how", "hows", "in", "de", "da", "for", "of", "outside",
        "please", "lutfen", "efendim", "sir", "open", "ac", "show", "tell", "me", "bana",
        "goster", "nasil", "ne", "kac", "derece", "and", "ve", "rain", "yagmur", "snow",
        "kar", "wind", "ruzgar", "humidity", "nem", "guzel",
    ];

    let mut tokens = Vec::new();
    for token in input.split_whitespace() {
        let base = token.split('\'').next().unwrap_or(token);
        let key = lang::fold(base)
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_string();
        if key.is_empty() || FILLER.contains(&key.as_str()) {
            continue;
        }
        tokens.push(strip_punctuation(base));
        if tokens.len() >= 3 {
            break;
        }
    }
    tokens.join(" ")
}

fn fetch_weather(city: &str, lang: Lang) -> Result<String, String> {
    let url = if city.is_empty() {
        "https://wttr.in/?format=j1".to_string()
    } else {
        format!("https://wttr.in/{}?format=j1", urlencoding::encode(city))
    };

    let response = ureq::get(&url)
        .set("User-Agent", "curl/8.5.0")
        .timeout(Duration::from_secs(12))
        .call()
        .map_err(|err| err.to_string())?;

    let value: Value = response.into_json().map_err(|err| err.to_string())?;
    let current = value
        .get("current_condition")
        .and_then(|c| c.get(0))
        .ok_or_else(|| "beklenmeyen hava verisi".to_string())?;

    let area = value
        .get("nearest_area")
        .and_then(|a| a.get(0))
        .and_then(|a| a.get("areaName"))
        .and_then(|names| names.get(0))
        .and_then(|name| name.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("konumunuz");

    let temp = value_str(current, "temp_C");
    let feels = value_str(current, "FeelsLikeC");
    let humidity = value_str(current, "humidity");
    let wind = value_str(current, "windspeedKmph");
    let desc = current
        .get("weatherDesc")
        .and_then(|d| d.get(0))
        .and_then(|d| d.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("bilinmeyen kosullar");

    Ok(match lang {
        Lang::En => format!(
            "It's {temp}°C in {area} - {desc}, feels like {feels}°C. \
             Humidity {humidity}%, wind {wind} km/h."
        ),
        Lang::Tr => format!(
            "{area} icin {temp}°C, {}. Hissedilen {feels}°C, nem %{humidity}, ruzgar {wind} km/s.",
            desc_tr(desc)
        ),
    })
}

fn value_str(object: &Value, key: &str) -> String {
    match object.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(value) => value.to_string(),
        None => "?".to_string(),
    }
}

fn desc_tr(desc: &str) -> &str {
    match desc.to_lowercase().as_str() {
        "sunny" => "gunesli",
        "clear" => "acik",
        "partly cloudy" => "parcali bulutlu",
        "cloudy" => "bulutlu",
        "overcast" => "kapali",
        "mist" => "puslu",
        "fog" => "sisli",
        "light rain" => "hafif yagmurlu",
        "moderate rain" => "orta siddetli yagmur",
        "heavy rain" => "siddetli yagmur",
        "light drizzle" => "hafif cisenti",
        "patchy rain nearby" | "patchy rain possible" => "yer yer yagmur",
        "patchy light rain" => "yer yer hafif yagmur",
        "light snow" => "hafif kar",
        "snow" => "kar",
        "thunderstorm" => "gok gurultulu firtina",
        _ => desc,
    }
}

// ------------------------------------------------------------ arama

fn search_reply(input: &str, folded: &str, lang: Lang) -> Option<String> {
    let _ = folded;
    let triggers = ["search", "google", "ara", "arat", "bul", "lookup", "look"];
    let mut trigger_index = None;
    for (index, token) in input.split_whitespace().enumerate() {
        let key = trim_key(token);
        if triggers.contains(&key.as_str()) {
            trigger_index = Some(index);
            break;
        }
    }
    let start = trigger_index?;

    const FILLER: &[&str] = &[
        "search", "for", "google", "da", "de", "a", "the", "on", "internet", "web",
        "please", "lutfen", "look", "lookup", "up", "ara", "arat", "bul", "bana", "me",
        "bir", "jarvis", "efendim", "sir",
    ];

    let words: Vec<&str> = input.split_whitespace().collect();
    let mut query_tokens = Vec::new();
    for token in words.iter().skip(start + 1) {
        let key = trim_key(token);
        if key.is_empty() || FILLER.contains(&key.as_str()) {
            continue;
        }
        query_tokens.push(strip_punctuation(token));
    }
    if query_tokens.is_empty() {
        for token in words.iter().take(start) {
            let key = trim_key(token);
            if key.is_empty() || FILLER.contains(&key.as_str()) {
                continue;
            }
            query_tokens.push(strip_punctuation(token));
        }
    }

    let query = query_tokens.join(" ");
    if query.is_empty() {
        return Some(pick(
            lang,
            "What should I search for, sir?",
            "Neyi aramami istersiniz efendim?",
        ));
    }

    let url = format!(
        "https://www.google.com/search?q={}",
        urlencoding::encode(&query)
    );
    Some(match launch(&url) {
        Ok(()) => match lang {
            Lang::En => format!("Searching Google for \"{query}\", sir."),
            Lang::Tr => format!("Google'da \"{query}\" ariyorum efendim."),
        },
        Err(err) => match lang {
            Lang::En => format!("I couldn't open the browser, sir ({err})."),
            Lang::Tr => format!("Tarayiciyi acamadim efendim ({err})."),
        },
    })
}

// -------------------------------------------------------- matematik

fn math_reply(input: &str, folded: &str, lang: Lang) -> Option<String> {
    const KEYWORDS: &[&str] = &["calculate", "compute", "calc", "hesapla", "hesap"];
    let has_keyword = KEYWORDS.iter().any(|word| lang::has_word(folded, word))
        || folded.contains("what is")
        || folded.contains("kac eder");

    let expression = if has_keyword {
        let mut kept = Vec::new();
        for token in input.split_whitespace() {
            let key = trim_key(token);
            if KEYWORDS.contains(&key.as_str())
                || matches!(
                    key.as_str(),
                    "what" | "whats" | "is" | "kac" | "eder" | "sonuc" | "result"
                        | "the" | "of" | "equals" | "hesaplar" | "misin" | "misiniz"
                )
            {
                continue;
            }
            let token = token
                .trim_end_matches('=')
                .trim_end_matches('?')
                .trim_end_matches('.');
            if !token.is_empty() {
                kept.push(token);
            }
        }
        kept.join(" ")
    } else {
        const ALLOWED: &str = "0123456789+-*/%^()., ";
        if !input.chars().all(|c| ALLOWED.contains(c)) {
            return None;
        }
        if !input.chars().any(|c| "+-*/%^".contains(c)) {
            return None;
        }
        input.to_string()
    };

    let expression = expression.trim();
    if expression.is_empty() {
        return None;
    }
    let value = meval::eval_str(expression).ok()?;
    let number = format_number(value);
    Some(match lang {
        Lang::En => format!("That works out to {number}, sir."),
        Lang::Tr => format!("Sonuc: {number} efendim."),
    })
}

fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    if value.fract().abs() < 1e-9 && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    format!("{value:.6}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

// ------------------------------------------------------ saka / sans

fn joke_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = ["joke", "jokes", "fikra", "saka", "funny", "guldur", "komik"]
        .iter()
        .any(|word| lang::has_word(folded, word));
    if !wants {
        return None;
    }

    const EN: [&str; 4] = [
        "I would tell you a Rust joke, but it has to pass the borrow checker first.",
        "Why do programmers prefer dark mode? Because light attracts bugs.",
        "I asked the compiler for a joke. It said: expected one of `,`, `;` or `}`.",
        "My favourite exercise? Running... tasks on the async executor.",
    ];
    const TR: [&str; 4] = [
        "Rust sakasi anlatacaktim ama once borrow checker'dan gecmesi gerekiyor.",
        "Programcilar neden karanlik temayi sever? Isik bocekleri ceker.",
        "Derleyiciye bir saka anlatmasini soyledim: 'beklenen: `,`, `;` ya da `}`' dedi.",
        "En sevdigim spor kosu; ozellikle async executor uzerinde.",
    ];
    let index = (pseudo_rand() % 4) as usize;
    Some(match lang {
        Lang::En => EN[index].to_string(),
        Lang::Tr => TR[index].to_string(),
    })
}

fn coin_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = lang::has_word(folded, "coin")
        || lang::has_word(folded, "flip")
        || lang::has_word(folded, "tura")
        || folded.contains("yazi tura")
        || folded.contains("yazitura")
        || folded.contains("para at");
    if !wants {
        return None;
    }
    let heads = pseudo_rand() & 1 == 0;
    Some(match lang {
        Lang::En => pick(
            Lang::En,
            "It came up heads, sir.",
            "It came up tails, sir.",
        ),
        Lang::Tr => {
            if heads {
                "Yazi geldi efendim.".to_string()
            } else {
                "Tura geldi efendim.".to_string()
            }
        }
    })
}

fn dice_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = lang::has_word(folded, "dice")
        || lang::has_word(folded, "zar")
        || (lang::has_word(folded, "roll") && !lang::has_word(folded, "rolls"));
    if !wants {
        return None;
    }
    let roll = (pseudo_rand() % 6) + 1;
    Some(match lang {
        Lang::En => format!("You rolled a {roll}, sir."),
        Lang::Tr => format!("Zar {roll} geldi efendim."),
    })
}

fn pseudo_rand() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    let mut x = nanos ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}

// -------------------------------------------------------- sistem

fn system_reply(folded: &str, ctx: &Context) -> Option<String> {
    let wants = ["sistem", "system", "bilgisayar", "computer", "cpu", "islemci",
        "ram", "bellek", "memory", "machine"]
        .iter()
        .any(|word| lang::has_word(folded, word));
    if !wants {
        return None;
    }

    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "bilinmiyor".to_string());
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "bilinmiyor".to_string());
    let cpus = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(0);
    let now = Local::now().format("%Y-%m-%d %H:%M");
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let version = env!("CARGO_PKG_VERSION");

    Some(match ctx.lang {
        Lang::En => format!(
            "System status, sir:\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}v{} (Rust)",
            "OS", format!("{os} ({arch})"),
            "Host", host,
            "User", user,
            "Logical CPUs", cpus,
            "Local time", now,
            "AI brain", ctx.brain,
            "Core", version,
        ),
        Lang::Tr => format!(
            "Sistem durumu efendim:\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}{}\n  {:<16}v{} (Rust)",
            "Isletim sistemi", format!("{os} ({arch})"),
            "Makine", host,
            "Kullanici", user,
            "Mantiksal CPU", cpus,
            "Yerel saat", now,
            "Yapay zeka", ctx.brain,
            "Cekirdek", version,
        ),
    })
}

// ---------------------------------------------------------- selamlama

fn greeting_reply(folded: &str, lang: Lang) -> Option<String> {
    let wants = ["hello", "hi", "hey", "selam", "merhaba"]
        .iter()
        .any(|word| lang::has_word(folded, word))
        || folded.starts_with("good morning")
        || folded.starts_with("good afternoon")
        || folded.starts_with("good evening")
        || folded.contains("gunaydin")
        || folded.contains("iyi aksamlar");
    if !wants {
        return None;
    }

    let hour = Local::now().hour();
    Some(match lang {
        Lang::En => {
            let part = match hour {
                5..=11 => "Good morning",
                12..=17 => "Good afternoon",
                18..=22 => "Good evening",
                _ => "Good evening",
            };
            format!("{part}, sir. How may I help you?")
        }
        Lang::Tr => {
            let part = match hour {
                5..=11 => "Gunaydin",
                12..=17 => "Iyi gunler",
                18..=22 => "Iyi aksamlar",
                _ => "Iyi geceler",
            };
            format!("{part} efendim. Nasil yardimci olabilirim?")
        }
    })
}

// ------------------------------------------------------------ yardimcilar

fn trim_key(token: &str) -> String {
    lang::fold(token)
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
        .to_string()
}

fn strip_punctuation(token: &str) -> String {
    token
        .trim_matches(|c: char| c.is_ascii_punctuation())
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numbers() {
        assert_eq!(format_number(42.0), "42");
        assert_eq!(format_number(3.5), "3.5");
        assert_eq!(format_number(1.2300), "1.23");
    }

    #[test]
    fn resolves_known_targets() {
        assert!(matches!(resolve_target("notepad"), Some(Target::Command(_))));
        assert!(matches!(resolve_target("youtube"), Some(Target::Url(_))));
        assert!(resolve_target("bilinmeyen sey").is_none());
    }
}
