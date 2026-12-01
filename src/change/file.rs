//! The record of a file-level change, including how apply carries it out.

use std::path::Path;

use super::{
    applied_with_its_file, AddedFile, Change, ChangeLevel, Content, Digest, Replacement, Scope,
};

use crate::diff::sha256_hex;
use crate::filesystem::{path_inside, FileSystem};
use crate::semdif::{write_detail, write_file_contents};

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

impl Change for FileRenamed {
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

    fn write_details(&self, document: &mut String) {
        write_detail(document, "from", &self.from);
        write_detail(document, "to", &self.to);
        write_detail(document, "hash", &self.hash);
    }

    fn check_recorded_hash(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.from)?;
        let bytes = fs
            .read(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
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

impl Change for FileMoved {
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

    fn write_details(&self, document: &mut String) {
        write_detail(document, "from", &self.from);
        write_detail(document, "to", &self.to);
        write_detail(document, "hash", &self.hash);
    }

    fn check_recorded_hash(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.from)?;
        let bytes = fs
            .read(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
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

impl Change for FileDeleted {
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

    fn write_details(&self, document: &mut String) {
        write_detail(document, "path", &self.path);
        write_detail(document, "hash", &self.hash);
    }

    fn check_recorded_hash(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        let path = path_inside(source, &self.path)?;
        let bytes = fs
            .read(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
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

impl Change for FileAdded {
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

    fn write_details(&self, document: &mut String) {
        write_detail(document, "path", &self.path);
        write_detail(document, "hash", &self.hash);
        write_file_contents(document, &self.contents);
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
}

impl Change for FileChanged {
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

    fn write_details(&self, document: &mut String) {
        match &self.body {
            FileChangedBody::Hashes(hashes) => {
                write_detail(document, "old", &hashes.old_hash);
                write_detail(document, "new", &hashes.new_hash);
            }
            FileChangedBody::Contents(contents) => {
                write_file_contents(document, &contents.0);
            }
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
