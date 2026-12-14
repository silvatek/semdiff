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
/// `ignore_hash` still applies an added, changed, deleted, renamed, or moved
/// file when its recorded hash does not match. A file-changed or file-added
/// record is applied before a content edit, and its apply writes the bytes it
/// stores. A content edit skips a file whose bytes already match that new
/// hash. A path-scoped identifier rename is the name change, and it is left
/// alone on that file. Two different new hashes for one file abort, and the
/// file is left unchanged. `--ignore-hash` skips that check.
pub(crate) fn apply_changes(
    fs: &dyn FileSystem,
    changes: &ChangeList,
    source: &Path,
    ignore_hash: bool,
) -> Result<(), String> {
    if !ignore_hash {
        reject_conflicting_hashes(changes, source)?;
    }
    for change in changes {
        if is_content_edit(change) {
            continue;
        }
        apply_change(fs, source, change, ignore_hash)?;
    }
    let mut applied_content = BTreeSet::new();
    for change in changes {
        if !is_content_edit(change) {
            continue;
        }
        apply_content_change(fs, source, change, changes, &mut applied_content)?;
    }
    Ok(())
}

/// A line edit, a hash check, or a path-scoped identifier rename.
///
/// A path-scoped identifier rename is the name change.
fn is_content_edit(change: &dyn Change) -> bool {
    change.content().is_some() || change.directory_scope().is_some()
}

/// Stops before any write when one file records two different new hashes.
///
/// The file is left unchanged.
fn reject_conflicting_hashes(changes: &ChangeList, source: &Path) -> Result<(), String> {
    let mut hashes: BTreeMap<String, String> = BTreeMap::new();
    for change in changes {
        let Some(updated) = change.updated_hash() else {
            continue;
        };
        let Some(path) = hash_path(change) else {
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

/// The file whose new hash this change records.
fn hash_path(change: &dyn Change) -> Option<&str> {
    if let Some(added) = change.added_file() {
        return Some(added.path());
    }
    if let Some(content) = change.content() {
        let file = content.file();
        if !file.is_empty() {
            return Some(file);
        }
    }
    let path = change.scope().path();
    if path.is_empty() || path == "." {
        None
    } else {
        Some(path)
    }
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
        if change.updated_hash().is_some() && hash_path(change) == Some(path) {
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

/// Writes one change that is not a content edit.
///
/// The change's apply writes that change. `ignore_hash` still applies an
/// added, changed, deleted, renamed, or moved file when its recorded hash
/// does not match.
fn apply_change(
    fs: &dyn FileSystem,
    source: &Path,
    change: &dyn Change,
    ignore_hash: bool,
) -> Result<(), String> {
    if !ignore_hash {
        change.check_recorded_hash(fs, source)?;
    }
    change.apply(fs, source)
}

/// Checks one changed file, builds its new bytes, and writes them when the hashes match.
///
/// The old hash is checked against the file as it is. The new hash is checked
/// against the bytes about to be written, so a mismatch leaves the file unchanged.
fn apply_content(
    fs: &dyn FileSystem,
    root: &Path,
    relative: &str,
    batch: &[&dyn Change],
) -> Result<(), String> {
    let path = path_inside(root, relative)?;
    let bytes = fs.read(&path)?;
    let digest = file_digest(batch)?;
    if let Some((old_hash, _)) = &digest {
        check_hash(&path, &bytes, old_hash, "old")?;
    }
    let new_bytes = new_contents(&path, &bytes, batch)?;
    if let Some((_, new_hash)) = &digest {
        check_hash(&path, &new_bytes, new_hash, "new")?;
    }
    if new_bytes != bytes {
        fs.write(&path, &new_bytes)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(())
}

fn file_digest(batch: &[&dyn Change]) -> Result<Option<(String, String)>, String> {
    let mut found = None;
    for change in batch {
        let hashes = change
            .digest()
            .map(|digest| (digest.old_hash().to_string(), digest.new_hash().to_string()));
        if let Some(hashes) = hashes {
            if found.is_some() {
                return Err(format!("{} has more than one hash-check", change.scope()));
            }
            found = Some(hashes);
        }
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
