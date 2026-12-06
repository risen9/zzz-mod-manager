//! GameBanana API v11 client. Public, no key needed, and files download directly.

use anyhow::{Result, bail};
use serde_json::Value;

const API: &str = "https://gamebanana.com/apiv11";

/// GET an apiv11 path (e.g. `Mod/Index`). Only relative API paths are allowed,
/// so the UI can't use this to fetch arbitrary URLs.
pub async fn get(path: &str, query: &[(String, String)]) -> Result<Value> {
    if path.contains("://") || path.contains("..") || path.starts_with('/') {
        bail!("bad GameBanana path");
    }
    let res = reqwest::Client::builder()
        .user_agent(concat!("ZZZModManager/", env!("CARGO_PKG_VERSION")))
        .build()?
        .get(format!("{API}/{path}"))
        .query(query)
        .send()
        .await?;
    let status = res.status();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = body["_sErrorMessage"].as_str().or(body["error"].as_str()).unwrap_or("request failed").to_string();
        bail!("GameBanana: {msg} ({status})");
    }
    Ok(body)
}

pub fn download_url(file_id: i64) -> String {
    format!("https://gamebanana.com/dl/{file_id}")
}
