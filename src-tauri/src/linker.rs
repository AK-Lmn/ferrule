//! Creates, removes and converts skill deployments (symlink, junction or plain copy),
//! and checks them by reading them back. Nothing here runs code from a skill.
//!
//! Safety rules the tests pin down:
//! - never overwrite something that already exists at the destination;
//! - never leave a half-made deployment behind;
//! - unlink only removes a link, or a copied folder that really is a skill;
//! - converting a copy to a link refuses when the copy holds different files.

use crate::harness::LinkMode;
use crate::scanner::{kind_of, strip_verbatim, LinkKind};
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Deepest folder nesting copied or hashed. Stops runaway link loops inside a skill.
const MAX_DEPTH: usize = 32;

fn exists_at(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

pub(crate) fn mode_of(kind: LinkKind) -> LinkMode {
    match kind {
        LinkKind::Folder => LinkMode::Copy,
        LinkKind::Symlink => LinkMode::Symlink,
        LinkKind::Junction => LinkMode::Junction,
    }
}

/// Deploys the skill folder `source` at `dest` in `mode`. Returns the mode actually used:
/// a symlink falls back to a junction when Windows refuses to create one without privileges.
pub fn link(source: &Path, dest: &Path, mode: LinkMode) -> Result<LinkMode, String> {
    if !source.join("SKILL.md").is_file() {
        return Err(format!("{} is not a skill folder (no SKILL.md)", source.display()));
    }
    if exists_at(dest) {
        return Err(format!("{} already exists; refusing to overwrite it", dest.display()));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }

    let used = match mode {
        LinkMode::Copy => copy_atomic(source, dest).map(|_| LinkMode::Copy),
        LinkMode::Junction => make_junction(source, dest).map(|_| LinkMode::Junction),
        LinkMode::Symlink => make_symlink(source, dest).map(|_| LinkMode::Symlink).or_else(|sym_err| {
            make_junction(source, dest)
                .map(|_| LinkMode::Junction)
                .map_err(|j_err| io::Error::other(format!("symlink failed ({sym_err}) and so did a junction ({j_err})")))
        }),
    }
    .map_err(|e| format!("cannot deploy to {}: {e}", dest.display()))?;

    if let Err(e) = verify(source, dest, used) {
        let _ = unlink(dest);
        return Err(format!("deployed {} but it failed verification, rolled back: {e}", dest.display()));
    }
    Ok(used)
}

/// Removes the deployment at `dest`. A link is removed without touching its target.
pub fn unlink(dest: &Path) -> Result<(), String> {
    let kind = kind_of(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    match kind {
        LinkKind::Symlink | LinkKind::Junction => fs::remove_dir(dest)
            .or_else(|_| fs::remove_file(dest))
            .map_err(|e| format!("cannot remove link {}: {e}", dest.display())),
        LinkKind::Folder => {
            if !dest.is_dir() || !dest.join("SKILL.md").is_file() {
                return Err(format!("refusing to delete {}: not a skill folder", dest.display()));
            }
            fs::remove_dir_all(dest).map_err(|e| format!("cannot remove {}: {e}", dest.display()))
        }
    }
}

/// Reads the deployment back: `SKILL.md` must be readable through `dest`, links must resolve
/// to `source`, copies must match `source` file for file.
pub fn verify(source: &Path, dest: &Path, mode: LinkMode) -> Result<(), String> {
    let kind = kind_of(dest).map_err(|e| format!("{} is missing: {e}", dest.display()))?;
    match mode {
        LinkMode::Copy => {
            if kind != LinkKind::Folder {
                return Err(format!("{} should be a copy but is a link", dest.display()));
            }
            match (tree_hash(source), tree_hash(dest)) {
                (Ok(a), Ok(b)) if a == b => Ok(()),
                (Ok(_), Ok(_)) => Err(format!("{} and its source differ", dest.display())),
                (Err(e), _) | (_, Err(e)) => Err(format!("cannot compare copy with source: {e}")),
            }
        }
        LinkMode::Symlink | LinkMode::Junction => {
            if kind == LinkKind::Folder {
                return Err(format!("{} should be a link but is a plain folder", dest.display()));
            }
            fs::read(dest.join("SKILL.md"))
                .map_err(|e| format!("cannot read SKILL.md through {}: {e}", dest.display()))?;
            match (fs::canonicalize(dest), fs::canonicalize(source)) {
                (Ok(g), Ok(w)) if g == w => Ok(()),
                (Ok(g), Ok(w)) => Err(format!(
                    "{} points to {} instead of {}",
                    dest.display(),
                    strip_verbatim(g).display(),
                    strip_verbatim(w).display()
                )),
                (Err(e), _) | (_, Err(e)) => Err(format!("cannot resolve {}: {e}", dest.display())),
            }
        }
    }
}

/// Replaces the deployment at `dest` with one of mode `to`. On failure the old one is restored.
pub fn convert(source: &Path, dest: &Path, to: LinkMode) -> Result<LinkMode, String> {
    let from = mode_of(kind_of(dest).map_err(|e| format!("{}: {e}", dest.display()))?);
    // Never replace something that has local edits or points at the wrong place.
    verify(source, dest, from).map_err(|e| format!("not converting: {e}"))?;
    if from == to {
        return Ok(to);
    }
    unlink(dest)?;
    link(source, dest, to).map_err(|e| {
        let restored = link(source, dest, from);
        format!("{e} (previous deployment restored: {})", restored.is_ok())
    })
}

/// Replaces the copy at `dest` with a fresh copy of `source`. The new copy is built next to the
/// old one first, so a failure leaves the old copy in place.
pub fn refresh_copy(source: &Path, dest: &Path) -> Result<(), String> {
    if !source.join("SKILL.md").is_file() {
        return Err(format!("{} is not a skill folder (no SKILL.md)", source.display()));
    }
    match kind_of(dest) {
        Ok(LinkKind::Folder) if dest.join("SKILL.md").is_file() => {}
        Ok(LinkKind::Folder) => return Err(format!("{} is not a skill folder", dest.display())),
        Ok(_) => return Err(format!("{} is a link, not a copy", dest.display())),
        Err(e) => return Err(format!("{} is missing: {e}", dest.display())),
    }
    let sibling = |suffix: &str| {
        let mut name = dest.file_name().expect("dest has a name").to_os_string();
        name.push(suffix);
        dest.with_file_name(name)
    };
    let (fresh, old) = (sibling(".ferrule-tmp"), sibling(".ferrule-old"));
    for stale in [&fresh, &old] {
        if exists_at(stale) {
            fs::remove_dir_all(stale).map_err(|e| format!("cannot clear {}: {e}", stale.display()))?;
        }
    }
    if let Err(e) = copy_tree(source, &fresh, 0) {
        let _ = fs::remove_dir_all(&fresh);
        return Err(format!("cannot copy {}: {e}", source.display()));
    }
    // Swap: old copy aside, new copy in, then drop the old one. Undo the first step if the second fails.
    fs::rename(dest, &old).map_err(|e| format!("cannot move {} aside: {e}", dest.display()))?;
    if let Err(e) = fs::rename(&fresh, dest) {
        let _ = fs::rename(&old, dest);
        let _ = fs::remove_dir_all(&fresh);
        return Err(format!("cannot put the new copy at {}: {e}", dest.display()));
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Hash over every file's relative path and bytes, independent of directory order.
pub fn tree_hash(dir: &Path) -> io::Result<String> {
    let mut files = Vec::new();
    collect_files(dir, dir, 0, &mut files)?;
    files.sort();
    let mut h = Sha256::new();
    for rel in files {
        let bytes = fs::read(dir.join(&rel))?;
        h.update((rel.len() as u64).to_le_bytes());
        h.update(rel.as_bytes());
        h.update(Sha256::digest(&bytes));
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn collect_files(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Err(io::Error::other(format!("{} is nested too deeply", root.display())));
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if fs::metadata(&path)?.is_dir() {
            collect_files(root, &path, depth + 1, out)?;
        } else {
            let rel = path.strip_prefix(root).expect("entry is under root");
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Copies into a sibling temp folder, then renames, so a failure never leaves a partial copy.
fn copy_atomic(source: &Path, dest: &Path) -> io::Result<()> {
    let mut tmp_name = dest.file_name().expect("dest has a name").to_os_string();
    tmp_name.push(".ferrule-tmp");
    let tmp = dest.with_file_name(tmp_name);
    if exists_at(&tmp) {
        fs::remove_dir_all(&tmp)?;
    }
    let result = copy_tree(source, &tmp, 0).and_then(|_| fs::rename(&tmp, dest));
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result
}

pub(crate) fn copy_tree(from: &Path, to: &Path, depth: usize) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Err(io::Error::other(format!("{} is nested too deeply", from.display())));
    }
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        let target: PathBuf = to.join(path.file_name().expect("entry has a name"));
        if fs::metadata(&path)?.is_dir() {
            copy_tree(&path, &target, depth + 1)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

fn real_source(source: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(source).map(strip_verbatim)
}

#[cfg(windows)]
fn make_symlink(source: &Path, dest: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_dir(real_source(source)?, dest)
}

#[cfg(unix)]
fn make_symlink(source: &Path, dest: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(real_source(source)?, dest)
}

#[cfg(windows)]
fn make_junction(source: &Path, dest: &Path) -> io::Result<()> {
    let target = real_source(source)?;
    fs::create_dir(dest)?;
    let result = windows_junction::set_mount_point(dest, &target);
    if result.is_err() {
        let _ = fs::remove_dir(dest);
    }
    result
}

#[cfg(not(windows))]
fn make_junction(_source: &Path, _dest: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "junctions exist only on Windows"))
}

/// Turns an empty folder into a junction with the Win32 reparse-point API, so no shell
/// is involved and odd characters in paths cannot be misread.
#[cfg(windows)]
mod windows_junction {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    const GENERIC_WRITE: u32 = 0x4000_0000;
    const SHARE_ALL: u32 = 0x7; // read | write | delete
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
    const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
    const INVALID_HANDLE_VALUE: isize = -1;
    const MAX_REPARSE_BYTES: usize = 16 * 1024;

    unsafe extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *mut c_void,
            disposition: u32,
            flags: u32,
            template: isize,
        ) -> isize;
        fn DeviceIoControl(
            handle: isize,
            code: u32,
            input: *const c_void,
            input_len: u32,
            output: *mut c_void,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    fn push_u16(buf: &mut Vec<u8>, v: u16) {
        buf.extend_from_slice(&v.to_le_bytes());
    }

    fn push_wide(buf: &mut Vec<u8>, w: &[u16]) {
        for c in w {
            push_u16(buf, *c);
        }
        push_u16(buf, 0);
    }

    /// `dir` must be an existing empty folder; `target` an absolute path without a `\\?\` prefix.
    pub fn set_mount_point(dir: &Path, target: &Path) -> io::Result<()> {
        let print: Vec<u16> = target.as_os_str().encode_wide().collect();
        let substitute: Vec<u16> = r"\??\".encode_utf16().chain(print.iter().copied()).collect();
        let (sub_bytes, print_bytes) = (substitute.len() * 2, print.len() * 2);
        let data_len = 8 + sub_bytes + 2 + print_bytes + 2;
        if 8 + data_len > MAX_REPARSE_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "path is too long for a junction"));
        }

        let mut buf = Vec::with_capacity(8 + data_len);
        buf.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
        push_u16(&mut buf, data_len as u16);
        push_u16(&mut buf, 0); // reserved
        push_u16(&mut buf, 0); // substitute name offset
        push_u16(&mut buf, sub_bytes as u16);
        push_u16(&mut buf, (sub_bytes + 2) as u16); // print name offset
        push_u16(&mut buf, print_bytes as u16);
        push_wide(&mut buf, &substitute);
        push_wide(&mut buf, &print);

        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: `wide` is NUL-terminated; `buf` is a well-formed REPARSE_DATA_BUFFER of the
        // length we pass; the handle is closed on every path.
        unsafe {
            let handle = CreateFileW(
                wide.as_ptr(),
                GENERIC_WRITE,
                SHARE_ALL,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                0,
            );
            if handle == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let mut returned = 0u32;
            let ok = DeviceIoControl(
                handle,
                FSCTL_SET_REPARSE_POINT,
                buf.as_ptr().cast(),
                buf.len() as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            );
            let result = if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) };
            CloseHandle(handle);
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::{kind_of, LinkKind};
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    /// A skill with an aux file and a nested folder, like a real one with `tools/`.
    fn make_skill(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        fs::create_dir_all(p.join("tools/inner")).unwrap();
        fs::write(p.join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\nbody\n")).unwrap();
        fs::write(p.join("tools/run.py"), "print('hi')\n").unwrap();
        fs::write(p.join("tools/inner/data.txt"), "data\n").unwrap();
        p
    }

    fn same_files(a: &Path, b: &Path) -> bool {
        tree_hash(a).unwrap() == tree_hash(b).unwrap()
    }

    // ---- link ----

    #[test]
    fn junction_resolves_to_source_and_reads_through() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("harness").join("alpha");
        assert_eq!(link(&src, &dest, LinkMode::Junction), Ok(LinkMode::Junction));
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Junction);
        assert!(dest.join("SKILL.md").is_file());
        assert!(dest.join("tools/inner/data.txt").is_file());
        assert_eq!(fs::canonicalize(&dest).unwrap(), fs::canonicalize(&src).unwrap());
    }

    #[test]
    fn symlink_is_made_or_falls_back_to_a_junction_and_reports_which() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        let used = link(&src, &dest, LinkMode::Symlink).expect("link");
        let expected = if used == LinkMode::Symlink { LinkKind::Symlink } else { LinkKind::Junction };
        assert_eq!(used == LinkMode::Junction || used == LinkMode::Symlink, true);
        assert_eq!(kind_of(&dest).unwrap(), expected);
        assert!(dest.join("SKILL.md").is_file());
    }

    #[test]
    fn copy_makes_a_real_folder_with_every_file() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        assert_eq!(link(&src, &dest, LinkMode::Copy), Ok(LinkMode::Copy));
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Folder);
        assert!(same_files(&src, &dest));
        assert!(dest.join("tools/inner/data.txt").is_file());
    }

    #[test]
    fn copy_leaves_no_temp_folder_behind() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let h = t.path().join("h");
        link(&src, &h.join("alpha"), LinkMode::Copy).unwrap();
        let names: Vec<_> = fs::read_dir(&h).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "found {names:?}");
    }

    #[test]
    fn source_without_skill_md_is_refused_and_nothing_is_created() {
        let t = TempDir::new().unwrap();
        let src = t.path().join("empty");
        fs::create_dir_all(&src).unwrap();
        let dest = t.path().join("h").join("empty");
        for mode in [LinkMode::Junction, LinkMode::Copy, LinkMode::Symlink] {
            assert!(link(&src, &dest, mode).is_err());
            assert!(!dest.exists(), "{mode:?} left something behind");
        }
    }

    #[test]
    fn existing_destination_is_never_overwritten() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("mine.txt"), "keep me").unwrap();
        for mode in [LinkMode::Junction, LinkMode::Copy, LinkMode::Symlink] {
            assert!(link(&src, &dest, mode).is_err());
        }
        assert_eq!(fs::read_to_string(dest.join("mine.txt")).unwrap(), "keep me");
    }

    #[test]
    fn missing_parent_folders_are_created() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("a").join("b").join("c").join("alpha");
        assert!(link(&src, &dest, LinkMode::Junction).is_ok());
        assert!(dest.join("SKILL.md").is_file());
    }

    #[test]
    fn paths_with_spaces_and_shell_characters_work() {
        let t = TempDir::new().unwrap();
        let src = make_skill(&t.path().join("my skills & stuff %PATH%"), "al pha");
        let dest = t.path().join("harness dir").join("al pha");
        assert_eq!(link(&src, &dest, LinkMode::Junction), Ok(LinkMode::Junction));
        assert!(dest.join("SKILL.md").is_file());
        assert_eq!(fs::canonicalize(&dest).unwrap(), fs::canonicalize(&src).unwrap());
    }

    // ---- unlink ----

    #[test]
    fn unlinking_a_junction_keeps_the_source() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Junction).unwrap();
        unlink(&dest).unwrap();
        assert!(!dest.exists());
        assert!(src.join("SKILL.md").is_file());
        assert!(src.join("tools/inner/data.txt").is_file());
    }

    #[test]
    fn unlinking_a_symlink_keeps_the_source() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Symlink).unwrap();
        unlink(&dest).unwrap();
        assert!(!dest.exists());
        assert!(src.join("SKILL.md").is_file());
    }

    #[test]
    fn unlinking_a_copy_removes_the_folder_only() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Copy).unwrap();
        unlink(&dest).unwrap();
        assert!(!dest.exists());
        assert!(src.join("SKILL.md").is_file());
        assert!(dest.parent().unwrap().is_dir(), "harness folder itself must stay");
    }

    #[test]
    fn unlink_refuses_a_folder_that_is_not_a_skill() {
        let t = TempDir::new().unwrap();
        let dest = t.path().join("h").join("precious");
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("notes.txt"), "mine").unwrap();
        assert!(unlink(&dest).is_err());
        assert_eq!(fs::read_to_string(dest.join("notes.txt")).unwrap(), "mine");
    }

    #[test]
    fn unlink_of_a_missing_path_is_an_error() {
        let t = TempDir::new().unwrap();
        assert!(unlink(&t.path().join("nope")).is_err());
    }

    #[test]
    fn unlinking_a_broken_junction_still_works() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Junction).unwrap();
        fs::remove_dir_all(&src).unwrap();
        unlink(&dest).unwrap();
        assert!(fs::symlink_metadata(&dest).is_err(), "link entry should be gone");
    }

    // ---- verify ----

    #[test]
    fn verify_passes_for_fresh_deployments_of_every_mode() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        for (i, mode) in [LinkMode::Junction, LinkMode::Symlink, LinkMode::Copy].into_iter().enumerate() {
            let dest = t.path().join("h").join(format!("alpha{i}"));
            let used = link(&src, &dest, mode).unwrap();
            assert_eq!(verify(&src, &dest, used), Ok(()), "{mode:?}");
        }
    }

    #[test]
    fn verify_fails_when_the_link_target_is_gone() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Junction).unwrap();
        let moved = t.path().join("moved");
        fs::rename(&src, &moved).unwrap();
        assert!(verify(&src, &dest, LinkMode::Junction).is_err());
    }

    #[test]
    fn verify_fails_when_a_link_points_somewhere_else() {
        let t = TempDir::new().unwrap();
        let a = make_skill(t.path(), "alpha");
        let b = make_skill(t.path(), "beta");
        let dest = t.path().join("h").join("x");
        link(&b, &dest, LinkMode::Junction).unwrap();
        let err = verify(&a, &dest, LinkMode::Junction).unwrap_err();
        assert!(err.contains("points"), "got: {err}");
    }

    #[test]
    fn verify_flags_a_copy_that_drifted_from_the_source() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Copy).unwrap();
        fs::write(src.join("tools/run.py"), "print('v2')\n").unwrap();
        let err = verify(&src, &dest, LinkMode::Copy).unwrap_err();
        assert!(err.contains("differ"), "got: {err}");
    }

    #[test]
    fn verify_flags_a_missing_deployment() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        assert!(verify(&src, &t.path().join("nope"), LinkMode::Copy).is_err());
    }

    // ---- convert ----

    #[test]
    fn junction_to_copy_keeps_files_and_source() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Junction).unwrap();
        assert_eq!(convert(&src, &dest, LinkMode::Copy), Ok(LinkMode::Copy));
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Folder);
        assert!(same_files(&src, &dest));
        assert!(src.join("SKILL.md").is_file());
    }

    #[test]
    fn identical_copy_to_junction_works() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Copy).unwrap();
        assert_eq!(convert(&src, &dest, LinkMode::Junction), Ok(LinkMode::Junction));
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Junction);
    }

    #[test]
    fn copy_with_different_files_is_not_replaced_by_a_link() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Copy).unwrap();
        fs::write(dest.join("tools/run.py"), "print('my local edit')\n").unwrap();
        let err = convert(&src, &dest, LinkMode::Junction).unwrap_err();
        assert!(err.contains("differ"), "got: {err}");
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Folder);
        assert_eq!(fs::read_to_string(dest.join("tools/run.py")).unwrap(), "print('my local edit')\n");
    }

    #[test]
    fn converting_to_the_current_mode_changes_nothing() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Junction).unwrap();
        assert_eq!(convert(&src, &dest, LinkMode::Junction), Ok(LinkMode::Junction));
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Junction);
    }

    #[test]
    fn converting_a_missing_deployment_is_an_error() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        assert!(convert(&src, &t.path().join("nope"), LinkMode::Copy).is_err());
    }

    // ---- tree_hash ----

    #[test]
    fn tree_hash_is_stable_and_sees_every_change() {
        let t = TempDir::new().unwrap();
        let a = make_skill(t.path(), "a");
        let b = make_skill(t.path(), "b");
        // SKILL.md differs only by the name line, so make b identical to a first.
        fs::copy(a.join("SKILL.md"), b.join("SKILL.md")).unwrap();
        assert_eq!(tree_hash(&a).unwrap(), tree_hash(&b).unwrap());

        fs::write(b.join("tools/inner/data.txt"), "changed\n").unwrap();
        assert_ne!(tree_hash(&a).unwrap(), tree_hash(&b).unwrap());
        fs::write(b.join("tools/inner/data.txt"), "data\n").unwrap();
        assert_eq!(tree_hash(&a).unwrap(), tree_hash(&b).unwrap());

        fs::write(b.join("extra.txt"), "new file").unwrap();
        assert_ne!(tree_hash(&a).unwrap(), tree_hash(&b).unwrap());
    }

    #[test]
    fn tree_hash_tells_a_renamed_file_apart() {
        let t = TempDir::new().unwrap();
        let a = make_skill(t.path(), "a");
        let before = tree_hash(&a).unwrap();
        fs::rename(a.join("tools/run.py"), a.join("tools/go.py")).unwrap();
        assert_ne!(before, tree_hash(&a).unwrap());
    }

    // ---- refresh_copy ----

    #[test]
    fn refresh_brings_a_stale_copy_up_to_date_including_deletions() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let dest = t.path().join("h").join("alpha");
        link(&src, &dest, LinkMode::Copy).unwrap();
        fs::write(src.join("tools/run.py"), "print('v2')\n").unwrap();
        fs::write(src.join("new.md"), "new").unwrap();
        fs::remove_file(src.join("tools/inner/data.txt")).unwrap();
        refresh_copy(&src, &dest).unwrap();
        assert!(same_files(&src, &dest));
        assert!(dest.join("new.md").is_file());
        assert!(!dest.join("tools/inner/data.txt").exists());
        assert_eq!(verify(&src, &dest, LinkMode::Copy), Ok(()));
    }

    #[test]
    fn refresh_leaves_no_temp_folder_behind() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let h = t.path().join("h");
        link(&src, &h.join("alpha"), LinkMode::Copy).unwrap();
        refresh_copy(&src, &h.join("alpha")).unwrap();
        let names: Vec<_> = fs::read_dir(&h).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "found {names:?}");
    }

    #[test]
    fn refresh_refuses_a_link_a_missing_dest_and_a_non_skill_source() {
        let t = TempDir::new().unwrap();
        let src = make_skill(t.path(), "alpha");
        let linked = t.path().join("h").join("linked");
        link(&src, &linked, LinkMode::Junction).unwrap();
        assert!(refresh_copy(&src, &linked).is_err());
        assert_eq!(kind_of(&linked).unwrap(), LinkKind::Junction);

        assert!(refresh_copy(&src, &t.path().join("h").join("nope")).is_err());

        let copy = t.path().join("h").join("alpha");
        link(&src, &copy, LinkMode::Copy).unwrap();
        let bad = t.path().join("bad");
        fs::create_dir_all(&bad).unwrap();
        assert!(refresh_copy(&bad, &copy).is_err());
        assert!(copy.join("SKILL.md").is_file(), "old copy must survive a refused refresh");
    }

    #[test]
    fn tree_hash_of_a_missing_folder_is_an_error() {
        let t = TempDir::new().unwrap();
        assert!(tree_hash(&t.path().join("nope")).is_err());
    }
}
