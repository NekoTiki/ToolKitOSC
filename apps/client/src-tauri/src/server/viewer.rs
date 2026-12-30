//! Who sent a viewer command, worked out from the client list the server sends, the same way the
//! webview's `describeViewer` (useClientsDb.ts) does: the viewer key that groups and bans use,
//! their stable IP, and the name shown for them.
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::same_instance::Access;
use crate::instance::Identity;

// The share page's guest names, copied from packages/shared-ui/src/utils/guestName.ts. Change both.
const ADJECTIVES: [&str; 150] = [
    "Agile", "Amber", "Ancient", "Arctic", "Astral", "Autumn", "Bashful", "Blazing", "Bold", "Bouncy",
    "Brave", "Breezy", "Bright", "Brisk", "Bubbly", "Calm", "Candid", "Cheeky", "Cheerful", "Chill",
    "Chirpy", "Clever", "Cloudy", "Cosmic", "Cozy", "Crafty", "Crimson", "Crispy", "Curious", "Dapper",
    "Daring", "Dashing", "Dazzling", "Dreamy", "Dusky", "Eager", "Electric", "Elegant", "Emerald", "Epic",
    "Fancy", "Fearless", "Feisty", "Fiery", "Fluffy", "Frosty", "Funky", "Fuzzy", "Gentle", "Giddy",
    "Glowing", "Golden", "Goofy", "Graceful", "Grumpy", "Happy", "Hasty", "Hazy", "Heroic", "Hidden",
    "Honest", "Humble", "Icy", "Indigo", "Jazzy", "Jolly", "Jumpy", "Keen", "Kind", "Lazy",
    "Lively", "Lucky", "Lunar", "Magic", "Majestic", "Mellow", "Merry", "Mighty", "Minty", "Misty",
    "Modest", "Mossy", "Nifty", "Nimble", "Noble", "Nocturnal", "Odd", "Peppy", "Perky", "Playful",
    "Plucky", "Polite", "Proud", "Quick", "Quiet", "Quirky", "Radiant", "Rapid", "Rowdy", "Royal",
    "Rusty", "Salty", "Sassy", "Scarlet", "Secret", "Shiny", "Shy", "Silent", "Silky", "Silly",
    "Sleepy", "Slick", "Sly", "Snappy", "Sneaky", "Snowy", "Soft", "Solar", "Sparkly", "Speedy",
    "Spicy", "Spooky", "Sprightly", "Starry", "Stealthy", "Stormy", "Sturdy", "Sunny", "Swift", "Tidy",
    "Tiny", "Toasty", "Tranquil", "Turbo", "Twinkly", "Velvet", "Vivid", "Wacky", "Wandering", "Warm",
    "Whimsical", "Wild", "Windy", "Wise", "Witty", "Wobbly", "Wondrous", "Zany", "Zealous", "Zesty"
];

const ANIMALS: [&str; 150] = [
    "Aardvark", "Albatross", "Alpaca", "Anteater", "Armadillo", "Axolotl", "Badger", "Bat", "Beaver", "Beetle",
    "Bison", "Blobfish", "Boar", "Bobcat", "Buffalo", "Bumblebee", "Butterfly", "Camel", "Capybara", "Caracal",
    "Cardinal", "Caribou", "Catfish", "Chameleon", "Cheetah", "Chickadee", "Chinchilla", "Chipmunk", "Cobra", "Cockatoo",
    "Condor", "Corgi", "Cougar", "Coyote", "Crab", "Crane", "Cricket", "Crow", "Cuttlefish", "Dingo",
    "Dolphin", "Donkey", "Dormouse", "Dragonfly", "Duck", "Eagle", "Eel", "Elk", "Emu", "Falcon",
    "Ferret", "Finch", "Firefly", "Flamingo", "Fox", "Frog", "Gazelle", "Gecko", "Gerbil", "Gibbon",
    "Giraffe", "Goat", "Goose", "Gopher", "Gorilla", "Grasshopper", "Hamster", "Hare", "Hawk", "Hedgehog",
    "Heron", "Hippo", "Hornet", "Hummingbird", "Husky", "Hyena", "Ibex", "Iguana", "Impala", "Jackal",
    "Jaguar", "Jellyfish", "Kangaroo", "Kingfisher", "Kitten", "Kiwi", "Koala", "Koi", "Ladybug", "Lemming",
    "Lemur", "Leopard", "Llama", "Lobster", "Lynx", "Macaw", "Magpie", "Manatee", "Mantis", "Marmot",
    "Meerkat", "Mink", "Mole", "Mongoose", "Moose", "Moth", "Narwhal", "Newt", "Ocelot", "Octopus",
    "Opossum", "Orca", "Ostrich", "Otter", "Owl", "Panda", "Pangolin", "Panther", "Parrot", "Peacock",
    "Pelican", "Penguin", "Pigeon", "Platypus", "Porcupine", "Possum", "Puffin", "Puma", "Quail", "Quokka",
    "Rabbit", "Raccoon", "Raven", "Reindeer", "Robin", "Salamander", "Seahorse", "Seal", "Shark", "Sloth",
    "Snail", "Sparrow", "Squid", "Squirrel", "Starfish", "Stingray", "Tapir", "Tiger", "Toucan", "Walrus"
];

/// FNV-1a over UTF-16 units, like the TypeScript `charCodeAt` loop.
fn hash(seed: &str) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for unit in seed.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

/// A guest's "Adjective Animal" name, the same for a given session id everywhere.
pub fn guest_name(seed: &str) -> String {
    let h = hash(seed) as usize;
    format!("{} {}", ADJECTIVES[h % ADJECTIVES.len()], ANIMALS[(h / ADJECTIVES.len()) % ANIMALS.len()])
}

/// The address bans match on: an IPv4 address as is, an IPv6 one cut to its first 4 groups (a
/// home network's prefix), like `getStableIp`.
pub fn stable_ip(ip: &str) -> String {
    match ip.parse::<IpAddr>() {
        Ok(IpAddr::V6(v6)) => v6.segments()[..4].iter().map(|part| format!("{part:x}")).collect::<Vec<_>>().join(":"),
        Ok(IpAddr::V4(v4)) => v4.to_string(),
        Err(_) => ip.to_owned()
    }
}

#[derive(Debug, Clone)]
pub struct Viewer {
    /// `discord:<id>` when signed in, otherwise `guest:<peerId>`.
    pub key: String,
    /// This connection's session id.
    pub peer_id: String,
    pub discord_id: Option<String>,
    pub guest_id: Option<String>,
    pub ip: String,
    pub display_name: String,
    pub avatar: String,
    /// The client check (see `passes_client_check`) wants a name.
    pub has_name: bool,
    /// Joined from someone's app, gated by Remote access instead of the share page's own access.
    pub from_app: bool,
    pub vrchat: Option<Identity>,
    pub vrchat_known: bool
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Web,
    App
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Online {
    pub key: String,
    pub discord_id: Option<String>,
    pub guest_id: Option<String>,
    pub peer_ids: Vec<String>,
    pub ip: String,
    pub display_name: String,
    pub avatar: String,
    pub sources: Vec<Source>,
    pub vrchat: Option<Identity>,
    pub access: Option<Access>
}

pub fn online(clients: &[Value]) -> Vec<Online> {
    let mut people: Vec<Online> = Vec::new();
    for viewer in clients.iter().filter_map(describe) {
        let source = if viewer.from_app { Source::App } else { Source::Web };
        let known = people.iter().position(|person| person.key == viewer.key);
        let (mut peer_ids, mut sources, mut guest_id) = known.map(|at| (people[at].peer_ids.clone(), people[at].sources.clone(), people[at].guest_id.clone())).unwrap_or_default();
        peer_ids.push(viewer.peer_id);
        sources.push(source);
        sources.sort();
        sources.dedup();
        guest_id = viewer.guest_id.or(guest_id);
        let person = Online { key: viewer.key, discord_id: viewer.discord_id, guest_id, peer_ids, ip: viewer.ip, display_name: viewer.display_name, avatar: viewer.avatar, sources, vrchat: viewer.vrchat, access: None };
        match known {
            Some(at) => people[at] = person,
            None => people.push(person)
        }
    }
    people
}

fn text<'a>(value: &'a Value, path: &str) -> Option<&'a str> {
    value.pointer(path).and_then(Value::as_str).filter(|text| !text.is_empty())
}

/// One entry of the server's `client-list`.
pub fn describe(client: &Value) -> Option<Viewer> {
    let peer_id = text(client, "/peerId")?.to_owned();
    let discord_id = text(client, "/user/discord/id").map(str::to_owned);
    let user_name = text(client, "/user/userDefinedDisplayName");
    let guest = user_name.map(str::to_owned).unwrap_or_else(|| guest_name(&peer_id));
    let avatar = text(client, "/user/discord/avatar").map_or_else(|| format!("https://ui-avatars.com/api/?name={guest}&background=random&size=256&{peer_id}"), str::to_owned);
    let display_name = text(client, "/user/discord/name").or(text(client, "/user/username")).map(str::to_owned).unwrap_or(guest);

    Some(Viewer {
        key: match &discord_id {
            Some(id) => format!("discord:{id}"),
            None => format!("guest:{peer_id}")
        },
        has_name: user_name.is_some() || discord_id.is_some(),
        peer_id: peer_id.clone(),
        discord_id,
        guest_id: text(client, "/guestId").map(str::to_owned),
        avatar,
        ip: stable_ip(client.get("ip").and_then(Value::as_str).unwrap_or("unknown")),
        display_name,
        from_app: text(client, "/via") == Some("app"),
        vrchat: client.get("vrchat").and_then(|vrchat| Identity::deserialize(vrchat).ok()),
        vrchat_known: client.get("vrchat").is_some()
    })
}

/// The host's "Who can use your controls" setting (useClientType.ts). For `approved`, only the
/// sign-in part: the caller checks they were let in.
pub fn passes_client_check(client_type: &str, viewer: &Viewer) -> bool {
    match client_type {
        "discord" | "approved" => viewer.discord_id.is_some(),
        "username" => viewer.has_name,
        _ => true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_names_match_the_share_page() {
        // From the TypeScript guestName().
        assert_eq!(guest_name("abc"), "Toasty Hawk");
        assert_eq!(guest_name("7f3c2a90-peer"), "Polite Raccoon");
    }

    #[test]
    fn stable_ip_keeps_the_prefix() {
        assert_eq!(stable_ip("2a01:cb00:0abc:1200:1:2:3:4"), "2a01:cb00:abc:1200");
        assert_eq!(stable_ip("192.168.1.20"), "192.168.1.20");
        assert_eq!(stable_ip("unknown"), "unknown");
    }

    #[test]
    fn someone_on_the_website_and_the_app_counts_once() {
        let sam = |peer: &str, via: Option<&str>| serde_json::json!({ "peerId": peer, "ip": "10.0.0.1", "via": via, "user": { "discord": { "id": "42", "name": "Sam", "avatar": "" } } });
        let guest = |peer: &str| serde_json::json!({ "peerId": peer, "ip": "10.0.0.1", "user": null });
        let people = online(&[sam("app:42", Some("app")), guest("p1"), sam("a", None), sam("b", None), guest("p2")]);
        assert_eq!(people.iter().map(|person| person.key.as_str()).collect::<Vec<_>>(), ["discord:42", "guest:p1", "guest:p2"]);
        assert_eq!(people[0].sources, [Source::Web, Source::App]);
        assert_eq!(people[0].peer_ids, ["app:42", "a", "b"]);
        assert_eq!(people[1].sources, [Source::Web]);
    }

    #[test]
    fn describe_prefers_discord() {
        let viewer = describe(&serde_json::json!({
            "peerId": "p1", "ip": "10.0.0.1", "user": { "discord": { "id": "42", "name": "Sam", "avatar": "" } }
        }))
        .unwrap();
        assert_eq!(viewer.key, "discord:42");
        assert_eq!(viewer.display_name, "Sam");
        assert!(passes_client_check("discord", &viewer));

        let guest = describe(&serde_json::json!({ "peerId": "p2", "ip": "10.0.0.2", "user": null })).unwrap();
        assert_eq!(guest.key, "guest:p2");
        assert!(!passes_client_check("username", &guest));
    }
}
