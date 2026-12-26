use std::sync::LazyLock;

use serde_json::Value;

use crate::types::AvatarDetails;

static SHAPES: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let schema: Value = serde_json::from_str(super::CONTROL_TYPES_SCHEMA).unwrap_or_default();
    schema.pointer("/definitions/ControlType/anyOf").and_then(Value::as_array).cloned().unwrap_or_default()
});

fn types_of(shape: &Value) -> Vec<&str> {
    let kind = &shape["properties"]["type"];
    kind["const"].as_str().into_iter().chain(kind["enum"].as_array().into_iter().flatten().filter_map(Value::as_str)).collect()
}

pub fn control_types() -> Vec<&'static str> {
    SHAPES.iter().flat_map(types_of).collect()
}

pub fn problems(control: &Value, avatar: &AvatarDetails) -> Vec<String> {
    let kind = control["type"].as_str().unwrap_or_default();
    let Some(shape) = SHAPES.iter().find(|shape| types_of(shape).contains(&kind)) else {
        return vec![format!("type has to be one of {}", control_types().join(", "))];
    };
    let mut found = Vec::new();
    check_shape(control, shape, "", &mut found);
    check_values(control, kind, avatar, &mut found);
    found
}

fn is_a(value: &Value, wanted: &str) -> bool {
    match wanted {
        "string" => value.is_string(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => true
    }
}

fn check_shape(value: &Value, shape: &Value, path: &str, found: &mut Vec<String>) {
    let wanted: Vec<&str> = match &shape["type"] {
        Value::String(one) => vec![one],
        Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
        _ => vec![]
    };
    if !wanted.is_empty() && !wanted.iter().any(|wanted| is_a(value, wanted)) {
        found.push(format!("{path} has to be a {}", wanted.join(" or ")));
        return;
    }
    if shape.get("const").is_some_and(|only| only != value) {
        found.push(format!("{path} has to be {}", shape["const"]));
    }
    if let Some(allowed) = shape["enum"].as_array().filter(|allowed| !allowed.contains(value)) {
        found.push(format!("{path} has to be one of {}", allowed.iter().map(Value::to_string).collect::<Vec<_>>().join(", ")));
    }
    if let (Some(items), Some(item_shape)) = (value.as_array(), shape.get("items")) {
        for (at, item) in items.iter().enumerate() {
            check_shape(item, item_shape, &format!("{path}[{at}]"), found);
        }
    }
    if let (Some(fields), Some(known)) = (value.as_object(), shape["properties"].as_object()) {
        let at = |key: &str| if path.is_empty() { key.to_owned() } else { format!("{path}.{key}") };
        for key in shape["required"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|key| !fields.contains_key(*key)) {
            found.push(format!("{} is missing", at(key)));
        }
        for (key, field) in fields {
            match known.get(key) {
                Some(field_shape) => check_shape(field, field_shape, &at(key), found),
                None => found.push(format!("{} isn't a setting of this type", at(key)))
            }
        }
    }
}

fn check_values(value: &Value, kind: &str, avatar: &AvatarDetails, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                match (key.as_str(), field) {
                    ("inputAddress", _) => check_addresses(field, kind, avatar, found),
                    ("icon", Value::String(icon)) if !icon.is_empty() && !is_icon(icon) => found.push(format!("icon {icon} has to look like mdi:tail")),
                    _ => check_values(field, kind, avatar, found)
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| check_values(item, kind, avatar, found)),
        _ => {}
    }
}

fn is_icon(icon: &str) -> bool {
    let part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    icon.split_once(':').is_some_and(|(set, name)| part(set) && part(name))
}

fn check_addresses(value: &Value, kind: &str, avatar: &AvatarDetails, found: &mut Vec<String>) {
    let address = match value {
        Value::String(address) => address,
        Value::Array(items) => return items.iter().for_each(|item| check_addresses(item, kind, avatar, found)),
        Value::Object(sides) => return sides.values().for_each(|side| check_addresses(side, kind, avatar, found)),
        _ => return
    };
    let at = |side: &Option<crate::types::AvatarParameterAddress>| side.as_ref().is_some_and(|side| &side.address == address);
    let Some(parameter) = avatar.parameters.iter().find(|parameter| at(&parameter.input) || at(&parameter.output)) else {
        return found.push(format!("{address} isn't a parameter of this avatar: take the address from get_avatar"));
    };
    let Some(input) = &parameter.input else {
        return found.push(format!("{address} is read-only"));
    };
    let fits: &[&str] = match kind {
        "slider" => &["Float"],
        "enum" | "step-enum" => &["Int", "Float"],
        _ => &["Bool"]
    };
    if !fits.contains(&input.kind.as_str()) {
        let instead = match input.kind.as_str() {
            "Bool" => "boolean or button",
            "Int" => "enum or step-enum",
            _ => "slider"
        };
        found.push(format!("{address} is a {}, which {kind} can't set: use {instead}", input.kind));
    }
}

#[cfg(test)]
pub mod tests {
    use serde_json::json;

    use super::*;
    use crate::types::{AvatarParameter, AvatarParameterAddress};

    pub fn avatar() -> AvatarDetails {
        let parameter = |name: &str, kind: &str, writable: bool| {
            let address = Some(AvatarParameterAddress { address: format!("/avatar/parameters/{name}"), kind: kind.into() });
            AvatarParameter { name: name.into(), input: address.clone().filter(|_| writable), output: address }
        };
        AvatarDetails {
            id: "avtr_1".into(),
            name: "Test".into(),
            hash: 0,
            parameters: vec![parameter("Ears", "Bool", true), parameter("Hat", "Bool", true), parameter("Outfit", "Int", true), parameter("Hue", "Float", true), parameter("Voice", "Float", false)]
        }
    }

    fn control(kind: &str, parameter: &str) -> Value {
        json!({ "id": "a", "type": kind, "name": "A", "inputAddress": format!("/avatar/parameters/{parameter}") })
    }

    fn with(mut control: Value, extra: Value) -> Value {
        control.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        control
    }

    #[test]
    fn good_controls_pass() {
        let options = json!({ "options": [{ "name": "One", "value": 1, "icon": "" }] });
        for good in [
            with(control("boolean", "Ears"), json!({ "icon": "i-lucide-lab:bra-sports", "size": "wide" })),
            control("button", "Ears"),
            control("slider", "Hue"),
            with(control("enum", "Outfit"), options.clone()),
            with(control("step-enum", "Hue"), options)
        ] {
            assert_eq!(problems(&good, &avatar()), Vec::<String>::new(), "{good}");
        }
    }

    #[test]
    fn each_mistake_is_named() {
        for (bad, says) in [
            (json!({ "id": "a", "name": "A", "type": "nope" }), "type has to be one of boolean"),
            (json!({ "id": "a", "name": "A", "type": "slider" }), "inputAddress is missing"),
            (control("slider", "Nope"), "isn't a parameter of this avatar"),
            (control("slider", "Voice"), "is read-only"),
            (control("boolean", "Hue"), "is a Float, which boolean can't set: use slider"),
            (control("slider", "Ears"), "use boolean or button"),
            (with(control("boolean", "Ears"), json!({ "icon": "tail" })), "has to look like mdi:tail"),
            (with(control("boolean", "Ears"), json!({ "colour": "red" })), "colour isn't a setting of this type"),
            (with(control("boolean", "Ears"), json!({ "size": "huge" })), "size has to be one of"),
            (with(control("enum", "Outfit"), json!({ "options": [{ "name": "One", "value": "1" }] })), "options[0].value has to be a number"),
            (json!({ "id": "a", "name": "A", "type": "boolean-enum", "inputs": [{ "id": "x", "name": "X", "inputAddress": { "true": ["/avatar/parameters/Ears"], "false": ["/avatar/parameters/Hue"] } }] }), "Hue is a Float")
        ] {
            let found = problems(&bad, &avatar());
            assert!(found.len() == 1 && found[0].contains(says), "{found:?} should say {says}");
        }
    }
}
