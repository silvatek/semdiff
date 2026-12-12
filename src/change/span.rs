//! The record of a span-level change, including how such records combine and how
//! apply carries one out. A span is a changed sequence within a line.
//!
//! Directory, file, and line changes each have their own scope rules. A span
//! change names one old line, written `path:line`, or a run of old lines,
//! written `path:start-end`. When a line scope would not say which text
//! changed, the scope is a span, written `path:line(start-end)`. That includes
//! more than one change of the same kind, and one change whose text is
//! repeated. A span is one line. It is not a range of lines.
//! The path is the file apply edits. An identifier
//! rename is the first span change. An import move uses the same scope. A
//! constant, an expression, a word, and a whitespace span name one old line.
//! A word change records one word that cannot be an identifier, and whether
//! that word sits in a string or a comment. A word whose original text and
//! updated text are a rename's old name and new name joins that rename when
//! the renames are merged. A word with no such rename stays a word change. A
//! rename or an import move of one name across files drops the line numbers
//! and names the directory that covers those files. A whitespace addition
//! records the inserted spaces and tabs. A whitespace removal records how
//! many characters were deleted. A later conversion between tabs and spaces
//! can use the same line and the same starting character.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{
    applied_with_its_file, Change, ChangeLevel, Content, IdentifierRename, ImportMove, LineEdit,
    LinePlan, Scope,
};

use crate::dialect::dialect_for_path;
use crate::diff::import_line::{import_occurrence, import_range};
use crate::diff::span_changes::constant::{
    boolean_matches, integer_matches, is_boolean, is_integer,
};
use crate::diff::span_changes::identifier::{name_ranges, occurrence_count};
use crate::diff::span_changes::text_ranges;
use crate::diff::span_changes::whitespace::only_ascii_blank;
use crate::filesystem::FileSystem;
use crate::semdif::SemdifFields;
use crate::Strings;

/// An identifier rename on one or more old lines, or across the files in a directory.
///
/// The scope is the one the record was given. Apply edits the file it names
/// and replaces the old name on those lines. `new_line` is that line in the
/// new file when the record has one. A merged run does not record it, because
/// the lines do not share one new line number. A directory scope names the
/// directory that covers every file in the rename, and apply replaces the
/// name in each of those files. `position`, when set, is the byte offset
/// where the old name starts on that one old line. A directory and a run of
/// lines have none. `spans` counts the spans that widened to this rename,
/// including the one kept.
pub(crate) struct IdentifierRenamed {
    scope: Scope,
    new_line: Option<usize>,
    oldname: String,
    newname: String,
    position: Option<usize>,
    spans: usize,
}

impl IdentifierRenamed {
    /// A rename of one identifier on the old line named by `scope`.
    ///
    /// `new` is that line's number in the new file. `position` is the byte
    /// offset where the old name starts on that line.
    pub(crate) fn new(
        scope: Scope,
        new: usize,
        oldname: String,
        newname: String,
        position: usize,
    ) -> Self {
        Self::recorded(scope, Some(new), oldname, newname, Some(position))
    }

    /// A rename of one name within `scope`.
    ///
    /// `new` is the line in the new file when the record has one. `position`
    /// is the byte offset of the old name on that line, when it was measured.
    pub(crate) fn recorded(
        scope: Scope,
        new: Option<usize>,
        oldname: String,
        newname: String,
        position: Option<usize>,
    ) -> Self {
        Self {
            scope,
            new_line: new,
            oldname,
            newname,
            position,
            spans: 1,
        }
    }

    /// A rename of one name in every file under `scope`.
    ///
    /// The scope is a directory, or `.` for the whole tree. It records no line
    /// numbers.
    pub(crate) fn directory(scope: Scope, oldname: String, newname: String) -> Self {
        Self::recorded(scope, None, oldname, newname, None)
    }

    fn merged(scope: Scope, oldname: String, newname: String) -> Self {
        Self::recorded(scope, None, oldname, newname, None)
    }

    /// The renamed identifier recorded in a semdif.
    ///
    /// `new`, when the record has one, `oldname`, and `newname` are that
    /// record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self::recorded(
            scope,
            fields.get_optional_line("new", "identifier-renamed")?,
            fields.get_string("oldname", "identifier-renamed")?,
            fields.get_string("newname", "identifier-renamed")?,
            None,
        )))
    }
}

impl Change for IdentifierRenamed {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        if let Some(new_line) = self.new_line {
            fields.set_line("new", new_line);
        }
        fields.set_string("oldname", &self.oldname);
        fields.set_string("newname", &self.newname);
        fields
    }

    fn kind(&self) -> &'static str {
        "identifier-renamed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Span
    }

    fn direction(&self) -> i8 {
        0
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        lines_of(&self.scope).map(|_| self as &dyn Content)
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

    fn identifier_rename(&self) -> Option<IdentifierRename<'_>> {
        let scope = lines_of(&self.scope)?;
        Some(IdentifierRename {
            file: scope.path(),
            oldname: &self.oldname,
            newname: &self.newname,
            start: scope.start(),
            end: scope.end(),
        })
    }

    fn replaced_text(&self) -> Option<(&str, &str)> {
        Some((&self.oldname, &self.newname))
    }

    fn covered(&self) -> Option<(usize, usize)> {
        covered_text(self.position?, &self.oldname)
    }

    fn limit_to_characters(&mut self, line: &str) {
        let Some(position) = self.position else {
            return;
        };
        if lines_of(&self.scope).is_none() {
            return;
        }
        limit_placed_scope(&mut self.scope, line, position, &self.oldname);
    }

    fn spans(&self) -> usize {
        self.spans
    }

    fn increment_spans(&mut self) {
        self.spans += 1;
    }

    fn old_ranges(
        &self,
        path: &str,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        let (file, single) = match lines_of(&self.scope) {
            Some(scope) => (scope.path(), scope.is_single()),
            None => (path, false),
        };
        if let Some(scope) = lines_of(&self.scope) {
            if let Some(range) = bytes_named(scope, line, &self.oldname).map_err(|reason| {
                format!(
                    "cannot rename {} on line {line_no} in {}: {reason}",
                    self.oldname,
                    scope.path()
                )
            })? {
                return Ok(Some(vec![range]));
            }
        }
        let ranges = name_ranges(file, line, &self.oldname).map_err(|message| {
            format!(
                "cannot rename {} on line {line_no} in {file}: {message}",
                self.oldname
            )
        })?;
        if single && ranges.len() != 1 {
            return Err(format!(
                "cannot rename {} on line {line_no} in {file}: {} does not occur once",
                self.oldname, self.oldname
            ));
        }
        Ok(Some(ranges))
    }

    fn edits_file(&self, path: &str) -> bool {
        match self.scope.directory_path() {
            Some(directory) => covers(directory, path),
            None => self.scope.path() == path,
        }
    }

    fn directory_scope(&self) -> Option<&str> {
        self.scope.directory_path()
    }
}

impl Content for IdentifierRenamed {
    fn file(&self) -> &str {
        match lines_of(&self.scope) {
            Some(scope) => scope.path(),
            None => "",
        }
    }
}

impl LineEdit for IdentifierRenamed {
    fn position(&self) -> (usize, usize) {
        match lines_of(&self.scope) {
            Some(scope) => {
                let old = scope.start();
                (old, self.new_line.unwrap_or(old))
            }
            None => (0, 0),
        }
    }

    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        if lines_of(&self.scope).is_none() {
            self.rebuild_directory(file, source_lines, plan)
        } else {
            self.rebuild_lines(file, &self.scope, source_lines, plan)
        }
    }
}

impl IdentifierRenamed {
    /// Replaces the old name on each line of one file under a directory scope.
    ///
    /// A file with no dialect is left alone. A line that does not contain the
    /// name is left alone. Each occurrence is a substitution, so another edit
    /// of the same line still applies.
    fn rebuild_directory(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let path = file.to_string_lossy();
        if dialect_for_path(&path).is_none() {
            return Ok(());
        }
        for line_no in 1..=source_lines.len() {
            substitute_name(
                plan,
                file,
                line_no,
                &path,
                &source_lines[line_no - 1],
                &self.oldname,
                &self.newname,
            )?;
        }
        Ok(())
    }

    /// Replaces the old name on the old lines named by a line span.
    fn rebuild_lines(
        &self,
        file: &Path,
        scope: &Scope,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let start = scope.start();
        let end = scope.end();
        if start == 0 || end < start || end > source_lines.len() {
            return Err(format!(
                "line {start}-{end} is outside {} which has {} lines",
                file.display(),
                source_lines.len()
            ));
        }
        if let Some((from, to)) = bytes_named(scope, &source_lines[start - 1], &self.oldname)
            .map_err(|reason| {
                format!(
                    "cannot rename {} on line {start} in {}: {reason}",
                    self.oldname,
                    file.display()
                )
            })?
        {
            return plan.substitute(file, start, from, to, self.newname.clone());
        }
        if scope.is_single() {
            let count = substitute_name(
                plan,
                file,
                start,
                scope.path(),
                &source_lines[start - 1],
                &self.oldname,
                &self.newname,
            )?;
            if count != 1 {
                return Err(format!(
                    "cannot rename {} on line {start} in {}: {} does not occur once",
                    self.oldname,
                    file.display(),
                    self.oldname
                ));
            }
            return Ok(());
        }
        let mut found = false;
        for line_no in start..=end {
            let count = substitute_name(
                plan,
                file,
                line_no,
                scope.path(),
                &source_lines[line_no - 1],
                &self.oldname,
                &self.newname,
            )?;
            if count > 0 {
                found = true;
            }
        }
        if !found {
            return Err(format!(
                "cannot rename {} on lines {start}-{end} in {}: {} does not occur",
                self.oldname,
                file.display(),
                self.oldname
            ));
        }
        Ok(())
    }
}

/// An import whose path moved on one or more old lines, or across the files in a directory.
///
/// A line that would otherwise be a line modification is this change when both
/// copies start with one of the dialect's import keywords and replacing the
/// old path produces the new line. The scope is the one the record was given.
/// Apply edits the file it names and replaces the import path on those lines.
/// `new_line` is that line in the new file when the record has one. A merged
/// run does not record it, because the lines do not share one new line number.
/// A directory scope names the directory that covers every file in the move,
/// and apply replaces the import path in each of those files. `position`, when
/// set, is the byte offset where the path starts on the old line. `spans`
/// counts the spans that widened to this move, including the one kept.
pub(crate) struct ImportMoved {
    scope: Scope,
    new_line: Option<usize>,
    old_path: String,
    new_path: String,
    position: Option<usize>,
    spans: usize,
}

impl ImportMoved {
    /// A move of one import on the old line named by `scope`.
    ///
    /// `new` is that line's number in the new file.
    pub(crate) fn new(scope: Scope, new: usize, old_path: String, new_path: String) -> Self {
        Self::recorded(scope, Some(new), old_path, new_path)
    }

    /// A move of one import within `scope`.
    ///
    /// `new` is the line in the new file when the record has one.
    pub(crate) fn recorded(
        scope: Scope,
        new: Option<usize>,
        old_path: String,
        new_path: String,
    ) -> Self {
        Self {
            scope,
            new_line: new,
            old_path,
            new_path,
            position: None,
            spans: 1,
        }
    }

    /// The byte offset where this path starts on the old line.
    pub(crate) fn starting_at(mut self, position: usize) -> Self {
        self.position = Some(position);
        self
    }

    /// A move of one import in every file under `scope`.
    ///
    /// The scope is a directory, or `.` for the whole tree. It records no line
    /// numbers.
    pub(crate) fn directory(scope: Scope, old_path: String, new_path: String) -> Self {
        Self::recorded(scope, None, old_path, new_path)
    }

    fn merged(scope: Scope, old_path: String, new_path: String) -> Self {
        Self::recorded(scope, None, old_path, new_path)
    }

    /// The moved import recorded in a semdif.
    ///
    /// `new`, when the record has one, `oldPath`, and `newPath` are that
    /// record's details.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        Ok(Box::new(Self::recorded(
            scope,
            fields.get_optional_line("new", "import-moved")?,
            fields.get_string("oldPath", "import-moved")?,
            fields.get_string("newPath", "import-moved")?,
        )))
    }
}

impl Change for ImportMoved {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        if let Some(new_line) = self.new_line {
            fields.set_line("new", new_line);
        }
        fields.set_string("oldPath", &self.old_path);
        fields.set_string("newPath", &self.new_path);
        fields
    }

    fn kind(&self) -> &'static str {
        "import-moved"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Span
    }

    fn direction(&self) -> i8 {
        0
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        lines_of(&self.scope).map(|_| self as &dyn Content)
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

    fn replaced_text(&self) -> Option<(&str, &str)> {
        Some((&self.old_path, &self.new_path))
    }

    fn covered(&self) -> Option<(usize, usize)> {
        covered_text(self.position?, &self.old_path)
    }

    fn limit_to_characters(&mut self, line: &str) {
        let Some(position) = self.position else {
            return;
        };
        if lines_of(&self.scope).is_none() {
            return;
        }
        limit_placed_scope(&mut self.scope, line, position, &self.old_path);
    }

    fn spans(&self) -> usize {
        self.spans
    }

    fn increment_spans(&mut self) {
        self.spans += 1;
    }

    fn old_ranges(
        &self,
        path: &str,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        let (file, single) = match lines_of(&self.scope) {
            Some(scope) => (scope.path(), scope.is_single()),
            None => (path, false),
        };
        if let Some(scope) = lines_of(&self.scope) {
            if let Some(range) = bytes_named(scope, line, &self.old_path).map_err(|reason| {
                format!(
                    "cannot move import {} on line {line_no} in {}: {reason}",
                    self.old_path,
                    scope.path()
                )
            })? {
                return Ok(Some(vec![range]));
            }
        }
        let range = import_range(file, line, &self.old_path).map_err(|message| {
            format!(
                "cannot move import {} on line {line_no} in {file}: {message}",
                self.old_path
            )
        })?;
        match range {
            Some((start, end)) => Ok(Some(vec![(start, end)])),
            None if single => Err(format!(
                "cannot move import {} on line {line_no} in {file}: {} is not the import on this line",
                self.old_path, self.old_path
            )),
            None => Ok(Some(Vec::new())),
        }
    }

    fn import_move(&self) -> Option<ImportMove<'_>> {
        let scope = lines_of(&self.scope)?;
        Some(ImportMove {
            file: scope.path(),
            old_path: &self.old_path,
            new_path: &self.new_path,
            start: scope.start(),
            end: scope.end(),
        })
    }

    fn edits_file(&self, path: &str) -> bool {
        match self.scope.directory_path() {
            Some(directory) => covers(directory, path),
            None => self.scope.path() == path,
        }
    }

    fn directory_scope(&self) -> Option<&str> {
        self.scope.directory_path()
    }
}

impl Content for ImportMoved {
    fn file(&self) -> &str {
        match lines_of(&self.scope) {
            Some(scope) => scope.path(),
            None => "",
        }
    }
}

impl LineEdit for ImportMoved {
    fn position(&self) -> (usize, usize) {
        match lines_of(&self.scope) {
            Some(scope) => {
                let old = scope.start();
                (old, self.new_line.unwrap_or(old))
            }
            None => (0, 0),
        }
    }

    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        if lines_of(&self.scope).is_none() {
            self.rebuild_directory(file, source_lines, plan)
        } else {
            self.rebuild_lines(file, &self.scope, source_lines, plan)
        }
    }
}

impl ImportMoved {
    /// Replaces the old path on each line of one file under a directory scope.
    ///
    /// A file with no dialect is left alone. A line that does not import the
    /// old path is left alone. Only the path bytes change, so another edit of
    /// the line still applies.
    fn rebuild_directory(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let path = file.to_string_lossy();
        if dialect_for_path(&path).is_none() {
            return Ok(());
        }
        for line_no in 1..=source_lines.len() {
            substitute_import(
                plan,
                file,
                line_no,
                &path,
                &source_lines[line_no - 1],
                &self.old_path,
                &self.new_path,
            )?;
        }
        Ok(())
    }

    /// Replaces the old path on the old lines named by a line span.
    ///
    /// Only the path bytes change, so another edit of the line still applies.
    fn rebuild_lines(
        &self,
        file: &Path,
        scope: &Scope,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let start = scope.start();
        let end = scope.end();
        if start == 0 || end < start || end > source_lines.len() {
            return Err(format!(
                "line {start}-{end} is outside {} which has {} lines",
                file.display(),
                source_lines.len()
            ));
        }
        if let Some((from, to)) = bytes_named(scope, &source_lines[start - 1], &self.old_path)
            .map_err(|reason| {
                format!(
                    "cannot move import {} on line {start} in {}: {reason}",
                    self.old_path,
                    file.display()
                )
            })?
        {
            return plan.substitute(file, start, from, to, self.new_path.clone());
        }
        if scope.is_single() {
            if !substitute_import(
                plan,
                file,
                start,
                scope.path(),
                &source_lines[start - 1],
                &self.old_path,
                &self.new_path,
            )? {
                return Err(format!(
                    "cannot move import {} on line {start} in {}: {} is not the import on this line",
                    self.old_path,
                    scope.path(),
                    self.old_path
                ));
            }
            return Ok(());
        }
        let mut found = false;
        for line_no in start..=end {
            if substitute_import(
                plan,
                file,
                line_no,
                scope.path(),
                &source_lines[line_no - 1],
                &self.old_path,
                &self.new_path,
            )? {
                found = true;
            }
        }
        if !found {
            return Err(format!(
                "cannot move import {} on lines {start}-{end} in {}: {} does not occur",
                self.old_path,
                file.display(),
                self.old_path
            ));
        }
        Ok(())
    }
}

/// Whether both values are integers, or both are boolean spellings for `path`.
fn constant_pair(path: &str, old_value: &str, new_value: &str) -> bool {
    if is_integer(old_value) && is_integer(new_value) {
        return true;
    }
    is_boolean(path, old_value) && is_boolean(path, new_value)
}

/// Whether `text` is an integer or a boolean spelling for `path`.
fn constant_value(path: &str, text: &str) -> bool {
    is_integer(text) || is_boolean(path, text)
}

/// An integer or boolean constant changed on one old line.
///
/// The scope is that line when the value occurs once, and the characters of
/// the value when a line scope would not say which one changed. Apply replaces
/// that value. `new` is that line in the new file. `position`, when set, is
/// the byte offset where the constant starts. It is used while the span is
/// chosen, and it is not written into the semdif. `spans` is how many spans
/// widened to this constant, including the one kept.
pub(crate) struct ConstantChanged {
    scope: Scope,
    new_line: usize,
    old_value: String,
    new_value: String,
    position: Option<usize>,
    spans: usize,
}

impl ConstantChanged {
    /// A change of one integer or boolean constant on the old line named by `scope`.
    ///
    /// `new_line` is that line's number in the new file.
    pub(crate) fn new(scope: Scope, new_line: usize, old_value: String, new_value: String) -> Self {
        Self {
            scope,
            new_line,
            old_value,
            new_value,
            position: None,
            spans: 1,
        }
    }

    /// The byte offset where this constant starts on the old line.
    ///
    /// Classification measures it so the span can be named. A record read from
    /// a semdif has none: the scope already says where the value is.
    pub(crate) fn at(mut self, position: usize) -> Self {
        self.position = Some(position);
        self
    }

    /// The bytes of this constant on `line`.
    ///
    /// A span scope names them. A line scope is the one copy of the value.
    fn place(&self, line: &str) -> Result<(usize, usize), String> {
        if let Some(range) = bytes_named(&self.scope, line, &self.old_value)? {
            return Ok(range);
        }
        let (kind, found) = if is_integer(&self.old_value) {
            (
                "integer",
                integer_matches(self.scope.path(), line, &self.old_value)?,
            )
        } else {
            (
                "boolean",
                boolean_matches(self.scope.path(), line, &self.old_value)?,
            )
        };
        one_place(&found, &format!("{kind} {}", self.old_value))
    }

    /// The changed constant recorded in a semdif.
    ///
    /// `new`, `oldvalue`, and `newvalue` are that record's details. Both
    /// values are integers, or both are boolean spellings for the file.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let new_line = fields.get_line("new", "constant-changed")?;
        let old_value = fields.get_string("oldvalue", "constant-changed")?;
        let new_value = fields.get_string("newvalue", "constant-changed")?;
        if !constant_pair(scope.path(), &old_value, &new_value) {
            if !constant_value(scope.path(), &old_value) {
                return Err(format!("constant-changed has invalid oldvalue {old_value}"));
            }
            return Err(format!("constant-changed has invalid newvalue {new_value}"));
        }
        Ok(Box::new(Self::new(scope, new_line, old_value, new_value)))
    }
}

impl Change for ConstantChanged {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("new", self.new_line);
        fields.set_string("oldvalue", &self.old_value);
        fields.set_string("newvalue", &self.new_value);
        fields
    }

    fn kind(&self) -> &'static str {
        "constant-changed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Span
    }

    fn direction(&self) -> i8 {
        0
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn replaced_text(&self) -> Option<(&str, &str)> {
        Some((&self.old_value, &self.new_value))
    }

    fn covered(&self) -> Option<(usize, usize)> {
        covered_text(self.position?, &self.old_value)
    }

    fn limit_to_characters(&mut self, line: &str) {
        let Some(position) = self.position else {
            return;
        };
        limit_placed_scope(&mut self.scope, line, position, &self.old_value);
    }

    fn old_ranges(
        &self,
        _path: &str,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        let (start, end) = self.place(line).map_err(|message| {
            format!(
                "cannot change {} on line {line_no} in {}: {message}",
                self.old_value,
                self.scope.path()
            )
        })?;
        Ok(Some(vec![(start, end)]))
    }

    fn spans(&self) -> usize {
        self.spans
    }

    fn increment_spans(&mut self) {
        self.spans += 1;
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

    fn edits_file(&self, path: &str) -> bool {
        self.scope.path() == path
    }
}

impl Content for ConstantChanged {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for ConstantChanged {
    fn position(&self) -> (usize, usize) {
        (self.scope.start(), self.new_line)
    }

    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let line_no = self.scope.start();
        if line_no == 0 || line_no != self.scope.end() || line_no > source_lines.len() {
            return Err(format!(
                "line {line_no} is outside {} which has {} lines",
                file.display(),
                source_lines.len()
            ));
        }
        let line = &source_lines[line_no - 1];
        let (start, end) = self.place(line).map_err(|message| {
            let kind = if is_integer(&self.old_value) {
                "integer"
            } else {
                "boolean"
            };
            format!(
                "cannot change {kind} {} on line {line_no} in {}: {message}",
                self.old_value,
                file.display()
            )
        })?;
        let mut replaced = String::new();
        replaced.push_str(&line[..start]);
        replaced.push_str(&self.new_value);
        replaced.push_str(&line[end..]);
        match one_edit(&source_lines[line_no - 1], &replaced) {
            Some((start, end, text)) => plan.substitute(file, line_no, start, end, text),
            None => plan.replace(file, line_no, replaced),
        }
    }
}

/// An expression on one old line.
///
/// The edit is not a rename, a constant, or an import. The scope is that line
/// when the old text occurs once, and the characters of that text when a line
/// scope would not say which copy changed. Several expressions on one line
/// are separate records, and each is found on the original line so they can
/// be applied together. `position`, when set, is the byte offset where the
/// old text starts. It is used while the span is chosen, and it is not written
/// into the semdif. `spans` counts the spans that widened to this expression,
/// including the one kept.
pub(crate) struct ExpressionChanged {
    scope: Scope,
    new_line: usize,
    old_text: String,
    new_text: String,
    position: Option<usize>,
    spans: usize,
}

impl ExpressionChanged {
    /// A change of one expression on the old line named by `scope`.
    ///
    /// `new_line` is that line's number in the new file.
    pub(crate) fn new(scope: Scope, new_line: usize, old_text: String, new_text: String) -> Self {
        Self {
            scope,
            new_line,
            old_text,
            new_text,
            position: None,
            spans: 1,
        }
    }

    /// The byte offset where this expression starts on the old line.
    ///
    /// Classification measures it so the span can be named. A record read from
    /// a semdif has none: the scope already says where the text is.
    pub(crate) fn at(mut self, position: usize) -> Self {
        self.position = Some(position);
        self
    }

    /// The bytes of this expression on `line`.
    ///
    /// A span scope names them. A line scope is the one copy of the old text.
    fn place(&self, line: &str) -> Result<(usize, usize), String> {
        if let Some(range) = bytes_named(&self.scope, line, &self.old_text)? {
            return Ok(range);
        }
        one_place(&text_ranges(line, &self.old_text), &self.old_text)
    }

    /// The changed expression recorded in a semdif.
    ///
    /// `new`, `oldtext`, and `newtext` are that record's details. The old
    /// text is present, and the two texts differ.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let new_line = fields.get_line("new", "expression-changed")?;
        let old_text = fields.get_string("oldtext", "expression-changed")?;
        let new_text = fields.get_string("newtext", "expression-changed")?;
        if old_text.is_empty() {
            return Err("expression-changed is missing old text".to_string());
        }
        if old_text == new_text {
            return Err("expression-changed has the same text".to_string());
        }
        Ok(Box::new(Self::new(scope, new_line, old_text, new_text)))
    }
}

impl Change for ExpressionChanged {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("new", self.new_line);
        fields.set_string("oldtext", &self.old_text);
        fields.set_string("newtext", &self.new_text);
        fields
    }

    fn kind(&self) -> &'static str {
        "expression-changed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Span
    }

    fn direction(&self) -> i8 {
        0
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn replaced_text(&self) -> Option<(&str, &str)> {
        Some((&self.old_text, &self.new_text))
    }

    fn covered(&self) -> Option<(usize, usize)> {
        covered_text(self.position?, &self.old_text)
    }

    fn limit_to_characters(&mut self, line: &str) {
        let Some(position) = self.position else {
            return;
        };
        limit_placed_scope(&mut self.scope, line, position, &self.old_text);
    }

    fn old_ranges(
        &self,
        _path: &str,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        let (start, end) = self.place(line).map_err(|message| {
            format!(
                "cannot change expression on line {line_no} in {}: {message}",
                self.scope.path()
            )
        })?;
        Ok(Some(vec![(start, end)]))
    }

    fn spans(&self) -> usize {
        self.spans
    }

    fn increment_spans(&mut self) {
        self.spans += 1;
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

    fn edits_file(&self, path: &str) -> bool {
        self.scope.path() == path
    }
}

impl Content for ExpressionChanged {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for ExpressionChanged {
    fn position(&self) -> (usize, usize) {
        (self.scope.start(), self.new_line)
    }

    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let line_no = self.scope.start();
        if line_no == 0 || line_no != self.scope.end() || line_no > source_lines.len() {
            return Err(format!(
                "line {line_no} is outside {} which has {} lines",
                file.display(),
                source_lines.len()
            ));
        }
        let (start, end) = self.place(&source_lines[line_no - 1]).map_err(|message| {
            format!(
                "cannot change expression on line {line_no} in {}: {message}",
                file.display()
            )
        })?;
        plan.substitute(file, line_no, start, end, self.new_text.clone())
    }
}

/// One word on one old line that cannot be an identifier.
///
/// The scope is that line when the original word occurs once, and the
/// characters of that word when a line scope would not say which copy changed.
/// `updated_line` is that line in the new file. `in_string` and `in_comment`
/// say whether either side of the word sits in a string or a comment. They
/// stay set when one side is inside and the other is not. `position`, when
/// set, is the byte offset where the original word starts. It is used while
/// the span is chosen, and it is not written into the semdif. `spans` counts
/// the spans that widened to this word, including the one kept.
pub(crate) struct WordChanged {
    scope: Scope,
    updated_line: usize,
    original_text: String,
    updated_text: String,
    in_string: bool,
    in_comment: bool,
    position: Option<usize>,
    spans: usize,
}

impl WordChanged {
    /// A change of one word on the old line named by `scope`.
    ///
    /// `updated_line` is that line's number in the new file. `in_string` and
    /// `in_comment` are the flags of the widened word.
    pub(crate) fn new(
        scope: Scope,
        updated_line: usize,
        original_text: String,
        updated_text: String,
        in_string: bool,
        in_comment: bool,
    ) -> Self {
        Self {
            scope,
            updated_line,
            original_text,
            updated_text,
            in_string,
            in_comment,
            position: None,
            spans: 1,
        }
    }

    /// The byte offset where this word starts on the old line.
    ///
    /// Classification measures it so the span can be named. A record read from
    /// a semdif has none: the scope already says where the text is.
    pub(crate) fn at(mut self, position: usize) -> Self {
        self.position = Some(position);
        self
    }

    /// The bytes of this word on `line`.
    ///
    /// A span scope names them. A line scope is the one copy of the original word.
    fn place(&self, line: &str) -> Result<(usize, usize), String> {
        if let Some(range) = bytes_named(&self.scope, line, &self.original_text)? {
            return Ok(range);
        }
        one_place(&text_ranges(line, &self.original_text), &self.original_text)
    }

    /// The changed word recorded in a semdif.
    ///
    /// `new`, `originaltext`, `updatedtext`, `inString`, and `inComment` are
    /// that record's details. Both words are present, and they differ.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let updated_line = fields.get_line("new", "word-changed")?;
        let original_text = fields.get_string("originaltext", "word-changed")?;
        let updated_text = fields.get_string("updatedtext", "word-changed")?;
        let in_string = fields.get_boolean("inString", "word-changed")?;
        let in_comment = fields.get_boolean("inComment", "word-changed")?;
        if original_text.is_empty() || updated_text.is_empty() {
            return Err("word-changed is missing a word".to_string());
        }
        if original_text == updated_text {
            return Err("word-changed has the same text".to_string());
        }
        Ok(Box::new(Self::new(
            scope,
            updated_line,
            original_text,
            updated_text,
            in_string,
            in_comment,
        )))
    }
}

impl Change for WordChanged {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("new", self.updated_line);
        fields.set_string("originaltext", &self.original_text);
        fields.set_string("updatedtext", &self.updated_text);
        if self.in_string {
            fields.set_boolean("inString", true);
        }
        if self.in_comment {
            fields.set_boolean("inComment", true);
        }
        fields
    }

    fn kind(&self) -> &'static str {
        "word-changed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Span
    }

    fn direction(&self) -> i8 {
        0
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn replaced_text(&self) -> Option<(&str, &str)> {
        Some((&self.original_text, &self.updated_text))
    }

    fn word_change(&self) -> Option<(&str, &str)> {
        Some((&self.original_text, &self.updated_text))
    }

    fn covered(&self) -> Option<(usize, usize)> {
        covered_text(self.position?, &self.original_text)
    }

    fn limit_to_characters(&mut self, line: &str) {
        let Some(position) = self.position else {
            return;
        };
        limit_placed_scope(&mut self.scope, line, position, &self.original_text);
    }

    fn old_ranges(
        &self,
        _path: &str,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        let (start, end) = self.place(line).map_err(|message| {
            format!(
                "cannot change the word on line {line_no} in {}: {message}",
                self.scope.path()
            )
        })?;
        Ok(Some(vec![(start, end)]))
    }

    fn spans(&self) -> usize {
        self.spans
    }

    fn increment_spans(&mut self) {
        self.spans += 1;
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

    fn edits_file(&self, path: &str) -> bool {
        self.scope.path() == path
    }
}

impl Content for WordChanged {
    fn file(&self) -> &str {
        self.scope.path()
    }
}

impl LineEdit for WordChanged {
    fn position(&self) -> (usize, usize) {
        (self.scope.start(), self.updated_line)
    }

    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let line_no = self.scope.start();
        if line_no == 0 || line_no != self.scope.end() || line_no > source_lines.len() {
            return Err(format!(
                "line {line_no} is outside {} which has {} lines",
                file.display(),
                source_lines.len()
            ));
        }
        let (start, end) = self.place(&source_lines[line_no - 1]).map_err(|message| {
            format!(
                "cannot change the word on line {line_no} in {}: {message}",
                file.display()
            )
        })?;
        plan.substitute(file, line_no, start, end, self.updated_text.clone())
    }
}

/// The old line and the character where a whitespace span starts.
///
/// `whitespace-added` and `whitespace-removed` share this. A conversion
/// between tabs and spaces can share it later: the scope is still one old
/// line, and `start` is still the character where that run begins.
struct WhitespacePlace {
    scope: Scope,
    new_line: usize,
    /// How many characters of the old line come before the edit, counting from 0.
    start: usize,
}

impl WhitespacePlace {
    /// The old line this span edits.
    fn line<'a>(
        &self,
        file: &Path,
        source_lines: &'a [String],
    ) -> Result<(usize, &'a str), String> {
        let line_no = self.scope.start();
        if line_no == 0 || line_no != self.scope.end() || line_no > source_lines.len() {
            return Err(format!(
                "line {line_no} is outside {} which has {} lines",
                file.display(),
                source_lines.len()
            ));
        }
        Ok((line_no, &source_lines[line_no - 1]))
    }
}

/// Spaces or tabs inserted on one old line.
///
/// The scope is that line. `start` counts the characters before the insertion.
/// `text` is the spaces and tabs that were inserted. Apply inserts them at
/// that character.
pub(crate) struct WhitespaceAdded {
    place: WhitespacePlace,
    text: String,
}

impl WhitespaceAdded {
    /// An insertion of spaces or tabs on the old line named by `scope`.
    ///
    /// `new_line` is that line's number in the new file. `start` is how many
    /// characters of the old line come before the insertion. `text` is the
    /// inserted spaces and tabs.
    pub(crate) fn new(scope: Scope, new_line: usize, start: usize, text: String) -> Self {
        Self {
            place: WhitespacePlace {
                scope,
                new_line,
                start,
            },
            text,
        }
    }

    /// The inserted spaces or tabs recorded in a semdif.
    ///
    /// `new`, `start`, and `text` are that record's details. `text` is spaces
    /// or tabs.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let new_line = fields.get_line("new", "whitespace-added")?;
        let start = fields.get_number("start", "whitespace-added")?;
        let text = fields.get_string("text", "whitespace-added")?;
        if text.is_empty() || !only_ascii_blank(&text) {
            return Err(format!("whitespace-added has invalid text {text}"));
        }
        Ok(Box::new(Self::new(scope, new_line, start, text)))
    }
}

impl Change for WhitespaceAdded {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("new", self.place.new_line);
        fields.set_number("start", self.place.start);
        fields.set_string("text", &self.text);
        fields
    }

    fn kind(&self) -> &'static str {
        "whitespace-added"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Span
    }

    fn direction(&self) -> i8 {
        1
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.place.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn span_replacement(&self) -> Option<&str> {
        Some(&self.text)
    }

    fn summary_note(&self) -> Option<String> {
        Some(format!(
            "start: {}\ntext: {}",
            self.place.start,
            quoted_blank(&self.text)
        ))
    }

    fn old_ranges(
        &self,
        _path: &str,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        let at = character_index(line, self.place.start).ok_or_else(|| {
            whitespace_error(
                "add whitespace",
                line_no,
                self.place.scope.path(),
                "the position is outside the line",
            )
        })?;
        Ok(Some(vec![(at, at)]))
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

    fn edits_file(&self, path: &str) -> bool {
        self.place.scope.path() == path
    }
}

impl Content for WhitespaceAdded {
    fn file(&self) -> &str {
        self.place.scope.path()
    }
}

impl LineEdit for WhitespaceAdded {
    fn position(&self) -> (usize, usize) {
        (self.place.scope.start(), self.place.new_line)
    }

    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let (line_no, line) = self.place.line(file, source_lines)?;
        if self.text.is_empty() || !only_ascii_blank(&self.text) {
            return Err(whitespace_error(
                "add whitespace",
                line_no,
                &file.display().to_string(),
                "the text is not spaces or tabs",
            ));
        }
        let at = character_index(line, self.place.start).ok_or_else(|| {
            whitespace_error(
                "add whitespace",
                line_no,
                &file.display().to_string(),
                "the position is outside the line",
            )
        })?;
        plan.substitute(file, line_no, at, at, self.text.clone())
    }
}

/// Spaces or tabs deleted on one old line.
///
/// The scope is that line. `start` counts the characters before the deletion.
/// `count` is how many characters were removed. Apply deletes that many
/// characters when they are spaces or tabs.
pub(crate) struct WhitespaceRemoved {
    place: WhitespacePlace,
    count: usize,
}

impl WhitespaceRemoved {
    /// A deletion of spaces or tabs on the old line named by `scope`.
    ///
    /// `new_line` is that line's number in the new file. `start` is how many
    /// characters of the old line come before the deletion. `count` is how
    /// many characters were removed.
    pub(crate) fn new(scope: Scope, new_line: usize, start: usize, count: usize) -> Self {
        Self {
            place: WhitespacePlace {
                scope,
                new_line,
                start,
            },
            count,
        }
    }

    /// The deleted spaces or tabs recorded in a semdif.
    ///
    /// `new`, `start`, and `count` are that record's details. `count` is how
    /// many characters were removed.
    pub(crate) fn from(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
        let new_line = fields.get_line("new", "whitespace-removed")?;
        let start = fields.get_number("start", "whitespace-removed")?;
        let count = fields.get_number("count", "whitespace-removed")?;
        if count == 0 {
            return Err("whitespace-removed has invalid count 0".to_string());
        }
        Ok(Box::new(Self::new(scope, new_line, start, count)))
    }
}

impl Change for WhitespaceRemoved {
    fn fields(&self) -> SemdifFields {
        let mut fields = SemdifFields::new();
        fields.set_line("new", self.place.new_line);
        fields.set_number("start", self.place.start);
        fields.set_number("count", self.count);
        fields
    }

    fn kind(&self) -> &'static str {
        "whitespace-removed"
    }

    fn level(&self) -> ChangeLevel {
        ChangeLevel::Span
    }

    fn direction(&self) -> i8 {
        -1
    }

    fn is_semantic(&self) -> bool {
        true
    }

    fn scope(&self) -> &Scope {
        &self.place.scope
    }

    fn line_edit(&self) -> Option<&dyn LineEdit> {
        Some(self)
    }

    fn content(&self) -> Option<&dyn Content> {
        Some(self)
    }

    fn span_replacement(&self) -> Option<&str> {
        Some("")
    }

    fn summary_note(&self) -> Option<String> {
        Some(format!(
            "start: {}\ncount: {}",
            self.place.start, self.count
        ))
    }

    fn old_ranges(
        &self,
        _path: &str,
        line_no: usize,
        line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        let (from, to) = removed_bytes(line, self.place.start, self.count).map_err(|reason| {
            whitespace_error(
                "remove whitespace",
                line_no,
                self.place.scope.path(),
                reason,
            )
        })?;
        Ok(Some(vec![(from, to)]))
    }

    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

    fn edits_file(&self, path: &str) -> bool {
        self.place.scope.path() == path
    }
}

impl Content for WhitespaceRemoved {
    fn file(&self) -> &str {
        self.place.scope.path()
    }
}

impl LineEdit for WhitespaceRemoved {
    fn position(&self) -> (usize, usize) {
        (self.place.scope.start(), self.place.new_line)
    }

    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String> {
        let (line_no, line) = self.place.line(file, source_lines)?;
        let (from, to) = removed_bytes(line, self.place.start, self.count).map_err(|reason| {
            whitespace_error(
                "remove whitespace",
                line_no,
                &file.display().to_string(),
                reason,
            )
        })?;
        plan.substitute(file, line_no, from, to, String::new())
    }
}

/// The one-line scope tightened to the span that covers `bytes` of `line`.
///
/// `None` means the bytes do not sit on the line, or the scope is not one old line.
fn character_scope(scope: &Scope, line: &str, bytes: (usize, usize)) -> Option<Scope> {
    let (start, end) = character_offsets(line, bytes.0, bytes.1)?;
    scope.at_span(start, end).ok()
}

/// Character offsets for a byte range on `line`.
///
/// `start` is where the text starts. `end` is the character just past it.
/// Both count one Rust `char`.
fn character_offsets(line: &str, byte_start: usize, byte_end: usize) -> Option<(usize, usize)> {
    if byte_end < byte_start || byte_end > line.len() {
        return None;
    }
    if !line.is_char_boundary(byte_start) || !line.is_char_boundary(byte_end) {
        return None;
    }
    let start = line[..byte_start].chars().count();
    let end = start + line[byte_start..byte_end].chars().count();
    Some((start, end))
}

/// The bytes covered by `old_text` at `position`.
///
/// `position` is a byte offset. The end is the byte just past `old_text`.
fn covered_text(position: usize, old_text: &str) -> Option<(usize, usize)> {
    let end = position.checked_add(old_text.len())?;
    Some((position, end))
}

/// Tightens one old line to the characters of `old_text` at `position`.
///
/// `position` is a byte offset on `line`. The scope stays as it is when it is
/// not one old line, or when those bytes do not sit on `line`.
fn limit_placed_scope(scope: &mut Scope, line: &str, position: usize, old_text: &str) {
    tighten_scope(scope, line, covered_text(position, old_text));
}

/// The scope when it names lines of one file.
///
/// A directory, including the whole tree, covers every file under it and
/// names no lines.
fn lines_of(scope: &Scope) -> Option<&Scope> {
    if scope.directory_path().is_some() {
        None
    } else {
        Some(scope)
    }
}

/// Replaces a one-line scope with the characters that cover `bytes`.
fn tighten_scope(scope: &mut Scope, line: &str, bytes: Option<(usize, usize)>) {
    let Some(bytes) = bytes else {
        return;
    };
    let Some(tightened) = character_scope(scope, line, bytes) else {
        return;
    };
    *scope = tightened;
}

/// Gives each ambiguous change on this old line a character scope.
///
/// One change whose text occurs once keeps the line. A repeated kind, or one
/// change whose text is repeated, names the characters. The place recorded on
/// a change is a byte offset. The scope counts characters of `line`. `line_no`
/// is that old line, starting at 1.
pub(crate) fn disambiguate_line(changes: &mut super::ChangeList, line_no: usize, line: &str) {
    repeated_on_line(changes, None, line_no, line);
}

/// Gives each repeated kind in one file a character scope.
///
/// `lines` are the old lines of `path`, in order. A change for another file
/// is left as it is. One change of a kind on a line keeps that line.
pub(crate) fn disambiguate_file(changes: &mut super::ChangeList, path: &str, lines: &[String]) {
    let mut line_numbers = BTreeSet::new();
    for index in 0..changes.len() {
        let scope = changes[index].scope();
        if scope.path() != path || !scope.is_single() {
            continue;
        }
        let line_no = scope.start();
        if line_no >= 1 && line_no <= lines.len() {
            line_numbers.insert(line_no);
        }
    }
    for line_no in line_numbers {
        repeated_on_line(changes, Some(path), line_no, &lines[line_no - 1]);
    }
}

/// Names the characters of each change a line scope would not locate.
///
/// That is more than one change of a kind, or one change whose text occurs
/// again on the line. `path` limits the changes to one file. Without it, every
/// change on that line number is included.
fn repeated_on_line(
    changes: &mut super::ChangeList,
    path: Option<&str>,
    line_no: usize,
    line: &str,
) {
    if line_no == 0 {
        return;
    }
    let mut counts = BTreeMap::new();
    let mut matched = Vec::new();
    for index in 0..changes.len() {
        let change = &changes[index];
        let scope = change.scope();
        if path.is_some_and(|path| scope.path() != path) {
            continue;
        }
        if !scope.is_single() || scope.start() != line_no {
            continue;
        }
        let kind = change.kind();
        *counts.entry(kind).or_insert(0usize) += 1;
        matched.push((index, kind));
    }
    for (index, kind) in matched {
        let repeated = text_is_repeated(&changes[index], line);
        if counts.get(kind).copied().unwrap_or(0) > 1 || repeated {
            changes.get_mut(index).limit_to_characters(line);
        }
    }
}

/// Whether `change`'s old text occurs more than once on `line`.
///
/// A line scope cannot choose among those copies. A kind this does not place
/// is left to the count of that kind.
fn text_is_repeated(change: &dyn Change, line: &str) -> bool {
    let Some((old, _)) = change.replaced_text() else {
        return false;
    };
    let path = change.scope().path();
    match change.kind() {
        "constant-changed" if is_integer(old) => {
            integer_matches(path, line, old).is_ok_and(|found| found.len() > 1)
        }
        "constant-changed" => boolean_matches(path, line, old).is_ok_and(|found| found.len() > 1),
        "expression-changed" | "word-changed" => text_ranges(line, old).len() > 1,
        "identifier-renamed" => occurrence_count(path, line, old).unwrap_or(0) > 1,
        _ => false,
    }
}

/// The bytes a character scope names, when they are `text`.
///
/// `None` means the scope does not name characters. Offsets past `line`, or
/// characters that are not `text`, are an error.
fn bytes_named(scope: &Scope, line: &str, text: &str) -> Result<Option<(usize, usize)>, String> {
    let Some((start, end)) = scope.character_range() else {
        return Ok(None);
    };
    let from = character_index(line, start).ok_or("the position is outside the line")?;
    let to = character_index(line, end).ok_or("the position is outside the line")?;
    if line.get(from..to) != Some(text) {
        return Err(format!("{text} does not occur"));
    }
    Ok(Some((from, to)))
}

/// The one place named by `label`.
///
/// None is missing. More than one means a line scope cannot choose.
fn one_place(found: &[(usize, usize)], label: &str) -> Result<(usize, usize), String> {
    match found {
        [place] => Ok(*place),
        [] => Err(format!("{label} does not occur")),
        _ => Err(format!("{label} occurs more than once")),
    }
}

/// The byte index of character `index`, or the end of `line` when `index` is its length.
fn character_index(line: &str, index: usize) -> Option<usize> {
    let mut count = 0;
    for (byte, _) in line.char_indices() {
        if count == index {
            return Some(byte);
        }
        count += 1;
    }
    (count == index).then_some(line.len())
}

/// The bytes of the spaces or tabs that a removal deletes.
///
/// `start` and `count` are characters of `line`. A position past the line, or
/// a slice that is not spaces and tabs, is an error.
fn removed_bytes(line: &str, start: usize, count: usize) -> Result<(usize, usize), &'static str> {
    let end = start
        .checked_add(count)
        .ok_or("the position is outside the line")?;
    let from = character_index(line, start).ok_or("the position is outside the line")?;
    let to = character_index(line, end).ok_or("the position is outside the line")?;
    let removed = &line[from..to];
    if removed.is_empty() || !only_ascii_blank(removed) {
        return Err("the characters are not spaces or tabs");
    }
    Ok((from, to))
}

fn whitespace_error(action: &str, line_no: usize, file: &str, reason: &str) -> String {
    format!("cannot {action} on line {line_no} in {file}: {reason}")
}

/// Spaces and tabs quoted so a summary can show them.
fn quoted_blank(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        if character == '\t' {
            quoted.push_str("\\t");
        } else {
            quoted.push(character);
        }
    }
    quoted.push('"');
    quoted
}

/// Substitutes `old_path` on this line when it is the import path.
///
/// `false` means the line does not import that path, and the line is left
/// alone. The range is on the original line, so another edit of a different
/// span can be applied with it.
fn substitute_import(
    plan: &mut LinePlan,
    file: &Path,
    line_no: usize,
    path: &str,
    line: &str,
    old_path: &str,
    new_path: &str,
) -> Result<bool, String> {
    let range = import_range(path, line, old_path).map_err(|message| {
        format!(
            "cannot move import {old_path} on line {line_no} in {}: {message}",
            file.display()
        )
    })?;
    let Some((start, end)) = range else {
        return Ok(false);
    };
    plan.substitute(file, line_no, start, end, new_path.to_string())?;
    Ok(true)
}

/// Substitutes every occurrence of `oldname` on this line.
///
/// The count is how many occurrences were written. A missing name counts as
/// zero and leaves the line alone. The ranges are on the original line, so
/// another edit of a different span can be applied with them.
fn substitute_name(
    plan: &mut LinePlan,
    file: &Path,
    line_no: usize,
    path: &str,
    line: &str,
    oldname: &str,
    newname: &str,
) -> Result<usize, String> {
    let ranges = match name_ranges(path, line, oldname) {
        Ok(ranges) => ranges,
        Err(message) => {
            return Err(format!(
                "cannot rename {oldname} on line {line_no} in {}: {message}",
                file.display()
            ));
        }
    };
    for (start, end) in ranges.iter().copied() {
        plan.substitute(file, line_no, start, end, newname.to_string())?;
    }
    Ok(ranges.len())
}

/// The one region where `before` and `after` differ.
///
/// The offsets are bytes of `before`. Two regions, or a split inside a
/// character, are `None`.
fn one_edit(before: &str, after: &str) -> Option<(usize, usize, String)> {
    let prefix = before
        .bytes()
        .zip(after.bytes())
        .take_while(|(left, right)| left == right)
        .count();
    let before_bytes = before.as_bytes();
    let after_bytes = after.as_bytes();
    let mut suffix = 0;
    while suffix < before_bytes.len() - prefix
        && suffix < after_bytes.len() - prefix
        && before_bytes[before_bytes.len() - 1 - suffix]
            == after_bytes[after_bytes.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_end = before.len() - suffix;
    let new_end = after.len() - suffix;
    if prefix == old_end && prefix == new_end {
        return None;
    }
    if !before.is_char_boundary(prefix)
        || !before.is_char_boundary(old_end)
        || !after.is_char_boundary(prefix)
        || !after.is_char_boundary(new_end)
    {
        return None;
    }
    Some((prefix, old_end, after[prefix..new_end].to_string()))
}

/// Merges identifier renames of one name in one file.
///
/// Every rename with the same old name and new name is a candidate. A word
/// change whose original text and updated text are that old name and new name
/// is a candidate too. Finding those candidates does not require the lines to
/// be adjacent. A candidate merges with the next candidate of that name when
/// every occurrence of the old name between them is already one of those
/// candidates. The merged scope is `file` tightened to the lines the run
/// covers. A run that holds no rename stays as separate word changes.
pub(crate) fn merge_identifier_spans(
    file: &Scope,
    old_lines: &[String],
    changes: &mut super::ChangeList,
) -> Result<(), String> {
    merge_line_moves(
        file,
        old_lines,
        changes,
        identifier_line_move,
        occurrence_count,
        |scope, oldname, newname| Box::new(IdentifierRenamed::merged(scope, oldname, newname)),
    )
}

/// One identifier rename, or a word change of that rename's old and new text.
///
/// A rename is an anchor: the merged record is a rename. A word can join that
/// run. A word with no rename of its text is not an anchor, so it stays.
fn identifier_line_move(change: &dyn Change) -> Option<MoveKey> {
    if let Some(rename) = change.identifier_rename() {
        return Some(MoveKey {
            oldname: rename.oldname.to_string(),
            newname: rename.newname.to_string(),
            start: rename.start,
            end: rename.end,
            anchor: true,
        });
    }
    let (oldname, newname, start, end) = word_lines(change)?;
    Some(MoveKey {
        oldname,
        newname,
        start,
        end,
        anchor: false,
    })
}

/// The original text, the updated text, and the old lines of one word change.
fn word_lines(change: &dyn Change) -> Option<(String, String, usize, usize)> {
    let (oldname, newname) = change.word_change()?;
    let scope = change.scope();
    Some((
        oldname.to_string(),
        newname.to_string(),
        scope.start(),
        scope.end(),
    ))
}

/// Merges import moves of one import in one file.
///
/// This is the same merge as an identifier rename. Every move with the same
/// old path and new path is a candidate. A candidate merges
/// with the next candidate of that import when every line between them that
/// imports the old path is already one of those moves. The merged scope is
/// `file` tightened to the lines the run covers.
pub(crate) fn merge_import_spans(
    file: &Scope,
    old_lines: &[String],
    changes: &mut super::ChangeList,
) -> Result<(), String> {
    merge_line_moves(
        file,
        old_lines,
        changes,
        |change| {
            let moved = change.import_move()?;
            Some(MoveKey {
                oldname: moved.old_path.to_string(),
                newname: moved.new_path.to_string(),
                start: moved.start,
                end: moved.end,
                anchor: true,
            })
        },
        import_occurrence,
        |scope, oldname, newname| Box::new(ImportMoved::merged(scope, oldname, newname)),
    )
}

/// One rename, import move, or matching word taken from the change list.
///
/// `anchor` is set when this change is the record the merge writes. A word
/// change of the same text has it clear. The word can join a run, and a run
/// with no anchor is left unchanged.
struct MoveKey {
    oldname: String,
    newname: String,
    start: usize,
    end: usize,
    anchor: bool,
}

/// Merges line-scoped moves of one name in one file.
///
/// `select` reads a move from a change. `occurs` counts that old name on one
/// old line. `build` makes the merged record. Candidates that share an old
/// name and a new name join when every occurrence of the old name between
/// them is already one of those candidates. A run with no anchor is left as
/// the separate changes.
fn merge_line_moves(
    file: &Scope,
    old_lines: &[String],
    changes: &mut super::ChangeList,
    select: impl Fn(&dyn Change) -> Option<MoveKey>,
    occurs: impl Fn(&str, &str, &str) -> Option<usize>,
    build: impl Fn(Scope, String, String) -> Box<dyn Change>,
) -> Result<(), String> {
    let path = file.path();
    let mut groups: BTreeMap<(String, String), Vec<Candidate>> = BTreeMap::new();
    for index in 0..changes.len() {
        let Some(moved) = select(&changes[index]) else {
            continue;
        };
        groups
            .entry((moved.oldname, moved.newname))
            .or_default()
            .push(Candidate {
                index,
                start: moved.start,
                end: moved.end,
                anchor: moved.anchor,
            });
    }

    let mut pending = Vec::new();
    for ((oldname, newname), mut group) in groups {
        group.sort_by_key(|candidate| (candidate.start, candidate.end));
        let covered = covered_lines(&group);
        let mut runs = Vec::new();
        for candidate in &group {
            let extend = runs.last().is_some_and(|run: &Run| {
                candidate.start > run.end
                    && occurrences_covered(
                        path,
                        old_lines,
                        run.start,
                        candidate.end,
                        &oldname,
                        &covered,
                        &occurs,
                    )
            });
            if extend {
                let run = runs.last_mut().expect("the run was just found");
                run.end = candidate.end;
                run.anchor |= candidate.anchor;
                run.rest.push(candidate.index);
            } else {
                runs.push(Run {
                    first: candidate.index,
                    start: candidate.start,
                    end: candidate.end,
                    rest: Vec::new(),
                    anchor: candidate.anchor,
                });
            }
        }
        for run in runs {
            if !run.anchor || run.rest.is_empty() || run.end <= run.start {
                continue;
            }
            pending.push((
                run.first,
                run.rest,
                build(
                    file.at_lines(run.start, run.end)
                        .map_err(|scope| scope.tighten_error("tighten to old lines"))?,
                    oldname.clone(),
                    newname.clone(),
                ),
            ));
        }
    }
    apply_merges(changes, pending);
    Ok(())
}

/// One rename, import move, or matching word already in the change list.
///
/// `index` is its place in that list. `start` and `end` are the old lines it
/// already covers. `anchor` is set when this change is the record the merge writes.
struct Candidate {
    index: usize,
    start: usize,
    end: usize,
    anchor: bool,
}

/// A run of moves of one name that can share a scope.
///
/// `anchor` is set when the run holds the record the merge writes. A run of
/// only word changes has it clear and is left unchanged.
struct Run {
    first: usize,
    start: usize,
    end: usize,
    rest: Vec<usize>,
    anchor: bool,
}

fn covered_lines(group: &[Candidate]) -> BTreeSet<usize> {
    group
        .iter()
        .flat_map(|candidate| candidate.start..=candidate.end)
        .collect()
}

/// Whether every occurrence of `oldname` on `start` through `end` is a line
/// already moved to that name.
///
/// `occurs` counts the old name on one line. A line with no occurrence is
/// skipped. A line where the name occurs has to be one of the candidates, and
/// the name has to occur once there.
fn occurrences_covered(
    path: &str,
    old_lines: &[String],
    start: usize,
    end: usize,
    oldname: &str,
    covered: &BTreeSet<usize>,
    occurs: &impl Fn(&str, &str, &str) -> Option<usize>,
) -> bool {
    if start == 0 || end < start || end > old_lines.len() {
        return false;
    }
    for line_no in start..=end {
        let Some(count) = occurs(path, &old_lines[line_no - 1], oldname) else {
            return false;
        };
        if count == 0 {
            continue;
        }
        if count != 1 || !covered.contains(&line_no) {
            return false;
        }
    }
    true
}

/// One old file's text, used to see where a name still occurs.
///
/// The lines are the old file. A file that is not text has no lines, so it
/// holds no identifiers and no imports.
pub(crate) struct SourceText {
    pub(crate) path: String,
    pub(crate) lines: Strings,
}

/// Merges identifier renames of one name across files.
///
/// Renames inside one file are already merged. Every remaining rename with the
/// same old name and new name is a candidate, in path order. A word change
/// whose original text and updated text are that old name and new name is a
/// candidate too. Finding those candidates does not require the files to be
/// adjacent. A candidate joins the next candidate when every occurrence of the
/// old name in the directory that covers both is already one of those
/// candidates. The merged scope is that directory, with no line numbers. A
/// run that holds no rename stays as separate word changes.
pub(crate) fn merge_identifier_files(sources: &[SourceText], changes: &mut super::ChangeList) {
    merge_file_moves(
        sources,
        changes,
        identifier_file_move,
        occurrence_count,
        |scope, oldname, newname| {
            Box::new(IdentifierRenamed::directory(
                Scope::directory(&scope),
                oldname,
                newname,
            ))
        },
    );
}

/// One identifier rename in a file, or a word change of that rename's text.
///
/// A rename is an anchor: the merged record is a directory rename. A word can
/// join that run. A word with no rename of its text is not an anchor, so it stays.
fn identifier_file_move(change: &dyn Change) -> Option<FileMoveKey> {
    if let Some(rename) = change.identifier_rename() {
        return Some(FileMoveKey {
            file: rename.file.to_string(),
            oldname: rename.oldname.to_string(),
            newname: rename.newname.to_string(),
            start: rename.start,
            end: rename.end,
            anchor: true,
        });
    }
    let (oldname, newname, start, end) = word_lines(change)?;
    Some(FileMoveKey {
        file: change.scope().path().to_string(),
        oldname,
        newname,
        start,
        end,
        anchor: false,
    })
}

/// Merges import moves of one import across files.
///
/// This is the same merge as an identifier rename. Moves inside one file are
/// already merged. A candidate joins the next candidate when every import of
/// the old path in the directory that covers both is already one of those
/// moves. The merged scope is that directory, with no line numbers.
pub(crate) fn merge_import_files(sources: &[SourceText], changes: &mut super::ChangeList) {
    merge_file_moves(
        sources,
        changes,
        |change| {
            let moved = change.import_move()?;
            Some(FileMoveKey {
                file: moved.file.to_string(),
                oldname: moved.old_path.to_string(),
                newname: moved.new_path.to_string(),
                start: moved.start,
                end: moved.end,
                anchor: true,
            })
        },
        import_occurrence,
        |scope, oldname, newname| {
            Box::new(ImportMoved::directory(
                Scope::directory(&scope),
                oldname,
                newname,
            ))
        },
    );
}

/// One rename, import move, or matching word in a file, taken from the change list.
///
/// `anchor` is set when this change is the record the merge writes. A word
/// change of the same text has it clear. The word can join a run, and a run
/// with no anchor is left unchanged.
struct FileMoveKey {
    file: String,
    oldname: String,
    newname: String,
    start: usize,
    end: usize,
    anchor: bool,
}

/// Merges file-scoped moves of one name across files.
///
/// `select` reads a move from a change. `occurs` counts that old name on one
/// old line. `build` makes the directory-scoped record. Candidates that share
/// an old name and a new name join when every occurrence of the old name in
/// the directory that covers them is already one of those candidates. A run
/// with no anchor is left as the separate changes.
fn merge_file_moves(
    sources: &[SourceText],
    changes: &mut super::ChangeList,
    select: impl Fn(&dyn Change) -> Option<FileMoveKey>,
    occurs: impl Fn(&str, &str, &str) -> Option<usize>,
    build: impl Fn(String, String, String) -> Box<dyn Change>,
) {
    let mut groups: BTreeMap<(String, String), Vec<FileCandidate>> = BTreeMap::new();
    for index in 0..changes.len() {
        let Some(moved) = select(&changes[index]) else {
            continue;
        };
        groups
            .entry((moved.oldname, moved.newname))
            .or_default()
            .push(FileCandidate {
                index,
                file: moved.file,
                start: moved.start,
                end: moved.end,
                anchor: moved.anchor,
            });
    }

    let mut pending = Vec::new();
    for ((oldname, newname), mut group) in groups {
        group.sort_by_key(|candidate| (candidate.file.clone(), candidate.start, candidate.end));
        let covered = covered_file_lines(&group);
        let mut runs = Vec::new();
        for candidate in &group {
            let directory = runs.last().and_then(|run: &FileRun| {
                if run.files.last() == Some(&candidate.file) {
                    return None;
                }
                let mut paths: Vec<&str> = run.files.iter().map(String::as_str).collect();
                paths.push(&candidate.file);
                let directory = common_directory(&paths);
                directory_occurrences_covered(sources, &directory, &oldname, &covered, &occurs)
                    .then_some(directory)
            });
            if let Some(directory) = directory {
                let run = runs.last_mut().expect("the run was just found");
                run.directory = directory;
                run.anchor |= candidate.anchor;
                run.files.push(candidate.file.clone());
                run.rest.push(candidate.index);
            } else {
                runs.push(FileRun {
                    first: candidate.index,
                    directory: String::new(),
                    files: vec![candidate.file.clone()],
                    rest: Vec::new(),
                    anchor: candidate.anchor,
                });
            }
        }
        for run in runs {
            if !run.anchor || run.rest.is_empty() {
                continue;
            }
            pending.push((
                run.first,
                run.rest,
                build(run.directory, oldname.clone(), newname.clone()),
            ));
        }
    }
    apply_merges(changes, pending);
}

/// Writes each merged change and removes the changes it folded in.
///
/// The indexes name changes in the list before any of these merges. The merge
/// whose first change is furthest down the list runs first. Removing the
/// changes it folded in shifts every remaining index that followed one of
/// those removals.
fn apply_merges(
    changes: &mut super::ChangeList,
    mut pending: Vec<(usize, Vec<usize>, Box<dyn Change>)>,
) {
    pending.sort_by_key(|merge| merge.0);
    while let Some((index, folded, change)) = pending.pop() {
        let removed = folded.clone();
        changes.merge(index, &folded, change);
        for (later_index, later_folded, _) in &mut pending {
            shift_past(later_index, &removed);
            for slot in later_folded.iter_mut() {
                shift_past(slot, &removed);
            }
        }
    }
}

/// Moves `index` back by every removed position that sits before it.
///
/// The positions are the indexes a merge just deleted. Counting them against
/// the original index keeps a later merge pointed at the same change. Stepping
/// the index down one removal at a time stops when the index lands on another
/// removal, and the next change in the list is left behind.
fn shift_past(index: &mut usize, removed: &[usize]) {
    let earlier = removed
        .iter()
        .filter(|position| **position < *index)
        .count();
    *index -= earlier;
}

/// One rename, import move, or matching word in a file.
///
/// `anchor` is set when this change is the record the merge writes.
struct FileCandidate {
    index: usize,
    file: String,
    start: usize,
    end: usize,
    anchor: bool,
}

/// A run of moves of one name that can share a directory scope.
///
/// `anchor` is set when the run holds the record the merge writes. A run of
/// only word changes has it clear and is left unchanged.
struct FileRun {
    first: usize,
    directory: String,
    files: Strings,
    rest: Vec<usize>,
    anchor: bool,
}

fn covered_file_lines(group: &[FileCandidate]) -> BTreeSet<(String, usize)> {
    let mut covered = BTreeSet::new();
    for candidate in group {
        for line in candidate.start..=candidate.end {
            covered.insert((candidate.file.clone(), line));
        }
    }
    covered
}

/// The directory that contains every path.
///
/// The directory is the parents' common prefix. Files at the top of the tree
/// share `.`.
fn common_directory(paths: &[&str]) -> String {
    let mut common: Option<Vec<&str>> = None;
    for path in paths {
        let parent = path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
        let parts: Vec<&str> = if parent.is_empty() {
            Vec::new()
        } else {
            parent.split('/').collect()
        };
        common = Some(match common {
            None => parts,
            Some(existing) => existing
                .into_iter()
                .zip(parts)
                .take_while(|(left, right)| left == right)
                .map(|(left, _)| left)
                .collect(),
        });
    }
    match common {
        Some(parts) if !parts.is_empty() => parts.join("/"),
        _ => Scope::global().as_str().to_string(),
    }
}

fn covers(directory: &str, file: &str) -> bool {
    if directory == Scope::global().as_str() {
        return true;
    }
    file.strip_prefix(directory)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether every occurrence of `oldname` under `directory` is a line already moved to that name.
///
/// `occurs` counts the old name on one line. A file with no dialect is
/// skipped. A line where the name occurs has to be one of the candidates, and
/// the name has to occur once there.
fn directory_occurrences_covered(
    sources: &[SourceText],
    directory: &str,
    oldname: &str,
    covered: &BTreeSet<(String, usize)>,
    occurs: &impl Fn(&str, &str, &str) -> Option<usize>,
) -> bool {
    for source in sources {
        if !covers(directory, &source.path) {
            continue;
        }
        for (index, line) in source.lines.iter().enumerate() {
            let line_no = index + 1;
            let Some(count) = occurs(&source.path, line, oldname) else {
                continue;
            };
            if count == 0 {
                continue;
            }
            if count != 1 || !covered.contains(&(source.path.clone(), line_no)) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::{
        merge_identifier_files, merge_identifier_spans, merge_import_files, merge_import_spans,
        Change, ConstantChanged, ExpressionChanged, IdentifierRenamed, ImportMoved, SourceText,
        WhitespaceAdded, WhitespaceRemoved, WordChanged,
    };
    use crate::change::{ChangeList, Scope};

    /// The list after renames in one file have been merged.
    fn spans(path: &str, lines: &[String], mut changes: ChangeList) -> ChangeList {
        let file = Scope::file(path);
        merge_identifier_spans(&file, lines, &mut changes).expect("file");
        changes
    }

    /// The list after renames across files have been merged.
    fn files(sources: &[SourceText], mut changes: ChangeList) -> ChangeList {
        merge_identifier_files(sources, &mut changes);
        changes
    }

    fn rename(line: usize, oldname: &str, newname: &str) -> IdentifierRenamed {
        rename_at("src/main.rs", line, oldname, newname)
    }

    fn rename_at(path: &str, line: usize, oldname: &str, newname: &str) -> IdentifierRenamed {
        IdentifierRenamed::new(
            Scope::line(path, line),
            line,
            oldname.to_string(),
            newname.to_string(),
            0,
        )
    }

    /// A change list holding these renames, in order.
    fn listed(items: impl IntoIterator<Item = IdentifierRenamed>) -> ChangeList {
        let mut changes = ChangeList::new();
        for item in items {
            changes.add(item);
        }
        changes
    }

    fn word(line: usize, original: &str, updated: &str) -> WordChanged {
        word_at("src/main.rs", line, original, updated)
    }

    fn word_at(path: &str, line: usize, original: &str, updated: &str) -> WordChanged {
        WordChanged::new(
            Scope::line(path, line),
            line,
            original.to_string(),
            updated.to_string(),
            true,
            false,
        )
    }

    fn source(path: &str, text: &str) -> SourceText {
        SourceText {
            path: path.to_string(),
            lines: text
                .strip_suffix('\n')
                .unwrap_or(text)
                .split('\n')
                .map(str::to_string)
                .collect(),
        }
    }

    #[test]
    fn a_span_is_semantic() {
        let line = Scope::line("src/main.rs", 1);
        assert!(Change::is_semantic(&rename(1, "alpha", "beta")));
        assert_eq!(Change::direction(&rename(1, "alpha", "beta")), 0);
        assert!(Change::is_semantic(&ImportMoved::new(
            line.clone(),
            1,
            "old::Item".to_string(),
            "new::Item".to_string(),
        )));
        assert!(Change::is_semantic(&ConstantChanged::new(
            line.clone(),
            1,
            "1".to_string(),
            "2".to_string(),
        )));
        assert!(Change::is_semantic(&ExpressionChanged::new(
            line.clone(),
            1,
            "a + b".to_string(),
            "a - b".to_string(),
        )));
        assert!(Change::is_semantic(&WhitespaceAdded::new(
            line.clone(),
            1,
            0,
            " ".to_string(),
        )));
        assert_eq!(
            Change::direction(&WhitespaceAdded::new(line.clone(), 1, 0, " ".to_string())),
            1
        );
        assert!(Change::is_semantic(&WhitespaceRemoved::new(line, 1, 0, 1)));
        assert_eq!(
            Change::direction(&WhitespaceRemoved::new(
                Scope::line("src/main.rs", 1),
                1,
                0,
                1,
            )),
            -1
        );
    }

    #[test]
    fn an_import_move_marks_the_import_name() {
        let line = "use old::path::Item;";
        let moved = ImportMoved::new(
            Scope::line("src/main.rs", 1),
            1,
            "old::path::Item".to_string(),
            "new::place::Item".to_string(),
        );
        assert_eq!(
            Change::replaced_text(&moved),
            Some(("old::path::Item", "new::place::Item"))
        );
        let ranges = Change::old_ranges(&moved, "src/main.rs", 1, line)
            .expect("range")
            .expect("span");
        assert_eq!(&line[ranges[0].0..ranges[0].1], "old::path::Item");
        assert!(
            Change::old_ranges(&moved, "src/main.rs", 1, "let item = old::path::Item;").is_err()
        );

        let directory = ImportMoved::directory(
            Scope::directory("src"),
            "old::path::Item".to_string(),
            "new::place::Item".to_string(),
        );
        let ranges = Change::old_ranges(&directory, "src/lib.rs", 1, line)
            .expect("range")
            .expect("span");
        assert_eq!(&line[ranges[0].0..ranges[0].1], "old::path::Item");
        let absent = Change::old_ranges(&directory, "src/lib.rs", 2, "let item = 1;")
            .expect("range")
            .expect("span");
        assert!(absent.is_empty());
    }

    #[test]
    fn renames_of_one_name_merge_across_a_gap_that_lacks_that_name() {
        let lines = vec![
            "foo".to_string(),
            "keep".to_string(),
            "foo".to_string(),
            "keep".to_string(),
            "foo".to_string(),
        ];
        let changes = listed([
            rename(1, "foo", "bar"),
            rename(3, "foo", "bar"),
            rename(5, "foo", "bar"),
        ]);
        let merged = spans("src/main.rs", &lines, changes);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].scope(), "src/main.rs:1-5");
    }

    /// A different rename between two lines of one name does not leave the later line.
    ///
    /// Merging the inner name removes changes that sit between the outer pair.
    /// The outer pair is still one span. A rename after that pair stays.
    #[test]
    fn a_different_rename_between_a_pair_does_not_keep_the_later_line() {
        let lines = vec![
            "foo".to_string(),
            "old".to_string(),
            "old".to_string(),
            "plain".to_string(),
            "foo".to_string(),
            "baz".to_string(),
        ];
        let changes = listed([
            rename(1, "foo", "bar"),
            rename(2, "old", "new"),
            rename(3, "old", "new"),
            rename(5, "foo", "bar"),
            rename(6, "baz", "qux"),
        ]);
        let merged = spans("src/main.rs", &lines, changes);

        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].scope(), "src/main.rs:1-5");
        assert_eq!(merged[1].scope(), "src/main.rs:2-3");
        assert_eq!(merged[2].scope(), "src/main.rs:6");
    }

    /// Two names on the same lines both merge, and a rename after them stays.
    ///
    /// The second name's records sit between the first name's records. Folding
    /// the second name deletes indexes the first name still has to find. The
    /// later rename is the change that used to be dropped instead.
    #[test]
    fn two_renames_on_the_same_lines_keep_a_later_rename() {
        let lines = vec![
            "foo old".to_string(),
            "foo old".to_string(),
            "foo old".to_string(),
            "baz".to_string(),
        ];
        let changes = listed([
            rename(1, "foo", "bar"),
            rename(1, "old", "new"),
            rename(2, "old", "new"),
            rename(2, "foo", "bar"),
            rename(3, "old", "new"),
            rename(3, "foo", "bar"),
            rename(4, "baz", "qux"),
        ]);
        let merged = spans("src/main.rs", &lines, changes);

        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].scope(), "src/main.rs:1-3");
        assert_eq!(merged[0].identifier_rename().expect("foo").oldname, "foo");
        assert_eq!(merged[1].scope(), "src/main.rs:1-3");
        assert_eq!(merged[1].identifier_rename().expect("old").oldname, "old");
        assert_eq!(merged[2].scope(), "src/main.rs:4");
        assert_eq!(merged[2].identifier_rename().expect("baz").oldname, "baz");
    }

    #[test]
    fn an_uncovered_name_between_renames_keeps_them_apart() {
        let lines = vec!["foo".to_string(), "foo".to_string(), "foo".to_string()];
        let changes = listed([rename(1, "foo", "bar"), rename(3, "foo", "bar")]);
        let merged = spans("src/main.rs", &lines, changes);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].scope(), "src/main.rs:1");
        assert_eq!(merged[1].scope(), "src/main.rs:3");
    }

    /// A word of the rename's old text and new text is one of the occurrences.
    ///
    /// The word sits on its own line, between two renames. The merged record
    /// is the rename. The word is no longer a separate change.
    #[test]
    fn a_word_of_the_same_text_joins_a_rename() {
        let lines = vec![
            "fn foo() {}".to_string(),
            "let s = \"foo\";".to_string(),
            "fn foo() {}".to_string(),
        ];
        let mut changes = listed([rename(1, "foo", "bar"), rename(3, "foo", "bar")]);
        changes.add(word(2, "foo", "bar"));
        let merged = spans("src/main.rs", &lines, changes);

        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].kind(), "identifier-renamed");
        assert_eq!(merged[0].scope(), "src/main.rs:1-3");
        assert_eq!(merged[0].identifier_rename().expect("foo").oldname, "foo");
        assert_eq!(merged[0].identifier_rename().expect("foo").newname, "bar");
    }

    /// A word whose new text differs is not an occurrence of the rename.
    ///
    /// The old line still holds the rename's old name, so the renames stay
    /// apart. The word stays a word change.
    #[test]
    fn a_word_of_different_text_keeps_renames_apart() {
        let lines = vec!["foo".to_string(), "foo".to_string(), "foo".to_string()];
        let mut changes = ChangeList::new();
        changes.add(rename(1, "foo", "bar"));
        changes.add(word(2, "foo", "baz"));
        changes.add(rename(3, "foo", "bar"));
        let merged = spans("src/main.rs", &lines, changes);

        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].kind(), "identifier-renamed");
        assert_eq!(merged[0].scope(), "src/main.rs:1");
        assert_eq!(merged[1].kind(), "word-changed");
        assert_eq!(merged[1].scope(), "src/main.rs:2");
        assert_eq!(merged[2].kind(), "identifier-renamed");
        assert_eq!(merged[2].scope(), "src/main.rs:3");
    }

    /// Two words of one text, with no rename of that text, stay word changes.
    #[test]
    fn words_without_a_rename_stay_word_changes() {
        let lines = vec!["foo".to_string(), "keep".to_string(), "foo".to_string()];
        let mut changes = ChangeList::new();
        changes.add(word(1, "foo", "bar"));
        changes.add(word(3, "foo", "bar"));
        let merged = spans("src/main.rs", &lines, changes);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].kind(), "word-changed");
        assert_eq!(merged[1].kind(), "word-changed");
    }

    /// A line where the name occurs twice keeps the word beside the rename.
    ///
    /// One rename record does not cover both occurrences, so the word is not
    /// folded in. Apply still changes each one on its own.
    #[test]
    fn a_word_on_the_renamed_line_stays_when_the_name_occurs_twice() {
        let lines = vec!["let foo = \"foo\";".to_string()];
        let mut changes = listed([rename(1, "foo", "bar")]);
        changes.add(word(1, "foo", "bar"));
        let merged = spans("src/main.rs", &lines, changes);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].kind(), "identifier-renamed");
        assert_eq!(merged[1].kind(), "word-changed");
    }

    #[test]
    fn a_different_new_name_stays_apart() {
        let lines = vec!["foo".to_string(), "foo".to_string()];
        let changes = listed([rename(1, "foo", "bar"), rename(2, "foo", "baz")]);
        let merged = spans("src/main.rs", &lines, changes);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].scope(), "src/main.rs:1");
        assert_eq!(merged[1].scope(), "src/main.rs:2");
    }

    #[test]
    fn renames_in_one_directory_merge_when_that_directory_is_covered() {
        let sources = vec![
            source("src/a.rs", "foo\n"),
            source("src/b.rs", "foo\n"),
            source("tests/c.rs", "foo\n"),
        ];
        let changes = listed([
            rename_at("src/a.rs", 1, "foo", "bar"),
            rename_at("src/b.rs", 1, "foo", "bar"),
        ]);
        let merged = files(&sources, changes);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].scope(), "src");
    }

    #[test]
    fn an_uncovered_name_in_the_directory_keeps_the_files_apart() {
        let sources = vec![
            source("src/a.rs", "foo\n"),
            source("src/b.rs", "foo\n"),
            source("src/c.rs", "foo\n"),
        ];
        let changes = listed([
            rename_at("src/a.rs", 1, "foo", "bar"),
            rename_at("src/b.rs", 1, "foo", "bar"),
        ]);
        let merged = files(&sources, changes);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].scope(), "src/a.rs:1");
        assert_eq!(merged[1].scope(), "src/b.rs:1");
    }

    /// A word in another file, of the rename's old text and new text, joins it.
    ///
    /// The word is the first path. The merged record is still the rename, and
    /// the word is no longer a separate change.
    #[test]
    fn a_word_in_another_file_joins_the_directory_rename() {
        let sources = vec![
            source("src/a.rs", "// foo\n"),
            source("src/b.rs", "fn foo() {}\n"),
        ];
        let mut changes = listed([rename_at("src/b.rs", 1, "foo", "bar")]);
        changes.add(word_at("src/a.rs", 1, "foo", "bar"));
        let merged = files(&sources, changes);

        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].kind(), "identifier-renamed");
        assert_eq!(merged[0].scope(), "src");
    }

    /// A word whose new text differs leaves an occurrence of the old name.
    ///
    /// The files stay apart. The word stays a word change.
    #[test]
    fn a_word_of_different_text_keeps_the_files_apart() {
        let sources = vec![source("src/a.rs", "foo\n"), source("src/b.rs", "foo\n")];
        let mut changes = listed([rename_at("src/a.rs", 1, "foo", "bar")]);
        changes.add(word_at("src/b.rs", 1, "foo", "baz"));
        let merged = files(&sources, changes);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].kind(), "identifier-renamed");
        assert_eq!(merged[0].scope(), "src/a.rs:1");
        assert_eq!(merged[1].kind(), "word-changed");
        assert_eq!(merged[1].scope(), "src/b.rs:1");
    }

    /// Words of one text in two files, with no rename, stay word changes.
    #[test]
    fn words_in_two_files_without_a_rename_stay_word_changes() {
        let sources = vec![
            source("src/a.rs", "// foo\n"),
            source("src/b.rs", "// foo\n"),
        ];
        let mut changes = ChangeList::new();
        changes.add(word_at("src/a.rs", 1, "foo", "bar"));
        changes.add(word_at("src/b.rs", 1, "foo", "bar"));
        let merged = files(&sources, changes);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].kind(), "word-changed");
        assert_eq!(merged[1].kind(), "word-changed");
    }

    #[test]
    fn a_covered_directory_merges_and_a_later_file_stays_apart() {
        let sources = vec![
            source("other/c.rs", "foo\n"),
            source("other/d.rs", "foo\n"),
            source("src/a.rs", "foo\n"),
            source("src/b.rs", "foo\n"),
        ];
        let changes = listed([
            rename_at("other/c.rs", 1, "foo", "bar"),
            rename_at("src/a.rs", 1, "foo", "bar"),
            rename_at("src/b.rs", 1, "foo", "bar"),
        ]);
        let merged = files(&sources, changes);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].scope(), "other/c.rs:1");
        assert_eq!(merged[1].scope(), "src");
    }

    /// The list after import moves in one file have been merged.
    fn import_spans(path: &str, lines: &[String], mut changes: ChangeList) -> ChangeList {
        let file = Scope::file(path);
        merge_import_spans(&file, lines, &mut changes).expect("file");
        changes
    }

    /// The list after import moves across files have been merged.
    fn import_files(sources: &[SourceText], mut changes: ChangeList) -> ChangeList {
        merge_import_files(sources, &mut changes);
        changes
    }

    fn moved(line: usize, oldname: &str, newname: &str) -> ImportMoved {
        moved_at("src/main.rs", line, oldname, newname)
    }

    fn moved_at(path: &str, line: usize, oldname: &str, newname: &str) -> ImportMoved {
        ImportMoved::new(
            Scope::line(path, line),
            line,
            oldname.to_string(),
            newname.to_string(),
        )
    }

    /// A change list holding these import moves, in order.
    fn listed_imports(items: impl IntoIterator<Item = ImportMoved>) -> ChangeList {
        let mut changes = ChangeList::new();
        for item in items {
            changes.add(item);
        }
        changes
    }

    #[test]
    fn import_moves_of_one_import_merge_across_a_gap_that_lacks_that_import() {
        let lines = vec![
            "use old::path::Item;".to_string(),
            "let keep = 1;".to_string(),
            "use old::path::Item;".to_string(),
        ];
        let changes = listed_imports([
            moved(1, "old::path::Item", "new::place::Item"),
            moved(3, "old::path::Item", "new::place::Item"),
        ]);
        let merged = import_spans("src/main.rs", &lines, changes);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].scope(), "src/main.rs:1-3");
        assert_eq!(merged[0].kind(), "import-moved");
    }

    #[test]
    fn an_uncovered_import_between_moves_keeps_them_apart() {
        let lines = vec![
            "use old::path::Item;".to_string(),
            "use old::path::Item;".to_string(),
            "use old::path::Item;".to_string(),
        ];
        let changes = listed_imports([
            moved(1, "old::path::Item", "new::place::Item"),
            moved(3, "old::path::Item", "new::place::Item"),
        ]);
        let merged = import_spans("src/main.rs", &lines, changes);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].scope(), "src/main.rs:1");
        assert_eq!(merged[1].scope(), "src/main.rs:3");
    }

    #[test]
    fn a_different_new_import_stays_apart() {
        let lines = vec![
            "use old::path::Item;".to_string(),
            "use old::path::Item;".to_string(),
        ];
        let changes = listed_imports([
            moved(1, "old::path::Item", "new::place::Item"),
            moved(2, "old::path::Item", "other::spot::Item"),
        ]);
        let merged = import_spans("src/main.rs", &lines, changes);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].scope(), "src/main.rs:1");
        assert_eq!(merged[1].scope(), "src/main.rs:2");
    }

    #[test]
    fn import_moves_in_one_directory_merge_when_that_directory_is_covered() {
        let sources = vec![
            source("src/a.rs", "use old::path::Item;\n"),
            source("src/b.rs", "use old::path::Item;\n"),
            source("tests/c.rs", "use old::path::Item;\n"),
        ];
        let changes = listed_imports([
            moved_at("src/a.rs", 1, "old::path::Item", "new::place::Item"),
            moved_at("src/b.rs", 1, "old::path::Item", "new::place::Item"),
        ]);
        let merged = import_files(&sources, changes);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].scope(), "src");
        assert_eq!(merged[0].kind(), "import-moved");
    }

    #[test]
    fn an_uncovered_import_in_the_directory_keeps_the_files_apart() {
        let sources = vec![
            source("src/a.rs", "use old::path::Item;\n"),
            source("src/b.rs", "use old::path::Item;\n"),
            source("src/c.rs", "use old::path::Item;\n"),
        ];
        let changes = listed_imports([
            moved_at("src/a.rs", 1, "old::path::Item", "new::place::Item"),
            moved_at("src/b.rs", 1, "old::path::Item", "new::place::Item"),
        ]);
        let merged = import_files(&sources, changes);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].scope(), "src/a.rs:1");
        assert_eq!(merged[1].scope(), "src/b.rs:1");
    }
}
