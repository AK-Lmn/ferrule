pub mod auto;
pub mod autoconf;
pub mod detail;
pub mod drift;
pub mod duplicates;
pub mod harness;
pub mod hooks;
pub mod hookrun;
pub mod installer;
pub mod ledger;
pub mod library;
pub mod linker;
pub mod manage;
pub mod remove;
pub mod opencode;
pub mod portable;
pub mod projects;
pub mod matcher;
pub mod scan;
pub mod settings;
pub mod scanner;
pub mod sharpen;
pub mod sources;
pub mod updater;
pub mod updates;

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
    let ids: Vec<&str> = registry.iter().map(|d| d.id.as_str()).collect();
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

/// SKILL.md, the file list and the install source of one skill.
#[tauri::command]
async fn skill_detail(skill_id: String) -> Result<detail::Detail, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || detail::detail(std::path::Path::new(&skill_id), &sources::default_path(&home)))
        .await
        .map_err(|e| format!("reading the skill failed: {e}"))?
}

/// Opens a skill's folder in Explorer.
#[tauri::command]
async fn open_skill_folder(skill_id: String) -> Result<(), String> {
    detail::open_folder(std::path::Path::new(&skill_id))
}

/// Removes a skill from every harness and deletes its folder, after backing it up.
#[tauri::command]
async fn remove_skill(skill_id: String) -> Result<remove::Removed, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, defs) = current(&home)?;
        remove::remove(&defs, std::path::Path::new(&skill_id), &remove::Paths::for_home(&home, &settings.shared_dir))
    })
    .await
    .map_err(|e| format!("remove failed: {e}"))?
}

/// Keeps one skill of a duplicate group, removes the others and links the kept one where they were.
#[tauri::command]
async fn resolve_duplicates(keep_id: String, drop_ids: Vec<String>) -> Result<duplicates::Resolved, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, defs) = current(&home)?;
        let drops: Vec<PathBuf> = drop_ids.iter().map(PathBuf::from).collect();
        duplicates::resolve(&defs, std::path::Path::new(&keep_id), &drops, &remove::Paths::for_home(&home, &settings.shared_dir))
    })
    .await
    .map_err(|e| format!("resolve failed: {e}"))?
}

/// Puts a removed skill back from its backup.
#[tauri::command]
async fn undo_remove(backup_id: String) -> Result<remove::Restored, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, _) = current(&home)?;
        remove::undo(&backup_id, &remove::Paths::for_home(&home, &settings.shared_dir))
    })
    .await
    .map_err(|e| format!("undo failed: {e}"))?
}

/// Backups of removed skills, newest first.
#[tauri::command]
async fn list_removed() -> Result<Vec<remove::RemovedSkill>, String> {
    let home = home()?;
    let (settings, _) = current(&home)?;
    remove::list(&remove::Paths::for_home(&home, &settings.shared_dir))
}

fn portable_paths(home: &std::path::Path, settings: &Settings) -> portable::Paths {
    portable::Paths {
        shared: PathBuf::from(&settings.shared_dir),
        ledger: ledger::default_path(home),
        sources: sources::default_path(home),
        ferrule_dir: autoconf::ferrule_dir(home),
    }
}

/// Writes the library (skills, sources, harnesses and trigger rules) to a file for another PC.
#[tauri::command]
async fn export_library(path: String) -> Result<usize, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        let skills = scan::scan_defs(defs).skills;
        let file = portable::export(&skills, &sources::load(&sources::default_path(&home))?, &autoconf::load_triggers(&autoconf::ferrule_dir(&home))?);
        portable::write_file(std::path::Path::new(&path), &file)?;
        Ok(file.skills.len())
    })
    .await
    .map_err(|e| format!("export failed: {e}"))?
}

/// What importing a library file would do, without doing it.
#[tauri::command]
async fn preview_import(path: String) -> Result<Vec<portable::PlanItem>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, defs) = current(&home)?;
        let file = portable::read_file(std::path::Path::new(&path))?;
        let skills = scan::scan_defs(defs.clone()).skills;
        Ok(portable::plan(&defs, &file, &skills, std::path::Path::new(&settings.shared_dir)))
    })
    .await
    .map_err(|e| format!("reading the file failed: {e}"))?
}

/// Imports a library file: links skills already here, installs the ones from GitHub, adds rules.
#[tauri::command]
async fn apply_import(path: String) -> Result<portable::Imported, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, defs) = current(&home)?;
        let file = portable::read_file(std::path::Path::new(&path))?;
        let skills = scan::scan_defs(defs.clone()).skills;
        Ok(portable::apply(&installer::Fetch::github(), &defs, &file, &skills, &portable_paths(&home, &settings)))
    })
    .await
    .map_err(|e| format!("import failed: {e}"))?
}

/// Every project folder the user added, with the skills inside it.
#[tauri::command]
async fn list_projects() -> Result<Vec<projects::ProjectScan>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || Ok(projects::scan(&projects::load(&projects::default_path(&home))?)))
        .await
        .map_err(|e| format!("reading projects failed: {e}"))?
}

#[tauri::command]
async fn add_project(dir: String) -> Result<Vec<projects::ProjectScan>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || Ok(projects::scan(&projects::add(&projects::default_path(&home), &dir)?)))
        .await
        .map_err(|e| format!("adding the project failed: {e}"))?
}

/// Forgets a project folder. Nothing on disk is touched.
#[tauri::command]
async fn remove_project(dir: String) -> Result<Vec<projects::ProjectScan>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || Ok(projects::scan(&projects::remove(&projects::default_path(&home), &dir)?)))
        .await
        .map_err(|e| format!("removing the project failed: {e}"))?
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

/// Checks every skill installed from GitHub against its repo. Downloads, never installs.
#[tauri::command]
async fn check_skill_updates() -> Result<Vec<updates::UpdateStatus>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let records = sources::load(&sources::default_path(&home))?;
        Ok(updates::check(&installer::Fetch::github(), &records))
    })
    .await
    .map_err(|e| format!("update check failed: {e}"))?
}

/// Updates one skill from its repo. Edits made here are only replaced with `overwrite_local`.
#[tauri::command]
async fn update_skill(skill_id: String, overwrite_local: bool) -> Result<updates::Applied, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        updates::apply(
            &installer::Fetch::github(),
            &skill_id,
            overwrite_local,
            &sources::default_path(&home),
            &ledger::default_path(&home),
        )
    })
    .await
    .map_err(|e| format!("update failed: {e}"))?
}

/// The hook program that sits next to the Ferrule app.
fn hook_exe() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find the Ferrule app: {e}"))?;
    Ok(exe.with_file_name("ferrule-hook.exe"))
}

/// Where each harness stands on auto-trigger.
#[tauri::command]
async fn get_auto_view() -> Result<auto::AutoView, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        let dir = autoconf::ferrule_dir(&home);
        auto::sync(&defs, &dir)?;
        Ok(auto::view(&defs, &home, &dir, &hook_exe()?))
    })
    .await
    .map_err(|e| format!("auto-trigger check failed: {e}"))?
}

/// Switches auto-trigger on or off for a harness and returns the new state.
#[tauri::command]
async fn set_auto(harness_id: String, on: bool) -> Result<auto::AutoView, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        let dir = autoconf::ferrule_dir(&home);
        let exe = hook_exe()?;
        auto::set_enabled(&defs, &home, &dir, &exe, &harness_id, on)?;
        Ok(auto::view(&defs, &home, &dir, &exe))
    })
    .await
    .map_err(|e| format!("auto-trigger change failed: {e}"))?
}

/// What a prompt would load or suggest in a harness. Changes nothing.
#[tauri::command]
async fn test_auto_prompt(harness_id: String, prompt: String) -> Result<Vec<auto::TestMatch>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, defs) = current(&home)?;
        auto::test_prompt(&defs, &autoconf::ferrule_dir(&home), &harness_id, &prompt)
    })
    .await
    .map_err(|e| format!("test failed: {e}"))?
}

/// The saved per-skill trigger rules, keyed by lowercase skill name.
#[tauri::command]
async fn get_triggers() -> Result<autoconf::TriggerFile, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || autoconf::load_triggers(&autoconf::ferrule_dir(&home)))
        .await
        .map_err(|e| format!("could not read the rules: {e}"))?
}

/// Saves the trigger rules for one skill.
#[tauri::command]
async fn save_triggers(name: String, triggers: matcher::Triggers) -> Result<autoconf::TriggerFile, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = autoconf::ferrule_dir(&home);
        auto::set_triggers(&dir, &name, triggers)?;
        autoconf::load_triggers(&dir)
    })
    .await
    .map_err(|e| format!("could not save the rules: {e}"))?
}

/// The skills whose descriptions harnesses match prompts against, with the person's rules and sharpen state.
fn sharpen_items(home: &std::path::Path) -> Result<(Vec<sharpen::Item>, std::path::PathBuf, autoconf::TriggerFile), String> {
    let (_, defs) = current(home)?;
    let dir = autoconf::ferrule_dir(home);
    let triggers = autoconf::load_triggers(&dir)?;
    let scanned = scan::scan_defs(defs.clone());
    let items = sharpen::list(&scanned.skills, &defs, &triggers.skills, &dir);
    Ok((items, dir, triggers))
}

/// Skills a sharpened description would help (Codex, Antigravity, the shared folder). Read-only.
#[tauri::command]
async fn list_sharpen() -> Result<Vec<sharpen::Item>, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || sharpen_items(&home).map(|(items, _, _)| items))
        .await
        .map_err(|e| format!("could not list skills: {e}"))?
}

/// What sharpening one skill would change. Writes nothing.
#[tauri::command]
async fn preview_sharpen(skill_id: String) -> Result<sharpen::Preview, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (items, dir, triggers) = sharpen_items(&home)?;
        let item = sharpen::find(&items, &skill_id)?;
        if item.muted {
            return Err("This skill is muted, so Ferrule leaves its description alone.".into());
        }
        let keywords = sharpen::keywords_for(&triggers.skills, &item.name);
        sharpen::preview(std::path::Path::new(&item.id), &keywords, &dir)
    })
    .await
    .map_err(|e| format!("preview failed: {e}"))?
}

/// Writes the sharpened description after saving a backup. `base_hash` comes from the preview that was shown.
#[tauri::command]
async fn apply_sharpen(skill_id: String, base_hash: String) -> Result<sharpen::Applied, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (items, dir, triggers) = sharpen_items(&home)?;
        let item = sharpen::find(&items, &skill_id)?;
        if item.muted {
            return Err("This skill is muted, so Ferrule leaves its description alone.".into());
        }
        let keywords = sharpen::keywords_for(&triggers.skills, &item.name);
        let records = ledger::load(&ledger::default_path(&home))?;
        sharpen::apply(std::path::Path::new(&item.id), &keywords, &base_hash, &dir, &records)
    })
    .await
    .map_err(|e| format!("sharpen failed: {e}"))?
}

/// Puts a skill's original description back.
#[tauri::command]
async fn revert_sharpen(skill_id: String) -> Result<sharpen::Applied, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let (items, dir, _) = sharpen_items(&home)?;
        let item = sharpen::find(&items, &skill_id)?;
        let records = ledger::load(&ledger::default_path(&home))?;
        sharpen::revert(std::path::Path::new(&item.id), &dir, &records)
    })
    .await
    .map_err(|e| format!("undo failed: {e}"))?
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

/// Whether this build carries an updater key and endpoint. Local and unsigned builds do not.
#[tauri::command]
fn updater_available(app: tauri::AppHandle) -> bool {
    updater::configured(app.config().plugins.0.get("updater"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            #[cfg(desktop)]
            if updater::configured(app.config().plugins.0.get("updater")) {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![scan_harnesses, get_settings, get_settings_view, save_settings,
            enable_skill,
            disable_skill,
            remove_skill,
            list_projects,
            add_project,
            remove_project,
            export_library,
            preview_import,
            apply_import,
            skill_detail,
            open_skill_folder,
            resolve_duplicates,
            undo_remove,
            list_removed,
            check_skill_updates,
            update_skill,
            convert_skill,
            preview_install,
            install_skill,
            get_auto_view,
            set_auto,
            test_auto_prompt,
            get_triggers,
            save_triggers,
            list_sharpen,
            preview_sharpen,
            apply_sharpen,
            revert_sharpen,
            check_drift,
            repair_drift,
            forget_deployment,
            updater_available
        ])
        .run(tauri::generate_context!())
        .expect("error while running Ferrule");
}
