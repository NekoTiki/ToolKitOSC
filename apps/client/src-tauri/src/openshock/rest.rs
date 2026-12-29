//! OpenShock's REST API: the shocker list (which also checks the token), and sending controls.
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;

use super::{Control, Hub, Key, API};

/// GET /1/shockers/own wraps its list in `{ data, message }`.
#[derive(Deserialize)]
struct Envelope<T> {
    data: T
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Key(String),
    Shocker { id: String, reason: &'static str },
    Other(String)
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Key(message) | Self::Other(message) => f.write_str(message),
            Self::Shocker { id, reason } => write!(f, "Shocker {id} {reason}")
        }
    }
}

impl From<reqwest::Error> for Failure {
    fn from(err: reqwest::Error) -> Self {
        Self::Other(err.to_string())
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Problem {
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    shocker_id: Option<String>
}

fn failure(status: StatusCode, problem: Problem) -> Failure {
    let reason = match problem.kind.as_str() {
        "Shocker.Control.Paused" => Some("is paused on OpenShock"),
        "Shocker.Control.NoPermission" => Some("doesn't allow this on OpenShock"),
        "Shocker.Control.NotFound" => Some("isn't on your OpenShock account anymore"),
        _ => None
    };
    if let (Some(id), Some(reason)) = (problem.shocker_id, reason) {
        return Failure::Shocker { id, reason };
    }
    let message = match problem.title {
        Some(title) => format!("OpenShock answered {}: {title}", status.as_u16()),
        None => format!("OpenShock answered {status}")
    };
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        Failure::Key(message)
    } else {
        Failure::Other(message)
    }
}

async fn checked(response: Response) -> Result<Response, Failure> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    Err(failure(status, response.json().await.unwrap_or_default()))
}

pub async fn shockers(client: &Client, token: &str) -> Result<Vec<Hub>, Failure> {
    let response = client.get(format!("{API}/1/shockers/own")).header("OpenShockToken", token).send().await?;
    Ok(checked(response).await?.json::<Envelope<Vec<Hub>>>().await?.data)
}

pub async fn key(client: &Client, token: &str) -> Result<Key, Failure> {
    let response = client.get(format!("{API}/2/tokens/self")).header("OpenShockToken", token).send().await?;
    Ok(checked(response).await?.json().await?)
}

pub async fn logs(client: &Client, token: &str) -> Result<super::log::Page, Failure> {
    let response = client.get(format!("{API}/1/shockers/logs?pageSize=50")).header("OpenShockToken", token).send().await?;
    Ok(checked(response).await?.json().await?)
}

pub async fn stats(client: &Client, token: &str, tz: &str, from: Option<&str>) -> Result<serde_json::Value, Failure> {
    let mut url = reqwest::Url::parse(&format!("{API}/1/users/self/control-stats")).map_err(|err| Failure::Other(err.to_string()))?;
    url.query_pairs_mut().append_pair("tz", tz).extend_pairs(from.map(|from| ("from", from)));
    let response = client.get(url).header("OpenShockToken", token).send().await?;
    Ok(checked(response).await?.json().await?)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gateway {
    host: String,
    port: u16,
    #[serde(default)]
    path_prefix: String
}

impl Gateway {
    fn live_url(&self, hub_id: &str) -> String {
        let prefix = self.path_prefix.trim_matches('/');
        let slash = if prefix.is_empty() { "" } else { "/" };
        format!("wss://{}:{}{slash}{prefix}/1/ws/live/{hub_id}?tps=10", self.host, self.port)
    }
}

pub async fn live_url(client: &Client, token: &str, hub_id: &str) -> Result<String, Failure> {
    let response = client.get(format!("{API}/2/devices/{hub_id}/lcg")).header("OpenShockToken", token).send().await?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(Failure::Other("the hub is offline".into()));
    }
    Ok(checked(response).await?.json::<Gateway>().await?.live_url(hub_id))
}

pub async fn pause(client: &Client, token: &str, shocker_id: &str, paused: bool) -> Result<(), Failure> {
    let response = client
        .post(format!("{API}/1/shockers/{shocker_id}/pause"))
        .header("OpenShockToken", token)
        .json(&json!({ "pause": paused }))
        .send()
        .await?;
    checked(response).await.map(|_| ())
}

pub async fn control(client: &Client, token: &str, controls: &[Control], name: &str) -> Result<(), Failure> {
    let shocks: Vec<_> = controls.iter().map(Control::rest_json).collect();
    let response = client
        .post(format!("{API}/2/shockers/control"))
        .header("OpenShockToken", token)
        .json(&json!({ "shocks": shocks, "customName": name }))
        .send()
        .await?;
    checked(response).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(value: serde_json::Value) -> Problem {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_refusal_names_its_shocker() {
        let paused = problem(json!({ "type": "Shocker.Control.Paused", "title": "Shocker is paused", "status": 412, "shockerId": "s1" }));
        assert_eq!(failure(StatusCode::PRECONDITION_FAILED, paused), Failure::Shocker { id: "s1".into(), reason: "is paused on OpenShock" });
        let forbidden = problem(json!({ "type": "Shocker.Control.NoPermission", "shockerId": "s1" }));
        assert!(matches!(failure(StatusCode::FORBIDDEN, forbidden), Failure::Shocker { .. }));
    }

    #[test]
    fn only_a_refused_key_blames_the_key() {
        assert!(matches!(failure(StatusCode::UNAUTHORIZED, Problem::default()), Failure::Key(_)));
        assert!(matches!(failure(StatusCode::BAD_GATEWAY, Problem::default()), Failure::Other(_)));
        assert!(matches!(failure(StatusCode::TOO_MANY_REQUESTS, Problem::default()), Failure::Other(_)));
    }
}
