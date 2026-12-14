//! The record of a file-level change, including how apply carries it out.

use std::path::Path;

use super::{AddedFile, Change, ChangeLevel, Content, Digest, Scope};

use crate::diff::sha256_hex;
use crate::filesystem::{path_inside, FileSystem};
use crate::semdif::SemdifFields;

/// A file moved to a new path without a content change.
///
/// `hash` is the SHA-256 of those bytes. Apply renames the file only when the
/// bytes still at `from` have that hash. `--ignore-hash` renames it anyway.
pub(crate) struct FileRenamed {
    pub(crate) scope: Scope,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) hash: String,
}

impl FileRenamed {
    /// The renamed file recorded in a semdif.
    ///
    /// `from`, `to`, and `hash` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            scope,
            from: fields.get_string("from", "file-renamed")?,
            to: fields.get_string("to", "file-renamed")?,
            hash: fields.get_hash("hash", "file-renamed")?,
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
        "file-renamed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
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
    pub(crate) scope: Scope,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) hash: String,
}

impl FileMoved {
    /// The moved file recorded in a semdif.
    ///
    /// `from`, `to`, and `hash` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            scope,
            from: fields.get_string("from", "file-moved")?,
            to: fields.get_string("to", "file-moved")?,
            hash: fields.get_hash("hash", "file-moved")?,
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
        "file-moved"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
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
    pub(crate) scope: Scope,
    pub(crate) path: String,
    pub(crate) hash: String,
}

impl FileDeleted {
    /// The deleted file recorded in a semdif.
    ///
    /// `path` and `hash` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            scope,
            path: fields.get_string("path", "file-deleted")?,
            hash: fields.get_hash("hash", "file-deleted")?,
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
        "file-deleted"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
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
/// `hash` is the SHA-256 of `contents`. Apply writes the file only when those
/// bytes have that hash. `--ignore-hash` writes them anyway.
pub(crate) struct FileAdded {
    pub(crate) scope: Scope,
    pub(crate) path: String,
    pub(crate) hash: String,
    pub(crate) contents: Vec<u8>,
}

impl FileAdded {
    /// The added file recorded in a semdif.
    ///
    /// `path`, `hash`, `contents`, and `encoding` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            scope,
            path: fields.get_string("path", "file-added")?,
            hash: fields.get_hash("hash", "file-added")?,
            contents: fields.get_bytes("contents", "encoding", "file-added")?,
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
        "file-added"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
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

    fn check_recorded_hash(&self, _fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.path)?;
        require_recorded_hash(&path, &self.contents, &self.hash)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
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
///
/// An addition or a changed file checks the bytes about to be written. A
/// mismatch leaves the tree unchanged.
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
    pub(crate) scope: Scope,
    pub(crate) original_hash: String,
    pub(crate) updated_hash: String,
}

impl HashCheck {
    /// The hash check recorded in a semdif.
    ///
    /// `old` and `new` are that record's digests.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self {
            scope,
            original_hash: fields.get_hash("old", "hash-check")?,
            updated_hash: fields.get_hash("new", "hash-check")?,
        }))
    }
}

impl Change for HashCheck {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("old", &self.original_hash);
        fields.set_string("new", &self.updated_hash);
        fields
    }

    fn kind(&self) -> &'static str {
        "hash-check"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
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
        Some(self.old_hash())
    }
}

impl Content for HashCheck {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl Digest for HashCheck {
    fn old_hash(&self) -> &str {
        &self.original_hash
    }

    fn new_hash(&self) -> &str {
        &self.updated_hash
    }
}

/// The new bytes of a changed file.
///
/// `hash` is the SHA-256 of those bytes. Apply writes the file only when
/// the bytes have that hash. `--ignore-hash` writes them anyway. A file
/// whose edit is recorded as lines does not carry them.
pub(crate) struct FileChanged {
    pub(crate) scope: Scope,
    pub(crate) hash: String,
    pub(crate) contents: Vec<u8>,
}

impl FileChanged {
    /// The changed file recorded in a semdif.
    ///
    /// `hash`, `contents`, and `encoding` are that record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let contents = fields.get_bytes("contents", "encoding", "file-changed")?;
        Ok(Box::new(Self {
            scope,
            hash: fields.get_hash("hash", "file-changed")?,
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
        "file-changed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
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

    fn check_recorded_hash(&self, _fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, self.scope.path())?;
        require_recorded_hash(&path, &self.contents, &self.hash)
    }

    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        fs.write_file(source, self.scope.path(), &self.contents)?;
        Ok(())
    }
}
