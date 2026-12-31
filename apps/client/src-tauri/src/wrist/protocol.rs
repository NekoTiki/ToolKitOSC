//! What the app and the panel say to each other over the localhost WebSocket, as JSON. The app
//! sends the whole state whenever it changes (it's small); the panel sends what you pressed.
use serde::{Deserialize, Serialize};

use crate::bhaptics::model::Position;
use crate::overlay::model::{HudSettings, NotifySettings, PanelSettings};
use crate::owo::model::Muscle;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String
}

/// Something a viewer did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Unix time in ms.
    pub at: u64,
    pub who: String,
    /// After the name: "turned on Ears".
    pub what: String
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewer {
    pub name: String,
    /// The names of the viewer groups they're in.
    pub groups: Vec<String>,
    pub signed_in: bool,
    pub sources: Vec<crate::server::viewer::Source>,
    /// What they did last.
    pub last: Option<Entry>
}

/// How a pinned tile works.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TileKind {
    /// A press switches it.
    Toggle { on: bool },
    /// Arrows go to the option before or after. `at` of `count` is the one it's on.
    Step { option: String, at: usize, count: usize },
    /// A voice effect the control sets. `left`: seconds until a timed one ends or, off, can play again.
    Voice { effect: String, on: bool, timed: bool, left: u64 },
    /// A press opens a list to pick from, on its own page: an enum or a boolean-enum's inputs.
    /// `current` is highlighted.
    Menu { options: Vec<String>, current: Option<usize> },
    Body { parts: Vec<Part>, effects: Vec<String>, longest: u64 },
    Muscles { muscles: Vec<Muscle>, sensations: Vec<String>, power: f64, wait: u64 },
    Pattern { patterns: Vec<Pattern>, current: Option<usize>, status: String, mine: bool, longest: u64 },
    /// Dragged along, 0–1: a slider or a toy.
    Level { value: f64 },
    /// A press applies it: a preset.
    Press,
    /// Fires after a hold: a shocker. `wait`: seconds until it can fire again.
    Hold { mode: ShockMode, wait: u64 },
    Shock { mode: ShockMode, power: [f64; 2], time: [f64; 2], wait: u64 },
    VoicePick { effects: Vec<String>, pick: usize, level: f64, on: bool, seconds: u64, left: u64 },
    /// Only in the app: a type the panel doesn't know.
    AppOnly
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShockMode {
    Shock,
    Vibrate,
    Beep
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub position: Position,
    pub name: String,
    pub columns: usize,
    pub cells: Vec<Vec<usize>>
}

impl Part {
    pub fn rows(&self) -> usize {
        self.cells.len().div_ceil(self.columns.max(1)).max(1)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub name: String,
    pub shape: Vec<u8>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    pub group_id: String,
    pub control_id: String,
    pub name: String,
    #[serde(flatten)]
    pub kind: TileKind,
    /// The active profile locks it, or it can't be used right now.
    pub locked: bool,
    #[serde(default)]
    pub blocked: Vec<usize>,
    #[serde(default)]
    pub range: Option<[f64; 2]>
}

/// An add-on that's on, as its card in the app shows it, with a level for what has one (the leash).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddonRow {
    pub name: String,
    /// Its card's dot.
    pub state: crate::addons::State,
    pub status: String,
    pub level: Option<f64>,
    /// Intiface Central is installed but not running: the row has a button that starts it.
    #[serde(default)]
    pub launch: bool
}

/// A connected toy, with the power it gets now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToyRow {
    pub name: String,
    pub level: f64,
    /// Avatar touch is driving it right now.
    pub touched: bool,
    pub battery: Option<f64>
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BatteryKind {
    Headset,
    Controller,
    Tracker,
    Toy
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Battery {
    pub name: String,
    pub kind: BatteryKind,
    pub level: Option<f64>,
    pub charging: bool,
    #[serde(default)]
    pub icon: Option<String>
}

/// The app's primary and secondary colors, as the panel draws them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub primary: [u8; 3],
    pub secondary: [u8; 3]
}

impl Default for Theme {
    /// Violet and cyan, the app's own defaults.
    fn default() -> Self {
        Self { primary: [0xa7, 0x8b, 0xfa], secondary: [0x22, 0xd3, 0xee] }
    }
}

/// The Home page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    /// Viewers on the share page now, and how many of them signed in.
    pub watching: usize,
    pub signed_in: usize,
    /// Viewer actions in the last minute.
    pub recent: usize,
    /// The active profile, None for no profile.
    pub profile: Option<String>,
    pub profiles: Vec<Profile>
}

/// The Pinned page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pinned {
    /// The avatar you're wearing.
    pub avatar: Option<String>,
    /// Every control of that avatar, group after group.
    pub tiles: Vec<Tile>,
    pub groups: Vec<Group>,
    pub favorites: Vec<String>
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String
}

/// Everything the panel shows, grouped by the page that shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub paused: bool,
    pub panel: PanelSettings,
    pub hud: HudSettings,
    pub notify: NotifySettings,
    pub theme: Theme,
    pub home: Home,
    /// What viewers did, newest first, at most 20: Home's Last and Viewers' Activity.
    pub activity: Vec<Entry>,
    pub viewers: Vec<Viewer>,
    pub pinned: Pinned,
    pub addons: Vec<AddonRow>,
    pub toys: Vec<ToyRow>,
    pub batteries: Vec<Battery>,
    /// Someone pulls your leash, for the HUD.
    pub leash: Option<Pull>,
    pub location: Option<Location>,
    #[serde(default)]
    pub remote: Remote,
    #[serde(default)]
    pub asking: Vec<Ask>,
    #[serde(default)]
    pub toy_asks: Vec<ToyAsk>,
    #[serde(default)]
    pub sync_asks: Vec<SyncAsk>,
    #[serde(default)]
    pub avatars: Option<Avatars>,
    #[serde(default)]
    pub voice: Voice,
    #[serde(default)]
    pub calibrations: u32
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Voice {
    pub listening: bool,
    pub answer: Option<VoiceAnswer>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceAnswer {
    pub at: u64,
    pub outcome: crate::voice_commands::Outcome,
    pub text: String,
    pub detail: String
}

impl VoiceAnswer {
    pub fn waits_for_yes(&self, now: u64) -> bool {
        self.outcome == crate::voice_commands::Outcome::Asking && u128::from(now.saturating_sub(self.at)) < crate::voice_commands::YES_WITHIN.as_millis()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Avatars {
    pub folders: Vec<AvatarFolder>,
    pub avatars: Vec<AvatarRow>,
    pub worn: Option<String>,
    pub changing: Option<String>,
    pub failed: Option<WearFailed>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AvatarFolder {
    pub id: String,
    pub name: String,
    pub parent: Option<String>
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvatarRow {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub folders: Vec<String>,
    pub count: u32,
    pub time_ms: u64,
    pub last_at: u64
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WearFailed {
    pub id: String,
    pub why: String
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Remote {
    pub people: Vec<RemotePerson>,
    pub folders: Vec<RemoteFolder>,
    pub last: Option<RemoteLast>
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RemotePerson {
    pub id: String,
    pub name: String,
    pub status: String,
    pub connected: bool,
    pub paused: bool,
    pub controls: Pinned
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteFolder {
    pub person: u8,
    pub remote: Option<String>,
    pub who: Option<String>,
    pub status: String,
    pub online: bool,
    pub slots: Vec<RemoteSlot>,
    pub choices: Vec<RemoteChoice>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteSlot {
    pub key: String,
    pub kind: String,
    pub index: u32,
    pub control: Option<String>,
    pub value: Option<f64>,
    #[serde(default)]
    pub hold: bool
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteChoice {
    pub group_id: String,
    pub control_id: String,
    pub name: String,
    pub kinds: Vec<String>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteLast {
    pub key: String,
    pub value: f64,
    pub at: u64
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub peer_id: String,
    pub discord_id: String,
    pub name: String,
    #[serde(default)]
    pub avatar: String,
    pub app: bool
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToyAsk {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub avatar: String,
    pub control: String
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncAsk {
    pub id: String,
    pub name: String,
    pub wants: String,
    pub yes: String,
    pub no: String
}

impl ToyAsk {
    pub fn wants(&self) -> String {
        format!("wants a turn on {}", self.control)
    }
}

impl Ask {
    pub fn wants(&self) -> &'static str {
        if self.app { "wants to control you" } else { "wants to join" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    Always,
    Once,
    No
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub minutes: u64,
    pub people: usize,
    pub friends: Option<usize>
}

/// Who pulls your leash, how hard, and where it moves you.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pull {
    pub who: String,
    /// 0–1.
    pub stretch: f64,
    /// Where it walks you, -1–1: to your right, and forward.
    pub right: f64,
    pub forward: f64
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ToApp {
    /// First, with the token the app passed on the command line.
    Hello { token: String },
    #[serde(rename_all = "camelCase")]
    RemoteBind { slot: String, group_id: String, control_id: String },
    RemoteClear { slot: String },
    #[serde(rename_all = "camelCase")]
    Wear { avatar_id: String },
    Remote { id: String, action: Box<ToApp> },
    #[serde(rename_all = "camelCase")]
    Answer { peer_id: String, answer: Answer },
    AnswerToy { id: u64, yes: bool },
    AnswerSync { id: String, yes: bool },
    Stop,
    /// Only after the hold on Resume.
    Resume,
    Profile { id: Option<String> },
    Settings { panel: PanelSettings, hud: HudSettings, notify: NotifySettings },
    #[serde(rename_all = "camelCase")]
    Favorite { control_id: String, on: bool },
    TestToast,
    #[serde(rename_all = "camelCase")]
    Placed { at: Option<[[f32; 4]; 3]>, wrist_at: Option<[[f32; 4]; 3]> },
    Calibrated { fix: Option<[f32; 2]>, seen: bool },
    HeadsetCharged { level: u8 },
    /// Starts Intiface Central.
    LaunchIntiface,
    #[serde(rename_all = "camelCase")]
    Live { group_id: String, control_id: String, level: Option<f64> },
    #[serde(rename_all = "camelCase")]
    Touch { group_id: String, control_id: String, position: Position, motors: Vec<usize>, hold: Option<u32> },
    #[serde(rename_all = "camelCase")]
    Sensation { group_id: String, control_id: String, sensation: usize, muscles: Vec<Muscle> },
    #[serde(rename_all = "camelCase")]
    Record { group_id: String, control_id: String, samples: Vec<f64> },
    /// A pinned tile pressed: toggled, a preset, a shock after its hold. `level` for a slider or toy
    /// dragged to it or a chosen strength, `pick` for the option picked from a `TileKind::Menu` or stepped to.
    #[serde(rename_all = "camelCase")]
    Control {
        group_id: String,
        control_id: String,
        level: Option<f64>,
        #[serde(default)]
        pick: Option<usize>,
        #[serde(default)]
        time: Option<f64>
    }
}
