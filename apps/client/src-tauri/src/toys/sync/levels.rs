use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use super::model::{End, Link, State, Toy};

pub const SILENT: Duration = Duration::from_secs(3);
const GRACE: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToyLevel {
    pub motors: Vec<f64>,
    #[serde(default)]
    pub viewer: bool
}

#[derive(Debug, Clone, PartialEq)]
pub struct Driven {
    pub motors: Vec<f64>,
    viewers: bool,
    first: String
}

pub type Levels = BTreeMap<String, ToyLevel>;

#[derive(Debug, Clone)]
pub struct Heard {
    pub toys: Levels,
    pub at: Instant
}

#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub from: End,
    pub to: End,
    pub both: bool
}

#[derive(Debug, Default, PartialEq)]
pub struct Settled {
    pub accept: Vec<String>,
    pub drop: Vec<String>
}

fn same(a: &Link, b: &Link) -> bool {
    a.id == b.id && a.from == b.from && a.to == b.to && a.both == b.both
}

pub fn settle(state: &State, asked: &mut Vec<Asked>, accepted: &mut Vec<Link>, trust: bool) -> Settled {
    let mut settled = Settled::default();
    accepted.retain(|link| state.links.iter().any(|now| same(now, link)));
    for link in state.links.iter().filter(|link| link.my_end(&state.you).is_some()) {
        if accepted.iter().any(|known| same(known, link)) {
            continue;
        }
        if link.by == state.you {
            let Some(at) = asked.iter().position(|ask| ask.from == link.from && ask.to == link.to && ask.both == link.both) else {
                settled.drop.push(link.id.clone());
                continue;
            };
            asked.remove(at);
            accepted.push(link.clone());
        } else if link.on {
            settled.drop.push(link.id.clone());
        } else if trust {
            settled.accept.push(link.id.clone());
            accepted.push(link.clone());
        }
    }
    settled
}

fn playing<'a>(state: &'a State, accepted: &'a [Link]) -> impl Iterator<Item = (&'a End, &'a End)> {
    state
        .links
        .iter()
        .filter(|link| link.on && accepted.iter().any(|known| same(known, link)))
        .flat_map(|link| [Some((&link.from, &link.to)), link.both.then_some((&link.to, &link.from))].into_iter().flatten())
}

pub fn outgoing(state: &State, accepted: &[Link]) -> BTreeSet<String> {
    playing(state, accepted).filter(|(from, _)| from.member == state.you).map(|(from, _)| from.toy.clone()).collect()
}

fn toy<'a>(state: &'a State, end: &End) -> Option<&'a Toy> {
    state.members.iter().find(|member| member.person.id == end.member)?.toys.iter().find(|toy| toy.id == end.toy)
}

pub fn map_motors(from: &[String], to: &[String], levels: &[f64]) -> Vec<f64> {
    let sorted = |motors: &[String]| {
        let mut motors = motors.to_vec();
        motors.sort();
        motors
    };
    if sorted(from) != sorted(to) {
        return vec![levels.iter().copied().fold(0.0, f64::max); to.len()];
    }
    let mut used = BTreeSet::new();
    to.iter()
        .map(|kind| {
            let at = from.iter().enumerate().position(|(at, other)| other == kind && !used.contains(&at)).unwrap_or_default();
            used.insert(at);
            levels.get(at).copied().unwrap_or_default()
        })
        .collect()
}

pub fn incoming(state: &State, accepted: &[Link], heard: &HashMap<String, Heard>, now: Instant) -> BTreeMap<String, Driven> {
    let mut synced: BTreeMap<String, Driven> = BTreeMap::new();
    for (from, to) in playing(state, accepted).filter(|(_, to)| to.member == state.you) {
        let level = heard.get(&from.member).filter(|heard| now.duration_since(heard.at) < SILENT).and_then(|heard| heard.toys.get(&from.toy));
        let (Some(level), Some(source), Some(mine)) = (level, toy(state, from), toy(state, to)) else {
            continue;
        };
        if level.motors.iter().all(|motor| *motor <= 0.0) {
            continue;
        }
        let motors = map_motors(&source.motors, &mine.motors, &level.motors);
        let so_far = synced.entry(to.toy.clone()).or_insert_with(|| Driven { motors: vec![0.0; motors.len()], viewers: true, first: from.member.clone() });
        so_far.viewers &= level.viewer;
        if from.member < so_far.first {
            so_far.first.clone_from(&from.member);
        }
        for (so_far, level) in so_far.motors.iter_mut().zip(motors) {
            *so_far = so_far.max(level.clamp(0.0, 1.0));
        }
    }
    synced
}

pub fn lock(you: &str, driven: &BTreeMap<String, Driven>, viewer_asks: &BTreeSet<String>, last: &mut HashMap<String, Instant>, now: Instant) -> BTreeSet<String> {
    for (toy, driven) in driven {
        let keeps_playing = driven.viewers && viewer_asks.contains(toy) && you < driven.first.as_str();
        if !keeps_playing {
            last.insert(toy.clone(), now);
        }
    }
    last.retain(|_, at| now.duration_since(*at) < GRACE);
    last.keys().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::super::model::{Member, Person};
    use super::*;

    fn end(member: &str) -> End {
        End { member: member.into(), toy: format!("{member}-toy") }
    }

    fn link(id: &str, from: &str, to: &str, both: bool, on: bool) -> Link {
        Link { id: id.into(), from: end(from), to: end(to), both, by: from.into(), on }
    }

    fn state(links: Vec<Link>) -> State {
        let member = |id: &str| Member {
            person: Person { id: id.into(), name: id.into(), avatar: None },
            online: true,
            paused: false,
            toys: vec![Toy { id: format!("{id}-toy"), name: id.into(), motors: vec!["Vibrate".into()], online: true }]
        };
        State {
            you: "me".into(),
            code: String::new(),
            creator: "me".into(),
            left_ms: None,
            max_members: 10,
            members: vec![member("me"), member("kim"), member("sam")],
            waiting: vec![],
            links
        }
    }

    fn heard(entries: &[(&str, f64)], at: Instant) -> HashMap<String, Heard> {
        entries
            .iter()
            .map(|(member, level)| ((*member).to_owned(), Heard { toys: BTreeMap::from([(format!("{member}-toy"), ToyLevel { motors: vec![*level], viewer: false })]), at }))
            .collect()
    }

    #[test]
    fn a_real_message_from_the_server_plays_the_linked_toy() {
        let state: State = serde_json::from_str(
            r#"{"you":"83","code":"bmww5vxz","creator":"82","leftMs":3597981,"maxMembers":10,"members":[
                {"id":"82","name":"A","avatar":"","toys":[{"id":"t1","name":"Fake Lush","motors":["Vibrate"],"online":true}],"paused":false,"online":true},
                {"id":"83","name":"B","avatar":"","toys":[{"id":"t2","name":"Fake Edge","motors":["Vibrate","Vibrate"],"online":true}],"paused":false,"online":true}],
                "waiting":[],"links":[{"id":"b759b874","from":{"member":"82","toy":"t1"},"to":{"member":"83","toy":"t2"},"both":true,"by":"82","on":true}]}"#
        )
        .unwrap();
        let toys: Levels = serde_json::from_str(r#"{"t1":{"motors":[0.6],"viewer":true}}"#).unwrap();
        let now = Instant::now();
        let driven = &incoming(&state, &state.links, &HashMap::from([("82".to_owned(), Heard { toys, at: now })]), now)["t2"];
        assert_eq!((driven.motors.as_slice(), driven.viewers), ([0.6, 0.6].as_slice(), true));
    }

    #[test]
    fn nothing_plays_that_you_did_not_accept() {
        let state = state(vec![link("1", "kim", "me", true, true)]);
        let now = Instant::now();
        assert!(incoming(&state, &[], &heard(&[("kim", 1.0)], now), now).is_empty());
        assert!(outgoing(&state, &[]).is_empty());
        let other_toy = Link { to: End { member: "me".into(), toy: "another".into() }, ..state.links[0].clone() };
        assert!(incoming(&state, &[other_toy], &heard(&[("kim", 1.0)], now), now).is_empty(), "changed after you accepted it");
        assert_eq!(incoming(&state, &state.links, &heard(&[("kim", 1.0)], now), now)["me-toy"].motors, [1.0]);
    }

    #[test]
    fn asking_and_trusting() {
        let asked_link = Link { on: false, ..link("1", "kim", "me", true, false) };
        let (mut asked, mut accepted) = (Vec::new(), Vec::new());
        assert_eq!(settle(&state(vec![asked_link.clone()]), &mut asked, &mut accepted, false), Settled::default(), "waits for you");
        assert!(accepted.is_empty());
        assert_eq!(settle(&state(vec![asked_link]), &mut asked, &mut accepted, true).accept, ["1"]);
        assert_eq!(accepted.len(), 1);
        assert_eq!(settle(&state(vec![]), &mut asked, &mut accepted, true), Settled::default());
        assert!(accepted.is_empty(), "gone from the group");
    }

    #[test]
    fn links_you_never_asked_for_or_accepted_are_dropped() {
        let (mut asked, mut accepted) = (vec![Asked { from: end("me"), to: end("kim"), both: true }], Vec::new());
        let links = vec![link("mine", "me", "kim", true, false), link("not-mine", "me", "sam", true, true), link("on", "sam", "me", true, true)];
        assert_eq!(settle(&state(links), &mut asked, &mut accepted, true).drop, ["not-mine", "on"]);
        assert_eq!(accepted.iter().map(|link| link.id.as_str()).collect::<Vec<_>>(), ["mine"]);
        assert!(asked.is_empty());
    }

    #[test]
    fn one_way_links_go_one_way() {
        let state = state(vec![link("1", "me", "kim", false, true)]);
        let now = Instant::now();
        assert!(incoming(&state, &state.links, &heard(&[("kim", 1.0)], now), now).is_empty());
        assert_eq!(outgoing(&state, &state.links).into_iter().collect::<Vec<_>>(), ["me-toy"]);
    }

    #[test]
    fn the_strongest_link_wins_and_a_silent_person_counts_as_zero() {
        let state = state(vec![link("1", "kim", "me", true, true), link("2", "sam", "me", true, true)]);
        let start = Instant::now();
        let mut heard = heard(&[("kim", 0.4), ("sam", 0.7)], start);
        assert_eq!(incoming(&state, &state.links, &heard, start)["me-toy"].motors, [0.7]);
        heard.get_mut("kim").unwrap().at = start + Duration::from_secs(2);
        assert_eq!(incoming(&state, &state.links, &heard, start + SILENT)["me-toy"].motors, [0.4]);
    }

    #[test]
    fn viewers_wait_while_the_sync_plays_and_a_moment_after() {
        let state = state(vec![link("1", "kim", "me", true, true)]);
        let start = Instant::now();
        let mut last = HashMap::new();
        let on = incoming(&state, &state.links, &heard(&[("kim", 0.5)], start), start);
        let asks = BTreeSet::from(["me-toy".to_owned()]);
        assert_eq!(lock("a", &on, &asks, &mut last, start).len(), 1, "the other side isn't a viewer");
        let off = incoming(&state, &state.links, &heard(&[("kim", 0.0)], start), start);
        assert!(off.is_empty());
        assert_eq!(lock("a", &off, &asks, &mut last, start + Duration::from_secs(1)).len(), 1);
        assert!(lock("a", &off, &asks, &mut last, start + GRACE).is_empty());
    }

    #[test]
    fn of_two_viewers_exactly_one_side_keeps_playing() {
        let driven = |first: &str| BTreeMap::from([("toy".to_owned(), Driven { motors: vec![0.5], viewers: true, first: first.into() })]);
        let asks = BTreeSet::from(["toy".to_owned()]);
        let locked = |you: &str, other: &str, asks: &BTreeSet<String>| !lock(you, &driven(other), asks, &mut HashMap::new(), Instant::now()).is_empty();
        assert!(!locked("1", "2", &asks));
        assert!(locked("2", "1", &asks));
        assert!(locked("1", "2", &BTreeSet::new()), "a viewer who comes later waits");
    }

    #[test]
    fn motors_match_by_kind_or_take_the_strongest() {
        let kinds = |kinds: &[&str]| kinds.iter().map(|kind| (*kind).to_owned()).collect::<Vec<_>>();
        assert_eq!(map_motors(&kinds(&["Vibrate", "Rotate"]), &kinds(&["Rotate", "Vibrate"]), &[0.2, 0.8]), [0.8, 0.2]);
        assert_eq!(map_motors(&kinds(&["Vibrate", "Vibrate"]), &kinds(&["Vibrate", "Vibrate"]), &[0.2, 0.8]), [0.2, 0.8]);
        assert_eq!(map_motors(&kinds(&["Vibrate", "Vibrate"]), &kinds(&["Vibrate"]), &[0.2, 0.8]), [0.8]);
        assert_eq!(map_motors(&kinds(&["Vibrate"]), &kinds(&["Rotate", "Vibrate"]), &[0.4]), [0.4, 0.4]);
    }
}
