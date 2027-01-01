use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tauri::tray::TrayIcon;
use tokio::net::UdpSocket;
use vrchat_osc::VRChatOsc;

use crate::activity::Activity;
use crate::addons::Addons;
use crate::automations::Automations;
use crate::bhaptics::Bhaptics;
use crate::boards::Boards;
use crate::haptics::Haptics;
use crate::intiface::Intiface;
use crate::leash::Leash;
use crate::mcp::Mcp;
use crate::microphones::Microphones;
use crate::openshock::OpenShock;
use crate::overlay::Overlay;
use crate::owo::Owo;
use crate::presets::Preset;
use crate::server::Server;
use crate::setup::Setup;
use crate::toys::patterns::Patterns;
use crate::toys::saved::Saved;
use crate::toys::Toys;
use crate::types::{AvatarDetails, OscMessage};
use crate::voice_commands::VoiceCommands;
use crate::voicefx::VoiceFx;
use crate::wardrobe::Wardrobe;

pub struct AppState {
    /// Last-known value of every OSC address for the current avatar. Mirrors the original's
    /// module-level `OSC_MESSAGES` Map.
    pub messages: Mutex<HashMap<String, OscMessage>>,
    pub avatar_details: Mutex<Option<AvatarDetails>>,
    /// Each avatar's values the first time it loaded since the app started, by avatar ID (see
    /// `presets::original_state`). Never saved: it's gone when the app quits.
    pub original_states: Mutex<HashMap<String, Preset>>,
    /// The last avatar ID whose OSC config couldn't be read (see `osc::udp::on_avatar_change`).
    /// The poll retries it every tick, so this only keeps the warning to once per avatar.
    pub unresolved_avatar: Mutex<Option<String>>,
    pub avatar_values_loaded: AtomicBool,
    /// The socket already `.connect()`-ed to VRChat's inbound OSC port (127.0.0.1:9000). Set
    /// once at startup by `osc::udp::run`; `osc::send` sends directly on it.
    pub sender_socket: Mutex<Option<Arc<UdpSocket>>>,
    /// VRChat's real OSC address, once `osc::oscquery` discovers it via mDNS - overrides the fixed
    /// send port 9000 in `osc::send` when present. `None` until discovery
    /// succeeds (or forever, on a network where mDNS doesn't work), in which case sending falls
    /// back to the fixed port unchanged.
    pub oscquery_target: Mutex<Option<SocketAddr>>,
    /// VRChat's OSCQuery HTTP address (distinct from `oscquery_target`, which is the OSC UDP
    /// address) - lets `osc::commands::force_pull_parameters` issue an on-demand GET without waiting
    /// for a new discovery event.
    pub oscquery_http_target: Mutex<Option<SocketAddr>>,
    /// Kept alive for the app's lifetime once `osc::oscquery::run` creates it - see that module.
    pub oscquery: Mutex<Option<Arc<VRChatOsc>>>,
    /// The task polling VRChat's OSCQuery tree for avatar changes (see `osc::oscquery`) - aborted
    /// and replaced whenever VRChat's OSCQuery service is rediscovered at a new address, so a
    /// stale poll never keeps running against an address that's no longer VRChat.
    pub avatar_poll_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// Mirrors the frontend's "keep running in the tray" setting (persisted in the webview's own
    /// localStorage, out of reach of the window's native close handler) - kept in sync via
    /// `app::set_minimize_to_tray`, which the frontend calls on load and on every toggle.
    pub minimize_to_tray: AtomicBool,
    /// The tray icon built once in `lib.rs::setup_tray`. Kept here so `app::set_minimize_to_tray`
    /// can show/hide it in step with the setting - the icon only earns its keep as a way back into
    /// a window that's hidden rather than closed, so it has no reason to exist while the setting is off.
    pub tray_icon: Mutex<Option<TrayIcon>>,
    pub activity: Activity,
    /// Which add-ons are on (see `addons`).
    pub addons: Addons,
    /// Added and found ESP32 boards (see `boards`).
    pub boards: Boards,
    /// Every automation, and what they're currently running (see `automations`).
    pub automations: Automations,
    /// The link to the share server (see `server`).
    pub server: Server,
    /// Your controls and profiles (see `setup`).
    pub setup: Setup,
    /// OpenShock's token check, live hub and pending shocks (see `openshock`).
    pub openshock: OpenShock,
    /// The Intiface connection and its devices (see `intiface`).
    pub intiface: Intiface,
    /// What was last sent to each toy (see `toys`).
    pub toys: Toys,
    pub toy_holds: crate::toys::holds::Holds,
    pub toy_sync: crate::toys::sync::ToySync,
    /// Patterns playing now (see `toys::patterns`).
    pub patterns: Patterns,
    /// The host's recorded patterns (see `toys::saved`).
    pub saved_patterns: Saved,
    /// Avatar contacts and the toys they drive (see `haptics`).
    pub haptics: Haptics,
    /// Avatar leash pulls and the movement they send (see `leash`).
    pub leash: Leash,
    /// bHaptics Player's connection and what each motor plays (see `bhaptics`).
    pub bhaptics: Bhaptics,
    /// The OWO app's connection and what each muscle plays (see `owo`).
    pub owo: Owo,
    /// Toasts in the headset (see `overlay`).
    pub overlay: Overlay,
    /// The MCP server AI assistants connect to (see `mcp`).
    pub mcp: Mcp,
    /// Your microphone on its way to VRChat, and the effects held on it (see `voicefx`).
    pub voicefx: VoiceFx,
    pub voice_commands: VoiceCommands,
    pub microphones: Microphones,
    pub wardrobe: Wardrobe
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            messages: Mutex::new(HashMap::new()),
            avatar_details: Mutex::new(None),
            original_states: Mutex::new(HashMap::new()),
            unresolved_avatar: Mutex::new(None),
            avatar_values_loaded: AtomicBool::new(true),
            sender_socket: Mutex::new(None),
            oscquery_target: Mutex::new(None),
            oscquery_http_target: Mutex::new(None),
            oscquery: Mutex::new(None),
            avatar_poll_task: Mutex::new(None),
            minimize_to_tray: AtomicBool::new(false),
            tray_icon: Mutex::new(None),
            activity: Activity::default(),
            addons: Addons::default(),
            boards: Boards::default(),
            automations: Automations::default(),
            server: Server::default(),
            setup: Setup::default(),
            openshock: OpenShock::default(),
            intiface: Intiface::default(),
            toys: Toys::default(),
            toy_holds: Default::default(),
            toy_sync: crate::toys::sync::ToySync::default(),
            patterns: Patterns::default(),
            saved_patterns: Saved::default(),
            haptics: Haptics::default(),
            leash: Leash::default(),
            bhaptics: Bhaptics::default(),
            owo: Owo::default(),
            overlay: Overlay::default(),
            mcp: Mcp::default(),
            voicefx: VoiceFx::default(),
            voice_commands: VoiceCommands::default(),
            microphones: Microphones::default(),
            wardrobe: Wardrobe::default()
        }
    }
}
