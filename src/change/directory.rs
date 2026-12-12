//! The record of a directory-level change, including how apply carries it out.

use std::path::Path;

use super::{Change, ChangeLevel, RemovedDirectory, Scope};

use crate::filesystem::FileSystem;
use crate::semdif::SemdifFields;

/// A directory added to the tree or deleted from it.
///
/// `directory-added` and `directory-deleted` both build this record. The scope
/// and the path are the same either way. An addition creates the directory.
/// A deletion removes it. Only a deletion is a removed directory.
pub(crate) struct DirectoryChange {
    scope: Scope,
    path: String,
    change: Operation,
}

/// What is done to the directory.
enum Operation {
    Added,
    Deleted,
}

use Operation::{Added, Deleted};

impl DirectoryChange {
    /// A directory that was added.
    pub(crate) fn added(scope: Scope, path: String) -> Self {
        Self {
            scope,
            path,
            change: Added,
        }
    }

    /// A directory that was deleted.
    pub(crate) fn deleted(scope: Scope, path: String) -> Self {
        Self {
            scope,
            path,
            change: Deleted,
        }
    }

    /// The added directory recorded in a semdif.
    ///
    /// `path` is that record's detail.
    pub(crate) fn from_added(
        scope: Scope,
        fields: SemdifFields,
    ) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self::added(
            scope,
            fields.get_string("path", "directory-added")?,
        )))
    }

    /// The deleted directory recorded in a semdif.
    ///
    /// `path` is that record's detail.
    pub(crate) fn from_deleted(
        scope: Scope,
        fields: SemdifFields,
    ) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self::deleted(
            scope,
            fields.get_string("path", "directory-deleted")?,
        )))
    }
}

impl Change for DirectoryChange {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("path", &self.path);
        fields
    }

    fn kind(&self) -> &'static str {
        match self.change {
            Added => "directory-added",
            Deleted => "directory-deleted",
        }
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Directory
    }

    fn direction(&self) -> i8 {
        match self.change {
            Added => 1,
            Deleted => -1,
        }
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.path, "")
    }

    fn removed_directory(&self) -> Option<&dyn RemovedDirectory> {
        match self.change {
            Deleted => Some(self),
            Added => None,
        }
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        match self.change {
            Added => fs.add_directory(source, &self.path)?,
            Deleted => fs.remove_directory(source, &self.path)?,
        }
        Ok(())
    }
}

impl RemovedDirectory for DirectoryChange {
    fn directory(&self) -> &str {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::DirectoryChange;
    use crate::change::{Change, ChangeLevel, ChangeList, Scope};
    use crate::filesystem::{FileSystem, MemoryFileSystem};
    use crate::semdif::{document, parse_changes};

    #[test]
    fn the_record_keeps_each_kind_and_shares_scope_path_level_and_sort_key() {
        let updated_directory =
            DirectoryChange::added(Scope::file("src/lib.rs"), "vacant/nested".to_string());
        let original_directory =
            DirectoryChange::deleted(Scope::directory("notes"), "vacant/nested".to_string());
        let records = [updated_directory, original_directory];

        assert_eq!(records[0].scope().as_str(), "src/lib.rs");
        assert_eq!(records[1].scope().as_str(), "notes");
        assert_eq!(records[0].level(), ChangeLevel::Directory);
        assert_eq!(records[1].level(), ChangeLevel::Directory);
        assert_eq!(records[0].sort_key(), ("vacant/nested", ""));
        assert_eq!(records[1].sort_key(), records[0].sort_key());
        assert_eq!(records[0].kind(), "directory-added");
        assert_eq!(records[1].kind(), "directory-deleted");
        assert_eq!(records[0].direction(), 1);
        assert_eq!(records[1].direction(), -1);
        assert!(records[0].removed_directory().is_none());
        let removed = records[1].removed_directory().expect("removed directory");
        assert_eq!(removed.directory(), "vacant/nested");

        let mut listed = ChangeList::new();
        listed.add(DirectoryChange::added(Scope::global(), "z".to_string()));
        listed.add(DirectoryChange::deleted(Scope::global(), "a".to_string()));
        listed.sort();
        assert_eq!(listed[0].kind(), "directory-deleted");
        assert_eq!(listed[0].sort_key(), ("a", ""));
        assert_eq!(listed[1].kind(), "directory-added");
        assert_eq!(listed[1].sort_key(), ("z", ""));
    }

    #[test]
    fn adding_creates_the_directory_and_deleting_removes_an_empty_one() {
        let fs = MemoryFileSystem::new();
        let root = Path::new("tree");
        fs.create_dir(Path::new("tree/gone/nested")).unwrap();
        fs.write(Path::new("tree/gone/note.txt"), b"inside\n")
            .unwrap();

        let updated_directory =
            DirectoryChange::added(Scope::global(), "vacant/nested".to_string());
        updated_directory.apply(&fs, root).unwrap();
        assert!(fs.is_dir(Path::new("tree/vacant/nested")).unwrap());
        assert!(fs.is_dir(Path::new("tree/gone/nested")).unwrap());
        assert!(fs.is_file(Path::new("tree/gone/note.txt")).unwrap());

        let original_directory = DirectoryChange::deleted(Scope::global(), "gone".to_string());
        assert!(original_directory.apply(&fs, root).is_err());
        assert!(fs.is_dir(Path::new("tree/gone")).unwrap());
        assert!(fs.is_file(Path::new("tree/gone/note.txt")).unwrap());

        let nested = DirectoryChange::deleted(Scope::global(), "gone/nested".to_string());
        nested.apply(&fs, root).unwrap();
        assert!(!fs.is_dir(Path::new("tree/gone/nested")).unwrap());
        assert!(fs.is_dir(Path::new("tree/gone")).unwrap());
        assert!(fs.is_file(Path::new("tree/gone/note.txt")).unwrap());

        fs.remove_file(Path::new("tree/gone/note.txt")).unwrap();
        original_directory.apply(&fs, root).unwrap();
        assert!(!fs.is_dir(Path::new("tree/gone")).unwrap());
        assert!(fs.is_dir(Path::new("tree/vacant/nested")).unwrap());
    }

    #[test]
    fn both_kinds_keep_their_semdif_names() {
        let mut changes = ChangeList::new();
        changes.add(DirectoryChange::added(
            Scope::span("src/main.rs", 4, 1, 2),
            "say \"hi\"".to_string(),
        ));
        changes.add(DirectoryChange::deleted(
            Scope::directory("notes"),
            "gone/nested".to_string(),
        ));

        let text = document(&changes);
        let recorded = text.split_once("changes:\n").expect("changes").1;
        assert_eq!(
            recorded,
            "  - type: directory-added\n    scope: \"src/main.rs:4(1-2)\"\n    details:\n      path: \"say \\\"hi\\\"\"\n  - type: directory-deleted\n    scope: \"notes\"\n    details:\n      path: \"gone/nested\"\n"
        );

        let parsed = parse_changes(&text).expect("directory changes");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].kind(), "directory-added");
        assert_eq!(parsed[0].direction(), 1);
        assert_eq!(parsed[0].level(), ChangeLevel::Directory);
        assert_eq!(parsed[0].scope().as_str(), "src/main.rs:4(1-2)");
        assert_eq!(parsed[0].sort_key(), ("say \"hi\"", ""));
        assert!(parsed[0].removed_directory().is_none());
        assert_eq!(parsed[1].kind(), "directory-deleted");
        assert_eq!(parsed[1].direction(), -1);
        assert_eq!(parsed[1].level(), ChangeLevel::Directory);
        assert_eq!(parsed[1].scope().as_str(), "notes");
        assert_eq!(parsed[1].sort_key(), ("gone/nested", ""));
        let removed = parsed[1].removed_directory().expect("removed directory");
        assert_eq!(removed.directory(), "gone/nested");

        let fs = MemoryFileSystem::new();
        fs.create_dir(Path::new("tree/gone/nested")).unwrap();
        parsed[1].apply(&fs, Path::new("tree")).unwrap();
        parsed[0].apply(&fs, Path::new("tree")).unwrap();
        assert!(!fs.is_dir(Path::new("tree/gone/nested")).unwrap());
        assert!(fs.is_dir(Path::new("tree/gone")).unwrap());
        assert!(fs.is_dir(Path::new("tree/say \"hi\"")).unwrap());
    }
}
