//! The record of a directory-level change, including how apply carries it out.

use std::path::Path;

use super::{Change, ChangeLevel, ChangeType, RemovedDirectory, Scope};

use crate::semdif::SemdifFields;

use crate::filesystem::FileSystem;

/// A directory added to the tree.
///
/// Apply creates the directory.
pub(crate) struct DirectoryAdded {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) path: String,
}

/// A directory deleted from the tree.
///
/// Apply removes the directory. A deletion is a removed directory.
pub(crate) struct DirectoryDeleted {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) path: String,
}

/// The change type of an added directory.
pub(crate) static DIRECTORY_ADDED_TYPE: ChangeType = ChangeType {
    kind: "directory-added",
    level: ChangeLevel::Directory,
    from: DirectoryAdded::from,
};

/// The change type of a deleted directory.
pub(crate) static DIRECTORY_DELETED_TYPE: ChangeType = ChangeType {
    kind: "directory-deleted",
    level: ChangeLevel::Directory,
    from: DirectoryDeleted::from,
};

impl DirectoryAdded {
    /// The added directory recorded in a semdif.
    ///
    /// `path` is that record's detail.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            change_type: &DIRECTORY_ADDED_TYPE,
            scope,
            path: fields.get_string("path")?,
        }))
    }
}

impl DirectoryDeleted {
    /// The deleted directory recorded in a semdif.
    ///
    /// `path` is that record's detail.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            change_type: &DIRECTORY_DELETED_TYPE,
            scope,
            path: fields.get_string("path")?,
        }))
    }
}

impl Change for DirectoryAdded {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("path", &self.path);
        fields
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn direction(&self) -> i8 {
        1
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.path, "")
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        fs.add_directory(source, &self.path)?;
        Ok(())
    }
}

impl Change for DirectoryDeleted {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("path", &self.path);
        fields
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn direction(&self) -> i8 {
        -1
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.path, "")
    }

    fn removed_directory(&self) -> Option<&dyn RemovedDirectory> {
        Some(self)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        fs.remove_directory(source, &self.path)?;
        Ok(())
    }
}

impl RemovedDirectory for DirectoryDeleted {
    fn directory(&self) -> &str {
        &self.path
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::path::Path;

    use super::{DirectoryAdded, DirectoryDeleted, DIRECTORY_ADDED_TYPE, DIRECTORY_DELETED_TYPE};
    use crate::change::{Change, ChangeLevel, ChangeList, Scope};
    use crate::filesystem::{FileSystem, MemoryFileSystem};
    use crate::semdif::{document, parse_changes};

    #[test]
    fn each_kind_keeps_its_scope_path_level_direction_and_sort_key() {
        let updated_directory = DirectoryAdded {
            change_type: &DIRECTORY_ADDED_TYPE,
            scope: Scope::file("src/lib.rs"),
            path: "vacant/nested".to_string(),
        };
        let original_directory = DirectoryDeleted {
            change_type: &DIRECTORY_DELETED_TYPE,
            scope: Scope::directory("notes"),
            path: "vacant/nested".to_string(),
        };

        assert_eq!(updated_directory.scope().as_str(), "src/lib.rs");
        assert_eq!(original_directory.scope().as_str(), "notes");
        assert_eq!(updated_directory.level(), ChangeLevel::Directory);
        assert_eq!(original_directory.level(), ChangeLevel::Directory);
        assert_eq!(updated_directory.sort_key(), ("vacant/nested", ""));
        assert_eq!(original_directory.sort_key(), updated_directory.sort_key());
        assert_eq!(updated_directory.kind(), "directory-added");
        assert_eq!(original_directory.kind(), "directory-deleted");
        assert_eq!(updated_directory.direction(), 1);
        assert_eq!(original_directory.direction(), -1);
        assert!(updated_directory.removed_directory().is_none());
        let removed = original_directory
            .removed_directory()
            .expect("removed directory");
        assert_eq!(removed.directory(), "vacant/nested");

        let mut listed = ChangeList::new();
        listed.add(DirectoryAdded {
            change_type: &DIRECTORY_ADDED_TYPE,
            scope: Scope::global(),
            path: "z".to_string(),
        });
        listed.add(DirectoryDeleted {
            change_type: &DIRECTORY_DELETED_TYPE,
            scope: Scope::global(),
            path: "a".to_string(),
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

        let updated_directory = DirectoryAdded {
            change_type: &DIRECTORY_ADDED_TYPE,
            scope: Scope::global(),
            path: "vacant/nested".to_string(),
        };
        updated_directory.apply(&fs, root).unwrap();
        assert!(fs.is_dir(Path::new("tree/vacant/nested")).unwrap());
        assert!(fs.is_dir(Path::new("tree/gone/nested")).unwrap());
        assert!(fs.is_file(Path::new("tree/gone/note.txt")).unwrap());

        let original_directory = DirectoryDeleted {
            change_type: &DIRECTORY_DELETED_TYPE,
            scope: Scope::global(),
            path: "gone".to_string(),
        };
        assert!(original_directory.apply(&fs, root).is_err());
        assert!(fs.is_dir(Path::new("tree/gone")).unwrap());
        assert!(fs.is_file(Path::new("tree/gone/note.txt")).unwrap());

        let nested = DirectoryDeleted {
            change_type: &DIRECTORY_DELETED_TYPE,
            scope: Scope::global(),
            path: "gone/nested".to_string(),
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
        changes.add(DirectoryAdded {
            change_type: &DIRECTORY_ADDED_TYPE,
            scope: Scope::span("src/main.rs", 4, 1, 2),
            path: "say \"hi\"".to_string(),
        });
        changes.add(DirectoryDeleted {
            change_type: &DIRECTORY_DELETED_TYPE,
            scope: Scope::directory("notes"),
            path: "gone/nested".to_string(),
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
