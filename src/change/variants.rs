//! Every change kind, as one enum.
//!
//! A list stores [`Change`]. Each variant holds the struct for that semdif
//! type. [`ChangeClass`] is the same list without the fields, so a match can
//! name every kind. Adding a kind means adding it here, and then to each
//! match on [`ChangeClass`].

use std::path::Path;

use super::{
    AddedFile, ConstantChanged, Content, Digest, DirectoryAdded, DirectoryDeleted,
    ExpressionChanged, FileAdded, FileChanged, FileDeleted, FileMoved, FileRenamed,
    IdentifierRename, IdentifierRenamed, ImportMove, ImportMoved, LineAdded, LineEdit,
    LineModified, LineRemoved, NamedBlock, NamedBlockAdded, NamedBlockRemoved, Record,
    RemovedDirectory, Replacement, Scope, WhitespaceAdded, WhitespaceRemoved,
};
use crate::filesystem::FileSystem;

/// One recorded change.
///
/// The variants are every semdif type, in the order the parser accepts them.
/// [`Change::class`] pairs each variant with its [`ChangeClass`].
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

/// The semdif type of a change, without its fields.
///
/// A match names every kind. File and line passes use this when they treat
/// some kinds one way and the rest another way.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangeClass {
    FileRenamed,
    FileMoved,
    FileDeleted,
    FileAdded,
    FileChanged,
    LineAdded,
    NamedBlockAdded,
    NamedBlockRemoved,
    LineRemoved,
    LineModified,
    IdentifierRenamed,
    ImportMoved,
    ConstantChanged,
    ExpressionChanged,
    WhitespaceAdded,
    WhitespaceRemoved,
    DirectoryAdded,
    DirectoryDeleted,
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
    /// The class of this change.
    ///
    /// This is the match that pairs a variant with its class. A new variant
    /// is named here.
    pub(crate) fn class(&self) -> ChangeClass {
        match self {
            Change::FileRenamed(_) => ChangeClass::FileRenamed,
            Change::FileMoved(_) => ChangeClass::FileMoved,
            Change::FileDeleted(_) => ChangeClass::FileDeleted,
            Change::FileAdded(_) => ChangeClass::FileAdded,
            Change::FileChanged(_) => ChangeClass::FileChanged,
            Change::LineAdded(_) => ChangeClass::LineAdded,
            Change::NamedBlockAdded(_) => ChangeClass::NamedBlockAdded,
            Change::NamedBlockRemoved(_) => ChangeClass::NamedBlockRemoved,
            Change::LineRemoved(_) => ChangeClass::LineRemoved,
            Change::LineModified(_) => ChangeClass::LineModified,
            Change::IdentifierRenamed(_) => ChangeClass::IdentifierRenamed,
            Change::ImportMoved(_) => ChangeClass::ImportMoved,
            Change::ConstantChanged(_) => ChangeClass::ConstantChanged,
            Change::ExpressionChanged(_) => ChangeClass::ExpressionChanged,
            Change::WhitespaceAdded(_) => ChangeClass::WhitespaceAdded,
            Change::WhitespaceRemoved(_) => ChangeClass::WhitespaceRemoved,
            Change::DirectoryAdded(_) => ChangeClass::DirectoryAdded,
            Change::DirectoryDeleted(_) => ChangeClass::DirectoryDeleted,
        }
    }

    /// The semdif type name, such as `line-removed`.
    pub(crate) fn kind(&self) -> &'static str {
        self.as_record().kind()
    }

    /// How widely this change applies.
    pub(crate) fn scope(&self) -> &Scope {
        self.as_record().scope()
    }

    /// The pair used to order changes before they are written.
    pub(crate) fn sort_key(&self) -> (&str, &str) {
        self.as_record().sort_key()
    }

    /// Writes the detail lines, under a `details` key the driver already opened.
    pub(crate) fn write_details(&self, document: &mut String) {
        self.as_record().write_details(document);
    }

    /// Replays this change on its own.
    ///
    /// A content edit is replayed with the other edits of its file, so that
    /// kind reports that instead of changing anything.
    pub(crate) fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String> {
        self.as_record().apply(fs, source)
    }

    /// Confirms a recorded hash before [`Change::apply`].
    pub(crate) fn check_recorded_hash(
        &self,
        fs: &dyn FileSystem,
        source: &Path,
    ) -> Result<(), String> {
        self.as_record().check_recorded_hash(fs, source)
    }

    /// This change edits lines of its file, when it does.
    pub(crate) fn line_edit(&self) -> Option<&dyn LineEdit> {
        self.as_record().line_edit()
    }

    /// The mutable line edit, when merging needs to append to it.
    pub(crate) fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        self.as_record_mut().line_edit_mut()
    }

    /// This change is applied with the other edits of its file, when it is.
    pub(crate) fn content(&self) -> Option<&dyn Content> {
        self.as_record().content()
    }

    /// The old and new hashes of a changed file, when this change carries them.
    pub(crate) fn digest(&self) -> Option<&dyn Digest> {
        self.as_record().digest()
    }

    /// The bytes that replace a whole file, when this change carries them.
    pub(crate) fn replacement(&self) -> Option<&dyn Replacement> {
        self.as_record().replacement()
    }

    /// The directory this change removes, when it removes one.
    pub(crate) fn removed_directory(&self) -> Option<&dyn RemovedDirectory> {
        self.as_record().removed_directory()
    }

    /// The file this change adds, when adding that file must wait for a
    /// directory at the same path to be removed.
    pub(crate) fn added_file(&self) -> Option<&dyn AddedFile> {
        self.as_record().added_file()
    }

    /// This change moves a file, when it does.
    pub(crate) fn file_move(&self) -> Option<&FileMoved> {
        self.as_record().file_move()
    }

    /// This change renames an identifier, when it does.
    pub(crate) fn identifier_rename(&self) -> Option<IdentifierRename<'_>> {
        self.as_record().identifier_rename()
    }

    /// The old piece and the new piece, when this change replaces one span.
    pub(crate) fn replaced_text(&self) -> Option<(&str, &str)> {
        self.as_record().replaced_text()
    }

    /// The category and identifier of a named block, when this change records one.
    pub(crate) fn named_block(&self) -> Option<NamedBlock<'_>> {
        self.as_record().named_block()
    }

    /// Byte ranges of the old piece on this old line.
    pub(crate) fn old_ranges(
        &self,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        self.as_record().old_ranges(line_no, line)
    }

    /// This change moves an import, when it does.
    pub(crate) fn import_move(&self) -> Option<ImportMove<'_>> {
        self.as_record().import_move()
    }

    /// This change edits `path` when its file batch is applied.
    pub(crate) fn edits_file(&self, path: &str) -> bool {
        self.as_record().edits_file(path)
    }

    /// The directory a span rename covers, when the scope names no lines.
    pub(crate) fn directory_scope(&self) -> Option<&str> {
        self.as_record().directory_scope()
    }

    /// The text this span writes in place of its old ranges.
    pub(crate) fn span_replacement(&self) -> Option<&str> {
        self.as_record().span_replacement()
    }

    /// More lines for the HTML summary, after the scope.
    pub(crate) fn summary_note(&self) -> Option<String> {
        self.as_record().summary_note()
    }

    /// The file this change counts in the summary, when it names one file.
    pub(crate) fn changed_file(&self) -> Option<&str> {
        self.as_record().changed_file()
    }

    /// Lines this change adds.
    pub(crate) fn lines_added(&self) -> usize {
        self.as_record().lines_added()
    }

    /// Lines this change removes.
    pub(crate) fn lines_removed(&self) -> usize {
        self.as_record().lines_removed()
    }

    /// The kind's own record.
    ///
    /// Every variant is named. A new kind is added to this match.
    fn as_record(&self) -> &dyn Record {
        match self {
            Change::FileRenamed(inner) => inner,
            Change::FileMoved(inner) => inner,
            Change::FileDeleted(inner) => inner,
            Change::FileAdded(inner) => inner,
            Change::FileChanged(inner) => inner,
            Change::LineAdded(inner) => inner,
            Change::NamedBlockAdded(inner) => inner,
            Change::NamedBlockRemoved(inner) => inner,
            Change::LineRemoved(inner) => inner,
            Change::LineModified(inner) => inner,
            Change::IdentifierRenamed(inner) => inner,
            Change::ImportMoved(inner) => inner,
            Change::ConstantChanged(inner) => inner,
            Change::ExpressionChanged(inner) => inner,
            Change::WhitespaceAdded(inner) => inner,
            Change::WhitespaceRemoved(inner) => inner,
            Change::DirectoryAdded(inner) => inner,
            Change::DirectoryDeleted(inner) => inner,
        }
    }

    /// The kind's own record, for a pass that appends to a line edit.
    fn as_record_mut(&mut self) -> &mut dyn Record {
        match self {
            Change::FileRenamed(inner) => inner,
            Change::FileMoved(inner) => inner,
            Change::FileDeleted(inner) => inner,
            Change::FileAdded(inner) => inner,
            Change::FileChanged(inner) => inner,
            Change::LineAdded(inner) => inner,
            Change::NamedBlockAdded(inner) => inner,
            Change::NamedBlockRemoved(inner) => inner,
            Change::LineRemoved(inner) => inner,
            Change::LineModified(inner) => inner,
            Change::IdentifierRenamed(inner) => inner,
            Change::ImportMoved(inner) => inner,
            Change::ConstantChanged(inner) => inner,
            Change::ExpressionChanged(inner) => inner,
            Change::WhitespaceAdded(inner) => inner,
            Change::WhitespaceRemoved(inner) => inner,
            Change::DirectoryAdded(inner) => inner,
            Change::DirectoryDeleted(inner) => inner,
        }
    }
}
