//! The record of a line-level change, including how such records combine and how
//! apply carries one out.
//!
//! A line change's scope is the file. A method's scope also names the enclosing
//! block, as `src/main.rs[Count]`. Apply still edits the file. A span change
//! names one old line instead, and lives in its own module. The same line
//! record can say that the edit is a full-line comment, and that it is
//! insignificant whitespace. Those are `isComment: true` and
//! `isWhitespace: true` in the semdif. False is the default and is left out.
//! A record may carry both. An addition the dialect reads as a new function,
//! method, or structure is `named-block-added`, and a removal of one is
//! `named-block-removed`. Each record carries that block's name. Annotation
//! lines directly above the block are part of its text.

use std::path::Path;

use crate::apply::LinePlan;
use crate::diff::span_changes::whitespace::only_ascii_blank;

use super::{Change, ChangeLevel, Content, LineEdit, LineStart, NamedBlock, Scope};

use crate::dialect::BlockCategory;
use crate::semdif::SemdifFields;

/// The line numbers and text shared by a line addition, removal, and modification.
///
/// The scope stays on each of those changes. These three differ in how long
/// the edit is on the old side and the new side, and in whether a following
/// edit of the same kind can be appended.
struct LineBody {
    old: usize,
    new: usize,
    text: String,
    /// Whether this edit is a full-line comment.
    ///
    /// Written as `isComment: true`. False is omitted from the semdif.
    is_comment: bool,
    /// Whether this edit is insignificant whitespace.
    ///
    /// Written as `isWhitespace: true`. False is omitted from the semdif.
    /// Apply replays the line text and does not read this flag.
    is_whitespace: bool,
}

fn line_count(text: &str) -> usize {
    text.split('\n').count()
}

/// Joins `next` onto `current` when it continues the same kind, scope, and flags.
///
/// `old_len` and `new_len` are how far `current` already reaches. The next
/// change continues it when each side's first line plus that length equals
/// the next change's first line. The joined text is stored on `current`.
/// A comment does not join a line that is not a comment, and a whitespace
/// edit does not join a line that is not whitespace, so those stay two records.
fn extend_following(
    current: &mut dyn Change,
    old_len: usize,
    new_len: usize,
    next: &dyn Change,
) -> bool {
    if next.kind() != current.kind() || next.scope() != current.scope() {
        return false;
    }
    let Some(line) = next.line_edit() else {
        return false;
    };
    let Some(following) = line.start() else {
        return false;
    };
    let (old, new, current_is_comment, current_is_whitespace) = match current.line_edit() {
        Some(current_line) => {
            let (old, new) = current_line.position();
            (
                old,
                new,
                current_line.is_comment(),
                current_line.is_whitespace(),
            )
        }
        None => return false,
    };
    if line.is_comment() != current_is_comment || line.is_whitespace() != current_is_whitespace {
        return false;
    }
    let Some(next_old) = old.checked_add(old_len) else {
        return false;
    };
    let Some(next_new) = new.checked_add(new_len) else {
        return false;
    };
    if next_old != following.old || next_new != following.new {
        return false;
    }
    let Some(text) = line.text() else {
        return false;
    };
    let Some(current_line) = current.line_edit_mut() else {
        return false;
    };
    current_line.append_text(text)
}

/// Stores another line on this edit, after the lines already there.
fn append_line(body: &mut LineBody, text: &str) {
    body.text.push('\n');
    body.text.push_str(text);
}

/// The line numbers, the text, and the comment and whitespace flags.
/// The message for a `lines` value that does not match the record.
fn invalid_lines(kind: &str, fields: &SemdifFields) -> String {
    match fields.get_string("lines", kind) {
        Ok(text) => format!("{kind} has invalid lines {text}"),
        Err(message) => message,
    }
}

/// Rejects an addition whose `lines` is not the count of lines in `text`.
fn require_added_lines(
    lines: isize,
    text: &str,
    fields: &SemdifFields,
    kind: &str,
) -> Result<(), String> {
    if lines <= 0 || text.split('\n').count() != lines as usize {
        return Err(invalid_lines(kind, fields));
    }
    Ok(())
}

/// Rejects a removal whose `lines` is not the negative count of lines in `text`.
///
/// `lines` of `-1` removes one line. `-2` removes two. The old line plus that
/// count has to stay a line number.
fn require_removed_lines(
    lines: isize,
    old: usize,
    text: &str,
    fields: &SemdifFields,
    kind: &str,
) -> Result<(), String> {
    if lines >= 0 {
        return Err(invalid_lines(kind, fields));
    }
    let count = lines
        .checked_neg()
        .ok_or_else(|| invalid_lines(kind, fields))? as usize;
    if text.split('\n').count() != count {
        return Err(invalid_lines(kind, fields));
    }
    old.checked_add(count - 1)
        .ok_or_else(|| invalid_lines(kind, fields))?;
    Ok(())
}

/// Rejects a modification whose `lines` is not zero.
///
/// The text holds the replacement lines. Several updated lines are still `+0`,
/// because a modification does not change how many lines the file has.
fn require_modified_lines(lines: isize, fields: &SemdifFields) -> Result<(), String> {
    if lines != 0 {
        return Err(invalid_lines("line-modified", fields));
    }
    Ok(())
}

fn line_start(body: &LineBody) -> LineStart {
    LineStart {
        old: body.old,
        new: body.new,
    }
}

/// Collapses adjacent line edits before they are written to the semdif file.
///
/// A run of line edits in one scope becomes one change when every line is a
/// comment, or none of them is. Removals follow one another on the old side
/// and share the new line that follows them, so `lines` is `-1` or `-2`.
/// Additions share an insertion point and follow one another on the new side,
/// so `lines` is `+1` or `+2`. Modifications follow one another on both sides.
/// They do not change the line count, so `lines` stays `+0`. The merged change
/// keeps the first line number. Its text keeps every line, joined by a newline.
/// A comment stays apart from a neighboring line that is not a comment. A
/// whitespace edit stays apart from a line that is not whitespace. A span
/// change stays its own change.
pub(crate) fn merge_adjacent(changes: &mut super::ChangeList) {
    let mut index = 0;
    while index < changes.len() {
        let absorbed = changes
            .with_next(index, |current, next| match current.line_edit_mut() {
                Some(line) => line.extend(next),
                None => false,
            })
            .unwrap_or(false);
        if absorbed {
            changes.remove(index + 1);
        } else {
            index += 1;
        }
    }
}

/// Moves a blank match so it does not sit between two runs of changed lines.
///
/// This runs after each line change is identified and before a named block is
/// read from those lines. A blank between two runs can instead match the same
/// blank before the first run or after the second. The pass uses the match
/// that leaves fewer contiguous runs. When both placements leave the same
/// number, the match is the blank before the first run. Only whitespace lines
/// move, and the number of matched lines stays the same. `new_sources` is the
/// new text of each file and `old_sources` is the old text.
pub(crate) fn whitespace_match_adjustment(
    new_sources: &[super::SourceText],
    old_sources: &[super::SourceText],
    changes: &mut super::ChangeList,
) {
    let limit = changes.len().saturating_add(1);
    for _ in 0..limit {
        let moved = new_sources
            .iter()
            .any(|source| adjust_blank(changes, &source.path, &source.lines, false))
            || old_sources
                .iter()
                .any(|source| adjust_blank(changes, &source.path, &source.lines, true));
        if !moved {
            break;
        }
    }
}

/// Whether one blank match moved to the blank before the first run or after the second.
///
/// `removal` selects old-file lines and removals. An addition uses new-file lines.
fn adjust_blank(
    changes: &mut super::ChangeList,
    path: &str,
    lines: &[String],
    removal: bool,
) -> bool {
    let changed = single_kind_lines(changes, path, removal);
    for gap in 1..=lines.len() {
        if changed.contains_key(&gap) || occupies_line(changes, path, gap, removal) {
            continue;
        }
        let Some(before_gap) = gap.checked_sub(1) else {
            continue;
        };
        if !changed.contains_key(&before_gap) || !changed.contains_key(&(gap + 1)) {
            continue;
        }
        let gap_text = &lines[gap - 1];
        if !only_ascii_blank(gap_text) {
            continue;
        }
        let start = run_edge(&changed, before_gap, false);
        let end = run_edge(&changed, gap + 1, true);
        let Some(anchor) =
            split_anchor(changes, &changed, start, before_gap, gap + 1, end, removal)
        else {
            continue;
        };
        let current = contiguous_runs(changed.keys().copied());
        let mut chosen: Option<(usize, usize)> = None;
        for candidate in [start, end] {
            let Some(&index) = changed.get(&candidate) else {
                continue;
            };
            let Some(line) = changes[index].line_edit() else {
                continue;
            };
            if !line.is_whitespace() || line.text() != Some(gap_text) {
                continue;
            }
            let runs = contiguous_runs(
                changed
                    .keys()
                    .copied()
                    .filter(|line_no| *line_no != candidate)
                    .chain(std::iter::once(gap)),
            );
            let better = runs < current
                && chosen.is_none_or(|(best_runs, best_line)| {
                    runs < best_runs || (runs == best_runs && candidate < best_line)
                });
            if better {
                chosen = Some((runs, candidate));
            }
        }
        let Some((_, target)) = chosen else {
            continue;
        };
        let shifted = if target > gap {
            (gap + 1)..target
        } else {
            (gap + 1)..(end + 1)
        };
        for line_no in shifted {
            let Some(&index) = changed.get(&line_no) else {
                continue;
            };
            place_line(changes, index, anchor, line_no, removal);
        }
        place_line(changes, changed[&target], anchor, gap, removal);
        changes.sort_scoped_line_edits(path);
        return true;
    }
    false
}

/// The first or last line of the run that contains `from`.
///
/// `forward` walks toward later lines. The other direction walks toward earlier lines.
fn run_edge(
    changed: &std::collections::BTreeMap<usize, usize>,
    from: usize,
    forward: bool,
) -> usize {
    let mut edge = from;
    if forward {
        while changed.contains_key(&(edge + 1)) {
            edge += 1;
        }
    } else {
        while edge > 1 && changed.contains_key(&(edge - 1)) {
            edge -= 1;
        }
    }
    edge
}

/// The anchor shared by the run before a blank, when the run after it sits one line later.
///
/// `None` means the two runs are not one blank apart in the other file.
fn split_anchor(
    changes: &super::ChangeList,
    changed: &std::collections::BTreeMap<usize, usize>,
    start: usize,
    before_gap: usize,
    after_gap: usize,
    end: usize,
    removal: bool,
) -> Option<usize> {
    let near = shared_anchor(changes, changed, start, before_gap, removal)?;
    let far = shared_anchor(changes, changed, after_gap, end, removal)?;
    if far == near + 1 {
        Some(near)
    } else {
        None
    }
}

/// The anchor of every line from `from` through `to`, when they share one.
fn shared_anchor(
    changes: &super::ChangeList,
    changed: &std::collections::BTreeMap<usize, usize>,
    from: usize,
    to: usize,
    removal: bool,
) -> Option<usize> {
    let mut anchor = None;
    for line_no in from..=to {
        let index = *changed.get(&line_no)?;
        let line = changes[index].line_edit()?;
        let (old, new) = line.position();
        let value = if removal { new } else { old };
        if anchor.is_some_and(|expected| expected != value) {
            return None;
        }
        anchor = Some(value);
    }
    anchor
}

/// How many contiguous runs these changed line numbers form.
fn contiguous_runs(lines: impl IntoIterator<Item = usize>) -> usize {
    let mut lines: Vec<usize> = lines.into_iter().collect();
    lines.sort_unstable();
    lines.dedup();
    let mut count = 0;
    let mut previous = None;
    for line in lines {
        if previous.is_none_or(|prev: usize| prev + 1 != line) {
            count += 1;
        }
        previous = Some(line);
    }
    count
}

/// Writes one added or removed line back at `anchor` and `line_no`.
fn place_line(
    changes: &mut super::ChangeList,
    index: usize,
    anchor: usize,
    line_no: usize,
    removal: bool,
) {
    if removal {
        place_removed(changes, index, line_no, anchor);
    } else {
        place_added(changes, index, anchor, line_no);
    }
}

/// Writes an added line back at `old` and `new`, keeping its text and flags.
fn place_added(changes: &mut super::ChangeList, index: usize, old: usize, new: usize) {
    let (path, text, is_comment, is_whitespace) = line_parts(&changes[index]);
    changes.replace(
        index,
        Box::new(LineAdded::new(
            path,
            old,
            new,
            text,
            is_comment,
            is_whitespace,
        )),
    );
}

/// Writes a removed line back at `old` and `new`, keeping its text and flags.
fn place_removed(changes: &mut super::ChangeList, index: usize, old: usize, new: usize) {
    let (path, text, is_comment, is_whitespace) = line_parts(&changes[index]);
    changes.replace(
        index,
        Box::new(LineRemoved::new(
            path,
            old,
            new,
            text,
            is_comment,
            is_whitespace,
        )),
    );
}

/// The scope, text, and flags of one line edit.
fn line_parts(change: &dyn Change) -> (Scope, String, bool, bool) {
    let line = change.line_edit();
    let text = line.and_then(|edit| edit.text()).unwrap_or("").to_string();
    let is_comment = line.is_some_and(|edit| edit.is_comment());
    let is_whitespace = line.is_some_and(|edit| edit.is_whitespace());
    (change.scope().clone(), text, is_comment, is_whitespace)
}

/// Single-line additions or removals in `path`, keyed by the line they occupy.
///
/// An addition is keyed by its new line. A removal is keyed by its old line.
/// A named block is left out: it is already one record.
fn single_kind_lines(
    changes: &super::ChangeList,
    path: &str,
    removal: bool,
) -> std::collections::BTreeMap<usize, usize> {
    let mut lines = std::collections::BTreeMap::new();
    for (index, change) in changes.into_iter().enumerate() {
        if !plain_line_change(change, removal) || change.scope() != path {
            continue;
        }
        let Some(line) = change.line_edit() else {
            continue;
        };
        let Some(text) = line.text() else {
            continue;
        };
        if line_count(text) != 1 {
            continue;
        }
        let (old, new) = line.position();
        lines.insert(if removal { old } else { new }, index);
    }
    lines
}

/// Whether a change other than the opposite line edit already uses `line_no`.
///
/// An addition does not occupy an old line: its old number is where the text
/// is inserted. A removal does not occupy a new line: its new number is the
/// line that follows it.
fn occupies_line(changes: &super::ChangeList, path: &str, line_no: usize, removal: bool) -> bool {
    changes.into_iter().any(|change| {
        if plain_line_change(change, !removal) || change.scope().path() != path {
            return false;
        }
        covers_line(change, line_no, removal)
    })
}

/// Whether this change's line span includes `line_no` on the side `removal` names.
fn covers_line(change: &dyn Change, line_no: usize, removal: bool) -> bool {
    let Some(line) = change.line_edit() else {
        return false;
    };
    let (old, new) = line.position();
    let at = if removal { old } else { new };
    let count = line.text().map(line_count).unwrap_or(1);
    let Some(end) = at.checked_add(count - 1) else {
        return false;
    };
    (at..=end).contains(&line_no)
}

/// Records a line addition or removal as a named block when that line starts one.
///
/// This runs before adjacent line edits are merged. The block is the text of
/// the new file, for an addition, or the old file, for a removal, from the
/// header through the end of that one block. Annotation lines directly above
/// the header join the text when each of them is the same kind of line
/// change. The change list is used for two decisions: whether this line
/// change is that header, and which existing line changes fall inside the
/// block and are replaced by it. A blank line or a comment in the file is
/// part of the block. A line before the header that is not an annotation is
/// left for the line merge. The next block is its own record. A header
/// without its body stays a line change. A block that still contains a
/// matched line has no line change for that line, so the records stay line
/// changes. Apply inserts or deletes the block's lines. `new_sources` is the
/// new text of each file and `old_sources` is the old text, so a callable
/// inside a type's block can be recorded as a method. Tightening that block
/// starts from a file scope, and another kind is an error.
pub(crate) fn promote_named_blocks(
    new_sources: &[super::SourceText],
    old_sources: &[super::SourceText],
    changes: &mut super::ChangeList,
) -> Result<(), String> {
    let mut index = 0;
    while index < changes.len() {
        if let Some(promoted) = named_block_replacing(new_sources, old_sources, changes, index)? {
            let earlier = promoted.drop.iter().filter(|at| **at < index).count();
            changes.merge(index, &promoted.drop, promoted.change);
            index = index - earlier + 1;
            continue;
        }
        index += 1;
    }
    Ok(())
}

/// A named block that takes the place of the line changes inside it.
struct BlockReplacement {
    change: Box<dyn Change>,
    /// Line changes, other than the header, whose lines are inside the block.
    drop: Vec<usize>,
}

/// The named block that replaces the line change at `index`, when that line starts one.
fn named_block_replacing(
    new_sources: &[super::SourceText],
    old_sources: &[super::SourceText],
    changes: &super::ChangeList,
    index: usize,
) -> Result<Option<BlockReplacement>, String> {
    let change = &changes[index];
    let Some(removal) = plain_line_removal(change) else {
        return Ok(None);
    };
    let Some(line) = change.line_edit() else {
        return Ok(None);
    };
    if line.is_comment() || line.is_whitespace() {
        return Ok(None);
    }
    let (header_old, header_new) = line.position();
    let at = if removal { header_old } else { header_new };
    let sources = if removal { old_sources } else { new_sources };
    let Some(lines) = file_lines(sources, change.scope().path()) else {
        return Ok(None);
    };
    let Some(mut block) = file_block(change.scope().path(), lines, at) else {
        return Ok(None);
    };
    include_leading_annotations(
        change.scope().path(),
        lines,
        &mut block,
        changes,
        removal,
        change.scope(),
    );
    let Some((old, new)) = line_position(changes, block.start, removal, change.scope()) else {
        return Ok(None);
    };
    let Some(drop) = incorporated_changes(changes, index, lines, &block, removal, change.scope())
    else {
        return Ok(None);
    };
    let scope = match block.named.enclosing.as_deref() {
        Some(name) => change
            .scope()
            .at_block(name)
            .map_err(|scope| scope.tighten_error("tighten to a named block"))?,
        None => change.scope().clone(),
    };
    let record: Box<dyn Change> = if removal {
        Box::new(NamedBlockRemoved::new(
            scope,
            old,
            new,
            block.text,
            block.named.category,
            block.named.name,
        ))
    } else {
        Box::new(NamedBlockAdded::new(
            scope,
            old,
            new,
            block.text,
            block.named.category,
            block.named.name,
        ))
    };
    Ok(Some(BlockReplacement {
        change: record,
        drop,
    }))
}

/// One complete named block in a file, starting at `start`.
struct FileBlock {
    text: String,
    /// The first line of the record, 1-based.
    ///
    /// This is the header, or the first annotation line directly above it.
    start: usize,
    /// The last line of the block, 1-based and inclusive.
    end: usize,
    named: crate::family::NamedBlock,
}

/// The block in `lines` whose header is `start`, when that line opens one complete block.
///
/// `start` is 1-based. A blank line does not end the block. The next line that
/// is not blank does. A line the dialect still places inside the block is
/// included, and so are the blank lines before it. A comment in that position
/// is part of the block. A line outside the block stops the read before any
/// blank line that only separates the two.
fn file_block(path: &str, lines: &[String], start: usize) -> Option<FileBlock> {
    let first = start.checked_sub(1)?;
    if first >= lines.len() {
        return None;
    }
    let mut last = start;
    let mut cursor = start + 1;
    while cursor <= lines.len() {
        if only_ascii_blank(&lines[cursor - 1]) {
            cursor += 1;
            continue;
        }
        let so_far = lines[first..last].join("\n");
        if !crate::family::block_resumes(path, &so_far, &lines[cursor - 1]) {
            break;
        }
        last = cursor;
        cursor += 1;
    }
    let text = lines[first..last].join("\n");
    let before = lines[..first].join("\n");
    let named = crate::family::named_block_in(path, &text, &before)?;
    Some(FileBlock {
        text,
        start,
        end: last,
        named,
    })
}

/// Pulls annotation lines directly above `block` into its text.
///
/// Each line has to be an annotation for this file's dialect, and it has to
/// be its own line addition or removal in `scope`. A blank line, a comment,
/// or an annotation that was already in the file stops the walk. The block's
/// name stays the one read from the header.
fn include_leading_annotations(
    path: &str,
    lines: &[String],
    block: &mut FileBlock,
    changes: &super::ChangeList,
    removal: bool,
    scope: &Scope,
) {
    while block.start > 1 {
        let previous = block.start - 1;
        if !crate::family::annotation_line(path, &lines[previous - 1]) {
            break;
        }
        if !annotation_change(changes, previous, removal, scope, lines) {
            break;
        }
        block.start = previous;
    }
    block.text = lines[block.start - 1..block.end].join("\n");
}

/// Whether line `line_no` is one whole line addition or removal in `scope`.
///
/// The change has to start on that line and hold no other line. Its text is
/// the file's text for the line.
fn annotation_change(
    changes: &super::ChangeList,
    line_no: usize,
    removal: bool,
    scope: &Scope,
    lines: &[String],
) -> bool {
    let Some(expected) = lines.get(line_no - 1).map(String::as_str) else {
        return false;
    };
    changes.into_iter().any(|change| {
        let Some((span_start, text)) = line_span(change, removal, scope) else {
            return false;
        };
        span_start == line_no && text == expected && !text.contains('\n')
    })
}

/// The old and new line numbers of the line change that starts at `line_no`.
fn line_position(
    changes: &super::ChangeList,
    line_no: usize,
    removal: bool,
    scope: &Scope,
) -> Option<(usize, usize)> {
    for change in changes {
        let Some((span_start, _)) = line_span(change, removal, scope) else {
            continue;
        };
        if span_start == line_no {
            return Some(change.line_edit()?.position());
        }
    }
    None
}

/// The lines of `path`, when that file was read for this comparison.
fn file_lines<'a>(sources: &'a [super::SourceText], path: &str) -> Option<&'a [String]> {
    sources
        .iter()
        .find(|source| source.path == path)
        .map(|source| source.lines.as_slice())
}

/// The other line changes whose lines lie inside `block`, when every block line is one of them.
///
/// A line change is included only when its whole span is inside the block and
/// its text is the file's text. The change at `index` is the header and is
/// replaced rather than listed here. A block line with no such change is a
/// matched line, and the block is left as line changes.
fn incorporated_changes(
    changes: &super::ChangeList,
    index: usize,
    lines: &[String],
    block: &FileBlock,
    removal: bool,
    scope: &Scope,
) -> Option<Vec<usize>> {
    let mut covered = vec![false; block.end - block.start + 1];
    let mut drop = Vec::new();
    for (cursor, change) in changes.into_iter().enumerate() {
        let Some((span_start, text)) = line_span(change, removal, scope) else {
            continue;
        };
        let count = line_count(text);
        let Some(span_end) = span_start.checked_add(count - 1) else {
            continue;
        };
        if span_start < block.start || span_end > block.end {
            continue;
        }
        for (offset, line) in text.split('\n').enumerate() {
            let line_no = span_start + offset;
            if lines.get(line_no - 1).map(String::as_str) != Some(line) {
                return None;
            }
            covered[line_no - block.start] = true;
        }
        if cursor != index {
            drop.push(cursor);
        }
    }
    if covered.iter().all(|line| *line) {
        Some(drop)
    } else {
        None
    }
}

/// Whether `change` is a line addition or a line removal, and which.
///
/// `Some(true)` removes lines. `Some(false)` adds lines. A named block is
/// neither: it has already been recorded as its own change.
fn plain_line_removal(change: &dyn Change) -> Option<bool> {
    if change.named_block().is_some() {
        return None;
    }
    if change.lines_removed() > 0 {
        Some(true)
    } else if change.lines_added() > 0 {
        Some(false)
    } else {
        None
    }
}

/// Whether `change` is the plain line addition or removal `removal` selects.
///
/// A named block is left out. An addition is selected when `removal` is false.
fn plain_line_change(change: &dyn Change, removal: bool) -> bool {
    let selected = if removal {
        change.lines_removed() > 0
    } else {
        change.lines_added() > 0
    };
    selected && change.named_block().is_none()
}

/// The first line and text of one addition or removal in `scope`.
///
/// An addition is measured in the new file. A removal is measured in the old file.
fn line_span<'a>(change: &'a dyn Change, removal: bool, scope: &Scope) -> Option<(usize, &'a str)> {
    if !plain_line_change(change, removal) || change.scope() != scope {
        return None;
    }
    let line = change.line_edit()?;
    let (old, new) = line.position();
    let at = if removal { old } else { new };
    Some((at, line.text()?))
}

pub(crate) struct LineAdded {
    scope: Scope,
    body: LineBody,
}

impl LineAdded {
    pub(crate) fn new(
        scope: Scope,
        old: usize,
        new: usize,
        text: String,
        is_comment: bool,
        is_whitespace: bool,
    ) -> Self {
        Self {
            scope,
            body: LineBody {
                old,
                new,
                text,
                is_comment,
                is_whitespace,
            },
        }
    }

    /// The added lines recorded in a semdif.
    ///
    /// `old`, `lines`, `new`, `text`, `isComment`, and `isWhitespace` are that
    /// record's details. `lines` counts the lines in `text`.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let old = fields.get_line("old", "line-added")?;
        let lines = fields.get_lines("lines", "line-added")?;
        let new = fields.get_line("new", "line-added")?;
        let text = fields.get_string("text", "line-added")?;
        let is_comment = fields.get_boolean("isComment", "line-added")?;
        let is_whitespace = fields.get_boolean("isWhitespace", "line-added")?;
        require_added_lines(lines, &text, &fields, "line-added")?;
        Ok(Box::new(Self::new(
            scope,
            old,
            new,
            text,
            is_comment,
            is_whitespace,
        )))
    }
}

impl Change for LineAdded {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("old", self.body.old);
        fields.set_lines("lines", line_count(&self.body.text) as isize);
        fields.set_line("new", self.body.new);
        fields.set_string("text", &self.body.text);
        if self.body.is_comment {
            fields.set_boolean("isComment", true);
        }
        if self.body.is_whitespace {
            fields.set_boolean("isWhitespace", true);
        }
        fields
    }

    fn kind(&self) -> &'static str {
        "line-added"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Line
    }

    fn direction(&self) -> i8 {
        1
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn lines_added(&self) -> usize {
        line_count(&self.body.text)
    }

    fn is_semantic(&self) -> bool {
        self.body.is_comment || self.body.is_whitespace
    }

    fn apply_content(&self, file: &Path, plan: &mut LinePlan) -> Result<(), String> {
        plan.insert(file, self.body.old, self.body.new, &self.body.text)
    }
}

impl Content for LineAdded {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for LineAdded {
    fn position(&self) -> (usize, usize) {
        (self.body.old, self.body.new)
    }

    fn start(&self) -> Option<LineStart> {
        Some(line_start(&self.body))
    }

    fn text(&self) -> Option<&str> {
        Some(&self.body.text)
    }

    fn append_text(&mut self, text: &str) -> bool {
        append_line(&mut self.body, text);
        true
    }

    fn is_comment(&self) -> bool {
        self.body.is_comment
    }

    fn is_whitespace(&self) -> bool {
        self.body.is_whitespace
    }

    fn extend(&mut self, next: &dyn Change) -> bool {
        let new_len = line_count(&self.body.text);
        extend_following(self, 0, new_len, next)
    }

    fn rebuild(
        &self,
        file: &Path,
        _source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        plan.insert(file, self.body.old, self.body.new, &self.body.text)
    }
}

/// A line addition that opens a named block.
///
/// `category` is the shared kind of block, and `name` is the identifier that
/// follows the dialect's keyword. A method's scope is the file and the
/// enclosing block, as `src/main.rs[Count]`. The record keeps the added
/// lines, and apply inserts them into the file. It does not join a
/// neighboring edit: the name belongs to this one block.
pub(crate) struct NamedBlockAdded {
    scope: Scope,
    body: LineBody,
    category: BlockCategory,
    name: String,
}

impl NamedBlockAdded {
    pub(crate) fn new(
        scope: Scope,
        old: usize,
        new: usize,
        text: String,
        category: BlockCategory,
        name: String,
    ) -> Self {
        Self {
            scope,
            body: LineBody {
                old,
                new,
                text,
                is_comment: false,
                is_whitespace: false,
            },
            category,
            name,
        }
    }

    /// The added block recorded in a semdif.
    ///
    /// `old`, `lines`, `new`, `text`, `category`, and `name` are that record's
    /// details. `lines` counts the lines in `text`. `category` is a kind of
    /// block every dialect shares, and `name` is not empty.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let old = fields.get_line("old", "named-block-added")?;
        let lines = fields.get_lines("lines", "named-block-added")?;
        let new = fields.get_line("new", "named-block-added")?;
        let text = fields.get_string("text", "named-block-added")?;
        let category = fields.get_string("category", "named-block-added")?;
        let category = BlockCategory::parse(&category)
            .ok_or_else(|| format!("named-block-added has invalid category {category}"))?;
        let name = fields.get_string("name", "named-block-added")?;
        if name.is_empty() {
            return Err("named-block-added has invalid name".to_string());
        }
        require_added_lines(lines, &text, &fields, "named-block-added")?;
        Ok(Box::new(Self::new(scope, old, new, text, category, name)))
    }
}

impl Change for NamedBlockAdded {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("old", self.body.old);
        fields.set_lines("lines", line_count(&self.body.text) as isize);
        fields.set_line("new", self.body.new);
        fields.set_string("text", &self.body.text);
        fields.set_string("category", self.category.as_str());
        fields.set_string("name", &self.name);
        fields
    }

    fn kind(&self) -> &'static str {
        "named-block-added"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Line
    }

    fn direction(&self) -> i8 {
        1
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn lines_added(&self) -> usize {
        line_count(&self.body.text)
    }

    fn named_block(&self) -> Option<NamedBlock<'_>> {
        Some(NamedBlock {
            category: self.category.as_str(),
            name: &self.name,
        })
    }
}

impl Content for NamedBlockAdded {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for NamedBlockAdded {
    fn position(&self) -> (usize, usize) {
        (self.body.old, self.body.new)
    }

    fn start(&self) -> Option<LineStart> {
        Some(line_start(&self.body))
    }

    fn text(&self) -> Option<&str> {
        Some(&self.body.text)
    }

    fn is_comment(&self) -> bool {
        false
    }

    fn is_whitespace(&self) -> bool {
        false
    }

    fn rebuild(
        &self,
        file: &Path,
        _source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        plan.insert(file, self.body.old, self.body.new, &self.body.text)
    }
}

/// A line removal that deletes a named block.
///
/// `category` is the shared kind of block, and `name` is the identifier that
/// follows the dialect's keyword. A method's scope is the file and the
/// enclosing block, as `src/main.rs[Count]`, read from the old file. The
/// record keeps the removed lines, and apply deletes them from the file. It
/// does not join a neighboring edit: the name belongs to this one block.
pub(crate) struct NamedBlockRemoved {
    scope: Scope,
    body: LineBody,
    category: BlockCategory,
    name: String,
}

impl NamedBlockRemoved {
    pub(crate) fn new(
        scope: Scope,
        old: usize,
        new: usize,
        text: String,
        category: BlockCategory,
        name: String,
    ) -> Self {
        Self {
            scope,
            body: LineBody {
                old,
                new,
                text,
                is_comment: false,
                is_whitespace: false,
            },
            category,
            name,
        }
    }

    /// The removed block recorded in a semdif.
    ///
    /// `old`, `lines`, `new`, `text`, `category`, and `name` are that record's
    /// details. `lines` is the negative count of lines in `text`. `category`
    /// is a kind of block every dialect shares, and `name` is not empty.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let old = fields.get_line("old", "named-block-removed")?;
        let lines = fields.get_lines("lines", "named-block-removed")?;
        let new = fields.get_line("new", "named-block-removed")?;
        let text = fields.get_string("text", "named-block-removed")?;
        let category = fields.get_string("category", "named-block-removed")?;
        let category = BlockCategory::parse(&category)
            .ok_or_else(|| format!("named-block-removed has invalid category {category}"))?;
        let name = fields.get_string("name", "named-block-removed")?;
        if name.is_empty() {
            return Err("named-block-removed has invalid name".to_string());
        }
        require_removed_lines(lines, old, &text, &fields, "named-block-removed")?;
        Ok(Box::new(Self::new(scope, old, new, text, category, name)))
    }
}

impl Change for NamedBlockRemoved {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("old", self.body.old);
        fields.set_lines("lines", -(line_count(&self.body.text) as isize));
        fields.set_line("new", self.body.new);
        fields.set_string("text", &self.body.text);
        fields.set_string("category", self.category.as_str());
        fields.set_string("name", &self.name);
        fields
    }

    fn kind(&self) -> &'static str {
        "named-block-removed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Line
    }

    fn direction(&self) -> i8 {
        -1
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn lines_removed(&self) -> usize {
        line_count(&self.body.text)
    }

    fn named_block(&self) -> Option<NamedBlock<'_>> {
        Some(NamedBlock {
            category: self.category.as_str(),
            name: &self.name,
        })
    }
}

impl Content for NamedBlockRemoved {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for NamedBlockRemoved {
    fn position(&self) -> (usize, usize) {
        (self.body.old, self.body.new)
    }

    fn start(&self) -> Option<LineStart> {
        Some(line_start(&self.body))
    }

    fn text(&self) -> Option<&str> {
        Some(&self.body.text)
    }

    fn is_comment(&self) -> bool {
        false
    }

    fn is_whitespace(&self) -> bool {
        false
    }

    fn rebuild(
        &self,
        file: &Path,
        _source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let count = line_count(&self.body.text);
        let old_end = self
            .body
            .old
            .checked_add(count - 1)
            .ok_or_else(|| format!("line {} is outside {}", self.body.old, file.display()))?;
        plan.remove_range(file, self.body.old, old_end)
    }
}

pub(crate) struct LineRemoved {
    scope: Scope,
    body: LineBody,
}

impl LineRemoved {
    pub(crate) fn new(
        scope: Scope,
        old: usize,
        new: usize,
        text: String,
        is_comment: bool,
        is_whitespace: bool,
    ) -> Self {
        Self {
            scope,
            body: LineBody {
                old,
                new,
                text,
                is_comment,
                is_whitespace,
            },
        }
    }

    /// The removed lines recorded in a semdif.
    ///
    /// `old`, `lines`, `new`, `text`, `isComment`, and `isWhitespace` are that
    /// record's details. `lines` is the negative count of lines in `text`.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let old = fields.get_line("old", "line-removed")?;
        let lines = fields.get_lines("lines", "line-removed")?;
        let new = fields.get_line("new", "line-removed")?;
        let text = fields.get_string("text", "line-removed")?;
        let is_comment = fields.get_boolean("isComment", "line-removed")?;
        let is_whitespace = fields.get_boolean("isWhitespace", "line-removed")?;
        require_removed_lines(lines, old, &text, &fields, "line-removed")?;
        Ok(Box::new(Self::new(
            scope,
            old,
            new,
            text,
            is_comment,
            is_whitespace,
        )))
    }
}

impl Change for LineRemoved {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("old", self.body.old);
        fields.set_lines("lines", -(line_count(&self.body.text) as isize));
        fields.set_line("new", self.body.new);
        fields.set_string("text", &self.body.text);
        if self.body.is_comment {
            fields.set_boolean("isComment", true);
        }
        if self.body.is_whitespace {
            fields.set_boolean("isWhitespace", true);
        }
        fields
    }

    fn kind(&self) -> &'static str {
        "line-removed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Line
    }

    fn direction(&self) -> i8 {
        -1
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn lines_removed(&self) -> usize {
        line_count(&self.body.text)
    }

    fn is_semantic(&self) -> bool {
        self.body.is_comment || self.body.is_whitespace
    }

    fn apply_content(&self, file: &Path, plan: &mut LinePlan) -> Result<(), String> {
        let count = line_count(&self.body.text);
        let old_end = self
            .body
            .old
            .checked_add(count - 1)
            .ok_or_else(|| format!("line {} is outside {}", self.body.old, file.display()))?;
        plan.remove_range(file, self.body.old, old_end)
    }
}

impl Content for LineRemoved {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for LineRemoved {
    fn position(&self) -> (usize, usize) {
        (self.body.old, self.body.new)
    }

    fn start(&self) -> Option<LineStart> {
        Some(line_start(&self.body))
    }

    fn text(&self) -> Option<&str> {
        Some(&self.body.text)
    }

    fn append_text(&mut self, text: &str) -> bool {
        append_line(&mut self.body, text);
        true
    }

    fn is_comment(&self) -> bool {
        self.body.is_comment
    }

    fn is_whitespace(&self) -> bool {
        self.body.is_whitespace
    }

    fn extend(&mut self, next: &dyn Change) -> bool {
        let old_len = line_count(&self.body.text);
        extend_following(self, old_len, 0, next)
    }

    fn rebuild(
        &self,
        file: &Path,
        _source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let count = line_count(&self.body.text);
        let old_end = self
            .body
            .old
            .checked_add(count - 1)
            .ok_or_else(|| format!("line {} is outside {}", self.body.old, file.display()))?;
        plan.remove_range(file, self.body.old, old_end)
    }
}

pub(crate) struct LineModified {
    scope: Scope,
    body: LineBody,
}

impl LineModified {
    pub(crate) fn new(
        scope: Scope,
        old: usize,
        new: usize,
        text: String,
        is_comment: bool,
        is_whitespace: bool,
    ) -> Self {
        Self {
            scope,
            body: LineBody {
                old,
                new,
                text,
                is_comment,
                is_whitespace,
            },
        }
    }

    /// The modified lines recorded in a semdif.
    ///
    /// `old`, `lines`, `new`, `text`, `isComment`, and `isWhitespace` are that
    /// record's details. `lines` is `+0`, because the edit does not change
    /// how many lines the file has.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let old = fields.get_line("old", "line-modified")?;
        let lines = fields.get_lines("lines", "line-modified")?;
        let new = fields.get_line("new", "line-modified")?;
        let text = fields.get_string("text", "line-modified")?;
        let is_comment = fields.get_boolean("isComment", "line-modified")?;
        let is_whitespace = fields.get_boolean("isWhitespace", "line-modified")?;
        require_modified_lines(lines, &fields)?;
        Ok(Box::new(Self::new(
            scope,
            old,
            new,
            text,
            is_comment,
            is_whitespace,
        )))
    }
}

impl Change for LineModified {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("old", self.body.old);
        fields.set_lines("lines", 0);
        fields.set_line("new", self.body.new);
        fields.set_string("text", &self.body.text);
        if self.body.is_comment {
            fields.set_boolean("isComment", true);
        }
        if self.body.is_whitespace {
            fields.set_boolean("isWhitespace", true);
        }
        fields
    }

    fn kind(&self) -> &'static str {
        "line-modified"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Line
    }

    fn direction(&self) -> i8 {
        0
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn is_semantic(&self) -> bool {
        self.body.is_comment || self.body.is_whitespace
    }

    fn apply_content(&self, file: &Path, plan: &mut LinePlan) -> Result<(), String> {
        for (offset, line) in self.body.text.split('\n').enumerate() {
            let line_no =
                self.body.old.checked_add(offset).ok_or_else(|| {
                    format!("line {} is outside {}", self.body.old, file.display())
                })?;
            plan.replace(file, line_no, line.to_string())?;
        }
        Ok(())
    }
}

impl Content for LineModified {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for LineModified {
    fn position(&self) -> (usize, usize) {
        (self.body.old, self.body.new)
    }

    fn start(&self) -> Option<LineStart> {
        Some(line_start(&self.body))
    }

    fn text(&self) -> Option<&str> {
        Some(&self.body.text)
    }

    fn append_text(&mut self, text: &str) -> bool {
        append_line(&mut self.body, text);
        true
    }

    fn is_comment(&self) -> bool {
        self.body.is_comment
    }

    fn is_whitespace(&self) -> bool {
        self.body.is_whitespace
    }

    fn extend(&mut self, next: &dyn Change) -> bool {
        let count = line_count(&self.body.text);
        extend_following(self, count, count, next)
    }

    fn rebuild(
        &self,
        file: &Path,
        _source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        for (offset, line) in self.body.text.split('\n').enumerate() {
            let line_no =
                self.body.old.checked_add(offset).ok_or_else(|| {
                    format!("line {} is outside {}", self.body.old, file.display())
                })?;
            plan.replace(file, line_no, line.to_string())?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::path::Path;

    use super::super::{Change, ChangeList, Scope, SourceText};
    use super::{
        merge_adjacent, promote_named_blocks, whitespace_match_adjustment, LineAdded, LineModified,
        LineRemoved,
    };
    use crate::apply::LinePlan;
    use crate::semdif::write_fields;

    /// A change list holding these changes, in order.
    fn listed<T: super::Change + 'static>(items: impl IntoIterator<Item = T>) -> ChangeList {
        let mut changes = ChangeList::new();
        for item in items {
            changes.add(item);
        }
        changes
    }

    /// The list after adjacent line edits have been merged.
    fn adjacent(mut changes: ChangeList) -> ChangeList {
        merge_adjacent(&mut changes);
        changes
    }

    /// The list after line additions and removals have been promoted.
    fn promoted(
        new_sources: &[SourceText],
        old_sources: &[SourceText],
        mut changes: ChangeList,
    ) -> ChangeList {
        promote_named_blocks(new_sources, old_sources, &mut changes).expect("named block");
        changes
    }

    /// An added line at one insertion point. `new` is its line in the new file.
    fn added(new: usize, text: &str, is_comment: bool, is_whitespace: bool) -> LineAdded {
        LineAdded::new(
            Scope::file("src/main.rs"),
            1,
            new,
            text.to_string(),
            is_comment,
            is_whitespace,
        )
    }

    /// An added line in `path`, at one insertion point.
    fn line_added(path: &str, new: usize, text: &str) -> LineAdded {
        LineAdded::new(Scope::file(path), 1, new, text.to_string(), false, false)
    }

    /// A removed line. `old` is its line in the old file.
    fn removed(old: usize, text: &str, is_comment: bool, is_whitespace: bool) -> LineRemoved {
        LineRemoved::new(
            Scope::file("src/main.rs"),
            old,
            old,
            text.to_string(),
            is_comment,
            is_whitespace,
        )
    }

    /// A modified line.
    fn modified(text: &str, is_comment: bool, is_whitespace: bool) -> LineModified {
        LineModified::new(
            Scope::file("src/main.rs"),
            1,
            1,
            text.to_string(),
            is_comment,
            is_whitespace,
        )
    }

    #[test]
    fn a_comment_or_whitespace_line_is_semantic() {
        assert!(added(1, "// note", true, false).is_semantic());
        assert_eq!(added(1, "// note", true, false).direction(), 1);
        assert!(added(1, "", false, true).is_semantic());
        assert!(added(1, "// note", true, true).is_semantic());
        assert!(!added(1, "let n = 1;", false, false).is_semantic());
        assert_eq!(added(1, "let n = 1;", false, false).direction(), 1);
        assert!(removed(1, "// gone", true, false).is_semantic());
        assert_eq!(removed(1, "// gone", true, false).direction(), -1);
        assert!(!removed(1, "let n = 1;", false, false).is_semantic());
        assert!(modified("// note", true, false).is_semantic());
        assert_eq!(modified("// note", true, false).direction(), 0);
        assert!(modified("", false, true).is_semantic());
        assert!(!modified("let n = 1;", false, false).is_semantic());
    }

    #[test]
    fn a_whitespace_line_stays_apart_from_a_line_that_is_not_whitespace() {
        let merged = adjacent(listed([
            added(1, "    ", false, true),
            added(2, "fn main() {}", false, false),
        ]));

        assert_eq!(merged.len(), 2);
        let first = merged[0].line_edit().expect("line edit");
        let second = merged[1].line_edit().expect("line edit");
        assert!(first.is_whitespace());
        assert!(!second.is_whitespace());
        assert_eq!(first.text(), Some("    "));
        assert_eq!(second.text(), Some("fn main() {}"));
    }

    #[test]
    fn adjacent_whitespace_lines_merge_and_keep_the_flag() {
        let merged = adjacent(listed([
            added(1, "    ", false, true),
            added(2, "\t", false, true),
        ]));

        assert_eq!(merged.len(), 1);
        let line = merged[0].line_edit().expect("line edit");
        assert!(line.is_whitespace());
        assert!(!line.is_comment());
        assert_eq!(line.text(), Some("    \n\t"));
    }

    #[test]
    fn a_function_addition_becomes_a_named_block() {
        let merged = promoted(
            &[source(
                "src/main.rs",
                &["", "fn added() {", "    let value = 1;", "}"],
            )],
            &[],
            listed([added(
                2,
                "fn added() {\n    let value = 1;\n}",
                false,
                false,
            )]),
        );

        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].kind(), "named-block-added");
        let line = merged[0].line_edit().expect("line edit");
        assert_eq!(line.text(), Some("fn added() {\n    let value = 1;\n}"));
        assert!(!line.is_comment());
        assert!(!line.is_whitespace());
        let mut details = String::new();
        write_fields(&mut details, &merged[0]);
        assert!(details.contains("category: \"function\"\n"), "{details}");
        assert!(details.contains("name: \"added\"\n"), "{details}");
    }

    #[test]
    fn a_function_inside_the_new_file_type_becomes_a_method() {
        let sources = [SourceText {
            path: "src/main.rs".to_string(),
            lines: vec![
                "impl Foo {".to_string(),
                "    fn added() {}".to_string(),
                "}".to_string(),
            ],
        }];
        let merged = promoted(
            &sources,
            &[],
            listed([added(2, "    fn added() {}", false, false)]),
        );

        assert_eq!(merged[0].kind(), "named-block-added");
        assert_eq!(merged[0].scope(), "src/main.rs[Foo]");
        assert_eq!(merged[0].content().expect("content").file(), "src/main.rs");
        let mut details = String::new();
        write_fields(&mut details, &merged[0]);
        assert!(details.contains("category: \"method\"\n"), "{details}");
        assert!(details.contains("name: \"added\"\n"), "{details}");
    }

    #[test]
    fn a_function_removal_becomes_a_named_block() {
        let merged = promoted(
            &[],
            &[source(
                "src/main.rs",
                &["", "fn dropped() {", "    let value = 1;", "}"],
            )],
            listed([removed(
                2,
                "fn dropped() {\n    let value = 1;\n}",
                false,
                false,
            )]),
        );

        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].kind(), "named-block-removed");
        assert_eq!(merged[0].scope(), "src/main.rs");
        let mut details = String::new();
        write_fields(&mut details, &merged[0]);
        assert!(details.contains("lines: -3\n"), "{details}");
        assert!(details.contains("category: \"function\"\n"), "{details}");
        assert!(details.contains("name: \"dropped\"\n"), "{details}");
    }

    #[test]
    fn a_method_removal_inside_the_old_file_type_names_that_type() {
        let sources = [SourceText {
            path: "src/main.rs".to_string(),
            lines: vec![
                "impl Foo {".to_string(),
                "    fn dropped() {}".to_string(),
                "}".to_string(),
            ],
        }];
        let merged = promoted(
            &[],
            &sources,
            listed([removed(2, "    fn dropped() {}", false, false)]),
        );

        assert_eq!(merged[0].kind(), "named-block-removed");
        assert_eq!(merged[0].scope(), "src/main.rs[Foo]");
        assert_eq!(merged[0].content().expect("content").file(), "src/main.rs");
        let mut details = String::new();
        write_fields(&mut details, &merged[0]);
        assert!(details.contains("lines: -1\n"), "{details}");
        assert!(details.contains("category: \"method\"\n"), "{details}");
        assert!(details.contains("name: \"dropped\"\n"), "{details}");

        let nested = [SourceText {
            path: "src/main.rs".to_string(),
            lines: vec![
                "fn outer() {".to_string(),
                "    fn dropped() {}".to_string(),
                "    let value = 1;".to_string(),
                "}".to_string(),
            ],
        }];
        let inner = promoted(
            &[],
            &nested,
            listed([removed(2, "    fn dropped() {}", false, false)]),
        );
        assert_eq!(inner[0].kind(), "named-block-removed");
        assert_eq!(inner[0].scope(), "src/main.rs");
        let mut details = String::new();
        write_fields(&mut details, &inner[0]);
        assert!(details.contains("category: \"function\"\n"), "{details}");
    }

    #[test]
    fn an_unclosed_or_paired_function_stays_a_line_removal() {
        let unclosed = promoted(
            &[],
            &[source(
                "src/main.rs",
                &["", "fn dropped() {", "    let value = 1;"],
            )],
            listed([removed(
                2,
                "fn dropped() {\n    let value = 1;",
                false,
                false,
            )]),
        );
        assert_eq!(unclosed[0].kind(), "line-removed");

        let pair = promoted(
            &[],
            &[source("src/main.rs", &["", "fn one() {}", "fn two() {}"])],
            listed([removed(2, "fn one() {}\nfn two() {}", false, false)]),
        );
        assert_eq!(pair[0].kind(), "line-removed");
    }

    #[test]
    fn a_python_removal_split_by_a_blank_line_is_one_block() {
        let continued = promoted(
            &[],
            &[source(
                "calc.py",
                &["def dropped():", "    return 1", "", "    return 2"],
            )],
            listed([
                LineRemoved::new(
                    Scope::file("calc.py"),
                    1,
                    1,
                    "def dropped():\n    return 1".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(Scope::file("calc.py"), 3, 1, "".to_string(), false, true),
                LineRemoved::new(
                    Scope::file("calc.py"),
                    4,
                    1,
                    "    return 2".to_string(),
                    false,
                    false,
                ),
            ]),
        );
        assert_eq!(continued.len(), 1);
        assert_eq!(continued[0].kind(), "named-block-removed");
        let mut details = String::new();
        write_fields(&mut details, &continued[0]);
        assert!(details.contains("lines: -4\n"), "{details}");
        assert!(
            details.contains("text: \"def dropped():\\n    return 1\\n\\n    return 2\"\n"),
            "{details}"
        );
        assert!(details.contains("name: \"dropped\"\n"), "{details}");
    }

    #[test]
    fn an_unclosed_or_paired_function_stays_a_line_addition() {
        let unclosed = promoted(
            &[source(
                "src/main.rs",
                &["", "fn added() {", "    let value = 1;"],
            )],
            &[],
            listed([added(2, "fn added() {\n    let value = 1;", false, false)]),
        );
        assert_eq!(unclosed[0].kind(), "line-added");

        let pair = promoted(
            &[source("src/main.rs", &["", "fn one() {}", "fn two() {}"])],
            &[],
            listed([added(2, "fn one() {}\nfn two() {}", false, false)]),
        );
        assert_eq!(pair[0].kind(), "line-added");
    }

    #[test]
    fn a_python_addition_split_by_a_blank_line_is_one_block() {
        let continued = promoted(
            &[source(
                "calc.py",
                &["def added():", "    return 1", "", "    return 2"],
            )],
            &[],
            listed([
                LineAdded::new(
                    Scope::file("calc.py"),
                    1,
                    1,
                    "def added():\n    return 1".to_string(),
                    false,
                    false,
                ),
                LineAdded::new(Scope::file("calc.py"), 1, 3, "".to_string(), false, true),
                LineAdded::new(
                    Scope::file("calc.py"),
                    1,
                    4,
                    "    return 2".to_string(),
                    false,
                    false,
                ),
            ]),
        );
        assert_eq!(continued.len(), 1);
        assert_eq!(continued[0].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &continued[0]);
        assert!(details.contains("lines: +4\n"), "{details}");
        assert!(
            details.contains("text: \"def added():\\n    return 1\\n\\n    return 2\"\n"),
            "{details}"
        );
        assert!(details.contains("name: \"added\"\n"), "{details}");
    }

    #[test]
    fn a_python_comment_inside_the_block_is_part_of_the_addition() {
        let commented = promoted(
            &[source(
                "calc.py",
                &["def added():", "    return 1", "    # note"],
            )],
            &[],
            listed([
                LineAdded::new(
                    Scope::file("calc.py"),
                    1,
                    1,
                    "def added():\n    return 1".to_string(),
                    false,
                    false,
                ),
                LineAdded::new(
                    Scope::file("calc.py"),
                    1,
                    3,
                    "    # note".to_string(),
                    true,
                    false,
                ),
            ]),
        );
        assert_eq!(commented.len(), 1);
        assert_eq!(commented[0].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &commented[0]);
        assert!(
            details.contains("text: \"def added():\\n    return 1\\n    # note\"\n"),
            "{details}"
        );
        assert!(details.contains("name: \"added\"\n"), "{details}");
    }

    #[test]
    fn a_rust_addition_split_by_a_blank_line_is_one_block() {
        let continued = promoted(
            &[source(
                "src/main.rs",
                &[
                    "fn added() {",
                    "    let value = 1;",
                    "",
                    "    let more = 2;",
                    "}",
                ],
            )],
            &[],
            listed([
                added(1, "fn added() {", false, false),
                added(2, "    let value = 1;", false, false),
                added(3, "", false, true),
                added(4, "    let more = 2;", false, false),
                added(5, "}", false, false),
            ]),
        );
        assert_eq!(continued.len(), 1);
        assert_eq!(continued[0].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &continued[0]);
        assert!(details.contains("lines: +5\n"), "{details}");
        assert!(
            details.contains(
                "text: \"fn added() {\\n    let value = 1;\\n\\n    let more = 2;\\n}\"\n"
            ),
            "{details}"
        );
        assert!(details.contains("name: \"added\"\n"), "{details}");
    }

    #[test]
    fn a_rust_removal_split_by_a_blank_line_is_one_block() {
        let continued = promoted(
            &[],
            &[source(
                "src/main.rs",
                &[
                    "fn dropped() {",
                    "    let value = 1;",
                    "",
                    "    let more = 2;",
                    "}",
                ],
            )],
            listed([
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    1,
                    1,
                    "fn dropped() {".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    2,
                    1,
                    "    let value = 1;".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    3,
                    1,
                    "".to_string(),
                    false,
                    true,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    4,
                    1,
                    "    let more = 2;".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    5,
                    1,
                    "}".to_string(),
                    false,
                    false,
                ),
            ]),
        );
        assert_eq!(continued.len(), 1);
        assert_eq!(continued[0].kind(), "named-block-removed");
        assert!(continued[0].is_semantic());
        let mut details = String::new();
        write_fields(&mut details, &continued[0]);
        assert!(details.contains("lines: -5\n"), "{details}");
        assert!(
            details.contains(
                "text: \"fn dropped() {\\n    let value = 1;\\n\\n    let more = 2;\\n}\"\n"
            ),
            "{details}"
        );
        assert!(details.contains("name: \"dropped\"\n"), "{details}");
    }

    #[test]
    fn a_matched_line_inside_a_block_stays_a_line_change() {
        let removed_block = promoted(
            &[],
            &[source(
                "src/main.rs",
                &[
                    "// kept",
                    "fn dropped() {",
                    "    let value = 1;",
                    "",
                    "}",
                    "UNIQUE",
                    "// after",
                ],
            )],
            listed([
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    2,
                    2,
                    "fn dropped() {".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    3,
                    2,
                    "    let value = 1;".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    5,
                    3,
                    "}".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    6,
                    3,
                    "UNIQUE".to_string(),
                    false,
                    false,
                ),
            ]),
        );
        assert!((&removed_block)
            .into_iter()
            .all(|change| { change.kind() == "line-removed" && !change.is_semantic() }));

        let added_block = promoted(
            &[source(
                "src/main.rs",
                &[
                    "// kept",
                    "fn added() {",
                    "    let value = 1;",
                    "",
                    "}",
                    "// after",
                ],
            )],
            &[],
            listed([
                added(2, "fn added() {", false, false),
                added(3, "    let value = 1;", false, false),
                added(5, "}", false, false),
            ]),
        );
        assert!((&added_block)
            .into_iter()
            .all(|change| change.kind() == "line-added"));
    }

    #[test]
    fn successive_rust_functions_are_separate_blocks() {
        let pair = promoted(
            &[source("src/main.rs", &["fn one() {}", "fn two() {}"])],
            &[],
            listed([
                added(1, "fn one() {}", false, false),
                added(2, "fn two() {}", false, false),
            ]),
        );
        assert_eq!(pair.len(), 2);
        assert_eq!(pair[0].kind(), "named-block-added");
        assert_eq!(pair[1].kind(), "named-block-added");
        let mut first = String::new();
        write_fields(&mut first, &pair[0]);
        assert!(first.contains("name: \"one\"\n"), "{first}");
        let mut second = String::new();
        write_fields(&mut second, &pair[1]);
        assert!(second.contains("name: \"two\"\n"), "{second}");
    }

    #[test]
    fn an_attribute_line_joins_the_following_function() {
        let added_fn = promoted(
            &[source("src/main.rs", &["#[test]", "fn added() {}"])],
            &[],
            listed([
                added(1, "#[test]", false, false),
                added(2, "fn added() {}", false, false),
            ]),
        );
        assert_eq!(added_fn.len(), 1);
        assert_eq!(added_fn[0].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[0]);
        assert!(
            details.contains("text: \"#[test]\\nfn added() {}\"\n"),
            "{details}"
        );
        assert!(details.contains("lines: +2\n"), "{details}");
        assert!(details.contains("name: \"added\"\n"), "{details}");
    }

    #[test]
    fn stacked_attributes_and_arguments_join_the_function() {
        let stacked = promoted(
            &[source(
                "src/main.rs",
                &["#[derive(Debug)]", "#[cfg(test)]", "fn added() {}"],
            )],
            &[],
            listed([
                added(1, "#[derive(Debug)]", false, false),
                added(2, "#[cfg(test)]", false, false),
                added(3, "fn added() {}", false, false),
            ]),
        );
        assert_eq!(stacked.len(), 1);
        let mut details = String::new();
        write_fields(&mut details, &stacked[0]);
        assert!(
            details.contains("text: \"#[derive(Debug)]\\n#[cfg(test)]\\nfn added() {}\"\n"),
            "{details}"
        );
        assert!(details.contains("name: \"added\"\n"), "{details}");
    }

    #[test]
    fn an_annotated_function_leaves_the_next_function() {
        let pair = promoted(
            &[source(
                "src/main.rs",
                &["#[test]", "fn one() {}", "fn two() {}"],
            )],
            &[],
            listed([
                added(1, "#[test]", false, false),
                added(2, "fn one() {}", false, false),
                added(3, "fn two() {}", false, false),
            ]),
        );
        assert_eq!(pair.len(), 2);
        assert_eq!(pair[0].kind(), "named-block-added");
        assert_eq!(pair[1].kind(), "named-block-added");
        let mut first = String::new();
        write_fields(&mut first, &pair[0]);
        assert!(
            first.contains("text: \"#[test]\\nfn one() {}\"\n"),
            "{first}"
        );
        let mut second = String::new();
        write_fields(&mut second, &pair[1]);
        assert!(second.contains("text: \"fn two() {}\"\n"), "{second}");
        assert!(second.contains("name: \"two\"\n"), "{second}");
    }

    #[test]
    fn an_inner_attribute_stays_outside_the_function() {
        let added_fn = promoted(
            &[source(
                "src/main.rs",
                &["#![allow(dead_code)]", "fn added() {}"],
            )],
            &[],
            listed([
                added(1, "#![allow(dead_code)]", false, false),
                added(2, "fn added() {}", false, false),
            ]),
        );
        assert_eq!(added_fn.len(), 2);
        assert_eq!(added_fn[0].kind(), "line-added");
        assert_eq!(added_fn[1].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[1]);
        assert!(details.contains("text: \"fn added() {}\"\n"), "{details}");
    }

    #[test]
    fn a_blank_line_keeps_the_attribute_outside_the_function() {
        let added_fn = promoted(
            &[source("src/main.rs", &["#[test]", "", "fn added() {}"])],
            &[],
            listed([
                added(1, "#[test]", false, false),
                added(2, "", false, true),
                added(3, "fn added() {}", false, false),
            ]),
        );
        assert_eq!(added_fn.len(), 3);
        assert_eq!(added_fn[0].kind(), "line-added");
        assert!(added_fn[1].line_edit().expect("blank").is_whitespace());
        assert_eq!(added_fn[2].kind(), "named-block-added");
    }

    #[test]
    fn an_attribute_on_a_function_that_stays_is_a_line_addition() {
        let added_fn = promoted(
            &[source("src/main.rs", &["#[test]", "fn kept() {}"])],
            &[],
            listed([added(1, "#[test]", false, false)]),
        );
        assert_eq!(added_fn.len(), 1);
        assert_eq!(added_fn[0].kind(), "line-added");
    }

    #[test]
    fn a_new_function_under_an_existing_attribute_leaves_the_attribute() {
        let added_fn = promoted(
            &[source("src/main.rs", &["#[test]", "fn added() {}"])],
            &[],
            listed([added(2, "fn added() {}", false, false)]),
        );
        assert_eq!(added_fn.len(), 1);
        assert_eq!(added_fn[0].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[0]);
        assert!(details.contains("text: \"fn added() {}\"\n"), "{details}");
    }

    #[test]
    fn an_attribute_on_the_header_line_stays_a_line_addition() {
        let added_fn = promoted(
            &[source("src/main.rs", &["#[test] fn added() {}"])],
            &[],
            listed([added(1, "#[test] fn added() {}", false, false)]),
        );
        assert_eq!(added_fn.len(), 1);
        assert_eq!(added_fn[0].kind(), "line-added");
    }

    #[test]
    fn an_attribute_that_spans_lines_stays_outside_the_function() {
        let added_fn = promoted(
            &[source(
                "src/main.rs",
                &["#[derive(", "    Debug,", ")]", "fn added() {}"],
            )],
            &[],
            listed([
                added(1, "#[derive(", false, false),
                added(2, "    Debug,", false, false),
                added(3, ")]", false, false),
                added(4, "fn added() {}", false, false),
            ]),
        );
        assert_eq!(added_fn.len(), 4);
        assert_eq!(added_fn[3].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[3]);
        assert!(details.contains("text: \"fn added() {}\"\n"), "{details}");
    }

    #[test]
    fn a_removed_attribute_joins_the_removed_function() {
        let removed_fn = promoted(
            &[],
            &[source("src/main.rs", &["#[test]", "fn dropped() {}"])],
            listed([
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    1,
                    1,
                    "#[test]".to_string(),
                    false,
                    false,
                ),
                LineRemoved::new(
                    Scope::file("src/main.rs"),
                    2,
                    1,
                    "fn dropped() {}".to_string(),
                    false,
                    false,
                ),
            ]),
        );
        assert_eq!(removed_fn.len(), 1);
        assert_eq!(removed_fn[0].kind(), "named-block-removed");
        let mut details = String::new();
        write_fields(&mut details, &removed_fn[0]);
        assert!(
            details.contains("text: \"#[test]\\nfn dropped() {}\"\n"),
            "{details}"
        );
        assert!(details.contains("lines: -2\n"), "{details}");
        assert!(details.contains("old: 1\n"), "{details}");
    }

    #[test]
    fn a_python_decorator_joins_the_following_function() {
        let added_fn = promoted(
            &[source(
                "calc.py",
                &["@checked", "def marked():", "    return 1"],
            )],
            &[],
            listed([
                line_added("calc.py", 1, "@checked"),
                line_added("calc.py", 2, "def marked():"),
                line_added("calc.py", 3, "    return 1"),
            ]),
        );
        assert_eq!(added_fn.len(), 1);
        assert_eq!(added_fn[0].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[0]);
        assert!(
            details.contains("text: \"@checked\\ndef marked():\\n    return 1\"\n"),
            "{details}"
        );
        assert!(details.contains("category: \"function\"\n"), "{details}");
        assert!(details.contains("name: \"marked\"\n"), "{details}");
    }

    #[test]
    fn a_decorator_with_arguments_joins_a_method() {
        let added_fn = promoted(
            &[source(
                "calc.py",
                &[
                    "class Count:",
                    "    by = 1",
                    "    @property",
                    "    def step(self):",
                    "        return self.by",
                ],
            )],
            &[],
            listed([
                line_added("calc.py", 3, "    @property"),
                line_added("calc.py", 4, "    def step(self):"),
                line_added("calc.py", 5, "        return self.by"),
            ]),
        );
        assert_eq!(added_fn.len(), 1);
        assert_eq!(added_fn[0].kind(), "named-block-added");
        assert_eq!(added_fn[0].scope(), "calc.py[Count]");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[0]);
        assert!(details.contains("category: \"method\"\n"), "{details}");
        assert!(details.contains("name: \"step\"\n"), "{details}");
        assert!(details.contains("@property\\n"), "{details}");
    }

    #[test]
    fn a_decorator_that_spans_lines_stays_outside_the_function() {
        let added_fn = promoted(
            &[source(
                "calc.py",
                &["@wrap(", "    cache", ")", "def marked():", "    return 1"],
            )],
            &[],
            listed([
                line_added("calc.py", 1, "@wrap("),
                line_added("calc.py", 2, "    cache"),
                line_added("calc.py", 3, ")"),
                line_added("calc.py", 4, "def marked():"),
                line_added("calc.py", 5, "    return 1"),
            ]),
        );
        assert_eq!(added_fn.len(), 4);
        assert_eq!(added_fn[0].kind(), "line-added");
        assert_eq!(added_fn[3].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[3]);
        assert!(
            details.contains("text: \"def marked():\\n    return 1\"\n"),
            "{details}"
        );
    }

    #[test]
    fn a_javascript_decorator_joins_the_following_function() {
        let added_fn = promoted(
            &[source(
                "src/main.js",
                &["@checked", "function marked() {", "    return 1;", "}"],
            )],
            &[],
            listed([
                line_added("src/main.js", 1, "@checked"),
                line_added("src/main.js", 2, "function marked() {"),
                line_added("src/main.js", 3, "    return 1;"),
                line_added("src/main.js", 4, "}"),
            ]),
        );
        assert_eq!(added_fn.len(), 1);
        assert_eq!(added_fn[0].kind(), "named-block-added");
        let mut details = String::new();
        write_fields(&mut details, &added_fn[0]);
        assert!(details.contains("@checked\\n"), "{details}");
        assert!(details.contains("name: \"marked\"\n"), "{details}");
    }

    #[test]
    fn an_ansi_c_line_above_a_function_stays_a_line_addition() {
        let added_fn = promoted(
            &[source(
                "src/main.c",
                &["@checked", "int marked(void) {", "    return 1;", "}"],
            )],
            &[],
            listed([
                line_added("src/main.c", 1, "@checked"),
                line_added("src/main.c", 2, "int marked(void) {"),
                line_added("src/main.c", 3, "    return 1;"),
                line_added("src/main.c", 4, "}"),
            ]),
        );
        assert_eq!(added_fn.len(), 2);
        assert_eq!(added_fn[0].kind(), "line-added");
        assert_eq!(added_fn[1].kind(), "named-block-added");
    }

    #[test]
    fn a_blank_line_between_python_functions_leaves_each_one() {
        let merged = promoted(
            &[source(
                "calc.py",
                &[
                    "def one():",
                    "    return 1",
                    "",
                    "def two():",
                    "    return 2",
                ],
            )],
            &[],
            listed([
                LineAdded::new(
                    Scope::file("calc.py"),
                    1,
                    1,
                    "def one():\n    return 1".to_string(),
                    false,
                    false,
                ),
                LineAdded::new(Scope::file("calc.py"), 1, 3, "".to_string(), false, true),
                LineAdded::new(
                    Scope::file("calc.py"),
                    1,
                    4,
                    "def two():\n    return 2".to_string(),
                    false,
                    false,
                ),
            ]),
        );

        assert_eq!(merged[0].kind(), "named-block-added");
        assert!(merged[1].line_edit().expect("blank").is_whitespace());
        assert_eq!(merged[2].kind(), "named-block-added");
    }

    #[test]
    fn a_comment_or_plain_addition_stays_a_line_addition() {
        let merged = promoted(
            &[source(
                "src/main.rs",
                &["// fn fake() {}", "let value = 1;"],
            )],
            &[],
            listed([
                added(1, "// fn fake() {}", true, false),
                added(2, "let value = 1;", false, false),
            ]),
        );

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].kind(), "line-added");
        assert_eq!(merged[1].kind(), "line-added");
    }

    /// One file's lines, in order.
    fn source(path: &str, lines: &[&str]) -> SourceText {
        SourceText {
            path: path.to_string(),
            lines: lines.iter().map(|line| (*line).to_string()).collect(),
        }
    }

    #[test]
    fn a_blank_match_moves_to_the_blank_that_ends_the_following_addition() {
        let new_sources = [source(
            "src/main.rs",
            &[
                "// kept",
                "fn added() {",
                "    // note",
                "",
                "    let value = 1;",
                "}",
                "",
                "// after",
            ],
        )];
        let old_sources = [source("src/main.rs", &["// kept", "", "// after"])];
        let mut changes = listed([
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                2,
                "fn added() {".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                3,
                "    // note".to_string(),
                true,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                5,
                "    let value = 1;".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                6,
                "}".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                7,
                "".to_string(),
                false,
                true,
            ),
        ]);

        whitespace_match_adjustment(&new_sources, &old_sources, &mut changes);

        let positions: Vec<_> = (0..changes.len())
            .map(|index| {
                let line = changes[index].line_edit().expect("line");
                (line.position(), line.text().unwrap_or("").to_string())
            })
            .collect();
        assert_eq!(
            positions,
            vec![
                ((2, 2), "fn added() {".to_string()),
                ((2, 3), "    // note".to_string()),
                ((2, 4), "".to_string()),
                ((2, 5), "    let value = 1;".to_string()),
                ((2, 6), "}".to_string()),
            ]
        );
    }

    #[test]
    fn a_blank_match_moves_to_the_blank_that_ends_the_following_removal() {
        let old_sources = [source(
            "src/main.rs",
            &[
                "// kept",
                "fn dropped() {",
                "    // note",
                "",
                "    let value = 1;",
                "}",
                "",
                "// after",
            ],
        )];
        let new_sources = [source("src/main.rs", &["// kept", "", "// after"])];
        let mut changes = listed([
            LineRemoved::new(
                Scope::file("src/main.rs"),
                2,
                2,
                "fn dropped() {".to_string(),
                false,
                false,
            ),
            LineRemoved::new(
                Scope::file("src/main.rs"),
                3,
                2,
                "    // note".to_string(),
                true,
                false,
            ),
            LineRemoved::new(
                Scope::file("src/main.rs"),
                5,
                3,
                "    let value = 1;".to_string(),
                false,
                false,
            ),
            LineRemoved::new(
                Scope::file("src/main.rs"),
                6,
                3,
                "}".to_string(),
                false,
                false,
            ),
            LineRemoved::new(
                Scope::file("src/main.rs"),
                7,
                3,
                "".to_string(),
                false,
                true,
            ),
        ]);

        whitespace_match_adjustment(&new_sources, &old_sources, &mut changes);

        let positions: Vec<_> = (0..changes.len())
            .map(|index| changes[index].line_edit().expect("line").position())
            .collect();
        assert_eq!(positions, vec![(2, 2), (3, 2), (4, 2), (5, 2), (6, 2)]);
        assert_eq!(changes[2].line_edit().expect("blank").text(), Some(""));
    }

    #[test]
    fn a_blank_match_moves_before_the_first_run_when_that_joins_the_runs() {
        let new_sources = [source(
            "src/main.rs",
            &[
                "// kept",
                "",
                "fn one() {",
                "}",
                "",
                "fn two() {",
                "}",
                "// after",
            ],
        )];
        let old_sources = [source("src/main.rs", &["// kept", "", "// after"])];
        let mut changes = listed([
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                2,
                "".to_string(),
                false,
                true,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                3,
                "fn one() {".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                4,
                "}".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                6,
                "fn two() {".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                7,
                "}".to_string(),
                false,
                false,
            ),
        ]);

        whitespace_match_adjustment(&new_sources, &old_sources, &mut changes);

        let positions: Vec<_> = (0..changes.len())
            .map(|index| {
                let line = changes[index].line_edit().expect("line");
                (line.position(), line.text().unwrap_or("").to_string())
            })
            .collect();
        assert_eq!(
            positions,
            vec![
                ((2, 3), "fn one() {".to_string()),
                ((2, 4), "}".to_string()),
                ((2, 5), "".to_string()),
                ((2, 6), "fn two() {".to_string()),
                ((2, 7), "}".to_string()),
            ]
        );
    }

    #[test]
    fn both_ends_join_one_run_and_the_match_stays_before_the_first() {
        let new_sources = [source(
            "src/main.rs",
            &[
                "// kept",
                "",
                "fn one() {",
                "}",
                "",
                "fn two() {",
                "}",
                "",
                "// after",
            ],
        )];
        let old_sources = [source("src/main.rs", &["// kept", "", "// after"])];
        let mut changes = listed([
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                2,
                "".to_string(),
                false,
                true,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                3,
                "fn one() {".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                4,
                "}".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                6,
                "fn two() {".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                7,
                "}".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                8,
                "".to_string(),
                false,
                true,
            ),
        ]);

        whitespace_match_adjustment(&new_sources, &old_sources, &mut changes);

        let positions: Vec<_> = (0..changes.len())
            .map(|index| changes[index].line_edit().expect("line").position())
            .collect();
        assert_eq!(
            positions,
            vec![(2, 3), (2, 4), (2, 5), (2, 6), (2, 7), (2, 8)]
        );
    }

    #[test]
    fn a_repeated_closing_brace_keeps_the_match_the_matcher_chose() {
        let new_sources = [source(
            "src/main.rs",
            &[
                "// kept",
                "fn added() {",
                "    // note",
                "}",
                "    let value = 1;",
                "fn tail() {",
                "}",
                "// after",
            ],
        )];
        let old_sources = [source("src/main.rs", &["// kept", "}", "// after"])];
        let mut changes = listed([
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                2,
                "fn added() {".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                2,
                3,
                "    // note".to_string(),
                true,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                5,
                "    let value = 1;".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                6,
                "fn tail() {".to_string(),
                false,
                false,
            ),
            LineAdded::new(
                Scope::file("src/main.rs"),
                3,
                7,
                "}".to_string(),
                false,
                false,
            ),
        ]);

        whitespace_match_adjustment(&new_sources, &old_sources, &mut changes);

        assert_eq!(changes[4].line_edit().expect("brace").position(), (3, 7));
        assert_eq!(changes[4].line_edit().expect("brace").text(), Some("}"));
    }

    /// A modified line in `src/main.rs`.
    fn modified_at(old: usize, new_line: usize, text: &str) -> LineModified {
        LineModified::new(
            Scope::file("src/main.rs"),
            old,
            new_line,
            text.to_string(),
            false,
            false,
        )
    }

    /// The file's lines once `change` has supplied its edit.
    fn lines_after(change: &LineModified, lines: &[&str], replaced: &[usize]) -> Vec<String> {
        let file = Path::new("src/main.rs");
        let source: Vec<String> = lines.iter().copied().map(str::to_string).collect();
        let mut plan = LinePlan::new();
        change.apply_content(file, &mut plan).expect("content");
        for line_no in 1..=lines.len() {
            assert_eq!(
                plan.changes_line(line_no),
                replaced.contains(&line_no),
                "line {line_no}"
            );
            assert!(!plan.removes_line(line_no), "line {line_no}");
        }
        for before in 1..=lines.len() + 1 {
            assert_eq!(plan.inserted_before(before), 0, "before {before}");
        }
        plan.rebuild(file, &source).expect("rebuild")
    }

    #[test]
    fn a_modified_line_replaces_the_old_line() {
        let longer = lines_after(
            &modified_at(2, 4, "replaced text"),
            &["keep", "old", "tail"],
            &[2],
        );
        assert_eq!(longer, ["keep", "replaced text", "tail"]);

        let shorter = lines_after(
            &modified_at(2, 2, "x"),
            &["keep", "a much longer line", "tail"],
            &[2],
        );
        assert_eq!(shorter, ["keep", "x", "tail"]);
    }

    #[test]
    fn a_modified_run_replaces_each_old_line() {
        let lines = lines_after(
            &modified_at(2, 2, "alpha\n\nbeta"),
            &["keep", "one", "two", "three", "tail"],
            &[2, 3, 4],
        );
        assert_eq!(lines, ["keep", "alpha", "", "beta", "tail"]);
    }

    #[test]
    fn the_first_and_last_lines_are_replaced() {
        let file = Path::new("note.txt");
        let source = ["first", "keep", "last"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        let mut plan = LinePlan::new();
        LineModified::new(
            Scope::file("note.txt"),
            1,
            1,
            "one".to_string(),
            false,
            false,
        )
        .apply_content(file, &mut plan)
        .expect("first");
        LineModified::new(
            Scope::file("note.txt"),
            3,
            3,
            "three".to_string(),
            false,
            false,
        )
        .apply_content(file, &mut plan)
        .expect("last");

        assert!(plan.changes_line(1));
        assert!(!plan.changes_line(2));
        assert!(plan.changes_line(3));
        assert!(!plan.removes_line(1));
        assert_eq!(plan.inserted_before(1), 0);
        let rebuilt = plan.rebuild(file, &source).expect("rebuild");
        assert_eq!(rebuilt, ["one", "keep", "three"]);
    }

    #[test]
    fn an_empty_or_multibyte_replacement_replaces_the_line() {
        let empty = lines_after(&modified_at(2, 2, ""), &["keep", "old", "tail"], &[2]);
        assert_eq!(empty, ["keep", "", "tail"]);

        let multibyte = lines_after(&modified_at(1, 1, "café"), &["old"], &[1]);
        assert_eq!(multibyte, ["café"]);
    }

    #[test]
    fn a_comment_or_whitespace_modification_records_the_new_text() {
        let comment = LineModified::new(
            Scope::file("src/main.rs"),
            1,
            1,
            "// new".to_string(),
            true,
            false,
        );
        assert_eq!(lines_after(&comment, &["// old"], &[1]), ["// new"]);

        let whitespace = LineModified::new(
            Scope::file("src/main.rs"),
            1,
            1,
            "    ".to_string(),
            false,
            true,
        );
        assert_eq!(lines_after(&whitespace, &["\t"], &[1]), ["    "]);
    }

    #[test]
    fn a_line_modified_twice_is_rejected() {
        let file = Path::new("/tmp/work/src/main.rs");
        let mut plan = LinePlan::new();
        modified_at(2, 2, "alpha\nbeta")
            .apply_content(file, &mut plan)
            .expect("run");
        let error = modified_at(3, 3, "other")
            .apply_content(file, &mut plan)
            .expect_err("overlap");
        assert!(
            error.contains("line 3 is modified more than once in /tmp/work/src/main.rs"),
            "{error}"
        );
    }

    #[test]
    fn a_line_number_that_overflows_is_outside_the_file() {
        let change = LineModified::new(
            Scope::file("src/main.rs"),
            usize::MAX,
            usize::MAX,
            "one\ntwo".to_string(),
            false,
            false,
        );
        let error = change
            .apply_content(Path::new("src/main.rs"), &mut LinePlan::new())
            .expect_err("overflow");
        let line = usize::MAX;
        assert!(
            error.contains(&format!("line {line} is outside src/main.rs")),
            "{error}"
        );
    }

    /// An added line in `src/main.rs`.
    fn added_at(old: usize, new_line: usize, text: &str) -> LineAdded {
        LineAdded::new(
            Scope::file("src/main.rs"),
            old,
            new_line,
            text.to_string(),
            false,
            false,
        )
    }

    /// A removed line in `src/main.rs`.
    fn removed_at(old: usize, new_line: usize, text: &str) -> LineRemoved {
        LineRemoved::new(
            Scope::file("src/main.rs"),
            old,
            new_line,
            text.to_string(),
            false,
            false,
        )
    }

    /// The file's lines once `change` has supplied its edit.
    fn lines_after_addition(
        change: &LineAdded,
        lines: &[&str],
        before: usize,
        count: usize,
    ) -> Vec<String> {
        let file = Path::new("src/main.rs");
        let source: Vec<String> = lines.iter().copied().map(str::to_string).collect();
        let mut plan = LinePlan::new();
        change.apply_content(file, &mut plan).expect("content");
        for line_no in 1..=lines.len() {
            assert!(!plan.changes_line(line_no), "line {line_no}");
            assert!(!plan.removes_line(line_no), "line {line_no}");
        }
        for at in 1..=lines.len() + 1 {
            let expected = if at == before { count } else { 0 };
            assert_eq!(plan.inserted_before(at), expected, "before {at}");
        }
        plan.rebuild(file, &source).expect("rebuild")
    }

    /// The file's lines once `change` has supplied its edit.
    fn lines_after_removal(change: &LineRemoved, lines: &[&str], removed: &[usize]) -> Vec<String> {
        let file = Path::new("src/main.rs");
        let source: Vec<String> = lines.iter().copied().map(str::to_string).collect();
        let mut plan = LinePlan::new();
        change.apply_content(file, &mut plan).expect("content");
        for line_no in 1..=lines.len() {
            let gone = removed.contains(&line_no);
            assert_eq!(plan.removes_line(line_no), gone, "line {line_no}");
            assert_eq!(plan.changes_line(line_no), gone, "line {line_no}");
        }
        for at in 1..=lines.len() + 1 {
            assert_eq!(plan.inserted_before(at), 0, "before {at}");
        }
        plan.rebuild(file, &source).expect("rebuild")
    }

    #[test]
    fn an_added_line_is_inserted_before_the_old_line() {
        let longer = lines_after_addition(
            &added_at(2, 5, "a much longer line"),
            &["keep", "tail"],
            2,
            1,
        );
        assert_eq!(longer, ["keep", "a much longer line", "tail"]);

        let shorter = lines_after_addition(&added_at(2, 2, "x"), &["keep", "tail"], 2, 1);
        assert_eq!(shorter, ["keep", "x", "tail"]);
    }

    #[test]
    fn an_added_run_inserts_each_line() {
        let lines = lines_after_addition(&added_at(2, 2, "alpha\n\nbeta"), &["keep", "tail"], 2, 3);
        assert_eq!(lines, ["keep", "alpha", "", "beta", "tail"]);
    }

    #[test]
    fn a_line_is_added_at_the_start_and_the_end() {
        let file = Path::new("note.txt");
        let source = ["keep".to_string()];
        let mut plan = LinePlan::new();
        LineAdded::new(
            Scope::file("note.txt"),
            1,
            1,
            "first".to_string(),
            false,
            false,
        )
        .apply_content(file, &mut plan)
        .expect("start");
        LineAdded::new(
            Scope::file("note.txt"),
            2,
            3,
            "last".to_string(),
            false,
            false,
        )
        .apply_content(file, &mut plan)
        .expect("end");

        assert_eq!(plan.inserted_before(1), 1);
        assert_eq!(plan.inserted_before(2), 1);
        assert!(!plan.changes_line(1));
        let rebuilt = plan.rebuild(file, &source).expect("rebuild");
        assert_eq!(rebuilt, ["first", "keep", "last"]);

        let into_empty = lines_after_addition(&added_at(1, 1, "extra"), &[], 1, 1);
        assert_eq!(into_empty, ["extra"]);
    }

    #[test]
    fn two_additions_before_one_line_follow_the_new_line_number() {
        let file = Path::new("src/main.rs");
        let source = ["keep".to_string(), "tail".to_string()];
        let mut plan = LinePlan::new();
        added_at(2, 4, "second")
            .apply_content(file, &mut plan)
            .expect("later");
        added_at(2, 3, "first")
            .apply_content(file, &mut plan)
            .expect("earlier");

        assert_eq!(plan.inserted_before(2), 2);
        let rebuilt = plan.rebuild(file, &source).expect("rebuild");
        assert_eq!(rebuilt, ["keep", "first", "second", "tail"]);
    }

    #[test]
    fn an_empty_or_multibyte_addition_inserts_that_line() {
        let empty = lines_after_addition(&added_at(2, 2, ""), &["keep", "tail"], 2, 1);
        assert_eq!(empty, ["keep", "", "tail"]);

        let multibyte = lines_after_addition(&added_at(1, 1, "café"), &["keep"], 1, 1);
        assert_eq!(multibyte, ["café", "keep"]);
    }

    #[test]
    fn a_comment_or_whitespace_addition_inserts_the_new_text() {
        let comment = LineAdded::new(
            Scope::file("src/main.rs"),
            1,
            1,
            "// new".to_string(),
            true,
            false,
        );
        assert_eq!(
            lines_after_addition(&comment, &["keep"], 1, 1),
            ["// new", "keep"]
        );

        let whitespace = LineAdded::new(
            Scope::file("src/main.rs"),
            2,
            2,
            "    ".to_string(),
            false,
            true,
        );
        assert_eq!(
            lines_after_addition(&whitespace, &["keep"], 2, 1),
            ["keep", "    "]
        );
    }

    #[test]
    fn a_removed_line_drops_the_old_line() {
        let shorter = lines_after_removal(&removed_at(2, 5, "x"), &["keep", "x", "tail"], &[2]);
        assert_eq!(shorter, ["keep", "tail"]);

        let longer = lines_after_removal(
            &removed_at(2, 2, "a much longer line"),
            &["keep", "a much longer line", "tail"],
            &[2],
        );
        assert_eq!(longer, ["keep", "tail"]);

        let only = lines_after_removal(&removed_at(1, 1, "only"), &["only"], &[1]);
        assert!(only.is_empty());
    }

    #[test]
    fn a_removed_run_drops_each_old_line() {
        let lines = lines_after_removal(
            &removed_at(2, 2, "one\n\nthree"),
            &["keep", "one", "", "three", "tail"],
            &[2, 3, 4],
        );
        assert_eq!(lines, ["keep", "tail"]);
    }

    #[test]
    fn the_first_and_last_lines_are_removed() {
        let file = Path::new("note.txt");
        let source = ["first".to_string(), "keep".to_string(), "last".to_string()];
        let mut plan = LinePlan::new();
        LineRemoved::new(
            Scope::file("note.txt"),
            1,
            1,
            "first".to_string(),
            false,
            false,
        )
        .apply_content(file, &mut plan)
        .expect("first");
        LineRemoved::new(
            Scope::file("note.txt"),
            3,
            2,
            "last".to_string(),
            false,
            false,
        )
        .apply_content(file, &mut plan)
        .expect("last");

        assert!(plan.removes_line(1));
        assert!(!plan.removes_line(2));
        assert!(plan.removes_line(3));
        assert_eq!(plan.inserted_before(1), 0);
        let rebuilt = plan.rebuild(file, &source).expect("rebuild");
        assert_eq!(rebuilt, ["keep"]);
    }

    #[test]
    fn an_empty_or_multibyte_line_is_removed() {
        let empty = lines_after_removal(&removed_at(2, 2, ""), &["keep", "", "tail"], &[2]);
        assert_eq!(empty, ["keep", "tail"]);

        let multibyte = lines_after_removal(&removed_at(1, 1, "café"), &["café", "keep"], &[1]);
        assert_eq!(multibyte, ["keep"]);
    }

    #[test]
    fn a_comment_or_whitespace_removal_drops_the_line() {
        let comment = LineRemoved::new(
            Scope::file("src/main.rs"),
            1,
            1,
            "// gone".to_string(),
            true,
            false,
        );
        assert_eq!(
            lines_after_removal(&comment, &["// gone"], &[1]),
            [] as [String; 0]
        );

        let whitespace = LineRemoved::new(
            Scope::file("src/main.rs"),
            1,
            1,
            "    ".to_string(),
            false,
            true,
        );
        assert_eq!(
            lines_after_removal(&whitespace, &["    ", "keep"], &[1]),
            ["keep"]
        );
    }

    #[test]
    fn a_line_removed_twice_is_rejected() {
        let file = Path::new("/tmp/work/src/main.rs");
        let mut plan = LinePlan::new();
        removed_at(2, 2, "alpha\nbeta")
            .apply_content(file, &mut plan)
            .expect("run");
        let error = removed_at(3, 3, "beta")
            .apply_content(file, &mut plan)
            .expect_err("overlap");
        assert!(
            error.contains("line 3 is removed more than once in /tmp/work/src/main.rs"),
            "{error}"
        );
    }

    #[test]
    fn a_removed_line_number_that_overflows_is_outside_the_file() {
        let change = LineRemoved::new(
            Scope::file("src/main.rs"),
            usize::MAX,
            usize::MAX,
            "one\ntwo".to_string(),
            false,
            false,
        );
        let error = change
            .apply_content(Path::new("src/main.rs"), &mut LinePlan::new())
            .expect_err("overflow");
        let line = usize::MAX;
        assert!(
            error.contains(&format!("line {line} is outside src/main.rs")),
            "{error}"
        );
    }
}
