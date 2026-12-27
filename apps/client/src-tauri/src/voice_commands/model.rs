use serde::{Deserialize, Serialize};

use super::words::Language;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub mic: Option<String>,
    pub wake: bool,
    pub wake_word: String,
    pub talk: bool,
    pub hotkey: String
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: Language::English, mic: None, wake: true, wake_word: "toolkit".into(), talk: true, hotkey: String::new() }
    }
}

impl Settings {
    pub fn spoken_wake_word(&self) -> String {
        let words = self.wake_word.to_lowercase().replace("chatgpt", "chat gpt");
        let spelled = words.split_whitespace().map(|word| if word == "gpt" { "g p t" } else { word });
        spelled.collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_word_is_spelled_the_way_its_said() {
        let said = |wake_word: &str| Settings { wake_word: wake_word.into(), ..Default::default() }.spoken_wake_word();
        assert_eq!(said(" Hey  Claude "), "hey claude");
        assert_eq!(said("Hey ChatGPT"), "hey chat g p t");
    }

    #[test]
    fn missing_settings_keep_their_defaults() {
        let settings: Settings = serde_json::from_str(r#"{ "language": "french" }"#).unwrap();
        assert_eq!(settings, Settings { language: Language::French, ..Default::default() });
    }
}
