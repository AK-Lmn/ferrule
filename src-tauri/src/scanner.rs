//! Reads skill folders: SKILL.md parsing, hashing, link detection.

/// What we pull out of a SKILL.md header.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Frontmatter {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Parse `name` and `description` from SKILL.md text.
/// Without a usable description, falls back to the first non-heading body line.
pub fn parse_frontmatter(text: &str) -> Frontmatter {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut lines = text.lines().peekable();
    let mut fm = Frontmatter::default();

    let has_header = lines.peek().is_some_and(|l| l.trim() == "---");
    if has_header {
        lines.next();
        let mut header: Vec<&str> = Vec::new();
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
            header.push(line);
        }
        let mut i = 0;
        while i < header.len() {
            let line = header[i];
            i += 1;
            if line.starts_with(char::is_whitespace) {
                continue;
            }
            let Some((key, value)) = line.split_once(':') else { continue };
            let mut value = value.trim().to_string();
            if matches!(value.as_str(), ">" | "|" | ">-" | "|-") {
                let mut parts = Vec::new();
                while i < header.len() && (header[i].starts_with(char::is_whitespace) || header[i].trim().is_empty()) {
                    let part = header[i].trim();
                    if !part.is_empty() {
                        parts.push(part);
                    }
                    i += 1;
                }
                value = parts.join(" ");
            }
            let value = unquote(&value);
            match key.trim() {
                "name" if !value.is_empty() => fm.name = Some(value),
                "description" if !value.is_empty() => fm.description = Some(value),
                _ => {}
            }
        }
    }

    if fm.description.is_none() {
        fm.description = lines
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string);
    }
    fm
}

fn unquote(value: &str) -> String {
    let v = value.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].to_string();
        }
    }
    v.to_string()
}

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Folder,
    Symlink,
    Junction,
}

/// One skill folder found directly inside a harness skills directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEntry {
    pub folder_name: String,
    /// Path of the entry as the harness sees it.
    pub path: PathBuf,
    /// Fully resolved folder, links followed. Two entries with the same value are one skill.
    pub real_path: PathBuf,
    pub kind: LinkKind,
    pub name: String,
    pub description: String,
    /// sha256 of SKILL.md, lowercase hex.
    pub content_hash: String,
}

#[derive(Debug, Default)]
pub struct DirScan {
    pub entries: Vec<RawEntry>,
    /// Human-readable notes about entries that were skipped.
    pub problems: Vec<String>,
}

/// Walk one level of a skills directory. Entries starting with `.` are ignored.
/// Links are followed. Returns `Err` only when the directory itself cannot be read.
pub fn scan_dir(dir: &Path) -> io::Result<DirScan> {
    let mut scan = DirScan::default();
    for item in fs::read_dir(dir)? {
        let item = match item {
            Ok(i) => i,
            Err(e) => {
                scan.problems.push(format!("{}: {e}", dir.display()));
                continue;
            }
        };
        let folder_name = item.file_name().to_string_lossy().into_owned();
        if folder_name.starts_with('.') {
            continue;
        }
        let path = item.path();
        let kind = match fs::symlink_metadata(&path) {
            Ok(meta) => link_kind(&meta, &path),
            Err(e) => {
                scan.problems.push(format!("{folder_name}: {e}"));
                continue;
            }
        };
        // Follow links. A link whose target is gone is a problem worth showing.
        let resolved = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                scan.problems.push(format!("{folder_name}: broken {} ({e})", kind_label(kind)));
                continue;
            }
        };
        if !resolved.is_dir() {
            continue;
        }
        let skill_md = path.join("SKILL.md");
        if !skill_md.is_file() {
            continue;
        }
        let bytes = match fs::read(&skill_md) {
            Ok(b) => b,
            Err(e) => {
                scan.problems.push(format!("{folder_name}: cannot read SKILL.md ({e})"));
                continue;
            }
        };
        let real_path = match fs::canonicalize(&path) {
            Ok(p) => strip_verbatim(p),
            Err(e) => {
                scan.problems.push(format!("{folder_name}: cannot resolve path ({e})"));
                continue;
            }
        };
        let fm = parse_frontmatter(&String::from_utf8_lossy(&bytes));
        scan.entries.push(RawEntry {
            name: fm.name.unwrap_or_else(|| folder_name.clone()),
            description: fm.description.unwrap_or_default(),
            content_hash: format!("{:x}", Sha256::digest(&bytes)),
            folder_name,
            path,
            real_path,
            kind,
        });
    }
    scan.entries.sort_by(|a, b| a.folder_name.cmp(&b.folder_name));
    Ok(scan)
}

/// What kind of entry `path` is, without following it.
pub fn kind_of(path: &Path) -> io::Result<LinkKind> {
    let meta = fs::symlink_metadata(path)?;
    Ok(link_kind(&meta, path))
}

fn link_kind(meta: &fs::Metadata, path: &Path) -> LinkKind {
    #[cfg(windows)]
    {
        // Rust reports junctions as symlinks, so read the reparse tag to tell them apart.
        match windows_reparse::tag(path) {
            Some(windows_reparse::MOUNT_POINT) => return LinkKind::Junction,
            Some(windows_reparse::SYMLINK) => return LinkKind::Symlink,
            _ => {}
        }
    }
    let _ = path;
    if meta.file_type().is_symlink() {
        LinkKind::Symlink
    } else {
        LinkKind::Folder
    }
}

#[cfg(windows)]
mod windows_reparse {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    pub const SYMLINK: u32 = 0xA000_000C;
    pub const MOUNT_POINT: u32 = 0xA000_0003;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct FindData {
        attributes: u32,
        created: FileTime,
        accessed: FileTime,
        written: FileTime,
        size_high: u32,
        size_low: u32,
        /// For reparse points this holds the reparse tag.
        reserved0: u32,
        reserved1: u32,
        file_name: [u16; 260],
        alternate_name: [u16; 14],
    }

    unsafe extern "system" {
        fn FindFirstFileW(name: *const u16, data: *mut FindData) -> isize;
        fn FindClose(handle: isize) -> i32;
    }

    /// Reparse tag of `path`, or `None` when it is not a reparse point or cannot be queried.
    pub fn tag(path: &Path) -> Option<u32> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: `wide` is NUL-terminated, `data` is a correctly laid out WIN32_FIND_DATAW,
        // and the handle is closed before returning.
        unsafe {
            let mut data: FindData = std::mem::zeroed();
            let handle = FindFirstFileW(wide.as_ptr(), &mut data);
            if handle == INVALID_HANDLE_VALUE {
                return None;
            }
            FindClose(handle);
            (data.attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0).then_some(data.reserved0)
        }
    }
}
fn kind_label(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Folder => "folder",
        LinkKind::Symlink => "symlink",
        LinkKind::Junction => "junction",
    }
}

/// `canonicalize` on Windows returns `\\?\C:\...`; drop the prefix so paths compare and display normally.
pub(crate) fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_name_and_description() {
        let fm = parse_frontmatter("---\nname: pdf-review\ndescription: Review PDFs\n---\n\n# Body\n");
        assert_eq!(fm.name.as_deref(), Some("pdf-review"));
        assert_eq!(fm.description.as_deref(), Some("Review PDFs"));
    }

    #[test]
    fn strips_matching_quotes() {
        let fm = parse_frontmatter("---\nname: \"quoted\"\ndescription: 'single quoted'\n---\n");
        assert_eq!(fm.name.as_deref(), Some("quoted"));
        assert_eq!(fm.description.as_deref(), Some("single quoted"));
    }

    #[test]
    fn joins_folded_block_scalar() {
        let fm = parse_frontmatter("---\nname: x\ndescription: >\n  first line\n  second line\n---\n");
        assert_eq!(fm.description.as_deref(), Some("first line second line"));
    }

    #[test]
    fn keeps_colons_inside_values() {
        let fm = parse_frontmatter("---\nname: x\ndescription: Use when: the user asks\n---\n");
        assert_eq!(fm.description.as_deref(), Some("Use when: the user asks"));
    }

    #[test]
    fn handles_crlf_and_bom() {
        let fm = parse_frontmatter("\u{feff}---\r\nname: win\r\ndescription: crlf file\r\n---\r\n");
        assert_eq!(fm.name.as_deref(), Some("win"));
        assert_eq!(fm.description.as_deref(), Some("crlf file"));
    }

    #[test]
    fn no_frontmatter_uses_first_non_heading_line() {
        let fm = parse_frontmatter("# Title\n\nDoes a useful thing.\nMore text.\n");
        assert_eq!(fm.name, None);
        assert_eq!(fm.description.as_deref(), Some("Does a useful thing."));
    }

    #[test]
    fn frontmatter_without_description_falls_back_to_body() {
        let fm = parse_frontmatter("---\nname: x\n---\n# Title\nBody line.\n");
        assert_eq!(fm.name.as_deref(), Some("x"));
        assert_eq!(fm.description.as_deref(), Some("Body line."));
    }

    #[test]
    fn empty_text_gives_nothing() {
        assert_eq!(parse_frontmatter(""), Frontmatter::default());
    }

    // ---- scan_dir ----

    use std::fs;
    use tempfile::tempdir;

    fn write_skill(dir: &Path, folder: &str, body: &str) -> PathBuf {
        let p = dir.join(folder);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("SKILL.md"), body).unwrap();
        p
    }

    fn skill_md(name: &str) -> String {
        format!("---\nname: {name}\ndescription: about {name}\n---\n")
    }

    #[test]
    fn finds_skill_folders_with_name_description_and_hash() {
        let tmp = tempdir().unwrap();
        write_skill(tmp.path(), "alpha", &skill_md("alpha"));
        let scan = scan_dir(tmp.path()).unwrap();
        assert_eq!(scan.entries.len(), 1);
        let e = &scan.entries[0];
        assert_eq!(e.name, "alpha");
        assert_eq!(e.description, "about alpha");
        assert_eq!(e.kind, LinkKind::Folder);
        assert_eq!(e.content_hash.len(), 64);
    }

    #[test]
    fn identical_skill_files_share_a_hash_and_different_ones_do_not() {
        let tmp = tempdir().unwrap();
        write_skill(tmp.path(), "a", &skill_md("same"));
        write_skill(tmp.path(), "b", &skill_md("same"));
        write_skill(tmp.path(), "c", &skill_md("other"));
        let scan = scan_dir(tmp.path()).unwrap();
        let hash = |n: &str| scan.entries.iter().find(|e| e.folder_name == n).unwrap().content_hash.clone();
        assert_eq!(hash("a"), hash("b"));
        assert_ne!(hash("a"), hash("c"));
    }

    #[test]
    fn falls_back_to_folder_name_when_frontmatter_has_no_name() {
        let tmp = tempdir().unwrap();
        write_skill(tmp.path(), "no-name", "# Title\nSome text.\n");
        let scan = scan_dir(tmp.path()).unwrap();
        assert_eq!(scan.entries[0].name, "no-name");
        assert_eq!(scan.entries[0].description, "Some text.");
    }

    #[test]
    fn ignores_dot_folders_plain_files_and_folders_without_skill_md() {
        let tmp = tempdir().unwrap();
        write_skill(tmp.path(), ".system", &skill_md("hidden"));
        fs::create_dir(tmp.path().join("empty-folder")).unwrap();
        fs::write(tmp.path().join("notes.txt"), "x").unwrap();
        write_skill(tmp.path(), "real", &skill_md("real"));
        let scan = scan_dir(tmp.path()).unwrap();
        let names: Vec<_> = scan.entries.iter().map(|e| e.folder_name.as_str()).collect();
        assert_eq!(names, vec!["real"]);
    }

    #[test]
    fn missing_directory_is_an_error_not_a_panic() {
        let tmp = tempdir().unwrap();
        let err = scan_dir(&tmp.path().join("nope")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn real_path_has_no_windows_verbatim_prefix() {
        let tmp = tempdir().unwrap();
        write_skill(tmp.path(), "alpha", &skill_md("alpha"));
        let scan = scan_dir(tmp.path()).unwrap();
        assert!(!scan.entries[0].real_path.to_string_lossy().starts_with(r"\\?\"));
    }

    #[cfg(windows)]
    fn make_junction(link: &Path, target: &Path) {
        let out = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink /J failed: {}", String::from_utf8_lossy(&out.stdout));
    }

    #[cfg(windows)]
    #[test]
    fn junction_is_reported_as_junction_and_resolves_to_its_target() {
        let tmp = tempdir().unwrap();
        let store = tmp.path().join("store");
        let target = write_skill(&store, "shared", &skill_md("shared"));
        let harness = tmp.path().join("harness");
        fs::create_dir(&harness).unwrap();
        make_junction(&harness.join("shared"), &target);

        let scan = scan_dir(&harness).unwrap();
        assert_eq!(scan.entries.len(), 1);
        let e = &scan.entries[0];
        assert_eq!(e.kind, LinkKind::Junction);
        assert_eq!(e.real_path, scan_dir(&store).unwrap().entries[0].real_path);
    }

    #[cfg(windows)]
    #[test]
    fn symlink_is_reported_as_symlink_when_the_machine_allows_it() {
        let tmp = tempdir().unwrap();
        let store = tmp.path().join("store");
        let target = write_skill(&store, "shared", &skill_md("shared"));
        let harness = tmp.path().join("harness");
        fs::create_dir(&harness).unwrap();
        if std::os::windows::fs::symlink_dir(&target, harness.join("shared")).is_err() {
            eprintln!("SKIPPED: cannot create symlinks here (Developer Mode off?)");
            return;
        }
        let scan = scan_dir(&harness).unwrap();
        assert_eq!(scan.entries[0].kind, LinkKind::Symlink);
    }

    #[cfg(windows)]
    #[test]
    fn broken_junction_is_a_problem_not_an_entry() {
        let tmp = tempdir().unwrap();
        let gone = tmp.path().join("gone");
        fs::create_dir(&gone).unwrap();
        let harness = tmp.path().join("harness");
        fs::create_dir(&harness).unwrap();
        make_junction(&harness.join("dangling"), &gone);
        fs::remove_dir(&gone).unwrap();

        let scan = scan_dir(&harness).unwrap();
        assert!(scan.entries.is_empty());
        assert_eq!(scan.problems.len(), 1);
        assert!(scan.problems[0].contains("dangling"));
    }
}