pub mod drift;
pub mod harness;
pub mod ledger;
pub mod library;
pub mod linker;
pub mod manage;
pub mod scan;
pub mod settings;
pub mod scanner;

use settings::Settings;
use std::path::PathBuf;

fn home() -> Result<PathBuf, String> {
    harness::home_dir().ok_or_else(|| "could not find your home folder".to_string())
}

/// Settings plus the registry they apply to, loaded fresh so edits take effect at once.
fn current(home: &std::path::Path) -> Result<(Settings, Vec<harness::HarnessDef>), String> {
    let settings = settings::load(&settings::default_path(home), home)?;
    let defs = harness::apply_settings(harness::registry(home), &settings);
    Ok((settings, defs))
}

/// Read-only scan of every harness skills folder. Runs off the UI thread.
#[tauri::command]
async fn scan_harnesses() -> Result<scan::ScanResult, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        Ok(scan::scan_defs(defs))
    })
    .await
    .map_err(|e| format!("scan failed: {e}"))?
}

#[tauri::command]
async fn get_settings() -> Result<Settings, String> {
    let home = home()?;
    settings::load(&settings::default_path(&home), &home)
}

#[tauri::command]
async fn save_settings(settings: Settings) -> Result<(), String> {
    let home = home()?;
    let registry = harness::registry(&home);
    let ids: Vec<&str> = registry.iter().map(|d| d.id).collect();
    settings::save(&settings::default_path(&home), &settings, &ids)
}

/// Turns a skill on in one harness. Returns the link mode actually used.
#[tauri::command]
async fn enable_skill(skill_id: String, harness_id: String) -> Result<harness::LinkMode, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        manage::enable(&defs, std::path::Path::new(&skill_id), &harness_id)
    })
    .await
    .map_err(|e| format!("enable failed: {e}"))?
}

/// Turns a skill off in one harness. Returns how many deployments were removed.
#[tauri::command]
async fn disable_skill(skill_id: String, harness_id: String) -> Result<usize, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        manage::disable(&defs, std::path::Path::new(&skill_id), &harness_id)
    })
    .await
    .map_err(|e| format!("disable failed: {e}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![scan_harnesses, get_settings, save_settings, enable_skill, disable_skill])
        .run(tauri::generate_context!())
        .expect("error while running Ferrule");
}
