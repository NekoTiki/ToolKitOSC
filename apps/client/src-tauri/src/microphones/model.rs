use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const DESKTOP: &str = "desktop";
pub const VR: &str = "vr";

pub type Mutes = BTreeMap<String, bool>;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub microphones: BTreeMap<String, String>,
    pub places: BTreeMap<String, Mutes>
}

impl Settings {
    pub fn place<'a>(&self, vr: bool, source: Option<&'a str>) -> &'a str {
        if !vr {
            return DESKTOP;
        }
        source.filter(|source| self.places.contains_key(*source)).unwrap_or(VR)
    }

    pub fn mutes(&self, vr: bool, source: Option<&str>) -> Mutes {
        self.places.get(self.place(vr, source)).cloned().unwrap_or_default()
    }
}

pub fn edited(pending: &mut Mutes, before: &Mutes, after: &Mutes) {
    pending.retain(|id, _| after.contains_key(id));
    pending.extend(after.iter().filter(|(id, muted)| before.get(*id) != Some(*muted)).map(|(id, muted)| (id.clone(), *muted)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mutes(list: &[(&str, bool)]) -> Mutes {
        list.iter().map(|(id, muted)| (id.to_string(), *muted)).collect()
    }

    #[test]
    fn a_source_with_its_own_settings_wins_over_vr() {
        let settings = Settings {
            places: BTreeMap::from([
                (DESKTOP.into(), mutes(&[("desk", false), ("vd", true)])),
                (VR.into(), mutes(&[("desk", true)])),
                ("virtualdesktop".into(), mutes(&[("vd", false)]))
            ]),
            ..Settings::default()
        };
        assert_eq!(settings.mutes(true, Some("virtualdesktop")), mutes(&[("vd", false)]));
        assert_eq!(settings.mutes(true, Some("vrlink")), mutes(&[("desk", true)]));
        assert_eq!(settings.mutes(true, None), mutes(&[("desk", true)]));
        assert_eq!(settings.mutes(false, Some("virtualdesktop")), mutes(&[("desk", false), ("vd", true)]));
        assert!(Settings::default().mutes(true, Some("vrlink")).is_empty());
    }

    #[test]
    fn an_edit_only_touches_the_microphone_that_changed() {
        let mut pending = mutes(&[("gone", true), ("waiting", true)]);
        edited(&mut pending, &mutes(&[("desk", false), ("waiting", true), ("gone", true)]), &mutes(&[("desk", false), ("waiting", true), ("headset", true)]));
        assert_eq!(pending, mutes(&[("waiting", true), ("headset", true)]));
    }

    #[test]
    fn reads_a_partial_file() {
        let settings: Settings = serde_json::from_str(r#"{"microphones":{}}"#).unwrap();
        assert_eq!(settings, Settings::default());
    }
}
