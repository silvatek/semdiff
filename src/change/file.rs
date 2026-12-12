//! The record of a file-level change, including how apply carries it out.

use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use super::{
    applied_with_its_file, AddedFile, Change, ChangeLevel, Content, Digest, Replacement, Scope,
};

use crate::diff::sha256_hex;
use crate::filesystem::{path_inside, FileSystem};
use crate::semdif::{SemdifFields, BINARY_ENCODING};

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
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Self, String> {
        Ok(Self {
            scope,
            from: fields.get_string("from", "file-renamed")?,
            to: fields.get_string("to", "file-renamed")?,
            hash: fields.get_hash("hash", "file-renamed")?,
        })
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

    fn direction(&self) -> i8 {
        0
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.from, &self.to)
    }

    fn check_recorded_hash(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.from)?;
        let bytes = fs.read(&path)?;
        require_recorded_hash(&path, &bytes, &self.hash)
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
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Self, String> {
        Ok(Self {
            scope,
            from: fields.get_string("from", "file-moved")?,
            to: fields.get_string("to", "file-moved")?,
            hash: fields.get_hash("hash", "file-moved")?,
        })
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

    fn direction(&self) -> i8 {
        0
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

    fn check_recorded_hash(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.from)?;
        let bytes = fs.read(&path)?;
        require_recorded_hash(&path, &bytes, &self.hash)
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
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Self, String> {
        Ok(Self {
            scope,
            path: fields.get_string("path", "file-deleted")?,
            hash: fields.get_hash("hash", "file-deleted")?,
        })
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

    fn direction(&self) -> i8 {
        -1
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn sort_key(&self) -> (&str, &str) {
        (&self.path, "")
    }

    fn check_recorded_hash(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.path)?;
        let bytes = fs.read(&path)?;
        require_recorded_hash(&path, &bytes, &self.hash)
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
    /// `encoding` is present when `contents` is not stored as text.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Self, String> {
        let path = fields.get_string("path", "file-added")?;
        let hash = fields.get_hash("hash", "file-added")?;
        let contents = fields.get_string("contents", "file-added")?;
        let encoding = if fields.contains("encoding") {
            Some(fields.get_string("encoding", "file-added")?)
        } else {
            None
        };
        let contents = match encoding.as_deref() {
            None => contents.into_bytes(),
            Some(BINARY_ENCODING) => STANDARD
                .decode(contents)
                .map_err(|_| format!("file-added contents are not valid {BINARY_ENCODING}"))?,
            Some(other) => return Err(format!("file-added has unsupported encoding {other}")),
        };
        Ok(Self {
            scope,
            path,
            hash,
            contents,
        })
    }
}

impl Change for FileAdded {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_string("path", &self.path);
        fields.set_string("hash", &self.hash);
        match std::str::from_utf8(&self.contents) {
            Ok(contents) => fields.set_string("contents", contents),
            Err(_) => {
                fields.set_string("encoding", BINARY_ENCODING);
                fields.set_string("contents", &STANDARD.encode(&self.contents));
            }
        }
        fields
    }

    fn kind(&self) -> &'static str {
        "file-added"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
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

    fn added_file(&self) -> Option<&dyn AddedFile> {
        Some(self)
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

/// Rejects a tree edit whose bytes are not the recorded SHA-256.
///
/// A deletion, a rename, and a move check the file still in the tree. An
/// addition checks the bytes about to be written. A mismatch leaves the tree
/// unchanged.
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

/// A `file-changed` change.
///
/// One type, and one semdif type name. The change carries either the old and
/// new SHA-256 hashes of a changed file, or the bytes that replace the whole
/// file.
pub(crate) struct FileChanged {
    scope: Scope,
    body: FileChangedBody,
}

enum FileChangedBody {
    Hashes(FileHashes),
    Contents(FileContents),
}

struct FileHashes {
    old_hash: String,
    new_hash: String,
}

struct FileContents(Vec<u8>);

impl FileChanged {
    /// The hashes written for every changed file.
    ///
    /// `scope` is that file.
    pub(crate) fn hashes(scope: Scope, old_hash: String, new_hash: String) -> Self {
        Self {
            scope,
            body: FileChangedBody::Hashes(FileHashes { old_hash, new_hash }),
        }
    }

    /// The bytes that replace a file which has no line edits.
    ///
    /// `scope` is that file.
    pub(crate) fn contents(scope: Scope, contents: Vec<u8>) -> Self {
        Self {
            scope,
            body: FileChangedBody::Contents(FileContents(contents)),
        }
    }

    /// The changed file recorded in a semdif.
    ///
    /// `old` and `new` are the hashes. A replacement records `contents`
    /// instead, and `encoding` when `contents` is not stored as text.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Self, String> {
        if fields.contains("contents") {
            let contents = fields.get_string("contents", "file-changed")?;
            let encoding = if fields.contains("encoding") {
                Some(fields.get_string("encoding", "file-changed")?)
            } else {
                None
            };
            let contents = match encoding.as_deref() {
                None => contents.into_bytes(),
                Some(BINARY_ENCODING) => STANDARD.decode(contents).map_err(|_| {
                    format!("file-changed contents are not valid {BINARY_ENCODING}")
                })?,
                Some(other) => {
                    return Err(format!("file-changed has unsupported encoding {other}"))
                }
            };
            return Ok(Self::contents(scope, contents));
        }
        Ok(Self::hashes(
            scope,
            fields.get_hash("old", "file-changed")?,
            fields.get_hash("new", "file-changed")?,
        ))
    }
}

impl Change for FileChanged {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        match &self.body {
            FileChangedBody::Hashes(hashes) => {
                fields.set_string("old", &hashes.old_hash);
                fields.set_string("new", &hashes.new_hash);
            }
            FileChangedBody::Contents(FileContents(contents)) => {
                match std::str::from_utf8(contents) {
                    Ok(contents) => fields.set_string("contents", contents),
                    Err(_) => {
                        fields.set_string("encoding", BINARY_ENCODING);
                        fields.set_string("contents", &STANDARD.encode(contents));
                    }
                }
            }
        }
        fields
    }

    fn kind(&self) -> &'static str {
        "file-changed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::File
    }

    fn direction(&self) -> i8 {
        0
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn digest(&self) -> Option<&dyn Digest> {
        match &self.body {
            FileChangedBody::Hashes(hashes) => Some(hashes),
            FileChangedBody::Contents(_) => None,
        }
    }

    fn replacement(&self) -> Option<&dyn Replacement> {
        match &self.body {
            FileChangedBody::Contents(contents) => Some(contents),
            FileChangedBody::Hashes(_) => None,
        }
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }
}

impl Content for FileChanged {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl Digest for FileHashes {
    fn old_hash(&self) -> &str {
        &self.old_hash
    }

    fn new_hash(&self) -> &str {
        &self.new_hash
    }
}

impl Replacement for FileContents {
    fn bytes(&self) -> &[u8] {
        &self.0
    }
}
