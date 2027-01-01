use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::people::Known;
use crate::intiface::protocol::Device;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub share_all: bool,
    pub toys: Vec<String>,
    pub trust: bool,
    pub max: BTreeMap<String, f64>,
    pub people: Vec<Known>
}

impl Default for Settings {
    fn default() -> Self {
        Self { share_all: true, toys: Vec::new(), trust: false, max: BTreeMap::new(), people: Vec::new() }
    }
}

impl Settings {
    pub fn shares(&self, key: &str) -> bool {
        self.share_all || self.toys.iter().any(|toy| toy == key)
    }

    pub fn max(&self, key: &str) -> f64 {
        self.max.get(key).copied().unwrap_or(1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub avatar: Option<String>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Toy {
    pub id: String,
    pub name: String,
    pub motors: Vec<String>,
    pub online: bool
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Member {
    #[serde(flatten)]
    pub person: Person,
    pub online: bool,
    pub paused: bool,
    pub toys: Vec<Toy>
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct End {
    pub member: String,
    pub toy: String
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub from: End,
    pub to: End,
    pub both: bool,
    pub by: String,
    pub on: bool
}

impl Link {
    pub fn my_end(&self, you: &str) -> Option<&End> {
        [&self.from, &self.to].into_iter().find(|end| end.member == you)
    }

    pub fn drives(&self, you: &str) -> bool {
        self.to.member == you || (self.both && self.from.member == you)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub you: String,
    pub code: String,
    pub creator: String,
    pub left_ms: Option<u64>,
    pub max_members: usize,
    pub members: Vec<Member>,
    pub waiting: Vec<Person>,
    pub links: Vec<Link>
}

impl State {
    pub fn has_link(&self, toy: &str) -> bool {
        self.links.iter().any(|link| link.my_end(&self.you).is_some_and(|end| end.toy == toy))
    }

    pub fn toy_name(&self, end: &End) -> &str {
        let member = self.members.iter().find(|member| member.person.id == end.member);
        member.and_then(|member| member.toys.iter().find(|toy| toy.id == end.toy)).map_or("toy", |toy| &toy.name)
    }

    pub fn brief(&self, link: &Link) -> String {
        let mine = link.my_end(&self.you).map_or("toy", |end| self.toy_name(end));
        match (link.both, link.drives(&self.you)) {
            (true, _) => format!("wants to link your {mine} both ways"),
            (false, true) => format!("wants to drive your {mine}"),
            (false, false) => format!("wants your {mine} to drive theirs")
        }
    }

    pub fn wants(&self, link: &Link) -> String {
        let (from, to) = (self.toy_name(&link.from), self.toy_name(&link.to));
        let mine = link.from.member == self.you;
        match (link.both, mine) {
            (true, true) => format!("Wants to link their {to} with your {from}, both ways"),
            (true, false) => format!("Wants to link their {from} with your {to}, both ways"),
            (false, true) => format!("Wants your {from} to drive their {to}"),
            (false, false) => format!("Wants their {from} to drive your {to}")
        }
    }
}

pub fn key(device: &Device) -> String {
    format!("{}:{}", device.server, device.index)
}

pub fn shared_toys(devices: &[Device], settings: &Settings, ids: &mut BTreeMap<String, String>, sent: &[Toy], state: Option<&State>) -> Vec<Toy> {
    let mut toys: Vec<Toy> = devices
        .iter()
        .filter(|device| !device.actuators.is_empty() && settings.shares(&key(device)))
        .map(|device| Toy {
            id: ids.entry(key(device)).or_insert_with(|| format!("{:08x}", rand::random::<u32>())).clone(),
            name: device.name.clone(),
            motors: device.actuators.iter().map(|actuator| actuator.actuator_type.clone()).collect(),
            online: true
        })
        .collect();
    for toy in sent {
        let still_shared = ids.iter().any(|(key, id)| *id == toy.id && settings.shares(key));
        if still_shared && !toys.iter().any(|now| now.id == toy.id) && state.is_some_and(|state| state.has_link(&toy.id)) {
            toys.push(Toy { online: false, ..toy.clone() });
        }
    }
    toys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intiface::protocol::Actuator;

    fn device(index: u32, name: &str) -> Device {
        let actuator = Actuator { index: 0, description: String::new(), actuator_type: "Vibrate".into() };
        Device { server: "this-pc".into(), index, name: name.into(), actuators: vec![actuator], battery_sensor_index: None, battery: None }
    }

    fn linked(toy: &str) -> State {
        let end = |member: &str, toy: &str| End { member: member.into(), toy: toy.into() };
        let link = Link { id: "l".into(), from: end("you", toy), to: end("kim", "k"), both: true, by: "you".into(), on: true };
        State { you: "you".into(), code: String::new(), creator: "you".into(), left_ms: None, max_members: 10, members: vec![], waiting: vec![], links: vec![link] }
    }

    #[test]
    fn every_toy_is_shared_unless_you_picked_some() {
        let devices = [device(0, "Lush"), device(1, "Edge")];
        let names = |settings: &Settings| shared_toys(&devices, settings, &mut BTreeMap::new(), &[], None).into_iter().map(|toy| toy.name).collect::<Vec<_>>();
        assert_eq!(names(&Settings::default()), ["Lush", "Edge"]);
        assert_eq!(names(&Settings { share_all: false, toys: vec!["this-pc:1".into()], ..Settings::default() }), ["Edge"]);
    }

    #[test]
    fn a_toy_keeps_its_id_and_never_shows_its_address() {
        let mut ids = BTreeMap::new();
        let first = shared_toys(&[device(0, "Lush")], &Settings::default(), &mut ids, &[], None);
        assert_eq!(shared_toys(&[device(0, "Lush")], &Settings::default(), &mut ids, &first, None), first);
        assert!(!serde_json::to_string(&first).unwrap().contains("this-pc"));
    }

    #[test]
    fn a_linked_toy_that_drops_stays_listed_as_offline() {
        let mut ids = BTreeMap::new();
        let settings = Settings::default();
        let first = shared_toys(&[device(0, "Lush")], &settings, &mut ids, &[], None);
        let state = linked(&first[0].id);
        assert!(shared_toys(&[], &settings, &mut ids, &first, None).is_empty());
        assert!(!shared_toys(&[], &settings, &mut ids, &first, Some(&state))[0].online);
        assert!(shared_toys(&[], &Settings { share_all: false, ..Settings::default() }, &mut ids, &first, Some(&state)).is_empty(), "taken out of the group");
    }
}
