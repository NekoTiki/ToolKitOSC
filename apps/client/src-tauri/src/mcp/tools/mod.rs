//! The tools, one file per level in Settings › Assistants (see `super::guard::level_of`).
mod check;
mod edit;
mod play;
mod read;

/// tkosc://docs/automations: the shape `save_automation` takes, from the same types the app saves.
pub fn automation_docs() -> String {
    serde_json::to_string_pretty(&schemars::schema_for!(edit::AutomationRequest)).unwrap_or_default()
}

pub const CONTROL_TYPES_DOCS: &str = include_str!("control-types.md");

/// tkosc://docs/control-types/schema: the full schema, generated from shared-ui's `ControlType` by `npm run schema:controls`.
pub const CONTROL_TYPES_SCHEMA: &str = include_str!("../../../../../../packages/shared-ui/control-types.schema.json");

/// A tool's answer as JSON text, the way MCP clients show it to the model.
fn json(value: impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(&value).map_err(|err| err.to_string())
}

fn fix_addresses(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(text) if text.starts_with("/avatar/parameters/") => *text = text.replace(' ', "_"),
        serde_json::Value::Array(items) => items.iter_mut().for_each(fix_addresses),
        serde_json::Value::Object(fields) => fields.values_mut().for_each(fix_addresses),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn addresses_are_written_as_vrchat_does() {
        let mut control = serde_json::json!({ "name": "Elf Ears", "inputAddress": "/avatar/parameters/Elf Ears", "inputs": [{ "inputAddress": { "true": ["/avatar/parameters/A b/C d"] } }] });
        super::fix_addresses(&mut control);
        assert_eq!(control, serde_json::json!({ "name": "Elf Ears", "inputAddress": "/avatar/parameters/Elf_Ears", "inputs": [{ "inputAddress": { "true": ["/avatar/parameters/A_b/C_d"] } }] }));
    }

    #[test]
    fn docs_describe_the_shapes() {
        let automations = super::automation_docs();
        assert!(automations.contains("\"when\"") && automations.contains("avatar-parameter"), "{automations}");
        let controls: serde_json::Value = serde_json::from_str(super::CONTROL_TYPES_SCHEMA).unwrap();
        assert!(controls.pointer("/definitions/ControlType/anyOf").is_some());
    }

    #[test]
    fn every_control_type_is_documented_with_examples_that_pass() {
        for kind in super::check::control_types() {
            assert!(super::CONTROL_TYPES_DOCS.contains(&format!("`{kind}`")), "{kind} isn't documented");
        }
        let examples: Vec<serde_json::Value> = super::CONTROL_TYPES_DOCS.lines().filter(|line| line.starts_with('{')).map(|line| serde_json::from_str(line).unwrap()).collect();
        assert!(!examples.is_empty());
        for mut example in examples {
            example["id"] = "a".into();
            assert_eq!(super::check::problems(&example, &super::check::tests::avatar()), Vec::<String>::new(), "{example}");
        }
    }
}
