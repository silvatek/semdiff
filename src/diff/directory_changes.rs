//! Identifying and classifying changes at the directory level.

use std::collections::BTreeSet;

use crate::change::{ChangeList, DirectoryChange, Operation, Scope};

/// Directories added or removed between the two sources.
///
/// A directory that exists only on the right, and holds no files, was added.
/// A directory that exists only on the left was removed, including one that
/// becomes empty because its files moved or were deleted. Removals come first,
/// nested directories before their parents, so a directory is empty when it is
/// removed. Additions follow, parents before their children.
pub(crate) fn directory_changes(
    left_dirs: &[String],
    right_dirs: &[String],
    right_files: &[String],
) -> ChangeList {
    let left_names: BTreeSet<_> = left_dirs.iter().collect();
    let right_names: BTreeSet<_> = right_dirs.iter().collect();
    let mut removed: Vec<_> = left_dirs
        .iter()
        .filter(|path| !right_names.contains(path))
        .cloned()
        .collect();
    removed.sort_by(|left, right| {
        directory_depth(right)
            .cmp(&directory_depth(left))
            .then(right.cmp(left))
    });
    let mut added: Vec<_> = right_dirs
        .iter()
        .filter(|path| !left_names.contains(path) && !contains_file(path, right_files))
        .cloned()
        .collect();
    added.sort_by(|left, right| {
        directory_depth(left)
            .cmp(&directory_depth(right))
            .then(left.cmp(right))
    });

    let mut changes = ChangeList::new();
    for path in removed {
        changes.add(DirectoryChange {
            change_type: DirectoryChange::change_type_for(Operation::Deleted),
            scope: Scope::global(),
            path,
            operation: Operation::Deleted,
        });
    }
    for path in added {
        changes.add(DirectoryChange {
            change_type: DirectoryChange::change_type_for(Operation::Added),
            scope: Scope::global(),
            path,
            operation: Operation::Added,
        });
    }
    changes
}

/// Puts a file that replaces a removed directory after that directory is removed.
///
/// The file cannot be written while its path is still a directory. Deleting the
/// files inside, then the directory, leaves the path free for the new file.
pub(crate) fn place_replacement_files(changes: &mut ChangeList) {
    let mut removed = BTreeSet::new();
    for change in &*changes {
        if let Some(dir) = change.removed_directory() {
            removed.insert(dir.directory().to_string());
        }
    }
    let mut replacements = Vec::new();
    for index in 0..changes.len() {
        if changes[index]
            .added_file()
            .is_some_and(|file| removed.contains(file.path()))
        {
            replacements.push(index);
        }
    }
    // Each earlier replacement has already moved to the end, which shifts
    // this index left by one for each of those moves.
    for (nth, index) in replacements.into_iter().enumerate() {
        let from = index - nth;
        let to = changes.len() - 1;
        if from != to {
            changes.move_change(from, to);
        }
    }
}

fn directory_depth(path: &str) -> usize {
    path.matches('/').count()
}

fn contains_file(directory: &str, files: &[String]) -> bool {
    let prefix = format!("{directory}/");
    files
        .iter()
        .any(|path| path.starts_with(&prefix) && !keeps_the_directory(path))
}

/// Whether `path` exists only so git keeps its directory.
///
/// Git does not store an empty directory. A `.gitkeep` file holds one in the
/// samples. The file is still added or removed, but it does not stop that
/// directory from being added on its own.
fn keeps_the_directory(path: &str) -> bool {
    path.rsplit('/').next() == Some(".gitkeep")
}
