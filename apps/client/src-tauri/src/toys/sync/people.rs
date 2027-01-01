use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::AppHandle;
use tokio::time::Instant;

use super::model::{Person, State};
use super::{Entry, Inner, Request};

const MAX_KNOWN: usize = 50;
const INVITE_LASTS: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub server: String,
    #[serde(flatten)]
    pub person: Person
}

pub struct Invite {
    server: String,
    code: String,
    from: Person,
    until: Instant
}

#[derive(Deserialize)]
struct Message {
    code: String,
    from: Person
}

pub fn same_server(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

fn remember(known: &mut Vec<Known>, server: &str, state: &State) -> bool {
    let before = known.clone();
    for member in state.members.iter().filter(|member| member.person.id != state.you) {
        match known.iter_mut().find(|known| known.person.id == member.person.id && same_server(&known.server, server)) {
            Some(known) => known.person = member.person.clone(),
            None => known.insert(0, Known { server: server.trim_end_matches('/').to_owned(), person: member.person.clone() })
        }
    }
    known.truncate(MAX_KNOWN);
    *known != before
}

pub fn met(app: &AppHandle, server: &str, state: &State) {
    let mut people = super::settings(app).people;
    if remember(&mut people, server, state) {
        if let Err(err) = super::change_settings(app, |settings| settings.people = people) {
            tracing::error!("Couldn't remember who you synced with: {err}");
        }
    }
}

pub fn forget(app: &AppHandle, id: &str) -> Result<(), String> {
    let Some(server) = server(app) else {
        return Ok(());
    };
    super::change_settings(app, |settings| settings.people.retain(|known| known.person.id != id || !same_server(&known.server, &server)))?;
    super::changed(app);
    Ok(())
}

pub fn server(app: &AppHandle) -> Option<String> {
    super::with(app, |inner| inner.session.as_ref().map(|session| session.server.clone())).or_else(|| crate::server::url(app))
}

pub fn invite(app: &AppHandle, id: String, minutes: Option<u32>) -> Result<(), String> {
    if super::with(app, |inner| inner.session.is_some()) {
        return super::send(app, "invite", json!({ "id": id }));
    }
    super::create(app, minutes)?;
    super::with(app, |inner| {
        if let Some(session) = &mut inner.session {
            session.invite_next = Some(id);
        }
    });
    Ok(())
}

pub fn invited(app: &AppHandle, message: serde_json::Value) {
    let (Ok(Message { code, from }), Some(server)) = (serde_json::from_value(message), crate::server::url(app)) else {
        return;
    };
    let known = super::settings(app).people.into_iter().find(|known| known.person.id == from.id && same_server(&known.server, &server));
    if known.is_none() || !crate::addons::is_on(app, "intiface") {
        return;
    }
    super::with(app, |inner| {
        inner.invites.retain(|invite| invite.from.id != from.id);
        inner.invites.push(Invite { server, code, from, until: Instant::now() + INVITE_LASTS });
    });
    super::changed(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(INVITE_LASTS).await;
        super::with(&app, |inner| inner.invites.retain(|invite| invite.until > Instant::now()));
        super::changed(&app);
    });
}

pub fn answer(app: &AppHandle, code: &str, yes: bool) -> Result<(), String> {
    let invite = super::with(app, |inner| {
        let at = inner.invites.iter().position(|invite| invite.code == code)?;
        Some(inner.invites.remove(at))
    })
    .ok_or("That invite has run out")?;
    super::changed(app);
    if yes { super::start(app, invite.server, Entry::Join(invite.code)) } else { Ok(()) }
}

pub(super) fn requests(inner: &Inner) -> impl Iterator<Item = Request> + '_ {
    let busy = inner.session.is_some();
    inner.invites.iter().map(move |invite| Request {
        id: format!("invite:{}", invite.code),
        name: invite.from.name.clone(),
        avatar: invite.from.avatar.clone(),
        wants: if busy { "Invites you to their toy sync group. You'd leave the one you're in" } else { "Invites you to their toy sync group" }.into(),
        brief: "invites you to sync toys".into(),
        yes: "Join",
        no: "No",
        toy: None
    })
}

#[cfg(test)]
mod tests {
    use super::super::model::Member;
    use super::*;

    fn state(names: &[(&str, &str)]) -> State {
        State {
            you: "me".into(),
            code: String::new(),
            creator: "me".into(),
            left_ms: None,
            max_members: 10,
            members: names
                .iter()
                .map(|(id, name)| Member { person: Person { id: (*id).into(), name: (*name).into(), avatar: None }, online: true, paused: false, toys: vec![] })
                .collect(),
            waiting: vec![],
            links: vec![]
        }
    }

    #[test]
    fn remembers_everyone_but_you_once_per_server() {
        let mut known = Vec::new();
        assert!(remember(&mut known, "wss://a/", &state(&[("me", "Me"), ("kim", "Kim")])));
        assert!(!remember(&mut known, "wss://a", &state(&[("me", "Me"), ("kim", "Kim")])));
        assert!(remember(&mut known, "wss://a", &state(&[("sam", "Sam"), ("kim", "Kim 2")])));
        assert!(remember(&mut known, "wss://b", &state(&[("kim", "Kim")])));
        let names: Vec<_> = known.iter().map(|known| (known.server.as_str(), known.person.name.as_str())).collect();
        assert_eq!(names, [("wss://b", "Kim"), ("wss://a", "Sam"), ("wss://a", "Kim 2")]);
    }

    #[test]
    fn the_oldest_are_forgotten_first() {
        let mut known = Vec::new();
        for i in 0..=MAX_KNOWN {
            remember(&mut known, "wss://a", &state(&[(&i.to_string(), "Someone")]));
        }
        assert_eq!(known.len(), MAX_KNOWN);
        assert!(known.iter().all(|known| known.person.id != "0"));
    }
}
