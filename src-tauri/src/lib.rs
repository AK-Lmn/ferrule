pub mod harness;
pub mod library;
pub mod linker;
pub mod scan;
pub mod scanner;

/// Read-only scan of every harness skills folder. Runs off the UI thread.
#[tauri::command]
async fn scan_harnesses() -> Result<scan::ScanResult, String> {
    let home = harness::home_dir().ok_or("could not find your home folder")?;
    tauri::async_runtime::spawn_blocking(move || scan::scan_all(&home))
        .await
        .map_err(|e| format!("scan failed: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![scan_harnesses])
        .run(tauri::generate_context!())
        .expect("error while running Ferrule");
}
