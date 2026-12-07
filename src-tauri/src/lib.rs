pub mod autoconf;
pub mod drift;
pub mod harness;
pub mod hooks;
pub mod hookrun;
pub mod installer;
pub mod ledger;
pub mod library;
pub mod linker;
pub mod manage;
pub mod matcher;
pub mod scan;
pub mod settings;
pub mod scanner;
pub mod sources;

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

/// Saved settings plus the built-in defaults, for the settings screen.
#[tauri::command]
async fn get_settings_view() -> Result<settings::SettingsView, String> {
    let home = home()?;
    let saved = settings::load(&settings::default_path(&home), &home)?;
    Ok(settings::view(saved, &home))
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
        manage::enable_recorded(&defs, std::path::Path::new(&skill_id), &harness_id, &ledger::default_path(&home))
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
        manage::disable_recorded(&defs, std::path::Path::new(&skill_id), &harness_id, &ledger::default_path(&home))
    })
    .await
    .map_err(|e| format!("disable failed: {e}"))?
}

/// Switches a skill's deployment in one harness between a link and a real copy.
/// Returns the mode in use afterwards.
#[tauri::command]
async fn convert_skill(skill_id: String, harness_id: String, to: harness::LinkMode) -> Result<harness::LinkMode, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        manage::convert_recorded(&defs, std::path::Path::new(&skill_id), &harness_id, to, &ledger::default_path(&home))
    })
    .await
    .map_err(|e| format!("convert failed: {e}"))?
}

/// Looks up the skills behind a GitHub link without installing anything.
#[tauri::command]
async fn preview_install(input: String) -> Result<installer::Preview, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, _) = current(&home)?;
        installer::preview(&installer::Fetch::github(), &input, std::path::Path::new(&settings.shared_dir))
    })
    .await
    .map_err(|e| format!("lookup failed: {e}"))?
}

/// Installs one skill from a GitHub link into the shared folder and links it into the chosen harnesses.
#[tauri::command]
async fn install_skill(request: installer::InstallRequest) -> Result<installer::InstallResult, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, defs) = current(&home)?;
        let ledger_path = ledger::default_path(&home);
        let sources_path = sources::default_path(&home);
        let paths = installer::Paths {
            shared_dir: std::path::Path::new(&settings.shared_dir),
            ledger: &ledger_path,
            sources: &sources_path,
        };
        installer::install(&installer::Fetch::github(), &defs, &request, &paths)
    })
    .await
    .map_err(|e| format!("install failed: {e}"))?
}

/// Compares every deployment Ferrule recorded with what is on disk. Read-only.
#[tauri::command]
async fn check_drift() -> Result<Vec<drift::DriftItem>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        let records = ledger::load(&ledger::default_path(&home))?;
        Ok(drift::check(&records, &defs))
    })
    .await
    .map_err(|e| format!("drift check failed: {e}"))?
}

/// Repairs one drifted deployment, named by its path. Everything else is looked up here.
#[tauri::command]
async fn repair_drift(dest: String) -> Result<(), String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        let path = ledger::default_path(&home);
        let mut records = ledger::load(&path)?;
        drift::repair(&dest, &mut records, &defs)?;
        ledger::save(&path, &records)
    })
    .await
    .map_err(|e| format!("repair failed: {e}"))?
}

/// Stops tracking a deployment without touching any files.
#[tauri::command]
async fn forget_deployment(dest: String) -> Result<(), String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let path = ledger::default_path(&home);
        let mut records = ledger::load(&path)?;
        ledger::remove_dest(&mut records, &dest);
        ledger::save(&path, &records)
    })
    .await
    .map_err(|e| format!("forget failed: {e}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![scan_harnesses, get_settings, get_settings_view, save_settings,
            enable_skill,
            disable_skill,
            convert_skill,
            preview_install,
            install_skill,
            check_drift,
            repair_drift,
            forget_deployment
        ])
        .run(tauri::generate_context!())
        .expect("error while running Ferrule");
}
