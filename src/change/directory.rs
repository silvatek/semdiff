//! The record of a directory-level change, including how apply carries it out.

use std::path::Path;

use super::{Change, ChangeLevel, ChangeType, RemovedDirectory, Scope};

use crate::semdif::SemdifFields;

use crate::filesystem::FileSystem;

/// A directory added to the tree or deleted from it.
///
/// `directory-added` and `directory-deleted` both build this record. The scope
/// and the path are the same either way. An addition creates the directory.
/// A deletion removes it. Only a deletion is a removed directory.
pub(crate) struct DirectoryChange {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) path: String,
    /// Whether the directory was added or deleted.
    pub(crate) operation: Operation,
}

/// What is done to the directory.
pub(crate) enum Operation {
    /// The directory was added.
    Added,
    /// The directory was deleted.
    Deleted,
}

use Operation::{Added, Deleted};

/// The change type of an added directory.
pub(crate) static DIRECTORY_ADDED_TYPE: ChangeType = ChangeType {
    kind: DirectoryChange::ADDED_KIND,
    level: ChangeLevel::Directory,
    from: directory_added,
};

/// The change type of a deleted directory.
pub(crate) static DIRECTORY_DELETED_TYPE: ChangeType = ChangeType {
    kind: DirectoryChange::DELETED_KIND,
    level: ChangeLevel::Directory,
    from: directory_deleted,
};

impl DirectoryChange {
    /// The semdif type name of an added directory.
    pub(crate) const ADDED_KIND: &'static str = "directory-added";

    /// The semdif type name of a deleted directory.
    pub(crate) const DELETED_KIND: &'static str = "directory-deleted";

    /// The change type of an added or deleted directory.
    pub(crate) fn change_type_for(operation: Operation) -> &'static ChangeType {
        match operation {
            Added => &DIRECTORY_ADDED_TYPE,
            Deleted => &DIRECTORY_DELETED_TYPE,
        }
    }

    /// The directory recorded in a semdif.
    ///
    /// `path` is that record's detail. `kind` is `directory-added` or
    /// `directory-deleted`, and it sets the operation.
    pub(crate) fn from(
        scope: Scope,
        fields: SemdifFields,
        kind: &str,
    ) -> Result<Box<dyn Change>, String> {
        let path = fields.get_string("path")?;
        let (operation, change_type) = match kind {
            Self::ADDED_KIND => (Added, &DIRECTORY_ADDED_TYPE),
            Self::DELETED_KIND => (Deleted, &DIRECTORY_DELETED_TYPE),
            _ => return Err(format!("unknown change type {kind}")),
        };
        Ok(Box::new(Self {
            change_type,
            scope,
            path,
            operation,
        }))
    }
}

/// An added directory recorded in a semdif.
fn directory_added(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
    DirectoryChange::from(scope, fields, DirectoryChange::ADDED_KIND)
}

/// A deleted directory recorded in a semdif.
fn directory_deleted(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
    DirectoryChange::from(scope, fields, DirectoryChange::DELETED_KIND)
}

impl Change for DirectoryChange {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("path", &self.path);
        fields
    }

    fn kind(&self) -> &'static str {
        match self.operation {
            Added => Self::ADDED_KIND,
            Deleted => Self::DELETED_KIND,
        }
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn direction(&self) -> i8 {
        match self.operation {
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
        match self.operation {
            Deleted => Some(self),
            Added => None,
        }
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        match self.operation {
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
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::path::Path;

    use super::{DirectoryChange, Operation};
    use crate::change::{Change, ChangeLevel, ChangeList, Scope};
    use crate::filesystem::{FileSystem, MemoryFileSystem};
    use crate::semdif::{document, parse_changes};
    use Operation::{Added, Deleted};

    #[test]
    fn the_record_keeps_each_kind_and_shares_scope_path_level_and_sort_key() {
        let updated_directory = DirectoryChange {
            change_type: DirectoryChange::change_type_for(Added),
            scope: Scope::file("src/lib.rs"),
            path: "vacant/nested".to_string(),
            operation: Added,
        };
        let original_directory = DirectoryChange {
            change_type: DirectoryChange::change_type_for(Deleted),
            scope: Scope::directory("notes"),
            path: "vacant/nested".to_string(),
            operation: Deleted,
        };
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
        listed.add(DirectoryChange {
            change_type: DirectoryChange::change_type_for(Added),
            scope: Scope::global(),
            path: "z".to_string(),
            operation: Added,
        });
        listed.add(DirectoryChange {
            change_type: DirectoryChange::change_type_for(Deleted),
            scope: Scope::global(),
            path: "a".to_string(),
            operation: Deleted,
        });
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

        let updated_directory = DirectoryChange {
            change_type: DirectoryChange::change_type_for(Added),
            scope: Scope::global(),
            path: "vacant/nested".to_string(),
            operation: Added,
        };
        updated_directory.apply(&fs, root).unwrap();
        assert!(fs.is_dir(Path::new("tree/vacant/nested")).unwrap());
        assert!(fs.is_dir(Path::new("tree/gone/nested")).unwrap());
        assert!(fs.is_file(Path::new("tree/gone/note.txt")).unwrap());

        let original_directory = DirectoryChange {
            change_type: DirectoryChange::change_type_for(Deleted),
            scope: Scope::global(),
            path: "gone".to_string(),
            operation: Deleted,
        };
        assert!(original_directory.apply(&fs, root).is_err());
        assert!(fs.is_dir(Path::new("tree/gone")).unwrap());
        assert!(fs.is_file(Path::new("tree/gone/note.txt")).unwrap());

        let nested = DirectoryChange {
            change_type: DirectoryChange::change_type_for(Deleted),
            scope: Scope::global(),
            path: "gone/nested".to_string(),
            operation: Deleted,
        };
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
        changes.add(DirectoryChange {
            change_type: DirectoryChange::change_type_for(Added),
            scope: Scope::span("src/main.rs", 4, 1, 2),
            path: "say \"hi\"".to_string(),
            operation: Added,
        });
        changes.add(DirectoryChange {
            change_type: DirectoryChange::change_type_for(Deleted),
            scope: Scope::directory("notes"),
            path: "gone/nested".to_string(),
            operation: Deleted,
        });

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
