//! OpenCode on the Auto screen. Shares the fixture in `auto_tests.rs`.
use super::*;
use crate::autoconf;
use std::fs;

#[test]
fn opencode_can_be_switched_on_once_it_is_installed() {
    let fx = Fx::new().with_opencode();
    let o = fx.open_code();
    assert!(o.can_enable && o.blocker.is_none() && !o.enabled, "{o:?}");
    fx.set("opencode", true).unwrap();
    let server = fs::read_to_string(fx.oc_plugin()).unwrap();
    assert!(server.contains("ferrule-hook.exe") && server.contains("\"opencode\""), "{server}");
    let h = &autoconf::load_config(fx.data.path()).unwrap().harnesses["opencode"];
    assert!(h.enabled);
    assert!(h.skills_dir.replace('\\', "/").ends_with(".config/opencode/skills"), "{}", h.skills_dir);
    let o = fx.open_code();
    assert!(o.enabled && !o.out_of_date && o.error.is_none(), "{o:?}");
}

#[test]
fn switching_opencode_on_does_not_touch_claude_code_or_its_own_config() {
    let fx = Fx::new().with_opencode();
    let conf = "{ \"plugin\": [\"./plugins/caveman\"] }\n";
    write(&fx.oc_config().join("opencode.json"), conf);
    fx.set("opencode", true).unwrap();
    assert!(!fx.settings().exists(), "Claude Code's settings are not part of this");
    assert!(!fx.claude().enabled);
    fx.set("opencode", false).unwrap();
    assert_eq!(fs::read_to_string(fx.oc_config().join("opencode.json")).unwrap(), conf);
}

#[test]
fn switching_opencode_off_removes_the_plugin_and_clears_the_flag() {
    let fx = Fx::new().with_opencode();
    fx.set("opencode", true).unwrap();
    fx.set("opencode", false).unwrap();
    assert!(!fx.oc_plugin().exists());
    assert!(!autoconf::load_config(fx.data.path()).unwrap().harnesses["opencode"].enabled);
    assert!(!fx.open_code().enabled);
}

#[test]
fn both_harnesses_can_be_on_at_once_and_each_goes_off_alone() {
    let fx = Fx::new().with_opencode();
    fx.set("claude-code", true).unwrap();
    fx.set("opencode", true).unwrap();
    assert!(fx.claude().enabled && fx.open_code().enabled);
    fx.set("opencode", false).unwrap();
    assert!(fx.claude().enabled && !fx.open_code().enabled);
}

#[test]
fn opencode_is_blocked_without_the_hook_program_and_writes_nothing() {
    let fx = Fx::new().with_opencode();
    fs::remove_file(&fx.exe).unwrap();
    let o = fx.open_code();
    assert!(!o.can_enable && o.blocker.unwrap().contains("ferrule-hook"));
    assert!(fx.set("opencode", true).is_err());
    assert!(!fx.oc_config().join("plugins").exists());
    assert!(!autoconf::config_path(fx.data.path()).exists());
}

#[test]
fn a_plugin_folder_that_is_not_ours_stops_the_switch_and_the_config_stays_off() {
    let fx = Fx::new().with_opencode();
    write(&fx.oc_plugin(), "export default { id: 'mine' }\n");
    let err = fx.set("opencode", true).unwrap_err();
    assert!(err.contains("not made by Ferrule"), "{err}");
    assert_eq!(fs::read_to_string(fx.oc_plugin()).unwrap(), "export default { id: 'mine' }\n");
    let on = autoconf::load_config(fx.data.path()).unwrap().harnesses.get("opencode").is_some_and(|h| h.enabled);
    assert!(!on);
    let o = fx.open_code();
    assert!(o.error.is_some() && !o.enabled, "the screen says what is wrong: {o:?}");
}

#[test]
fn a_moved_app_makes_the_opencode_plugin_out_of_date_and_switching_on_repairs_it() {
    let fx = Fx::new().with_opencode();
    fx.set("opencode", true).unwrap();
    let moved = fx.home.path().join("elsewhere").join("ferrule-hook.exe");
    write(&moved, "exe");
    let seen = |exe: &std::path::Path| view(&fx.defs(), fx.home.path(), fx.data.path(), exe).harnesses.into_iter().find(|h| h.id == "opencode").unwrap();
    let o = seen(&moved);
    assert!(o.enabled && o.out_of_date);
    set_enabled(&fx.defs(), fx.home.path(), fx.data.path(), &moved, "opencode", true).unwrap();
    let o = seen(&moved);
    assert!(o.enabled && !o.out_of_date);
}

#[test]
fn a_plugin_file_without_the_flag_in_the_config_does_not_read_as_on() {
    let fx = Fx::new().with_opencode();
    fx.set("opencode", true).unwrap();
    fs::remove_file(autoconf::config_path(fx.data.path())).unwrap();
    assert!(!fx.open_code().enabled, "the hook program would find nothing to match against");
}

#[test]
fn the_opencode_prompt_test_uses_its_own_skills_folder() {
    let fx = Fx::new().with_opencode();
    write(
        &fx.oc_config().join("skills/docx/SKILL.md"),
        "---\nname: docx\ndescription: Creates and edits Word documents with tracked changes, comments and formatting.\n---\nbody\n",
    );
    let r = test_prompt(&fx.defs(), fx.data.path(), "opencode", "please edit this docx and keep the tracked changes").unwrap();
    assert!(r.iter().any(|m| m.name == "docx"), "{r:?}");
    assert!(!r.iter().any(|m| m.name == "pdf"));
}
