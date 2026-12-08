//! Whether this build can update itself. The updater plugin is only switched on when the build's config
//! carries a public key and an endpoint, which only release builds get (from `tauri.updater.conf.json`).
//! Local and unsigned builds run without it instead of failing at start.

use serde_json::Value;

/// True when `plugins.updater` has a non-empty `pubkey` and at least one endpoint.
pub fn configured(updater: Option<&Value>) -> bool {
    let Some(cfg) = updater else { return false };
    let pubkey = cfg.get("pubkey").and_then(Value::as_str).unwrap_or("").trim();
    let endpoints = cfg
        .get("endpoints")
        .and_then(Value::as_array)
        .map(|list| list.iter().any(|e| e.as_str().is_some_and(|s| !s.trim().is_empty())))
        .unwrap_or(false);
    !pubkey.is_empty() && endpoints
}

#[cfg(test)]
mod tests {
    use super::configured;
    use serde_json::json;

    const URL: &str = "https://github.com/AK-Lmn/ferrule/releases/latest/download/latest.json";

    #[test]
    fn a_build_without_updater_config_has_no_updater() {
        assert!(!configured(None));
    }

    #[test]
    fn an_empty_public_key_means_no_updater() {
        assert!(!configured(Some(&json!({ "pubkey": "", "endpoints": [URL] }))));
        assert!(!configured(Some(&json!({ "pubkey": "   ", "endpoints": [URL] }))));
        assert!(!configured(Some(&json!({ "endpoints": [URL] }))));
    }

    #[test]
    fn no_endpoint_means_no_updater() {
        assert!(!configured(Some(&json!({ "pubkey": "abc" }))));
        assert!(!configured(Some(&json!({ "pubkey": "abc", "endpoints": [] }))));
        assert!(!configured(Some(&json!({ "pubkey": "abc", "endpoints": [""] }))));
    }

    #[test]
    fn a_key_and_an_endpoint_switch_it_on() {
        assert!(configured(Some(&json!({ "pubkey": "abc", "endpoints": [URL] }))));
    }
}
