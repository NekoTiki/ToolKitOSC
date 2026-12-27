//! What `mcp.json` holds: the port, and what assistants may do.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The port Claude Code, Cursor and the others are set up with. Fixed so their configs stay valid
/// across restarts; changeable in Settings › Assistants if something else uses it.
pub const DEFAULT_PORT: u16 = 47631;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    /// Its tools aren't even listed to the assistant.
    Off,
    /// Each call waits for you to allow it.
    Ask,
    AlwaysAsk,
    On
}

/// What each group of tools may do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Levels {
    /// Avatar, controls, Activity.
    pub read: Permission,
    /// Controls, presets, toys, chatbox.
    pub play: Permission,
    /// Drafts of controls, profiles, automations and patterns.
    pub edit: Permission,
    /// OpenShock controls.
    pub shock: Permission
}

impl Default for Levels {
    fn default() -> Self {
        Self { read: Permission::On, play: Permission::On, edit: Permission::Ask, shock: Permission::On }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct McpSettings {
    pub port: u16,
    pub levels: Levels,
    pub tools: BTreeMap<String, Permission>,
    pub auto_mode: bool
}

impl Default for McpSettings {
    fn default() -> Self {
        Self { port: DEFAULT_PORT, levels: Levels::default(), tools: BTreeMap::from([("switch_profile".to_owned(), Permission::Off)]), auto_mode: false }
    }
}

pub fn parse(data: &str) -> serde_json::Result<McpSettings> {
    let file: serde_json::Value = serde_json::from_str(data)?;
    let old = file.get("tools").is_none();
    let raw_parameters_off = file["rawParameters"] == false;
    let switch_profiles_on = file["switchProfiles"] == true;
    let mut settings: McpSettings = serde_json::from_value(file)?;
    if old && raw_parameters_off {
        settings.tools.insert("set_parameter".to_owned(), Permission::Off);
    }
    if old && switch_profiles_on {
        settings.tools.remove("switch_profile");
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_switches_become_tool_permissions() {
        let old = parse(r#"{ "port": 5000, "rawParameters": false, "switchProfiles": true }"#).unwrap();
        assert_eq!(old.port, 5000);
        assert_eq!(old.tools, BTreeMap::from([("set_parameter".to_owned(), Permission::Off)]));
        assert_eq!(parse(r#"{ "rawParameters": true, "switchProfiles": false }"#).unwrap(), McpSettings::default());
        assert_eq!(parse("{}").unwrap(), McpSettings::default());
    }

    #[test]
    fn a_saved_file_reads_back_the_same() {
        let settings = McpSettings { tools: BTreeMap::from([("run_control".to_owned(), Permission::AlwaysAsk)]), auto_mode: true, ..McpSettings::default() };
        assert_eq!(parse(&serde_json::to_string(&settings).unwrap()).unwrap(), settings);
        let cleared = McpSettings { tools: BTreeMap::new(), ..McpSettings::default() };
        assert_eq!(parse(&serde_json::to_string(&cleared).unwrap()).unwrap(), cleared);
    }
}
