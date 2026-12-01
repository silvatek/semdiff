//! Every change kind, as one enum.
//!
//! A list stores [`Change`]. Each variant holds the struct for that semdif
//! type. Callers use the methods on [`Change`]. A method that is the same
//! for every kind is written once. A method that differs selects the kind
//! inside that method. A match that names every kind stays at the place
//! that needs a different answer for each one, such as a highlight color.
//!
//! [`each`] lists every variant, once, for the methods every kind has. A new
//! kind is added there, and to each match that has no wildcard. A wildcard
//! is the behavior every other kind shares, so a new kind picks that up
//! without an edit.

use std::path::Path;

use super::{
    AddedFile, ConstantChanged, Content, Digest, DirectoryAdded, DirectoryDeleted,
    ExpressionChanged, FileAdded, FileChanged, FileDeleted, FileMoved, FileRenamed,
    IdentifierRename, IdentifierRenamed, ImportMove, ImportMoved, LineAdded, LineEdit,
    LineModified, LineRemoved, NamedBlock, NamedBlockAdded, NamedBlockRemoved, RemovedDirectory,
    Replacement, Scope, WhitespaceAdded, WhitespaceRemoved,
};
use crate::filesystem::FileSystem;

/// One recorded change.
///
/// The variants are every semdif type, in the order the parser accepts them.
pub(crate) enum Change {
    FileRenamed(FileRenamed),
    FileMoved(FileMoved),
    FileDeleted(FileDeleted),
    FileAdded(FileAdded),
    FileChanged(FileChanged),
    LineAdded(LineAdded),
    NamedBlockAdded(NamedBlockAdded),
    NamedBlockRemoved(NamedBlockRemoved),
    LineRemoved(LineRemoved),
    LineModified(LineModified),
    IdentifierRenamed(IdentifierRenamed),
    ImportMoved(ImportMoved),
    ConstantChanged(ConstantChanged),
    ExpressionChanged(ExpressionChanged),
    WhitespaceAdded(WhitespaceAdded),
    WhitespaceRemoved(WhitespaceRemoved),
    DirectoryAdded(DirectoryAdded),
    DirectoryDeleted(DirectoryDeleted),
}

/// Calls one method on whichever kind `change` holds.
///
/// Every variant is named. `kind`, `scope`, `write_details`, and `apply`
/// differ for each kind, and each kind implements them, so this is the one
/// list those four methods share.
macro_rules! each {
    ($change:expr, |$inner:ident| $body:expr) => {
        match $change {
            Change::FileRenamed($inner) => $body,
            Change::FileMoved($inner) => $body,
            Change::FileDeleted($inner) => $body,
            Change::FileAdded($inner) => $body,
            Change::FileChanged($inner) => $body,
            Change::LineAdded($inner) => $body,
            Change::NamedBlockAdded($inner) => $body,
            Change::NamedBlockRemoved($inner) => $body,
            Change::LineRemoved($inner) => $body,
            Change::LineModified($inner) => $body,
            Change::IdentifierRenamed($inner) => $body,
            Change::ImportMoved($inner) => $body,
            Change::ConstantChanged($inner) => $body,
            Change::ExpressionChanged($inner) => $body,
            Change::WhitespaceAdded($inner) => $body,
            Change::WhitespaceRemoved($inner) => $body,
            Change::DirectoryAdded($inner) => $body,
            Change::DirectoryDeleted($inner) => $body,
        }
    };
}

impl From<FileRenamed> for Change {
    fn from(inner: FileRenamed) -> Self {
        Change::FileRenamed(inner)
    }
}

impl From<FileMoved> for Change {
    fn from(inner: FileMoved) -> Self {
        Change::FileMoved(inner)
    }
}

impl From<FileDeleted> for Change {
    fn from(inner: FileDeleted) -> Self {
        Change::FileDeleted(inner)
    }
}

impl From<FileAdded> for Change {
    fn from(inner: FileAdded) -> Self {
        Change::FileAdded(inner)
    }
}

impl From<FileChanged> for Change {
    fn from(inner: FileChanged) -> Self {
        Change::FileChanged(inner)
    }
}

impl From<LineAdded> for Change {
    fn from(inner: LineAdded) -> Self {
        Change::LineAdded(inner)
    }
}

impl From<NamedBlockAdded> for Change {
    fn from(inner: NamedBlockAdded) -> Self {
        Change::NamedBlockAdded(inner)
    }
}

impl From<NamedBlockRemoved> for Change {
    fn from(inner: NamedBlockRemoved) -> Self {
        Change::NamedBlockRemoved(inner)
    }
}

impl From<LineRemoved> for Change {
    fn from(inner: LineRemoved) -> Self {
        Change::LineRemoved(inner)
    }
}

impl From<LineModified> for Change {
    fn from(inner: LineModified) -> Self {
        Change::LineModified(inner)
    }
}

impl From<IdentifierRenamed> for Change {
    fn from(inner: IdentifierRenamed) -> Self {
        Change::IdentifierRenamed(inner)
    }
}

impl From<ImportMoved> for Change {
    fn from(inner: ImportMoved) -> Self {
        Change::ImportMoved(inner)
    }
}

impl From<ConstantChanged> for Change {
    fn from(inner: ConstantChanged) -> Self {
        Change::ConstantChanged(inner)
    }
}

impl From<ExpressionChanged> for Change {
    fn from(inner: ExpressionChanged) -> Self {
        Change::ExpressionChanged(inner)
    }
}

impl From<WhitespaceAdded> for Change {
    fn from(inner: WhitespaceAdded) -> Self {
        Change::WhitespaceAdded(inner)
    }
}

impl From<WhitespaceRemoved> for Change {
    fn from(inner: WhitespaceRemoved) -> Self {
        Change::WhitespaceRemoved(inner)
    }
}

impl From<DirectoryAdded> for Change {
    fn from(inner: DirectoryAdded) -> Self {
        Change::DirectoryAdded(inner)
    }
}

impl From<DirectoryDeleted> for Change {
    fn from(inner: DirectoryDeleted) -> Self {
        Change::DirectoryDeleted(inner)
    }
}

impl Change {
    /// The semdif type name, such as `line-removed`.
    pub(crate) fn kind(&self) -> &'static str {
        each!(self, |inner| inner.kind())
    }

    /// How widely this change applies.
    ///
    /// A change to one file returns that file. A change that covers several
    /// files returns the directory that limits where it is applied. A change
    /// of the tree itself returns [`ScopeKind::Global`](super::ScopeKind::Global)
    /// unless a narrower scope was stored.
    pub(crate) fn scope(&self) -> &Scope {
        each!(self, |inner| inner.scope())
    }

    /// The pair used to order changes before they are written.
    ///
    /// A content edit is ordered by its file. A rename, a move, an added or
    /// deleted file, and a directory change are ordered by a path in their
    /// details.
    pub(crate) fn sort_key(&self) -> (&str, &str) {
        if let Some(key) = self.detail_sort_key() {
            return key;
        }
        (self.scope().as_str(), "")
    }

    /// Writes the detail lines, under a `details` key the driver already opened.
    pub(crate) fn write_details(&self, document: &mut String) {
        each!(self, |inner| inner.write_details(document));
    }

    /// Replays this change on its own.
    ///
    /// A content edit is replayed with the other edits of its file, so that
    /// kind reports that instead of changing anything.
    pub(crate) fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        each!(self, |inner| inner.apply(fs, source))
    }

    /// Confirms a recorded hash before [`Change::apply`].
    ///
    /// An added, deleted, or renamed file records the SHA-256 of its bytes.
    /// A mismatch is an error, so apply leaves the tree unchanged. A change
    /// with no hash succeeds. `--ignore-hash` skips this check and applies
    /// the change anyway.
    pub(crate) fn check_recorded_hash(
        &self,
        fs: &dyn FileSystem,
        source: &Path,
    ) -> Result<(), String> {
        match self {
            Change::FileRenamed(inner) => inner.check_recorded_hash(fs, source),
            Change::FileMoved(inner) => inner.check_recorded_hash(fs, source),
            Change::FileDeleted(inner) => inner.check_recorded_hash(fs, source),
            Change::FileAdded(inner) => inner.check_recorded_hash(fs, source),
            _ => Ok(()),
        }
    }

    /// This change edits lines of its file, when it does.
    ///
    /// A line edit and a span edit do. A file or directory change does not.
    /// A new kind is named here, so a kind that edits lines is not left out.
    pub(crate) fn line_edit(&self) -> Option<&dyn LineEdit> {
        match self {
            Change::LineAdded(inner) => Some(inner),
            Change::NamedBlockAdded(inner) => Some(inner),
            Change::NamedBlockRemoved(inner) => Some(inner),
            Change::LineRemoved(inner) => Some(inner),
            Change::LineModified(inner) => Some(inner),
            Change::IdentifierRenamed(inner) => Some(inner),
            Change::ImportMoved(inner) => Some(inner),
            Change::ConstantChanged(inner) => Some(inner),
            Change::ExpressionChanged(inner) => Some(inner),
            Change::WhitespaceAdded(inner) => Some(inner),
            Change::WhitespaceRemoved(inner) => Some(inner),
            Change::FileRenamed(_)
            | Change::FileMoved(_)
            | Change::FileDeleted(_)
            | Change::FileAdded(_)
            | Change::FileChanged(_)
            | Change::DirectoryAdded(_)
            | Change::DirectoryDeleted(_) => None,
        }
    }

    /// The mutable line edit, when merging needs to append to it.
    ///
    /// Only a whole-line addition, removal, modification, or named block
    /// joins with the next record. A span does not.
    pub(crate) fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        match self {
            Change::LineAdded(inner) => Some(inner),
            Change::NamedBlockAdded(inner) => Some(inner),
            Change::NamedBlockRemoved(inner) => Some(inner),
            Change::LineRemoved(inner) => Some(inner),
            Change::LineModified(inner) => Some(inner),
            Change::FileRenamed(_)
            | Change::FileMoved(_)
            | Change::FileDeleted(_)
            | Change::FileAdded(_)
            | Change::FileChanged(_)
            | Change::IdentifierRenamed(_)
            | Change::ImportMoved(_)
            | Change::ConstantChanged(_)
            | Change::ExpressionChanged(_)
            | Change::WhitespaceAdded(_)
            | Change::WhitespaceRemoved(_)
            | Change::DirectoryAdded(_)
            | Change::DirectoryDeleted(_) => None,
        }
    }

    /// This change is applied with the other edits of its file, when it is.
    ///
    /// A directory-scoped rename or import move names no file content. A new
    /// kind is named here, so that distinction is not lost.
    pub(crate) fn content(&self) -> Option<&dyn Content> {
        match self {
            Change::LineAdded(inner) => Some(inner),
            Change::NamedBlockAdded(inner) => Some(inner),
            Change::NamedBlockRemoved(inner) => Some(inner),
            Change::LineRemoved(inner) => Some(inner),
            Change::LineModified(inner) => Some(inner),
            Change::ConstantChanged(inner) => Some(inner),
            Change::ExpressionChanged(inner) => Some(inner),
            Change::WhitespaceAdded(inner) => Some(inner),
            Change::WhitespaceRemoved(inner) => Some(inner),
            Change::FileChanged(inner) => Some(inner),
            Change::IdentifierRenamed(inner) => inner.content(),
            Change::ImportMoved(inner) => inner.content(),
            Change::FileRenamed(_)
            | Change::FileMoved(_)
            | Change::FileDeleted(_)
            | Change::FileAdded(_)
            | Change::DirectoryAdded(_)
            | Change::DirectoryDeleted(_) => None,
        }
    }

    /// The old and new hashes of a changed file, when this change carries them.
    pub(crate) fn digest(&self) -> Option<&dyn Digest> {
        if let Change::FileChanged(inner) = self {
            inner.digest()
        } else {
            None
        }
    }

    /// The bytes that replace a whole file, when this change carries them.
    pub(crate) fn replacement(&self) -> Option<&dyn Replacement> {
        if let Change::FileChanged(inner) = self {
            inner.replacement()
        } else {
            None
        }
    }

    /// The directory this change removes, when it removes one.
    pub(crate) fn removed_directory(&self) -> Option<&dyn RemovedDirectory> {
        if let Change::DirectoryDeleted(inner) = self {
            Some(inner)
        } else {
            None
        }
    }

    /// The file this change adds, when adding that file must wait for a
    /// directory at the same path to be removed.
    pub(crate) fn added_file(&self) -> Option<&dyn AddedFile> {
        if let Change::FileAdded(inner) = self {
            Some(inner)
        } else {
            None
        }
    }

    /// This change moves a file, when it does.
    ///
    /// The content comparison reads the old bytes at [`FileMoved::from`] and
    /// records the edit at [`FileMoved::to`].
    pub(crate) fn file_move(&self) -> Option<&FileMoved> {
        if let Change::FileMoved(inner) = self {
            Some(inner)
        } else {
            None
        }
    }

    /// This change renames an identifier, when it does.
    pub(crate) fn identifier_rename(&self) -> Option<IdentifierRename<'_>> {
        if let Change::IdentifierRenamed(inner) = self {
            inner.identifier_rename()
        } else {
            None
        }
    }

    /// The old piece and the new piece, when this change replaces one span.
    ///
    /// An identifier rename, a constant change, and an expression change
    /// record both. A line edit records one side, so it returns none.
    pub(crate) fn replaced_text(&self) -> Option<(&str, &str)> {
        match self {
            Change::IdentifierRenamed(inner) => inner.replaced_text(),
            Change::ConstantChanged(inner) => inner.replaced_text(),
            Change::ExpressionChanged(inner) => inner.replaced_text(),
            _ => None,
        }
    }

    /// The category and identifier of a named block, when this change records one.
    pub(crate) fn named_block(&self) -> Option<NamedBlock<'_>> {
        match self {
            Change::NamedBlockAdded(inner) => inner.named_block(),
            Change::NamedBlockRemoved(inner) => inner.named_block(),
            _ => None,
        }
    }

    /// Byte ranges of the old piece on this old line.
    ///
    /// `None` means this change is not a span. An empty list means `line` is
    /// inside a multi-line span and does not hold the piece. A line that must
    /// hold the piece, and does not, is an error.
    pub(crate) fn old_ranges(
        &self,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        match self {
            Change::IdentifierRenamed(inner) => inner.old_ranges(line_no, line),
            Change::ConstantChanged(inner) => inner.old_ranges(line_no, line),
            Change::ExpressionChanged(inner) => inner.old_ranges(line_no, line),
            Change::WhitespaceAdded(inner) => inner.old_ranges(line_no, line),
            Change::WhitespaceRemoved(inner) => inner.old_ranges(line_no, line),
            _ => Ok(None),
        }
    }

    /// This change moves an import, when it does.
    pub(crate) fn import_move(&self) -> Option<ImportMove<'_>> {
        if let Change::ImportMoved(inner) = self {
            inner.import_move()
        } else {
            None
        }
    }

    /// This change edits `path` when its file batch is applied.
    ///
    /// A content change edits the file it names. A directory-scoped rename
    /// or import move edits every file under that directory. A new kind is
    /// named here, so a directory scope is not treated as a single file.
    pub(crate) fn edits_file(&self, path: &str) -> bool {
        match self {
            Change::IdentifierRenamed(inner) => inner.edits_file(path),
            Change::ImportMoved(inner) => inner.edits_file(path),
            Change::LineAdded(inner) => inner.file() == path,
            Change::NamedBlockAdded(inner) => inner.file() == path,
            Change::NamedBlockRemoved(inner) => inner.file() == path,
            Change::LineRemoved(inner) => inner.file() == path,
            Change::LineModified(inner) => inner.file() == path,
            Change::ConstantChanged(inner) => inner.file() == path,
            Change::ExpressionChanged(inner) => inner.file() == path,
            Change::WhitespaceAdded(inner) => inner.file() == path,
            Change::WhitespaceRemoved(inner) => inner.file() == path,
            Change::FileChanged(inner) => inner.file() == path,
            Change::FileRenamed(_)
            | Change::FileMoved(_)
            | Change::FileDeleted(_)
            | Change::FileAdded(_)
            | Change::DirectoryAdded(_)
            | Change::DirectoryDeleted(_) => false,
        }
    }

    /// The directory a span rename covers, when the scope names no lines.
    pub(crate) fn directory_scope(&self) -> Option<&str> {
        match self {
            Change::IdentifierRenamed(inner) => inner.directory_scope(),
            Change::ImportMoved(inner) => inner.directory_scope(),
            _ => None,
        }
    }

    /// The text this span writes in place of its old ranges.
    ///
    /// A whitespace addition returns the inserted spaces and tabs. A
    /// whitespace removal returns an empty string. A rename, a constant, and
    /// an expression store both pieces in [`Change::replaced_text`] and
    /// return none here.
    pub(crate) fn span_replacement(&self) -> Option<&str> {
        match self {
            Change::WhitespaceAdded(inner) => inner.span_replacement(),
            Change::WhitespaceRemoved(inner) => inner.span_replacement(),
            _ => None,
        }
    }

    /// More lines for the HTML summary, after the scope.
    ///
    /// A whitespace span names where it starts, and either the inserted text
    /// or how many characters were removed.
    pub(crate) fn summary_note(&self) -> Option<String> {
        match self {
            Change::WhitespaceAdded(inner) => inner.summary_note(),
            Change::WhitespaceRemoved(inner) => inner.summary_note(),
            _ => None,
        }
    }

    /// The file this change counts in the summary, when it names one file.
    ///
    /// A content edit names its file. An added or deleted file names its path.
    /// A rename or a move names the path the file has afterwards. A directory
    /// change and a directory-scoped rename name no file. A new kind is named
    /// here.
    pub(crate) fn changed_file(&self) -> Option<&str> {
        let file = match self {
            Change::FileRenamed(inner) => inner.changed_file(),
            Change::FileMoved(inner) => inner.changed_file(),
            Change::FileDeleted(inner) => inner.changed_file(),
            Change::FileAdded(inner) => inner.changed_file(),
            Change::LineAdded(inner) => Some(inner.file()),
            Change::NamedBlockAdded(inner) => Some(inner.file()),
            Change::NamedBlockRemoved(inner) => Some(inner.file()),
            Change::LineRemoved(inner) => Some(inner.file()),
            Change::LineModified(inner) => Some(inner.file()),
            Change::ConstantChanged(inner) => Some(inner.file()),
            Change::ExpressionChanged(inner) => Some(inner.file()),
            Change::WhitespaceAdded(inner) => Some(inner.file()),
            Change::WhitespaceRemoved(inner) => Some(inner.file()),
            Change::FileChanged(inner) => Some(inner.file()),
            Change::IdentifierRenamed(inner) => inner.content().map(|item| item.file()),
            Change::ImportMoved(inner) => inner.content().map(|item| item.file()),
            Change::DirectoryAdded(_) | Change::DirectoryDeleted(_) => None,
        };
        file.filter(|name| !name.is_empty())
    }

    /// Lines this change adds.
    ///
    /// A line addition and a named-block addition add the line count already
    /// stored on the record. Every other kind adds none.
    pub(crate) fn lines_added(&self) -> usize {
        match self {
            Change::LineAdded(inner) => inner.lines_added(),
            Change::NamedBlockAdded(inner) => inner.lines_added(),
            _ => 0,
        }
    }

    /// Lines this change removes.
    ///
    /// A line removal and a named-block removal remove the line count already
    /// stored on the record. Every other kind removes none.
    pub(crate) fn lines_removed(&self) -> usize {
        match self {
            Change::LineRemoved(inner) => inner.lines_removed(),
            Change::NamedBlockRemoved(inner) => inner.lines_removed(),
            _ => 0,
        }
    }

    /// The sort pair of a change ordered by a path in its details.
    ///
    /// `None` means the change is ordered by its scope. A new kind takes that
    /// order until it is named here.
    fn detail_sort_key(&self) -> Option<(&str, &str)> {
        match self {
            Change::FileRenamed(inner) => Some(inner.sort_key()),
            Change::FileMoved(inner) => Some(inner.sort_key()),
            Change::FileDeleted(inner) => Some(inner.sort_key()),
            Change::FileAdded(inner) => Some(inner.sort_key()),
            Change::DirectoryAdded(inner) => Some(inner.sort_key()),
            Change::DirectoryDeleted(inner) => Some(inner.sort_key()),
            _ => None,
        }
    }
}
