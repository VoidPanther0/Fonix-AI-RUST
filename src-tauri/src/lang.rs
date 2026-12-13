//! Dil algılama ve Turkce'ye duyarli metin normalizasyonu.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Tr,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Tr => "tr",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Tr => "Turkce",
        }
    }
}

/// Kucuk harfe cevirir ve Turkce aksanlari sadelestirir.
/// Boylece `İstanbul`, `ISTANBUL`, `istanbul` hepsi `istanbul` olur.
pub fn fold(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.to_lowercase().chars() {
        if c == '\u{0307}' {
            continue; // İ -> i̇ donusumunden kalan birlesik nokta
        }
        let c = match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            'â' => 'a',
            'î' => 'i',
            'û' => 'u',
            _ => c,
        };
        out.push(c);
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Sadece tam kelime eslesmesi arar (fold edilmis metin uzerinde).
pub fn has_word(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0;
    while start <= haystack.len() {
        let Some(pos) = haystack[start..].find(needle) else {
            break;
        };
        let idx = start + pos;
        let before_ok = haystack[..idx]
            .chars()
            .last()
            .map(|c| !is_word_char(c))
            .unwrap_or(true);
        let end = idx + needle.len();
        let after_ok = haystack[end..]
            .chars()
            .next()
            .map(|c| !is_word_char(c))
            .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        start = end;
    }
    false
}

const TR_WORDS: &[&str] = &[
    "merhaba", "selam", "nasilsin", "naber", "saat", "tarih", "hava", "lutfen",
    "tesekkur", "sagol", "gunaydin", "kimsin", "adin", "ismin", "nasil", "nerede",
    "bugun", "yarin", "dun", "simdi", "hesap", "makinesi", "ayarlar", "dosya",
    "gezgin", "tarayici", "kapat", "cikis", "yardim", "efendim", "tamam", "evet",
    "hayir", "cok", "guzel", "yap", "yapar", "soyle", "anlat", "bilgi", "sistem",
    "muzik", "saka", "fikra", "zar", "yazi", "tura", "dakika", "saniye", "ac",
    "ara", "bul", "kac", "derece", "yagmur", "kar", "ruzgar", "nem", "islemci",
    "bellek", "bilgisayar", "gorusuruz", "hoscakal", "surum", "temizle", "dil", "ses",
];

const EN_WORDS: &[&str] = &[
    "hello", "hi", "hey", "how", "are", "you", "what", "whats", "time", "date",
    "weather", "open", "search", "please", "thanks", "thank", "good", "morning",
    "evening", "who", "name", "system", "help", "exit", "quit", "voice",
    "calculate", "calc", "compute", "joke", "funny", "flip", "coin", "roll",
    "dice", "me", "my", "the", "tell", "about", "today", "tomorrow", "yesterday",
    "launch", "start", "find", "look", "up", "temperature", "forecast", "rain",
    "snow", "wind", "humidity", "cpu", "ram", "memory", "computer", "machine",
    "version", "clear", "language", "english", "turkish",
];

/// Metnin dilini tahmin eder. Turkce karakterler kesin sinyaldir.
pub fn detect(input: &str) -> Lang {
    let has_turkish_char = input
        .chars()
        .any(|c| matches!(c, 'ç' | 'Ç' | 'ğ' | 'Ğ' | 'ı' | 'İ' | 'ö' | 'Ö' | 'ş' | 'Ş' | 'ü' | 'Ü'));
    if has_turkish_char {
        return Lang::Tr;
    }

    let folded = fold(input);
    let tr_hits = TR_WORDS
        .iter()
        .filter(|word| has_word(&folded, word))
        .count();
    let en_hits = EN_WORDS
        .iter()
        .filter(|word| has_word(&folded, word))
        .count();

    if tr_hits > en_hits {
        Lang::Tr
    } else {
        Lang::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_turkish_text() {
        assert_eq!(fold("İSTANBUL"), "istanbul");
        assert_eq!(fold("Görüşürüz"), "gorusuruz");
        assert_eq!(fold("ÇĞİÖŞÜ"), "cgiosu");
    }

    #[test]
    fn detects_language() {
        assert_eq!(detect("Saat kaç?"), Lang::Tr);
        assert_eq!(detect("merhaba jarvis"), Lang::Tr);
        assert_eq!(detect("What time is it?"), Lang::En);
    }

    #[test]
    fn matches_whole_words_only() {
        assert!(has_word("ac notepad", "ac"));
        assert!(!has_word("yapacak bir sey", "ac"));
        assert!(has_word("what's up", "what"));
    }
}
