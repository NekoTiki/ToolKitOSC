//! What every tool call passes before it runs: its level allowed in Settings › Assistants, the
//! avatar's `TKOSC/Assistants` switch and Stop everything, and the rate limit. Kept free of Tauri
//! so it's tested on its own.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::model::{McpSettings, Permission};

/// The levels in Settings › Assistants, plus the tools any level gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// `stop_everything`: an assistant may always stop, never resume.
    Always,
    Read,
    Play,
    /// Makes drafts.
    Edit,
    Shock
}

/// The level a tool belongs to. A tool missing here is refused, so a new one can't slip out at a
/// level nobody picked.
pub fn level_of(tool: &str) -> Option<Level> {
    Some(match tool {
        "stop_everything" => Level::Always,
        "get_status" | "get_avatar" | "list_presets" | "list_patterns" | "list_automations" | "list_boards" | "list_controls" | "get_control" | "list_profiles" | "list_viewer_groups" | "list_viewers" | "get_activity" | "search_icons" => Level::Read,
        "run_control" | "send_chatbox" | "set_parameter" | "switch_profile" => Level::Play,
        "save_automation" | "test_automation" | "save_pattern" | "create_controls" | "move_drafts" | "move_to_shown_groups" | "show_groups" | "keep_drafts" | "update_control" | "save_profile" | "delete_draft" => Level::Edit,
        "fire_shocker" => Level::Shock,
        _ => return None
    })
}

fn permission(settings: &McpSettings, tool: &str) -> Permission {
    let Some(level) = level_of(tool) else {
        return Permission::Off;
    };
    let group = match level {
        Level::Always => return Permission::On,
        Level::Read => settings.levels.read,
        Level::Play => settings.levels.play,
        Level::Edit => settings.levels.edit,
        Level::Shock => settings.levels.shock
    };
    match settings.tools.get(tool) {
        Some(permission) => *permission,
        None if group != Permission::Off && asks_by_default(tool) => Permission::AlwaysAsk,
        None => group
    }
}

/// Whether the assistant sees the tool at all.
pub fn listed(settings: &McpSettings, tool: &str) -> bool {
    permission(settings, tool) != Permission::Off
}

const ASK_BY_DEFAULT: [&str; 3] = ["show_groups", "keep_drafts", "move_to_shown_groups"];

pub fn asks_by_default(tool: &str) -> bool {
    ASK_BY_DEFAULT.contains(&tool)
}

/// What else holds tools back right now.
#[derive(Debug, Default, Clone, Copy)]
pub struct Blocks {
    /// The avatar turned `TKOSC/Assistants` off.
    pub muted: bool,
    /// Stop everything is on.
    pub paused: bool
}

/// Whether a call runs right away (On) or waits for the host (Ask, AlwaysAsk). Err is why it can't run, as
/// the assistant reads it.
pub fn decide(settings: &McpSettings, tool: &str, blocks: Blocks) -> Result<Permission, &'static str> {
    let acts = level_of(tool).is_some_and(|level| !matches!(level, Level::Always | Level::Read));
    match permission(settings, tool) {
        Permission::Off => Err("This tool is turned off in ToolKitOSC"),
        _ if acts && blocks.paused => Err("Stopped by host: Stop everything is on, and only the host can resume"),
        _ if acts && blocks.muted => Err("The host turned assistants off from their avatar"),
        Permission::Ask if settings.auto_mode => Ok(Permission::On),
        permission => Ok(permission)
    }
}

/// Calls per session per second.
const RATE: usize = 10;

/// A sliding one-second window of a session's calls.
#[derive(Default)]
pub struct RateLimit(VecDeque<Instant>);

impl RateLimit {
    /// Counts the call, false when it's over the limit.
    pub fn allow(&mut self, now: Instant) -> bool {
        while self.0.front().is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(1)) {
            self.0.pop_front();
        }
        if self.0.len() >= RATE {
            return false;
        }
        self.0.push_back(now);
        true
    }
}

/// `Authorization: Bearer <key>`, compared in constant time.
pub fn key_matches(header: Option<&str>, key: &str) -> bool {
    let Some(given) = header.and_then(|h| h.strip_prefix("Bearer ")) else {
        return false;
    };
    given.len() == key.len() && given.bytes().zip(key.bytes()).fold(0, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// Parameters an assistant may never set directly: the app's own (`TKOSC/Assistants` among them,
/// so it can't turn itself back on).
pub fn parameter_reserved(name: &str) -> bool {
    name.starts_with("TKOSC/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::model::Levels;

    fn with(levels: Levels) -> McpSettings {
        McpSettings { levels, ..McpSettings::default() }
    }

    #[test]
    fn levels_decide_what_runs_and_what_is_listed() {
        let settings = with(Levels { read: Permission::Off, ..Levels::default() });
        assert!(!listed(&settings, "get_avatar"));
        assert!(decide(&settings, "get_avatar", Blocks::default()).is_err());
        assert!(listed(&settings, "stop_everything"), "Stop is there at any level");
        assert_eq!(decide(&settings, "stop_everything", Blocks::default()), Ok(Permission::On));

        let settings = with(Levels { read: Permission::Ask, ..Levels::default() });
        assert!(listed(&settings, "get_status"));
        assert_eq!(decide(&settings, "get_status", Blocks::default()), Ok(Permission::Ask));
        assert_eq!(decide(&McpSettings::default(), "get_status", Blocks::default()), Ok(Permission::On));
        assert_eq!(decide(&McpSettings::default(), "save_automation", Blocks::default()), Ok(Permission::Ask), "Edit starts on Ask");
    }

    #[test]
    fn showing_and_keeping_ask_until_the_host_picks_otherwise() {
        let edit = |edit| with(Levels { edit, ..Levels::default() });
        assert_eq!(decide(&edit(Permission::On), "create_controls", Blocks::default()), Ok(Permission::On));
        for tool in ASK_BY_DEFAULT {
            assert_eq!(decide(&edit(Permission::On), tool, Blocks::default()), Ok(Permission::AlwaysAsk));
            let picked = |permission| McpSettings { tools: [(tool.to_owned(), permission)].into(), auto_mode: true, ..McpSettings::default() };
            assert_eq!(decide(&picked(Permission::On), tool, Blocks::default()), Ok(Permission::On));
            assert_eq!(decide(&picked(Permission::Ask), tool, Blocks::default()), Ok(Permission::On));
            assert_eq!(decide(&picked(Permission::AlwaysAsk), tool, Blocks::default()), Ok(Permission::AlwaysAsk));
        }
        assert!(!listed(&edit(Permission::Off), "show_groups"));
    }

    #[test]
    fn unknown_tools_are_refused() {
        assert!(!listed(&McpSettings::default(), "resume_everything"));
        assert!(decide(&McpSettings::default(), "resume_everything", Blocks::default()).is_err());
    }

    #[test]
    fn a_tools_own_permission_wins_over_its_group() {
        let mut settings = McpSettings::default();
        assert!(listed(&settings, "set_parameter"), "raw parameters start on");
        assert!(!listed(&settings, "switch_profile"), "switching profiles starts blocked");
        settings.tools = [("set_parameter", Permission::Off), ("run_control", Permission::AlwaysAsk), ("save_pattern", Permission::On), ("stop_everything", Permission::Off)]
            .map(|(tool, permission)| (tool.to_owned(), permission))
            .into();
        assert!(!listed(&settings, "set_parameter"));
        assert!(decide(&settings, "set_parameter", Blocks::default()).is_err());
        assert!(listed(&settings, "switch_profile"), "back to its group's");
        assert_eq!(decide(&settings, "run_control", Blocks::default()), Ok(Permission::AlwaysAsk));
        assert_eq!(decide(&settings, "save_pattern", Blocks::default()), Ok(Permission::On));
        assert_eq!(decide(&settings, "stop_everything", Blocks::default()), Ok(Permission::On), "Stop can't be blocked");
    }

    #[test]
    fn auto_mode_skips_ask_but_not_always_ask_or_blocked() {
        let mut settings = McpSettings { auto_mode: true, ..McpSettings::default() };
        settings.tools.insert("save_pattern".to_owned(), Permission::AlwaysAsk);
        assert_eq!(decide(&settings, "save_automation", Blocks::default()), Ok(Permission::On));
        assert_eq!(decide(&settings, "save_pattern", Blocks::default()), Ok(Permission::AlwaysAsk));
        assert_eq!(decide(&settings, "show_groups", Blocks::default()), Ok(Permission::AlwaysAsk));
        assert!(decide(&settings, "switch_profile", Blocks::default()).is_err());
        assert!(decide(&settings, "save_automation", Blocks { paused: true, muted: false }).is_err());
    }

    #[test]
    fn stop_and_the_avatar_switch_hold_back_play_but_not_read() {
        let settings = McpSettings::default();
        for blocks in [Blocks { paused: true, muted: false }, Blocks { paused: false, muted: true }] {
            assert!(decide(&settings, "run_control", blocks).is_err());
            assert!(decide(&settings, "send_chatbox", blocks).is_err());
            assert!(decide(&settings, "fire_shocker", blocks).is_err());
            assert_eq!(decide(&settings, "get_avatar", blocks), Ok(Permission::On));
            assert_eq!(decide(&settings, "stop_everything", blocks), Ok(Permission::On));
        }
    }

    #[test]
    fn rate_limit_is_ten_per_second() {
        let mut limit = RateLimit::default();
        let start = Instant::now();
        assert!((0..10).all(|_| limit.allow(start)));
        assert!(!limit.allow(start + Duration::from_millis(500)));
        assert!(limit.allow(start + Duration::from_secs(1)));
    }

    #[test]
    fn key_needs_the_exact_bearer() {
        assert!(key_matches(Some("Bearer abc"), "abc"));
        assert!(!key_matches(Some("Bearer abd"), "abc"));
        assert!(!key_matches(Some("Bearer ab"), "abc"));
        assert!(!key_matches(Some("abc"), "abc"));
        assert!(!key_matches(None, "abc"));
    }

    #[test]
    fn the_apps_own_parameters_are_reserved() {
        assert!(parameter_reserved("TKOSC/Assistants"));
        assert!(parameter_reserved("TKOSC/Panic"));
        assert!(!parameter_reserved("Ears"));
    }
}
