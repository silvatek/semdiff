//! The shared shape of every change record.
//!
//! A change record implements [`Change`]. That trait is what every record has:
//! its semdif type, how widely it applies, the details it records, and how it
//! is replayed on its own. [`ChangeList`] holds the changes from one
//! comparison. A record that also edits lines or removes a directory implements
//! that narrower trait and reveals it from [`Change`].
//!
//! Directory changes, file changes, line changes, span changes, and the scope
//! they share live in their own modules. The list that holds the changes does
//! too. Every change names its scope with [`Scope`]. When the line has more
//! than one change of the same kind, the scope is a span on that one line,
//! written `path:line(start-end)`. A rename
//! or an import move that covers several files names the directory instead.

mod changelist;
mod directory;
mod file;
mod line;
mod scope;
mod span;

pub(crate) use changelist::ChangeList;
pub(crate) use directory::{
    DirectoryAdded, DirectoryDeleted, DIRECTORY_ADDED_TYPE, DIRECTORY_DELETED_TYPE,
};
pub(crate) use file::{
    FileAdded, FileChanged, FileDeleted, FileMoved, FileRenamed, HashCheck, FILE_ADDED_TYPE,
    FILE_CHANGED_TYPE, FILE_DELETED_TYPE, FILE_MOVED_TYPE, FILE_RENAMED_TYPE, HASH_CHECK_TYPE,
};
pub(crate) use line::{
    merge_adjacent, promote_named_blocks, whitespace_match_adjustment, LineAdded, LineModified,
    LineRemoved, LINE_ADDED_TYPE, LINE_MODIFIED_TYPE, LINE_REMOVED_TYPE, NAMED_BLOCK_ADDED_TYPE,
    NAMED_BLOCK_REMOVED_TYPE,
};
pub(crate) use scope::Scope;
#[cfg_attr(not(test), allow(unused_imports))]
pub(crate) use scope::ScopeKind;
pub(crate) use span::{
    disambiguate_file, disambiguate_line, merge_identifier_files, merge_identifier_spans,
    merge_import_files, merge_import_spans, ConstantChanged, ExpressionChanged, IdentifierRenamed,
    ImportMoved, SourceText, WhitespaceAdded, WhitespaceRemoved, WordChanged,
    CONSTANT_CHANGED_TYPE, EXPRESSION_CHANGED_TYPE, IDENTIFIER_RENAMED_TYPE, IMPORT_MOVED_TYPE,
    WHITESPACE_ADDED_TYPE, WHITESPACE_REMOVED_TYPE, WORD_CHANGED_TYPE,
};
use std::path::Path;

use crate::apply::LinePlan;
use crate::filesystem::FileSystem;
use crate::semdif::SemdifFields;

/// The part of the source a change describes.
///
/// This is not the scope. A rename limited to a directory is still a span.
/// The HTML writer paints a line as a whole cell and a span as the changed
/// characters. A file or a directory is not painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChangeLevel {
    /// A directory added to or removed from the tree.
    Directory,
    /// A file added, removed, renamed, moved, replaced, or checked as a whole.
    File,
    /// A whole line, including a named block.
    Line,
    /// A piece of a line, including a rename across a directory.
    Span,
}

/// One file and its lines before an edit of those lines.
pub(crate) struct ContentChangeContext<'a> {
    pub(crate) file: &'a Path,
    pub(crate) source_lines: &'a [String],
}

/// What every change has.
///
/// A list of changes holds `Box<dyn Change>`, so a rename, a line edit, and a
/// directory deletion can sit together. A kind reveals the narrower traits it
/// implements. The defaults say that this kind does not.
pub(crate) trait Change {
    /// The semdif type name, such as `line-removed`.
    ///
    /// The record reads this from its change type.
    fn kind(&self) -> &'static str {
        self.change_type().kind
    }

    /// The change type of this record.
    fn change_type(&self) -> &'static ChangeType;

    /// Whether this change is a directory, a file, a line, or a span.
    ///
    /// The record reads this from its change type.
    fn level(&self) -> ChangeLevel {
        self.change_type().level
    }

    /// Whether this change adds, removes, or modifies.
    ///
    /// `1` adds, `-1` removes, and `0` modifies. A kind that adds or removes
    /// says which.
    fn direction(&self) -> i8 {
        0
    }

    /// How widely this change applies.
    ///
    /// A change to one file returns that file. A change that covers several
    /// files returns the directory that limits where it is applied. A change
    /// of the tree itself returns [`ScopeKind::Global`] unless a narrower scope was stored.
    fn scope(&self) -> &Scope;

    /// The file this change names, when it names one file.
    ///
    /// The scope supplies that file. A scope of `.` names no file. A change
    /// that stores its file apart from the scope overrides this.
    fn path(&self) -> Option<&str> {
        let path = self.scope().path();
        if path.is_empty() || path == "." {
            None
        } else {
            Some(path)
        }
    }

    /// The pair used to order changes before they are written.
    ///
    /// A content edit is ordered by its file. A tree change overrides this
    /// when it is ordered by a path in its details.
    fn sort_key(&self) -> (&str, &str) {
        (self.scope().as_str(), "")
    }

    /// The named details of this change.
    ///
    /// The semdif writer adds each one to the record. A detail that does not
    /// apply is left out.
    fn fields(&self) -> SemdifFields;

    /// Writes this change into the tree.
    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        Ok(())
    }

    /// Records this change for one file's new lines.
    fn apply_content(
        &self,
        _plan: &mut LinePlan,
        _context: &ContentChangeContext<'_>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// This change edits lines of its file, when it does.
    fn line_edit(&self) -> Option<&dyn LineEdit> {
        None
    }

    /// The mutable line edit, when merging needs to append to it.
    fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        None
    }

    /// This change is applied with the other edits of its file, when it is.
    fn content(&self) -> Option<&dyn Content> {
        None
    }

    /// The old and new hashes of a changed file, when this change carries them.
    fn digest(&self) -> Option<&dyn Digest> {
        None
    }

    /// The SHA-256 the file has after this change, when the record stores one.
    fn updated_hash(&self) -> Option<&str> {
        None
    }

    /// The path stored as the old file.
    fn original_path(&self) -> Option<&str> {
        None
    }

    /// The old hash stored with that path.
    fn original_hash(&self) -> Option<&str> {
        None
    }

    /// The path this change gives the file, when the path changes.
    fn relocates_to(&self) -> Option<&str> {
        None
    }

    /// The directory this change removes, when it removes one.
    fn removed_directory(&self) -> Option<&dyn RemovedDirectory> {
        None
    }

    /// The file this change adds, when adding that file must wait for a
    /// directory at the same path to be removed.
    fn added_file(&self) -> Option<&dyn AddedFile> {
        None
    }

    /// This change moves a file, when it does.
    ///
    /// The content comparison reads the old bytes at [`FileMoved::from`] and
    /// records the edit at [`FileMoved::to`].
    fn file_move(&self) -> Option<&FileMoved> {
        None
    }

    /// This change renames an identifier, when it does.
    fn identifier_rename(&self) -> Option<IdentifierRename<'_>> {
        None
    }

    /// The original word and the updated word, when this change is one word.
    ///
    /// The texts are the old name and the new name of a matching rename. The
    /// word joins that rename. A word with any other text stays a word change.
    fn word_change(&self) -> Option<(&str, &str)> {
        None
    }

    /// The old piece and the new piece, when this change replaces one span.
    ///
    /// An identifier rename, an import move, a constant change, and an
    /// expression change record both. A line edit records one side, so it
    /// returns none.
    fn replaced_text(&self) -> Option<(&str, &str)> {
        None
    }

    /// The bytes of the old line this change covers, when it records where it starts.
    ///
    /// The pair is the byte offset and the offset just past the old text.
    /// `None` means this change does not record a place on the line.
    fn covered(&self) -> Option<(usize, usize)> {
        None
    }

    /// Tightens this change's scope to the characters it covers on `line`.
    ///
    /// The scope has to be one old line. `line` is that old line. A change
    /// that does not cover a place on the line keeps the line.
    fn limit_to_characters(&mut self, _line: &str) {}

    /// Whether this change's original text occurs more than once on `line`.
    ///
    /// A line that holds more than one copy cannot name the change by the
    /// line alone. Most kinds do not count copies of their text.
    fn text_is_repeated(&self, _line: &str) -> bool {
        false
    }

    /// How many spans widened to this change, including the one kept.
    fn spans(&self) -> usize {
        1
    }

    /// Counts one more span that widened to this change.
    fn increment_spans(&mut self) {}

    /// The category and identifier of a named block, when this change records one.
    fn named_block(&self) -> Option<NamedBlock<'_>> {
        None
    }

    /// Byte ranges of the old piece on this old line of `path`.
    ///
    /// `None` means this change is not a span. An empty list means `line`
    /// does not hold the piece. A line span that must hold the piece, and
    /// does not, is an error. A directory span uses `path` as the file under
    /// that directory.
    fn original_ranges(
        &self,
        _path: &str,
        _line_no: usize,
        _line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        Ok(None)
    }

    /// This change moves an import, when it does.
    fn import_move(&self) -> Option<ImportMove<'_>> {
        None
    }

    /// This change edits `path` when its file batch is applied.
    ///
    /// A content change edits the file it names. A directory-scoped rename
    /// edits every file under that directory.
    fn edits_file(&self, path: &str) -> bool {
        self.content().is_some_and(|item| item.file() == path)
    }

    /// The directory a span rename covers, when the scope names no lines.
    fn directory_scope(&self) -> Option<&str> {
        None
    }

    /// The text this span writes in place of its old ranges.
    ///
    /// A whitespace addition returns the inserted spaces and tabs. A
    /// whitespace removal returns an empty string. A rename, a constant, and
    /// an expression store both pieces in [`Change::replaced_text`] and
    /// return none here.
    fn span_replacement(&self) -> Option<&str> {
        None
    }

    /// More lines for the HTML summary, after the scope.
    ///
    /// A whitespace span names where it starts, and either the inserted text
    /// or how many characters were removed.
    fn summary_note(&self) -> Option<String> {
        None
    }

    /// The file this change counts in the summary, when it names one file.
    ///
    /// A content edit names its file. An added or deleted file names its path.
    /// A rename or a move names the path the file has afterwards. A directory
    /// change and a directory-scoped rename name no file.
    fn changed_file(&self) -> Option<&str> {
        self.content()
            .map(|item| item.file())
            .filter(|file| !file.is_empty())
    }

    /// Lines this change adds.
    ///
    /// A line addition and a named-block addition add lines. Every other kind
    /// adds none.
    fn lines_added(&self) -> usize {
        0
    }

    /// Lines this change removes.
    ///
    /// A line removal and a named-block removal remove lines. Every other kind
    /// removes none.
    fn lines_removed(&self) -> usize {
        0
    }

    /// Whether the dialect understood this change.
    ///
    /// A named block, an identifier rename, an import move, a constant, an
    /// expression, and a span that inserts or deletes spaces do. So does a
    /// line the dialect read as a comment or as whitespace only. A line the
    /// dialect did not read that way, and a file or directory change, do not.
    /// The HTML writer uses this with [`Change::direction`] to choose a
    /// line's color. A span's color follows its direction.
    fn is_semantic(&self) -> bool {
        false
    }
}

/// The names and old lines of one identifier rename.
///
/// `file` is the file the rename already covers. `start` and `end` are the old
/// lines in that file. A rename of one line has the same start and end.
pub(crate) struct IdentifierRename<'a> {
    pub(crate) file: &'a str,
    pub(crate) original_name: &'a str,
    pub(crate) updated_name: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// The category and identifier recorded on a named block.
///
/// `category` is the shared kind, such as `function` or `method`. `name` is
/// the identifier that follows the dialect's keyword.
pub(crate) struct NamedBlock<'a> {
    pub(crate) category: &'a str,
    pub(crate) name: &'a str,
}

/// The path and old lines of one import move.
///
/// `file` is the file the move already covers. `start` and `end` are the old
/// lines in that file. A move of one line has the same start and end. The
/// merge reads the two paths the way an identifier rename reads its names.
pub(crate) struct ImportMove<'a> {
    pub(crate) file: &'a str,
    pub(crate) original_path: &'a str,
    pub(crate) updated_path: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A change applied with the other edits of one file.
///
/// Apply groups these by [`Content::file`], builds the new bytes, checks the
/// new hash, and writes the file once. For a line
/// change, that file is the change's scope. For a span change, the scope names
/// the old lines and the file is their path. A rename whose scope is a
/// directory joins the batch of each file it covers.
pub(crate) trait Content {
    /// The file those edits share.
    fn file(&self) -> &str;
}

/// The old and new SHA-256 hex hashes of one changed file.
pub(crate) trait Digest {
    fn original_hash(&self) -> &str;
    fn updated_hash(&self) -> &str;
}

/// An edit of one or more lines.
///
/// `extend` stays separate unless this kind joins an adjacent run of the same
/// kind. A span change does not.
pub(crate) trait LineEdit {
    /// `old`, then `new`.
    fn position(&self) -> (usize, usize);

    /// Joins `next` onto this edit when the two are one adjacent run.
    fn extend(&mut self, _next: &dyn Change) -> bool {
        false
    }

    /// The first old line and the first new line, when this edit can be joined
    /// to the one before it.
    fn start(&self) -> Option<LineStart> {
        None
    }

    /// The line text a following edit would append, when this edit can merge.
    fn text(&self) -> Option<&str> {
        None
    }

    /// Appends one following line onto this edit.
    ///
    /// The text of a joined run is stored as one string, with a newline between
    /// lines. A kind that does not join, such as a span change, leaves its
    /// text unchanged and returns false.
    fn append_text(&mut self, _text: &str) -> bool {
        false
    }

    /// Whether this edit is a full-line comment.
    ///
    /// The semdif writes `isComment: true` and leaves the attribute out when
    /// this is false. A span change is not a comment change. Adjacent line
    /// edits join only when this flag matches.
    fn is_comment(&self) -> bool {
        false
    }

    /// Whether this edit is insignificant whitespace.
    ///
    /// The semdif writes `isWhitespace: true` and leaves the attribute out when
    /// this is false. A span change leaves this false. A whitespace span is
    /// its own record. Apply replays the line text and does not read this
    /// flag. A line may also be a comment. Adjacent line edits join only when
    /// this flag matches.
    fn is_whitespace(&self) -> bool {
        false
    }
}

/// A directory removed from the tree.
pub(crate) trait RemovedDirectory {
    fn directory(&self) -> &str;
}

/// A file added to the tree.
pub(crate) trait AddedFile {
    fn path(&self) -> &str;
}

/// The first original line and the first updated line of a line edit that can be joined
/// to the one before it.
///
/// The length on each side is known by the change being extended. A removal
/// has an updated length of zero, so `updated` is the line that follows it. An addition
/// has an original length of zero, so `original` is the line it is inserted before.
#[derive(Clone, Copy)]
pub(crate) struct LineStart {
    pub(super) original: usize,
    pub(super) updated: usize,
}

/// One kind of change a semdif can record.
///
/// `kind` is the semdif type name. `level` is whether that kind is a
/// directory, a file, a line, or a span. `from` builds that change from the
/// scope and details of one record.
pub(crate) struct ChangeType {
    pub(crate) kind: &'static str,
    pub(crate) level: ChangeLevel,
    pub(crate) from: fn(Scope, SemdifFields) -> Result<Box<dyn Change>, String>,
}

/// Each kind of change a semdif can record.
const CHANGE_TYPES: &[&ChangeType] = &[
    &FILE_RENAMED_TYPE,
    &FILE_MOVED_TYPE,
    &FILE_DELETED_TYPE,
    &FILE_ADDED_TYPE,
    &HASH_CHECK_TYPE,
    &FILE_CHANGED_TYPE,
    &LINE_ADDED_TYPE,
    &NAMED_BLOCK_ADDED_TYPE,
    &NAMED_BLOCK_REMOVED_TYPE,
    &LINE_REMOVED_TYPE,
    &LINE_MODIFIED_TYPE,
    &IDENTIFIER_RENAMED_TYPE,
    &IMPORT_MOVED_TYPE,
    &CONSTANT_CHANGED_TYPE,
    &EXPRESSION_CHANGED_TYPE,
    &WORD_CHANGED_TYPE,
    &WHITESPACE_ADDED_TYPE,
    &WHITESPACE_REMOVED_TYPE,
    &DIRECTORY_ADDED_TYPE,
    &DIRECTORY_DELETED_TYPE,
];

/// The change type with this semdif name.
pub(crate) fn change_type(kind: &str) -> Option<&'static ChangeType> {
    for change_type in CHANGE_TYPES {
        if change_type.kind == kind {
            return Some(*change_type);
        }
    }
    None
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::path::Path;

    use super::{change_type, Change, ContentChangeContext, Scope, CHANGE_TYPES};
    use crate::apply::LinePlan;
    use crate::filesystem::MemoryFileSystem;
    use crate::semdif::SemdifFields;

    #[test]
    fn an_unknown_kind_has_no_change_type() {
        assert!(change_type("line-comment-added").is_none());
        assert!(change_type("directory-added").is_some());
        assert!(change_type("directory-deleted").is_some());
    }

    /// A SHA-256 hex digest a file record will accept.
    const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    /// The scope and details that build one valid record of `kind`.
    ///
    /// Each kind is built through its own `from`. A kind with no record here
    /// fails the test, so a new change type has to be given one.
    fn record_for(kind: &str) -> (Scope, SemdifFields) {
        let mut fields = SemdifFields::new();
        match kind {
            "directory-added" | "directory-deleted" => {
                fields.set_string("path", "notes");
                (Scope::global(), fields)
            }
            "file-renamed" | "file-moved" => {
                fields.set_string("from", "old.rs");
                fields.set_string("to", "new.rs");
                fields.set_string("hash", HASH);
                (Scope::global(), fields)
            }
            "file-deleted" => {
                fields.set_string("path", "gone.rs");
                fields.set_string("hash", HASH);
                (Scope::global(), fields)
            }
            "file-added" => {
                fields.set_string("path", "added.rs");
                fields.set_string("hash", HASH);
                fields.set_string("contents", "added\n");
                (Scope::global(), fields)
            }
            "hash-check" => {
                fields.set_string("original", HASH);
                fields.set_string("updated", HASH);
                (Scope::file("src/main.rs"), fields)
            }
            "file-changed" => {
                fields.set_string("hash", HASH);
                fields.set_string("contents", "changed\n");
                (Scope::file("src/main.rs"), fields)
            }
            "line-added" => {
                fields.set_line("original", 1);
                fields.set_lines("lines", 1);
                fields.set_line("updated", 1);
                fields.set_string("text", "added");
                (Scope::file("src/main.rs"), fields)
            }
            "named-block-added" => {
                fields.set_line("original", 1);
                fields.set_lines("lines", 1);
                fields.set_line("updated", 1);
                fields.set_string("text", "fn main() {}");
                fields.set_string("category", "function");
                fields.set_string("name", "main");
                (Scope::file("src/main.rs"), fields)
            }
            "named-block-removed" => {
                fields.set_line("original", 1);
                fields.set_lines("lines", -1);
                fields.set_line("updated", 1);
                fields.set_string("text", "fn main() {}");
                fields.set_string("category", "function");
                fields.set_string("name", "main");
                (Scope::file("src/main.rs"), fields)
            }
            "line-removed" => {
                fields.set_line("original", 1);
                fields.set_lines("lines", -1);
                fields.set_line("updated", 1);
                fields.set_string("text", "removed");
                (Scope::file("src/main.rs"), fields)
            }
            "line-modified" => {
                fields.set_line("original", 1);
                fields.set_lines("lines", 0);
                fields.set_line("updated", 1);
                fields.set_string("text", "modified");
                (Scope::file("src/main.rs"), fields)
            }
            "identifier-renamed" => {
                fields.set_string("originalName", "old_name");
                fields.set_string("updatedName", "new_name");
                (Scope::line("src/main.rs", 1), fields)
            }
            "import-moved" => {
                fields.set_string("originalPath", "old.py");
                fields.set_string("updatedPath", "new.py");
                (Scope::line("src/main.rs", 1), fields)
            }
            "constant-changed" => {
                fields.set_line("updated", 1);
                fields.set_string("originalValue", "1");
                fields.set_string("updatedValue", "2");
                (Scope::line("src/main.rs", 1), fields)
            }
            "expression-changed" => {
                fields.set_line("updated", 1);
                fields.set_string("originalText", "a+b");
                fields.set_string("updatedText", "a+c");
                (Scope::line("src/main.rs", 1), fields)
            }
            "word-changed" => {
                fields.set_line("updated", 1);
                fields.set_string("originaltext", "old_word");
                fields.set_string("updatedtext", "new_word");
                (Scope::line("src/main.rs", 1), fields)
            }
            "whitespace-added" => {
                fields.set_line("updated", 1);
                fields.set_number("start", 0);
                fields.set_string("text", " ");
                (Scope::line("src/main.rs", 1), fields)
            }
            "whitespace-removed" => {
                fields.set_line("updated", 1);
                fields.set_number("start", 0);
                fields.set_number("count", 1);
                (Scope::line("src/main.rs", 1), fields)
            }
            other => panic!("no record for {other}"),
        }
    }

    /// Calls every method [`Change`] defines.
    ///
    /// The return values are ignored. A panic fails the test. An error from
    /// apply is not a panic.
    fn call_standard_methods(change: &mut dyn Change) {
        let fs = MemoryFileSystem::new();
        let source = Path::new("tree");
        let source_lines = vec![" old_name from old.py 1 a+b old_word".to_string()];
        let context = ContentChangeContext {
            file: Path::new("src/main.rs"),
            source_lines: &source_lines,
        };
        let mut plan = LinePlan::new();
        let line = source_lines[0].as_str();

        let _ = change.kind();
        let _ = change.change_type();
        let _ = change.level();
        let _ = change.direction();
        let _ = change.scope();
        let _ = change.path();
        let _ = change.sort_key();
        let _ = change.fields();
        let _ = change.apply(&fs, source);
        let _ = change.apply_content(&mut plan, &context);
        let _ = change.line_edit();
        let _ = change.line_edit_mut();
        let _ = change.content();
        let _ = change.digest();
        let _ = change.updated_hash();
        let _ = change.original_path();
        let _ = change.original_hash();
        let _ = change.relocates_to();
        let _ = change.removed_directory();
        let _ = change.added_file();
        let _ = change.file_move();
        let _ = change.identifier_rename();
        let _ = change.word_change();
        let _ = change.replaced_text();
        let _ = change.covered();
        change.limit_to_characters(line);
        let _ = change.text_is_repeated(line);
        let _ = change.spans();
        change.increment_spans();
        let _ = change.named_block();
        let _ = change.original_ranges("src/main.rs", 1, line);
        let _ = change.import_move();
        let _ = change.edits_file("src/main.rs");
        let _ = change.directory_scope();
        let _ = change.span_replacement();
        let _ = change.summary_note();
        let _ = change.changed_file();
        let _ = change.lines_added();
        let _ = change.lines_removed();
        let _ = change.is_semantic();
    }

    /// Each change type builds from a valid record, and every standard method
    /// on that record returns without panicking.
    ///
    /// Rust has no inheritance, so these methods are the shared shape of every
    /// change. The test does not check what a method returns. Other tests
    /// already cover that behavior.
    #[test]
    fn every_change_type_builds_and_answers_the_standard_methods() {
        for change_type in CHANGE_TYPES {
            let (scope, fields) = record_for(change_type.kind);
            let mut change = (change_type.from)(scope, fields).unwrap_or_else(|error| {
                panic!("{} did not build: {error}", change_type.kind);
            });
            call_standard_methods(change.as_mut());
        }
    }
}
