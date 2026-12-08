use super::*;
use std::fs;
use tempfile::TempDir;

fn setup() -> (TempDir, PathBuf, PathBuf) {
    let t = TempDir::new().unwrap();
    let config = t.path().join(".config").join("opencode");
    fs::create_dir_all(&config).unwrap();
    let exe = t.path().join("app").join("ferrule-hook.exe");
    (t, config, exe)
}

fn dir(config: &Path) -> PathBuf {
    config.join("plugins").join("ferrule")
}

#[test]
fn rendered_plugin_names_the_hook_program_and_opencode() {
    let s = render_server(Path::new(r"C:\Program Files\Ferrule\ferrule-hook.exe"));
    assert!(s.lines().next().unwrap().contains("ferrule-managed"));
    assert!(s.contains(r#"const COMMAND = "C:\\Program Files\\Ferrule\\ferrule-hook.exe";"#), "{s}");
    assert!(s.contains(r#"const ARGS = ["opencode"];"#));
    assert!(!s.contains("__FERRULE"), "every placeholder is filled in");
}

#[test]
fn a_path_with_quotes_cannot_break_out_of_the_string() {
    let s = render_server(Path::new("C:\\a\"b\\ferrule-hook.exe"));
    assert!(s.contains(r#"const COMMAND = "C:\\a\"b\\ferrule-hook.exe";"#), "{s}");
}

#[test]
fn nothing_installed_reads_as_off() {
    let (_t, config, exe) = setup();
    assert_eq!(status(&config, &exe).unwrap(), PluginStatus { installed: false, current: false });
}

#[test]
fn enable_writes_the_plugin_and_status_sees_it() {
    let (_t, config, exe) = setup();
    enable(&config, &exe).unwrap();
    let server = fs::read_to_string(dir(&config).join("server.js")).unwrap();
    assert_eq!(server, render_server(&exe));
    let pkg: serde_json::Value = serde_json::from_str(&fs::read_to_string(dir(&config).join("package.json")).unwrap()).unwrap();
    assert_eq!(pkg["type"], "module");
    assert_eq!(pkg["private"], true);
    assert_eq!(status(&config, &exe).unwrap(), PluginStatus { installed: true, current: true });
}

#[test]
fn enable_twice_changes_nothing() {
    let (_t, config, exe) = setup();
    enable(&config, &exe).unwrap();
    let before = (fs::read(dir(&config).join("server.js")).unwrap(), fs::read(dir(&config).join("package.json")).unwrap());
    enable(&config, &exe).unwrap();
    let after = (fs::read(dir(&config).join("server.js")).unwrap(), fs::read(dir(&config).join("package.json")).unwrap());
    assert_eq!(before, after);
}

#[test]
fn a_moved_app_reads_as_out_of_date_and_enable_repairs_it() {
    let (t, config, exe) = setup();
    enable(&config, &exe).unwrap();
    let moved = t.path().join("elsewhere").join("ferrule-hook.exe");
    assert_eq!(status(&config, &moved).unwrap(), PluginStatus { installed: true, current: false });
    enable(&config, &moved).unwrap();
    assert_eq!(status(&config, &moved).unwrap(), PluginStatus { installed: true, current: true });
    assert!(fs::read_to_string(dir(&config).join("server.js")).unwrap().contains("elsewhere"));
}

#[test]
fn enable_never_creates_the_opencode_folder() {
    let t = TempDir::new().unwrap();
    let config = t.path().join(".config").join("opencode");
    let err = enable(&config, &t.path().join("ferrule-hook.exe")).unwrap_err();
    assert!(err.contains("does not exist"), "{err}");
    assert!(!config.exists());
    assert!(!t.path().join(".config").exists());
}

#[test]
fn a_plugin_folder_that_is_not_ours_is_left_alone() {
    let (_t, config, exe) = setup();
    fs::create_dir_all(dir(&config)).unwrap();
    fs::write(dir(&config).join("server.js"), "export default { id: 'mine' }\n").unwrap();
    let err = enable(&config, &exe).unwrap_err();
    assert!(err.contains("not made by Ferrule"), "{err}");
    assert_eq!(fs::read_to_string(dir(&config).join("server.js")).unwrap(), "export default { id: 'mine' }\n");
    assert!(!dir(&config).join("package.json").exists());
    assert!(status(&config, &exe).is_err());
    assert!(disable(&config).is_err());
    assert!(dir(&config).join("server.js").exists());
}

#[test]
fn a_file_where_the_folder_should_be_is_refused() {
    let (_t, config, exe) = setup();
    fs::create_dir_all(config.join("plugins")).unwrap();
    fs::write(dir(&config), "x").unwrap();
    assert!(enable(&config, &exe).is_err());
    assert_eq!(fs::read_to_string(dir(&config)).unwrap(), "x");
}

#[test]
fn an_empty_folder_of_that_name_can_be_used() {
    let (_t, config, exe) = setup();
    fs::create_dir_all(dir(&config)).unwrap();
    enable(&config, &exe).unwrap();
    assert!(dir(&config).join("server.js").exists());
}

#[test]
fn disable_removes_what_enable_wrote_and_the_empty_folder() {
    let (_t, config, exe) = setup();
    enable(&config, &exe).unwrap();
    disable(&config).unwrap();
    assert!(!dir(&config).exists());
    assert!(config.join("plugins").exists(), "the shared plugins folder stays");
    assert_eq!(status(&config, &exe).unwrap(), PluginStatus { installed: false, current: false });
}

#[test]
fn disable_keeps_files_it_did_not_write() {
    let (_t, config, exe) = setup();
    enable(&config, &exe).unwrap();
    fs::write(dir(&config).join("notes.txt"), "mine").unwrap();
    disable(&config).unwrap();
    assert!(!dir(&config).join("server.js").exists());
    assert!(!dir(&config).join("package.json").exists());
    assert_eq!(fs::read_to_string(dir(&config).join("notes.txt")).unwrap(), "mine");
}

#[test]
fn disable_when_nothing_is_there_is_fine() {
    let (_t, config, _exe) = setup();
    disable(&config).unwrap();
    assert!(!config.join("plugins").exists(), "it does not create folders to remove them");
}

#[test]
fn other_plugins_and_the_opencode_config_are_never_touched() {
    let (_t, config, exe) = setup();
    let other = config.join("plugins").join("caveman");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("server.js"), "caveman").unwrap();
    let conf = "{\n  \"plugin\": [\"./plugins/caveman\"],\n  \"provider\": {}\n}\n";
    fs::write(config.join("opencode.json"), conf).unwrap();

    enable(&config, &exe).unwrap();
    disable(&config).unwrap();

    assert_eq!(fs::read_to_string(other.join("server.js")).unwrap(), "caveman");
    assert_eq!(fs::read_to_string(config.join("opencode.json")).unwrap(), conf);
}
