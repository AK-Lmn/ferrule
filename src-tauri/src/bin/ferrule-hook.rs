//! The command a harness runs on every prompt. Small on purpose: it shares only the matcher, the
//! config reader and the SKILL.md header parser with the app, so it starts fast and has no window.
//! Prints JSON for the harness to add to the conversation, or nothing. Always exits 0.
#![allow(dead_code)]

#[path = "../autoconf.rs"]
mod autoconf;
#[path = "../hookrun.rs"]
mod hookrun;
#[path = "../matcher.rs"]
mod matcher;
#[path = "../scanner.rs"]
mod scanner;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let harness = std::env::args().nth(1).unwrap_or_else(|| "claude-code".to_string());
    let mut bytes = Vec::new();
    let _ = std::io::stdin().take(1 << 20).read_to_end(&mut bytes);
    let input = String::from_utf8_lossy(&bytes);

    let home = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_default();
    let dir = autoconf::ferrule_dir(&home);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Some(out) = hookrun::run(&input, &dir, &harness, now) {
        let _ = std::io::stdout().write_all(out.as_bytes());
    }
}
