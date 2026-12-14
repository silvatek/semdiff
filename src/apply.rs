//! Replaying a parsed semdif onto one tree.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

use crate::change::{Change, ChangeList, LinePlan};
use crate::diff::{join_text, sha256_hex, split_text, Text};
use crate::filesystem::{path_inside, FileSystem};
use crate::semdif::{parse_changes, read_document};

/// Edits `source` so it gains the changes recorded in `semdif`.
///
/// The semdif file is the record of what changed, so the same edits can be replayed
/// on another copy of that directory. A semdif path of `-` is read from standard
/// input. `ignore_hash` still applies an added, changed, deleted, renamed, or
/// moved file when its recorded hash does not match. A problem is reported on
/// stderr.
pub(crate) fn apply(
    fs: &dyn FileSystem,
    semdif: &str,
    source: &str,
    ignore_hash: bool,
) -> ExitCode {
    let document = match read_document(fs, semdif) {
        Ok(document) => document,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(1);
        }
    };
    let changes = match parse_changes(&document) {
        Ok(changes) => changes,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(1);
        }
    };
    match apply_changes(fs, &changes, Path::new(source), ignore_hash) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}

/// Replays `changes` onto the tree at `source`.
///
/// Unless `ignore_hash` is set, every old hash is checked by reading the file
/// it names, and two different new hashes for one file abort before any write.
/// `ignore_hash` still applies an added, changed, deleted, renamed, or moved
/// file when its recorded hash does not match.
/// Every change's apply runs next, and then every change is offered as a
/// content edit. A change may write in its apply, edit content, or do both.
/// A content edit skips a file whose bytes already match that new hash. A
/// path-scoped identifier rename is the name change, and it is left alone on
/// that file.
pub(crate) fn apply_changes(
    fs: &dyn FileSystem,
    changes: &ChangeList,
    source: &Path,
    ignore_hash: bool,
) -> Result<(), String> {
    if !ignore_hash {
        check_hashes(fs, changes, source)?;
    }
    for change in changes {
        if !ignore_hash {
            change.check_recorded_hash(fs, source)?;
        }
        change.apply(fs, source)?;
    }
    let mut applied_content = BTreeSet::new();
    for change in changes {
        apply_content_change(fs, source, change, changes, &mut applied_content)?;
    }
    Ok(())
}

/// Checks old hashes by reading each file, then rejects two different new hashes.
///
/// The two walks stay separate. A mismatch or a conflict leaves the tree unchanged.
fn check_hashes(fs: &dyn FileSystem, changes: &ChangeList, source: &Path) -> Result<(), String> {
    check_old_hashes(fs, changes, source)?;
    reject_conflicting_new_hashes(changes, source)
}

/// Reads each file an old hash names and requires that hash.
///
/// The file can match only one hash, so a second, different hash fails this read.
fn check_old_hashes(
    fs: &dyn FileSystem,
    changes: &ChangeList,
    source: &Path,
) -> Result<(), String> {
    for change in changes {
        let Some((path, hash)) = change.original_bytes() else {
            continue;
        };
        verify_hash(fs, source, still_at_old_path(changes, path), hash, "old")?;
    }
    Ok(())
}

/// The path that still holds the bytes `path` names.
///
/// A rename or a move has the file at the old path. A hash recorded for the
/// new path names that file.
fn still_at_old_path<'a>(changes: &'a ChangeList, path: &'a str) -> &'a str {
    for change in changes {
        if change.relocates_to() != Some(path) {
            continue;
        }
        if let Some((from, _)) = change.original_bytes() {
            return from;
        }
    }
    path
}

/// Aborts when one path records two different new hashes.
///
/// The new bytes are not on disk yet, so this does not read the file.
fn reject_conflicting_new_hashes(changes: &ChangeList, source: &Path) -> Result<(), String> {
    let mut hashes: BTreeMap<String, String> = BTreeMap::new();
    for change in changes {
        let Some(updated) = change.updated_hash() else {
            continue;
        };
        let Some(path) = change.path() else {
            continue;
        };
        if let Some(existing) = hashes.get(path) {
            if existing.as_str() != updated {
                let full = path_inside(source, path)?;
                return Err(format!("{} has two different new hashes", full.display()));
            }
        } else {
            hashes.insert(path.to_string(), updated.to_string());
        }
    }
    Ok(())
}

/// Reads the file at `path` and requires its bytes to have `hash`.
fn verify_hash(
    fs: &dyn FileSystem,
    source: &Path,
    path: &str,
    hash: &str,
    side: &str,
) -> Result<(), String> {
    let full = path_inside(source, path)?;
    let bytes = fs.read(&full)?;
    check_hash(&full, &bytes, hash, side)
}

/// Applies one content edit, skipping a file that already has its new hash.
///
/// A path-scoped identifier rename that also covers such a file is left alone.
fn apply_content_change(
    fs: &dyn FileSystem,
    source: &Path,
    change: &dyn Change,
    changes: &ChangeList,
    applied_content: &mut BTreeSet<String>,
) -> Result<(), String> {
    if let Some(content) = change.content() {
        let path = content.file();
        if matches_updated_hash(fs, source, changes, path)? {
            return Ok(());
        }
        if !applied_content.insert(path.to_string()) {
            return Ok(());
        }
        return apply_file(fs, source, path, changes);
    }
    if change.directory_scope().is_none() {
        return Ok(());
    }
    for path in fs.collect_files(source)? {
        if !change.edits_file(&path) || matches_updated_hash(fs, source, changes, &path)? {
            continue;
        }
        if !applied_content.insert(path.clone()) {
            continue;
        }
        apply_file(fs, source, &path, changes)?;
    }
    Ok(())
}

/// Whether the bytes at `path` already have the new hash recorded for that file.
fn matches_updated_hash(
    fs: &dyn FileSystem,
    source: &Path,
    changes: &ChangeList,
    path: &str,
) -> Result<bool, String> {
    let Some(expected) = updated_hash_of(changes, path) else {
        return Ok(false);
    };
    let full = path_inside(source, path)?;
    let bytes = fs.read(&full)?;
    Ok(sha256_hex(&bytes) == expected)
}

/// The new hash recorded for `path`, when one change stores it.
fn updated_hash_of<'a>(changes: &'a ChangeList, path: &str) -> Option<&'a str> {
    for change in changes {
        if change.updated_hash().is_some() && change.path() == Some(path) {
            return change.updated_hash();
        }
    }
    None
}

/// Applies every edit of one file, including a path-scoped identifier rename that covers it.
fn apply_file(
    fs: &dyn FileSystem,
    source: &Path,
    path: &str,
    changes: &ChangeList,
) -> Result<(), String> {
    let mut batch = Vec::new();
    for change in changes {
        if change.edits_file(path) {
            batch.push(change);
        }
    }
    apply_content(fs, source, path, &batch)
}

/// Builds one file's new bytes and writes them when the new hash matches.
///
/// The new hash is checked against the bytes about to be written, so a
/// mismatch leaves the file unchanged.
fn apply_content(
    fs: &dyn FileSystem,
    root: &Path,
    relative: &str,
    batch: &[&dyn Change],
) -> Result<(), String> {
    let path = path_inside(root, relative)?;
    let bytes = fs.read(&path)?;
    let new_hash = file_digest(batch)?;
    let new_bytes = new_contents(&path, &bytes, batch)?;
    if let Some(hash) = &new_hash {
        check_hash(&path, &new_bytes, hash, "new")?;
    }
    if new_bytes != bytes {
        fs.write(&path, &new_bytes)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(())
}

fn file_digest(batch: &[&dyn Change]) -> Result<Option<String>, String> {
    let mut found = None;
    for change in batch {
        let Some(digest) = change.digest() else {
            continue;
        };
        if found.is_some() {
            return Err(format!("{} has more than one hash-check", change.scope()));
        }
        found = Some(digest.new_hash().to_string());
    }
    Ok(found)
}

fn check_hash(path: &Path, bytes: &[u8], expected: &str, side: &str) -> Result<(), String> {
    let actual = sha256_hex(bytes);
    if actual != expected {
        return Err(format!(
            "cannot apply {}: contents do not match the {side} hash",
            path.display()
        ));
    }
    Ok(())
}

fn new_contents(path: &Path, bytes: &[u8], batch: &[&dyn Change]) -> Result<Vec<u8>, String> {
    let mut lines = Vec::new();
    for change in batch {
        if change.line_edit().is_some() {
            lines.push(*change);
        }
    }
    if lines.is_empty() {
        return Ok(bytes.to_vec());
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_)
            if lines
                .iter()
                .all(|change| change.directory_scope().is_some()) =>
        {
            return Ok(bytes.to_vec());
        }
        Err(_) => {
            return Err(format!(
                "cannot edit lines in {}: file is not text",
                path.display()
            ));
        }
    };
    let source_lines = split_text(&text);
    // The only place a LinePlan is built. Each line edit adds the lines it
    // changes, then `rebuild` produces the new lines of this file.
    let mut plan = LinePlan::new();
    for change in &lines {
        let Some(line) = change.line_edit() else {
            continue;
        };
        line.rebuild(path, &source_lines.lines, &mut plan)?;
    }
    let rebuilt = plan.rebuild(path, &source_lines.lines)?;
    Ok(join_text(&Text {
        lines: rebuilt,
        trailing_newline: source_lines.trailing_newline,
    })
    .into_bytes())
}
