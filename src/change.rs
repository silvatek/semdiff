//! The shared shape of every change record, including how apply rebuilds a file
//! from one.
//!
//! Each kind of change is its own struct. [`Change`] is the enum of those
//! kinds, and [`ChangeList`] stores that enum. Callers use the methods on
//! [`Change`]. A method that is the same for every kind is written once
//! there. A kind that also edits lines, replaces a file, or removes a
//! directory implements that narrower trait, and [`Change`] reveals it.
//!
//! Directory changes, file changes, line changes, span changes, and the scope
//! they share live in their own modules. The list that holds the changes does
//! too. Every change names its scope with [`Scope`]. A span is a portion of
//! one line, so its scope names that line. A rename or an import move that
//! covers several files names the directory instead.

mod changelist;
mod directory;
mod file;
mod line;
mod scope;
mod span;
mod variants;

pub(crate) use changelist::ChangeList;
pub(crate) use directory::{DirectoryAdded, DirectoryDeleted};
pub(crate) use file::{FileAdded, FileChanged, FileDeleted, FileMoved, FileRenamed};
pub(crate) use line::{
    merge_adjacent, promote_named_blocks, whitespace_match_adjustment, LineAdded, LineModified,
    LineRemoved, NamedBlockAdded, NamedBlockRemoved,
};
pub(crate) use scope::{Scope, ScopeKind};
pub(crate) use span::{
    merge_identifier_files, merge_identifier_spans, merge_import_files, merge_import_spans,
    ConstantChanged, ExpressionChanged, IdentifierRenamed, ImportMoved, SourceText,
    WhitespaceAdded, WhitespaceRemoved,
};
pub(crate) use variants::Change;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::Strings;

/// The names and old lines of one identifier rename.
///
/// `file` is the file the rename already covers. `start` and `end` are the old
/// lines in that file. A rename of one line has the same start and end.
pub(crate) struct IdentifierRename<'a> {
    pub(crate) file: &'a str,
    pub(crate) oldname: &'a str,
    pub(crate) newname: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// The category and identifier recorded on a named block.
///
/// `category` is the shared kind, such as `function` or `method`. `name` is
/// the identifier that follows the dialect's keyword.
pub(crate) struct NamedBlock<'a> {
    pub(crate) category: &'a str,
    pub(crate) name: &'a str,
}

/// The names and old lines of one import move.
///
/// The fields match an identifier rename so the two kinds merge the same way.
/// `file` is the file the move already covers. `start` and `end` are the old
/// lines in that file. A move of one line has the same start and end.
pub(crate) struct ImportMove<'a> {
    pub(crate) file: &'a str,
    pub(crate) oldname: &'a str,
    pub(crate) newname: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A change applied with the other edits of one file.
///
/// Apply groups these by [`Content::file`], checks the old hash, builds the
/// new bytes, checks the new hash, and writes the file once. For a line
/// change, that file is the change's scope. For a span change, the scope names
/// the old lines and the file is their path. A rename whose scope is a
/// directory joins the batch of each file it covers.
pub(crate) trait Content {
    /// The file those edits share.
    fn file(&self) -> &str;
}

/// The old and new SHA-256 hex hashes of one changed file.
pub(crate) trait Digest {
    fn old_hash(&self) -> &str;
    fn new_hash(&self) -> &str;
}

/// Bytes that replace a whole file.
pub(crate) trait Replacement {
    fn bytes(&self) -> &[u8];
}

/// An edit of one or more lines.
///
/// `extend` stays separate unless this kind joins an adjacent run of the same
/// kind. A span change does not.
pub(crate) trait LineEdit {
    /// `old`, then `new`.
    fn position(&self) -> (usize, usize);

    /// Adds this edit to the file's [`LinePlan`].
    ///
    /// Apply calls this for every line edit of one file, then
    /// [`LinePlan::rebuild`] turns that plan into the file's new lines.
    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String>;

    /// Joins `next` onto this edit when the two are one adjacent run.
    fn extend(&mut self, _next: &Change) -> bool {
        false
    }

    /// The first old line and the first new line, when this edit can be joined
    /// to the one before it.
    fn start(&self) -> Option<LineStart> {
        None
    }

    /// The line text a following edit would append, when this edit can merge.
    fn text(&self) -> Option<&str> {
        None
    }

    /// Appends one following line onto this edit.
    ///
    /// The text of a joined run is stored as one string, with a newline between
    /// lines. A kind that does not join, such as a span change, leaves its
    /// text unchanged and returns false.
    fn append_text(&mut self, _text: &str) -> bool {
        false
    }

    /// Whether this edit is a full-line comment.
    ///
    /// The semdif writes `isComment: true` and leaves the attribute out when
    /// this is false. A span change is not a comment change. Adjacent line
    /// edits join only when this flag matches.
    fn is_comment(&self) -> bool {
        false
    }

    /// Whether this edit is insignificant whitespace.
    ///
    /// The semdif writes `isWhitespace: true` and leaves the attribute out when
    /// this is false. A span change leaves this false. A whitespace span is
    /// its own record. Apply replays the line text and does not read this
    /// flag. A line may also be a comment. Adjacent line edits join only when
    /// this flag matches.
    fn is_whitespace(&self) -> bool {
        false
    }
}

/// A directory removed from the tree.
pub(crate) trait RemovedDirectory {
    fn directory(&self) -> &str;
}

/// A file added to the tree.
pub(crate) trait AddedFile {
    fn path(&self) -> &str;
}

/// The first old line and the first new line of a line edit that can be joined
/// to the one before it.
///
/// The length on each side is known by the change being extended. A removal
/// has a new length of zero, so `new` is the line that follows it. An addition
/// has an old length of zero, so `old` is the line it is inserted before.
#[derive(Clone, Copy)]
pub(crate) struct LineStart {
    pub(super) old: usize,
    pub(super) new: usize,
}

/// One substitution of a byte range on a source line.
///
/// The range is measured on the original line. Several substitutions on one
/// line are applied from right to left, so an earlier occurrence stays put.
struct Substitution {
    line: usize,
    start: usize,
    end: usize,
    text: String,
}

/// Line edits gathered for one file during apply.
///
/// [`crate::apply`] is the only user. When a file's changes include line edits
/// and do not replace the whole file, apply creates one plan, asks each line
/// edit to add itself, and then rebuilds the file's lines from it. A rename,
/// an added or deleted file, a directory change, a hash with no line edits, or
/// a whole-file replacement never builds one. See [`LinePlan::rebuild`].
pub(crate) struct LinePlan {
    modified: BTreeMap<usize, String>,
    removed: BTreeSet<usize>,
    added: Vec<(usize, usize, String)>,
    substitutions: Vec<Substitution>,
}

impl LinePlan {
    pub(crate) fn new() -> Self {
        Self {
            modified: BTreeMap::new(),
            removed: BTreeSet::new(),
            added: Vec::new(),
            substitutions: Vec::new(),
        }
    }

    /// Replaces `line[start..end]` with `text` when the file is rebuilt.
    ///
    /// The offsets are bytes on the original line. Another substitution on
    /// that line is kept, and the two are applied together.
    pub(super) fn substitute(
        &mut self,
        file: &Path,
        line_no: usize,
        start: usize,
        end: usize,
        text: String,
    ) -> Result<(), String> {
        if start > end {
            return Err(format!(
                "line {line_no} has overlapping edits in {}",
                file.display()
            ));
        }
        self.substitutions.push(Substitution {
            line: line_no,
            start,
            end,
            text,
        });
        Ok(())
    }

    pub(super) fn replace(
        &mut self,
        file: &Path,
        line_no: usize,
        text: String,
    ) -> Result<(), String> {
        if self.modified.insert(line_no, text).is_some() {
            return Err(format!(
                "line {line_no} is modified more than once in {}",
                file.display()
            ));
        }
        Ok(())
    }

    pub(super) fn remove_range(
        &mut self,
        file: &Path,
        old: usize,
        old_end: usize,
    ) -> Result<(), String> {
        if old_end < old {
            return Err(format!(
                "line {old}-{old_end} is not a removal range in {}",
                file.display()
            ));
        }
        for line in old..=old_end {
            if !self.removed.insert(line) {
                return Err(format!(
                    "line {line} is removed more than once in {}",
                    file.display()
                ));
            }
        }
        Ok(())
    }

    pub(super) fn insert(
        &mut self,
        file: &Path,
        old: usize,
        new: usize,
        text: &str,
    ) -> Result<(), String> {
        for (offset, line) in text.split('\n').enumerate() {
            let line_no = new
                .checked_add(offset)
                .ok_or_else(|| format!("cannot insert before line {old} in {}", file.display()))?;
            self.added.push((old, line_no, line.to_string()));
        }
        Ok(())
    }

    /// Builds the new lines of one file from the edits gathered here.
    ///
    /// Apply calls this once, after the file's old hash has matched, for a
    /// text file whose changes are line edits. The lines are hashed and
    /// written only when that new hash matches the semdif file. A mismatch
    /// leaves the file on disk unchanged, and this plan is dropped with it.
    pub(crate) fn rebuild(self, file: &Path, lines: &[String]) -> Result<Strings, String> {
        let Self {
            modified,
            removed,
            mut added,
            substitutions,
        } = self;
        added.sort_by_key(|(old, new, _)| (*old, *new));
        let count = lines.len();
        for old in modified
            .keys()
            .chain(removed.iter())
            .chain(substitutions.iter().map(|edit| &edit.line))
        {
            if *old == 0 || *old > count {
                return Err(format!(
                    "line {old} is outside {} which has {count} lines",
                    file.display()
                ));
            }
        }
        let substituted = substituted_lines(file, lines, &substitutions, &modified, &removed)?;
        for (old, _, _) in &added {
            if *old == 0 || *old > count + 1 {
                return Err(format!(
                    "cannot insert before line {old} in {}: file has {count} lines",
                    file.display()
                ));
            }
        }
        for old in modified.keys() {
            if removed.contains(old) {
                return Err(format!(
                    "line {old} is both modified and removed in {}",
                    file.display()
                ));
            }
        }

        let mut rebuilt = Vec::new();
        for old in 1..=count {
            for (_, _, text) in added.iter().filter(|(before, _, _)| *before == old) {
                rebuilt.push(text.clone());
            }
            if removed.contains(&old) {
                continue;
            }
            if let Some(text) = substituted.get(&old) {
                rebuilt.push(text.clone());
            } else if let Some(text) = modified.get(&old) {
                rebuilt.push(text.clone());
            } else {
                rebuilt.push(lines[old - 1].clone());
            }
        }
        for (_, _, text) in added.iter().filter(|(before, _, _)| *before == count + 1) {
            rebuilt.push(text.clone());
        }
        Ok(rebuilt)
    }

    /// Whether rebuilding drops or rewrites old line `line`.
    ///
    /// A line that is removed, replaced, or substituted is not copied through.
    /// The HTML view uses that to tell an unchanged line from an edit.
    pub(crate) fn changes_line(&self, line: usize) -> bool {
        self.removes_line(line)
            || self.modified.contains_key(&line)
            || self.substitutions.iter().any(|edit| edit.line == line)
    }

    /// Whether rebuilding drops old line `line`.
    pub(crate) fn removes_line(&self, line: usize) -> bool {
        self.removed.contains(&line)
    }

    /// How many lines are inserted before old line `before`.
    ///
    /// `before` may be one past the last old line, which is where a trailing
    /// addition is inserted.
    pub(crate) fn inserted_before(&self, before: usize) -> usize {
        self.added
            .iter()
            .filter(|(old, _, _)| *old == before)
            .count()
    }
}

/// The lines that substitutions rewrite, with every edit of a line applied.
///
/// Edits are taken from the original line and applied from the right, so a
/// later occurrence does not shift an earlier one. A line that is also
/// replaced or removed is an error.
fn substituted_lines(
    file: &Path,
    lines: &[String],
    substitutions: &[Substitution],
    modified: &BTreeMap<usize, String>,
    removed: &BTreeSet<usize>,
) -> Result<BTreeMap<usize, String>, String> {
    let mut grouped: BTreeMap<usize, Vec<&Substitution>> = BTreeMap::new();
    for substitution in substitutions {
        grouped
            .entry(substitution.line)
            .or_default()
            .push(substitution);
    }
    let mut replaced = BTreeMap::new();
    for (line, mut edits) in grouped {
        if modified.contains_key(&line) || removed.contains(&line) {
            return Err(format!(
                "line {line} is modified more than once in {}",
                file.display()
            ));
        }
        edits.sort_by(|left, right| right.start.cmp(&left.start).then(right.end.cmp(&left.end)));
        let mut text = lines[line - 1].clone();
        let mut limit = text.len();
        for edit in edits {
            if edit.start > edit.end
                || edit.end > limit
                || !text.is_char_boundary(edit.start)
                || !text.is_char_boundary(edit.end)
            {
                return Err(format!(
                    "line {line} has overlapping edits in {}",
                    file.display()
                ));
            }
            text.replace_range(edit.start..edit.end, &edit.text);
            limit = edit.start;
        }
        replaced.insert(line, text);
    }
    Ok(replaced)
}

pub(super) fn applied_with_its_file(kind: &str) -> Result<(), String> {
    Err(format!("{kind} is applied with its file"))
}
