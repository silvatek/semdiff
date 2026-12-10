//! Comparing two trees, including the order of the stages and the passes that
//! combine records.
//!
//! One pass collects the files and directories, splits the paths, and records
//! file, content, and directory changes. Later passes read a named block from
//! the file when a line change starts one, merge the line changes that remain,
//! and join identifier renames and import moves that cover one directory.
//!
//! A file that exists on only one side, a paired file, an empty directory, and
//! the lines of a text file each live in their own module. A paired file whose
//! bytes differ is compared in `file_change`, which asks `line_changes` when
//! both copies are text. A line whose only edit is inserted or deleted
//! whitespace is that span. A changed line is otherwise split into spans.
//! One classified span becomes its own record. Several spans on one line
//! become renames, constants, and expression changes.

mod directory_changes;
mod file_change;
pub(crate) mod import_line;
mod line_changes;
pub(crate) mod span_changes;

pub(crate) use file_change::sha256_hex;
pub(crate) use line_changes::{full_line_comment, join_text, margin_whitespace, split_text, Text};

use std::collections::BTreeSet;
use std::path::Path;

use crate::change::{
    merge_adjacent, merge_identifier_files, merge_import_files, promote_named_blocks,
    whitespace_match_adjustment, ChangeList, SourceText,
};
use crate::filesystem::FileSystem;
use crate::Strings;

/// The shared paths and the change records for one comparison.
///
/// `paths` are the files whose contents were compared. A moved file is listed
/// at its new path. `changes` are written into the semdif.
pub(crate) struct Differences {
    pub(crate) paths: Strings,
    pub(crate) changes: ChangeList,
}

/// The shared files and file changes between the two sources.
///
/// The two file lists are split once, so a later step does not search the trees again.
/// Files that exist on only one side may be a rename, a move, a deletion, or an
/// addition. A move is one deleted file and one added file that share a filename
/// and keep more than half their lines in order. Its new path joins the paired
/// files before their contents are compared.
/// Files that exist on both sides are paired and compared in place.
/// Empty directories that appear or disappear are recorded too, including one
/// left empty because its files moved. A blank between two runs is then
/// paired with the same blank before the first run or after the second,
/// whichever leaves fewer contiguous runs. Only whitespace lines are
/// considered. An added or removed run that is
/// one complete named block is recorded from those lines, before adjacent
/// line edits are merged. The block runs from its header through its end.
/// Annotation lines directly above the header join that record when they
/// belong to the same addition or removal. A blank line or a comment inside
/// it is part of the block. A header without its body stays a line change.
/// Adjacent removed, added, or modified lines that remain then become one
/// record when every line in the run is a comment, or none of them is.
/// Identifier renames of one name then join across files when the directory
/// that covers them has no other occurrence of that name. A word change of
/// that same old text and new text counts as one of those renames. Import
/// moves of one import join the same way, when every import of that name in
/// the directory is already one of those moves. When `new_classifier` is set,
/// each paired line is classified from its changed spans.
pub(crate) fn find_differences(
    fs: &dyn FileSystem,
    sources: &crate::Sources,
    new_classifier: bool,
) -> Result<Differences, String> {
    let left_files = fs.collect_files(Path::new(&sources.left))?;
    let right_files = fs.collect_files(Path::new(&sources.right))?;
    let left_dirs = fs.collect_directories(Path::new(&sources.left))?;
    let right_dirs = fs.collect_directories(Path::new(&sources.right))?;
    let (left_only, right_only, mut paired_files) = partition_files(&left_files, &right_files);
    let mut changes = file_change::file_changes(fs, sources, &left_only, &right_only)?;
    paired_files.extend(changes.moved_destinations());
    paired_files.sort();
    let content =
        file_change::paired_changes(fs, sources, &paired_files, &changes, new_classifier)?;
    changes.append(content);
    changes.append(directory_changes::directory_changes(
        &left_dirs,
        &right_dirs,
        &right_files,
    ));
    directory_changes::place_replacement_files(&mut changes);
    let right_root = fs.source_base(Path::new(&sources.right))?;
    let right_texts = source_texts(fs, right_root, &paired_files, &changes, ComparedSide::Right)?;
    let left_root = fs.source_base(Path::new(&sources.left))?;
    let old_paths = changes.old_text_paths(&left_files);
    let texts = source_texts(fs, left_root, &old_paths, &changes, ComparedSide::Left)?;
    whitespace_match_adjustment(&right_texts, &texts, &mut changes);
    promote_named_blocks(&right_texts, &texts, &mut changes)?;
    merge_adjacent(&mut changes);
    merge_identifier_files(&texts, &mut changes);
    merge_import_files(&texts, &mut changes);
    Ok(Differences {
        paths: paired_files,
        changes,
    })
}

/// Which tree a paired path is read from.
#[derive(Clone, Copy)]
enum ComparedSide {
    /// The bytes before the change. A moved file is read at its old path.
    Left,
    /// The bytes after the change, at the paired path.
    Right,
}

/// The content at `path` on one side of the comparison.
///
/// On the right, those bytes are the file at `path`. On the left, a
/// file-moved record whose new path is `path` means the old bytes are still
/// at `from`. `root` is that side's tree.
fn read_content(
    path: &str,
    side: ComparedSide,
    root: &Path,
    fs: &dyn FileSystem,
    changes: &ChangeList,
) -> Result<Vec<u8>, String> {
    let mut relative = path;
    if let ComparedSide::Left = side {
        if let Some(moved) = changes.file_move_for(path) {
            relative = &moved.from;
        }
    }
    let full = root.join(relative);
    fs.read(&full)
        .map_err(|error| format!("cannot read {}: {error}", full.display()))
}

/// The old text of each file, so a rename can see every occurrence of a name.
///
/// A file that is not text has no lines. It holds no identifiers. A moved file
/// is stored under its new path, which is the scope of its content records.
/// The bytes are read from the old path.
fn source_texts(
    fs: &dyn FileSystem,
    root: &Path,
    files: &[String],
    changes: &ChangeList,
    side: ComparedSide,
) -> Result<Vec<SourceText>, String> {
    let mut texts = Vec::new();
    for path in files {
        let bytes = read_content(path, side, root, fs, changes)?;
        let lines = match std::str::from_utf8(&bytes) {
            Ok(text) => split_text(text).lines,
            Err(_) => Vec::new(),
        };
        texts.push(SourceText {
            path: path.clone(),
            lines,
        });
    }
    Ok(texts)
}

/// Files only on the left, only on the right, and present under the same path on both sides.
///
/// A paired path is the same file in both sources. The other two lists are the candidates
/// for a rename.
fn partition_files(left_files: &[String], right_files: &[String]) -> (Strings, Strings, Strings) {
    let left_names: BTreeSet<_> = left_files.iter().cloned().collect();
    let right_names: BTreeSet<_> = right_files.iter().cloned().collect();
    let mut left_only: Vec<_> = left_files
        .iter()
        .filter(|path| !right_names.contains(*path))
        .cloned()
        .collect();
    let mut right_only: Vec<_> = right_files
        .iter()
        .filter(|path| !left_names.contains(*path))
        .cloned()
        .collect();
    let mut paired_files: Vec<_> = left_names.intersection(&right_names).cloned().collect();
    left_only.sort();
    right_only.sort();
    paired_files.sort();
    (left_only, right_only, paired_files)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::find_differences;
    use crate::filesystem::{FileSystem, MemoryFileSystem};
    use crate::Sources;

    fn write_tree(fs: &MemoryFileSystem, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = Path::new(path);
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs.create_dir(parent).unwrap();
                }
            }
            fs.write(path, text.as_bytes()).unwrap();
        }
    }

    /// A word in one file and a rename of that text in another become one directory rename.
    ///
    /// Apply changes the word. The comparison does not keep a separate word change.
    #[test]
    fn a_word_in_another_file_joins_the_rename_and_applies() {
        let fs = MemoryFileSystem::new();
        write_tree(
            &fs,
            &[
                ("left/src/a.rs", "// foo\n"),
                ("left/src/b.rs", "fn foo() {}\n"),
                ("right/src/a.rs", "// bar\n"),
                ("right/src/b.rs", "fn bar() {}\n"),
                ("edited/src/a.rs", "// foo\n"),
                ("edited/src/b.rs", "fn foo() {}\n"),
            ],
        );
        let differences = find_differences(
            &fs,
            &Sources {
                left: "left".to_string(),
                right: "right".to_string(),
            },
            true,
        )
        .expect("compare");
        let text = crate::semdif::document(&differences.changes);
        assert!(text.contains("scope: \"src\"\n"), "{text}");
        assert!(!text.contains("word-changed"), "{text}");

        crate::apply::apply_document(&fs, &text, Path::new("edited"), false).expect("apply");
        assert_eq!(fs.read(Path::new("edited/src/a.rs")).unwrap(), b"// bar\n");
        assert_eq!(
            fs.read(Path::new("edited/src/b.rs")).unwrap(),
            b"fn bar() {}\n"
        );
    }
}
