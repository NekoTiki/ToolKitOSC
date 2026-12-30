use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use super::viewer::Viewer;

static SENT: Mutex<Option<Value>> = Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    Ok,
    Checking,
    SignIn,
    Unverified,
    Elsewhere,
    HostAway,
    HostUnverified
}

pub struct Check {
    host: Option<Value>,
    is_here: fn(&str) -> bool
}

impl Check {
    pub fn access(&self, viewer: &Viewer) -> Access {
        if viewer.discord_id.is_none() {
            return Access::SignIn;
        }
        if !viewer.vrchat_known {
            return Access::Checking;
        }
        let Some(vrchat) = &viewer.vrchat else {
            return Access::Unverified;
        };
        let Some(host) = self.host.as_ref().and_then(|host| host.get("id")?.as_str()) else {
            return Access::HostUnverified;
        };
        match ((self.is_here)(host), (self.is_here)(&vrchat.id)) {
            (false, _) => Access::HostAway,
            (true, false) => Access::Elsewhere,
            (true, true) => Access::Ok
        }
    }
}

pub fn required(app: &AppHandle) -> bool {
    let everywhere = super::server(app).inner.lock().unwrap().policy.as_ref().is_some_and(|policy| policy.same_instance);
    everywhere || crate::setup::same_instance(app)
}

pub fn check(app: &AppHandle) -> Option<Check> {
    required(app).then(|| Check { host: super::server(app).inner.lock().unwrap().vrchat_account.clone(), is_here: crate::instance::is_here })
}

pub fn sync(app: &AppHandle, again: bool) {
    if !super::authed(app) {
        return;
    }
    {
        let mut sent = SENT.lock().unwrap();
        let viewers: BTreeMap<String, Access> =
            super::online(app).into_iter().filter_map(|person| Some((person.peer_ids, person.access?))).flat_map(|(peer_ids, access)| peer_ids.into_iter().map(move |peer_id| (peer_id, access))).collect();
        let message = json!({ "sameInstance": required(app), "viewers": viewers });
        if !again && sent.as_ref() == Some(&message) {
            return;
        }
        *sent = Some(message.clone());
        super::send_message(app, "viewer-access", message);
    }
    super::emit_online(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::viewer::describe;

    fn access(host: Option<Value>, is_here: fn(&str) -> bool, client: Value) -> Access {
        Check { host, is_here }.access(&describe(&client).unwrap())
    }

    fn sam(vrchat: Value) -> Value {
        json!({ "peerId": "a", "ip": "", "user": { "discord": { "id": "42", "name": "Sam", "avatar": "" } }, "vrchat": vrchat })
    }

    #[test]
    fn only_a_verified_account_in_your_instance_gets_in() {
        let me = || Some(json!({ "id": "usr_me", "name": "Me" }));
        let verified = || sam(json!({ "id": "usr_sam", "name": "Sam" }));
        assert_eq!(access(me(), |_| true, verified()), Access::Ok);
        assert_eq!(access(me(), |id| id == "usr_me", verified()), Access::Elsewhere);
        assert_eq!(access(me(), |id| id == "usr_sam", verified()), Access::HostAway);
        assert_eq!(access(me(), |_| false, verified()), Access::HostAway);
        assert_eq!(access(Some(Value::Null), |_| true, verified()), Access::HostUnverified);
        assert_eq!(access(None, |_| true, verified()), Access::HostUnverified);
        assert_eq!(access(me(), |_| true, sam(Value::Null)), Access::Unverified);
    }

    #[test]
    fn a_guest_or_an_older_server_never_gets_in() {
        let mut old = sam(Value::Null);
        old.as_object_mut().unwrap().remove("vrchat");
        assert_eq!(access(None, |_| true, old), Access::Checking);
        let guest = json!({ "peerId": "g", "ip": "", "user": null, "vrchat": { "id": "usr_sam", "name": "Sam" } });
        assert_eq!(access(None, |_| true, guest), Access::SignIn);
    }
}
