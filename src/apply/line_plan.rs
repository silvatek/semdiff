//! Line edits gathered for one file, and the lines rebuilt from them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::Strings;

/// One substitution of a byte range on an original source line.
///
/// `start` and `end` are byte offsets on that line. Later substitutions on
/// the same line use those same original offsets.
struct Substitution {
    line: usize,
    start: usize,
    end: usize,
    text: String,
}

/// Line edits of one file, held until those lines are rebuilt.
///
/// Each edit names a line of the file as it was.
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

    /// Replaces one byte range of one old line with `text`.
    ///
    /// `start` and `end` name that line, so they are equal. `place` reads the
    /// original line and returns the bytes to replace. A line outside the
    /// file, or a run of more than one line, is an error.
    pub(crate) fn substitute_line(
        &mut self,
        file: &Path,
        source_lines: &[String],
        start: usize,
        end: usize,
        text: String,
        place: impl FnOnce(&str) -> Result<(usize, usize), String>,
    ) -> Result<(), String> {
        if start == 0 || start != end || start > source_lines.len() {
            return Err(format!(
                "line {start} is outside {} which has {} lines",
                file.display(),
                source_lines.len()
            ));
        }
        let (from, to) = place(&source_lines[start - 1])?;
        self.substitute(file, start, from, to, text)
    }

    /// Replaces `line[start..end]` with `text` when the file is rebuilt.
    ///
    /// The offsets are bytes on the original line. Another substitution on
    /// that line is kept, and the two are applied together.
    pub(crate) fn substitute(
        &mut self,
        _file: &Path,
        line_no: usize,
        start: usize,
        end: usize,
        text: String,
    ) -> Result<(), String> {
        self.substitutions.push(Substitution {
            line: line_no,
            start,
            end,
            text,
        });
        Ok(())
    }

    /// Replaces old line `line_no` with `text` when the file is rebuilt.
    pub(crate) fn replace(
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

    /// Drops original lines `original` through `original_end` when the file is rebuilt.
    pub(crate) fn remove_range(
        &mut self,
        file: &Path,
        original: usize,
        original_end: usize,
    ) -> Result<(), String> {
        for line in original..=original_end {
            if !self.removed.insert(line) {
                return Err(format!(
                    "line {line} is removed more than once in {}",
                    file.display()
                ));
            }
        }
        Ok(())
    }

    /// Inserts the lines of `text` before old line `old`.
    ///
    /// `new` is where the first inserted line sits in the rebuilt file.
    pub(crate) fn insert(
        &mut self,
        _file: &Path,
        original: usize,
        updated: usize,
        text: &str,
    ) -> Result<(), String> {
        for (offset, line) in text.split('\n').enumerate() {
            self.added
                .push((original, updated + offset, line.to_string()));
        }
        Ok(())
    }

    /// Builds the new lines of one file from the edits gathered here.
    pub(crate) fn rebuild(self, file: &Path, lines: &[String]) -> Result<Strings, String> {
        let Self {
            modified,
            removed,
            mut added,
            substitutions,
        } = self;
        added.sort_by_key(|(original, updated, _)| (*original, *updated));
        let count = lines.len();
        for original in modified
            .keys()
            .chain(removed.iter())
            .chain(substitutions.iter().map(|edit| &edit.line))
        {
            if *original == 0 || *original > count {
                return Err(format!(
                    "line {original} is outside {} which has {count} lines",
                    file.display()
                ));
            }
        }
        let substituted = substituted_lines(file, lines, &substitutions, &modified, &removed)?;
        for (original, _, _) in &added {
            if *original == 0 || *original > count + 1 {
                return Err(format!(
                    "cannot insert before line {original} in {}: file has {count} lines",
                    file.display()
                ));
            }
        }
        for original in modified.keys() {
            if removed.contains(original) {
                return Err(format!(
                    "line {original} is both modified and removed in {}",
                    file.display()
                ));
            }
        }

        let mut rebuilt = Vec::new();
        for original in 1..=count {
            for (_, _, text) in added.iter().filter(|(before, _, _)| *before == original) {
                rebuilt.push(text.clone());
            }
            if removed.contains(&original) {
                continue;
            }
            if let Some(text) = substituted.get(&original) {
                rebuilt.push(text.clone());
            } else if let Some(text) = modified.get(&original) {
                rebuilt.push(text.clone());
            } else {
                rebuilt.push(lines[original - 1].clone());
            }
        }
        for (_, _, text) in added.iter().filter(|(before, _, _)| *before == count + 1) {
            rebuilt.push(text.clone());
        }
        Ok(rebuilt)
    }

    /// Whether rebuilding drops or rewrites old line `line`.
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
            .filter(|(original, _, _)| *original == before)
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
