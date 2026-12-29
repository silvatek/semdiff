//! The record of a file-level change, including how apply carries it out.

use std::path::Path;

use super::{AddedFile, Change, ChangeLevel, ChangeType, Content, Digest, Scope};

use crate::diff::sha256_hex;
use crate::filesystem::{path_inside, FileSystem};
use crate::semdif::SemdifFields;

/// A file moved to a new path without a content change.
///
/// `hash` is the SHA-256 of those bytes. Apply renames the file only when the
/// bytes still at `from` have that hash. `--ignore-hash` renames it anyway.
pub(crate) struct FileRenamed {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) hash: String,
}

/// The change type of a renamed file.
pub(crate) static FILE_RENAMED_TYPE: ChangeType = ChangeType {
    kind: FileRenamed::KIND,
    level: ChangeLevel::File,
    from: FileRenamed::from,
};

impl FileRenamed {
    /// The semdif type name.
    pub(crate) const KIND: &'static str = "file-renamed";

    /// The renamed file recorded in a semdif.
    ///
    /// `from`, `to`, and `hash` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            change_type: &FILE_RENAMED_TYPE,
            scope,
            from: fields.get_string("from")?,
            to: fields.get_string("to")?,
            hash: fields.get_hash("hash")?,
        }))
    }
}

impl Change for FileRenamed {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("from", &self.from);
        fields.set_string("to", &self.to);
        fields.set_string("hash", &self.hash);
        fields
    }

    fn kind(&self) -> &'static str {
        Self::KIND
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.from, &self.to)
    }

    fn original_path(&self) -> Option<&str> {
        Some(&self.from)
    }

    fn original_hash(&self) -> Option<&str> {
        Some(&self.hash)
    }

    fn relocates_to(&self) -> Option<&str> {
        Some(&self.to)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        fs.rename_file(source, &self.from, &self.to)?;
        Ok(())
    }

    fn changed_file(&self) -> Option<&str> {
        Some(&self.to)
    }
}

/// A file moved to a new path, with its contents compared afterwards.
///
/// `from` is the old path and `to` is the new path. `hash` is the SHA-256 of
/// the bytes still at `from`. Apply renames the file only when those bytes
/// have that hash. The content comparison then edits the file at `to`.
/// `--ignore-hash` renames it anyway.
pub(crate) struct FileMoved {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) hash: String,
}

/// The change type of a moved file.
pub(crate) static FILE_MOVED_TYPE: ChangeType = ChangeType {
    kind: FileMoved::KIND,
    level: ChangeLevel::File,
    from: FileMoved::from,
};

impl FileMoved {
    /// The semdif type name.
    pub(crate) const KIND: &'static str = "file-moved";

    /// The moved file recorded in a semdif.
    ///
    /// `from`, `to`, and `hash` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            change_type: &FILE_MOVED_TYPE,
            scope,
            from: fields.get_string("from")?,
            to: fields.get_string("to")?,
            hash: fields.get_hash("hash")?,
        }))
    }
}

impl Change for FileMoved {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("from", &self.from);
        fields.set_string("to", &self.to);
        fields.set_string("hash", &self.hash);
        fields
    }

    fn kind(&self) -> &'static str {
        Self::KIND
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.from, &self.to)
    }

    fn file_move(&self) -> Option<&FileMoved> {
        Some(self)
    }

    fn original_path(&self) -> Option<&str> {
        Some(&self.from)
    }

    fn original_hash(&self) -> Option<&str> {
        Some(&self.hash)
    }

    fn relocates_to(&self) -> Option<&str> {
        Some(&self.to)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        fs.rename_file(source, &self.from, &self.to)?;
        Ok(())
    }

    fn changed_file(&self) -> Option<&str> {
        Some(&self.to)
    }
}

/// A file removed from the tree.
///
/// `hash` is the SHA-256 of the removed bytes. Apply deletes the file only
/// when its bytes still have that hash. `--ignore-hash` deletes it anyway.
pub(crate) struct FileDeleted {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) path: String,
    pub(crate) hash: String,
}

/// The change type of a deleted file.
pub(crate) static FILE_DELETED_TYPE: ChangeType = ChangeType {
    kind: FileDeleted::KIND,
    level: ChangeLevel::File,
    from: FileDeleted::from,
};

impl FileDeleted {
    /// The semdif type name.
    pub(crate) const KIND: &'static str = "file-deleted";

    /// The deleted file recorded in a semdif.
    ///
    /// `path` and `hash` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            change_type: &FILE_DELETED_TYPE,
            scope,
            path: fields.get_string("path")?,
            hash: fields.get_hash("hash")?,
        }))
    }
}

impl Change for FileDeleted {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("path", &self.path);
        fields.set_string("hash", &self.hash);
        fields
    }

    fn kind(&self) -> &'static str {
        Self::KIND
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.path, "")
    }

    fn original_path(&self) -> Option<&str> {
        Some(&self.path)
    }

    fn original_hash(&self) -> Option<&str> {
        Some(&self.hash)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        fs.delete_file(source, &self.path)?;
        Ok(())
    }

    fn changed_file(&self) -> Option<&str> {
        Some(&self.path)
    }
}

/// A file added to the tree.
///
/// `hash` is the SHA-256 of `contents`. The file is written when those bytes
/// have that hash.
pub(crate) struct FileAdded {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) path: String,
    pub(crate) hash: String,
    pub(crate) contents: Vec<u8>,
}

/// The change type of an added file.
pub(crate) static FILE_ADDED_TYPE: ChangeType = ChangeType {
    kind: FileAdded::KIND,
    level: ChangeLevel::File,
    from: FileAdded::from,
};

impl FileAdded {
    /// The semdif type name.
    pub(crate) const KIND: &'static str = "file-added";

    /// The added file recorded in a semdif.
    ///
    /// `path`, `hash`, `contents`, and `encoding` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            change_type: &FILE_ADDED_TYPE,
            scope,
            path: fields.get_string("path")?,
            hash: fields.get_hash("hash")?,
            contents: fields.get_bytes("contents", "encoding")?,
        }))
    }
}

impl Change for FileAdded {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("path", &self.path);
        fields.set_string("hash", &self.hash);
        fields.set_bytes("contents", &self.contents, "encoding");
        fields
    }

    fn kind(&self) -> &'static str {
        Self::KIND
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.path, "")
    }

    fn added_file(&self) -> Option<&dyn AddedFile> {
        Some(self)
    }

    fn path(&self) -> Option<&str> {
        Some(&self.path)
    }

    fn updated_hash(&self) -> Option<&str> {
        Some(&self.hash)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.path)?;
        require_recorded_hash(&path, &self.contents, &self.hash)?;
        fs.write_file(source, &self.path, &self.contents)?;
        Ok(())
    }

    fn changed_file(&self) -> Option<&str> {
        Some(&self.path)
    }
}

impl AddedFile for FileAdded {
    fn path(&self) -> &str {
        &self.path
    }
}

/// Rejects stored bytes that are not the recorded SHA-256.
fn require_recorded_hash(path: &Path, bytes: &[u8], expected: &str) -> Result<(), String> {
    let actual = sha256_hex(bytes);
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "cannot apply {}: contents do not match the hash",
            path.display()
        ))
    }
}

/// The recorded SHA-256 of a changed file before the edit and after it.
///
/// The old hash is checked before any write. The new hash is checked against
/// the bytes about to be written. A mismatch leaves the file unchanged.
/// `--ignore-hash` skips the old hash.
pub(crate) struct HashCheck {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) original_hash: String,
    pub(crate) updated_hash: String,
}

/// The change type of a hash check.
pub(crate) static HASH_CHECK_TYPE: ChangeType = ChangeType {
    kind: HashCheck::KIND,
    level: ChangeLevel::File,
    from: HashCheck::from,
};

impl HashCheck {
    /// The semdif type name.
    pub(crate) const KIND: &'static str = "hash-check";

    /// The hash check recorded in a semdif.
    ///
    /// `original` and `updated` are that record's digests.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            change_type: &HASH_CHECK_TYPE,
            scope,
            original_hash: fields.get_hash("original")?,
            updated_hash: fields.get_hash("updated")?,
        }))
    }
}

impl Change for HashCheck {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("original", &self.original_hash);
        fields.set_string("updated", &self.updated_hash);
        fields
    }

    fn kind(&self) -> &'static str {
        Self::KIND
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn digest(&self) -> Option<&dyn Digest> {
        Some(self)
    }

    fn updated_hash(&self) -> Option<&str> {
        Some(&self.updated_hash)
    }

    fn original_path(&self) -> Option<&str> {
        Some(self.scope.path())
    }

    fn original_hash(&self) -> Option<&str> {
        Some(Digest::original_hash(self))
    }
}

impl Content for HashCheck {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl Digest for HashCheck {
    fn original_hash(&self) -> &str {
        &self.original_hash
    }

    fn updated_hash(&self) -> &str {
        &self.updated_hash
    }
}

/// The new bytes of a changed file.
///
/// `hash` is the SHA-256 of those bytes. The file is written when they have
/// that hash. A file whose edit is recorded as lines does not carry them.
pub(crate) struct FileChanged {
    pub(crate) change_type: &'static ChangeType,
    pub(crate) scope: Scope,
    pub(crate) hash: String,
    pub(crate) contents: Vec<u8>,
}

/// The change type of a changed file.
pub(crate) static FILE_CHANGED_TYPE: ChangeType = ChangeType {
    kind: FileChanged::KIND,
    level: ChangeLevel::File,
    from: FileChanged::from,
};

impl FileChanged {
    /// The semdif type name.
    pub(crate) const KIND: &'static str = "file-changed";

    /// The changed file recorded in a semdif.
    ///
    /// `hash`, `contents`, and `encoding` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let contents = fields.get_bytes("contents", "encoding")?;
        Ok(Box::new(Self {
            change_type: &FILE_CHANGED_TYPE,
            scope,
            hash: fields.get_hash("hash")?,
            contents,
        }))
    }
}

impl Change for FileChanged {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("hash", &self.hash);
        fields.set_bytes("contents", &self.contents, "encoding");
        fields
    }

    fn kind(&self) -> &'static str {
        Self::KIND
    }

    fn change_type(&self) -> &'static ChangeType {
        self.change_type
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn changed_file(&self) -> Option<&str> {
        Some(self.scope.path())
    }

    fn updated_hash(&self) -> Option<&str> {
        Some(&self.hash)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, self.scope.path())?;
        require_recorded_hash(&path, &self.contents, &self.hash)?;
        fs.write_file(source, self.scope.path(), &self.contents)?;
        Ok(())
    }
}
