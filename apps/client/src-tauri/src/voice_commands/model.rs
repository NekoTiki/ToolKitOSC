use serde::{Deserialize, Serialize};

use super::sounds::Pack;
use super::words::{Category, Language};
use crate::instance::Access;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub mic: Option<String>,
    pub wake: bool,
    pub wake_word: String,
    pub talk: bool,
    pub hotkey: String,
    pub undress: Undress,
    pub messages: bool,
    pub sounds: bool,
    pub sound_pack: Pack,
    pub listening_parameter: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub corrections: Vec<Correction>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Undress {
    pub allow: bool,
    pub places: Vec<Access>,
    pub ask: bool
}

impl Default for Undress {
    fn default() -> Self {
        Self { allow: false, places: vec![Access::Friends, Access::InvitePlus, Access::Invite], ask: false }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    pub names: Vec<String>,
    pub category: Option<Category>,
    pub reversed: Option<bool>,
    pub ignored: bool,
    pub everywhere: bool
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Correction {
    pub avatar_id: String,
    pub control_id: String,
    pub parameters: Vec<String>,
    #[serde(flatten)]
    pub choice: Choice
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: Language::English, mic: None, wake: true, wake_word: "toolkit".into(), talk: true, hotkey: String::new(), undress: Undress::default(), messages: true, sounds: true, sound_pack: Pack::Beeps, listening_parameter: true, corrections: Vec::new() }
    }
}

impl Settings {
    pub fn choice(&self, avatar_id: &str, control_id: &str, parameters: &[String]) -> Option<&Choice> {
        let own = self.corrections.iter().find(|saved| saved.avatar_id == avatar_id && saved.control_id == control_id);
        let same = || self.corrections.iter().rev().find(|saved| saved.choice.everywhere && !parameters.is_empty() && saved.parameters == parameters);
        own.or_else(same).map(|saved| &saved.choice).filter(|choice| **choice != Choice::default())
    }

    pub fn correct(&mut self, correction: Correction) {
        self.corrections.retain(|saved| saved.avatar_id != correction.avatar_id || saved.control_id != correction.control_id);
        self.corrections.push(correction);
    }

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

    fn correction(avatar_id: &str, control_id: &str, name: &str, everywhere: bool) -> Correction {
        let choice = Choice { names: vec![name.into()], everywhere, ..Default::default() };
        Correction { avatar_id: avatar_id.into(), control_id: control_id.into(), parameters: vec!["/avatar/parameters/Tgl_07".into()], choice }
    }

    #[test]
    fn a_correction_is_reused_on_another_avatar_until_it_has_its_own() {
        let same = ["/avatar/parameters/Tgl_07".to_owned()];
        let name = |settings: &Settings, avatar: &str, control: &str| settings.choice(avatar, control, &same).map(|choice| choice.names.join(","));
        let mut settings = Settings::default();
        settings.correct(correction("one", "a", "sandals", false));
        assert_eq!(name(&settings, "two", "b"), None);
        settings.correct(correction("one", "a", "boots", true));
        assert_eq!(settings.corrections.len(), 1);
        assert_eq!(name(&settings, "two", "b").as_deref(), Some("boots"));
        assert_eq!(settings.choice("two", "b", &["/avatar/parameters/Other".to_owned()]), None);
        settings.correct(correction("two", "b", "shoes", false));
        assert_eq!(name(&settings, "two", "b").as_deref(), Some("shoes"));
        settings.correct(Correction { choice: Choice::default(), ..correction("two", "b", "", false) });
        assert_eq!(name(&settings, "two", "b"), None);
        assert_eq!(name(&settings, "one", "a").as_deref(), Some("boots"));
    }

    #[test]
    fn corrections_survive_the_file() {
        let mut settings = Settings::default();
        settings.correct(correction("one", "a", "boots", true));
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    }

    #[test]
    fn an_older_file_doesnt_allow_undressing() {
        let settings: Settings = serde_json::from_str(r#"{"wake":true,"wakeWord":"toolkit"}"#).unwrap();
        assert_eq!(settings.undress, Undress { allow: false, places: vec![Access::Friends, Access::InvitePlus, Access::Invite], ask: false });
    }

    #[test]
    fn missing_settings_keep_their_defaults() {
        let settings: Settings = serde_json::from_str(r#"{ "language": "french" }"#).unwrap();
        assert_eq!(settings, Settings { language: Language::French, ..Default::default() });
    }
}
