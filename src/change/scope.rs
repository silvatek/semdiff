//! How widely a change applies, and how a semdif scope string is read back.

use crate::dialect::{dialect_for_path, Dialect};

/// How widely a change applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    scope_str: String,
    kind: ScopeKind,
}

/// What distinguishes one scope from another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ScopeKind {
    /// The whole tree.
    Global,
    /// A directory that holds the files a change covers.
    Directory,
    /// One file.
    File,
    /// A change inside a named block. `name` is that block.
    Block { file: String, name: String },
    /// Old lines of one file.
    ///
    /// `start` and `end` are 1-based lines. One line has the same start and end.
    Lines {
        file: String,
        start: usize,
        end: usize,
    },
    /// Characters on one old line.
    ///
    /// `line` is that 1-based line. `start` is where the text starts and
    /// `end` is the character just past it. Both count one Rust `char`. A
    /// span is one line, not a range of lines. It is used when the line
    /// alone does not say which change.
    Span {
        file: String,
        line: usize,
        start: usize,
        end: usize,
    },
}

impl Scope {
    /// The whole tree.
    pub(crate) fn global() -> Self {
        Scope {
            scope_str: ".".to_string(),
            kind: ScopeKind::Global,
        }
    }

    /// A directory scope.
    pub(crate) fn directory(path: &str) -> Self {
        if path == "." {
            Self::global()
        } else {
            Scope {
                scope_str: path.to_string(),
                kind: ScopeKind::Directory,
            }
        }
    }

    /// A change that applies to one file.
    pub(crate) fn file(path: &str) -> Self {
        Scope {
            scope_str: path.to_string(),
            kind: ScopeKind::File,
        }
    }

    /// A change inside the named block `name`.
    pub(crate) fn block(file: &str, name: &str) -> Self {
        Scope {
            scope_str: format!("{file}[{name}]"),
            kind: ScopeKind::Block {
                file: file.to_string(),
                name: name.to_string(),
            },
        }
    }

    /// A span on the old `line` of `path`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn line(path: &str, line: usize) -> Self {
        Self::lines(path, line, line)
    }

    /// A span on the old lines `start` through `end` of `path`.
    pub(crate) fn lines(path: &str, start: usize, end: usize) -> Self {
        let scope_str = if start == end {
            format!("{path}:{start}")
        } else {
            format!("{path}:{start}-{end}")
        };
        Scope {
            scope_str,
            kind: ScopeKind::Lines {
                file: path.to_string(),
                start,
                end,
            },
        }
    }

    /// The characters from `start` up to `end` on the old `line` of `path`.
    ///
    /// `start` is where the text starts. `end` is the character just past the
    /// text. Both count one Rust `char`, not a byte. The scope is one line.
    pub(crate) fn span(path: &str, line: usize, start: usize, end: usize) -> Self {
        Scope {
            scope_str: format!("{path}:{line}({start}-{end})"),
            kind: ScopeKind::Span {
                file: path.to_string(),
                line,
                start,
                end,
            },
        }
    }

    /// The semdif text for this scope.
    pub(crate) fn as_str(&self) -> &str {
        &self.scope_str
    }

    /// What distinguishes this scope from the others.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn kind(&self) -> &ScopeKind {
        &self.kind
    }

    /// The path this scope names.
    pub(crate) fn path(&self) -> &str {
        match &self.kind {
            ScopeKind::Block { file, .. }
            | ScopeKind::Lines { file, .. }
            | ScopeKind::Span { file, .. } => file,
            ScopeKind::Global | ScopeKind::Directory | ScopeKind::File => &self.scope_str,
        }
    }

    /// The dialect of the file names this scope lists.
    ///
    /// [`Scope::path`] supplies the file name. The dialect is returned when
    /// every file name has a valid extension and those extensions are the
    /// same. A name with no listed extension has no dialect.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn dialect(&self) -> Option<&'static Dialect> {
        dialect_for_path(self.path())
    }

    /// The directory this scope covers, when it is not limited to one file.
    ///
    /// [`ScopeKind::Global`] covers the whole tree.
    pub(crate) fn directory_path(&self) -> Option<&str> {
        match &self.kind {
            ScopeKind::Global | ScopeKind::Directory => Some(&self.scope_str),
            _ => None,
        }
    }

    /// The first old line this scope names.
    ///
    /// A span names one line, so this is that line. A scope with no line reports 0.
    pub(crate) fn start(&self) -> usize {
        match &self.kind {
            ScopeKind::Lines { start, .. } => *start,
            ScopeKind::Span { line, .. } => *line,
            _ => 0,
        }
    }

    /// The last old line this scope names.
    ///
    /// A span names one line, so this is that line, not a range. A scope with
    /// no line reports 0. A single line has the same start and end.
    pub(crate) fn end(&self) -> usize {
        match &self.kind {
            ScopeKind::Lines { end, .. } => *end,
            ScopeKind::Span { line, .. } => *line,
            _ => 0,
        }
    }

    /// Whether this scope names exactly one old line.
    ///
    /// A span does. A line scope does when its start and end are that line.
    pub(crate) fn is_single(&self) -> bool {
        match &self.kind {
            ScopeKind::Lines { start, end, .. } => start == end,
            ScopeKind::Span { .. } => true,
            _ => false,
        }
    }

    /// The characters this span names.
    ///
    /// `start` is where the text starts. `end` is the character just past the
    /// text. A line scope has none.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn character_range(&self) -> Option<(usize, usize)> {
        match &self.kind {
            ScopeKind::Span { start, end, .. } => Some((*start, *end)),
            _ => None,
        }
    }

    /// This file tightened to the named block `name`.
    ///
    /// Any other kind is returned unchanged as the error. Its [`ScopeKind`] is the reason.
    pub(crate) fn at_block(&self, name: &str) -> Result<Scope, &Scope> {
        match &self.kind {
            ScopeKind::File => Ok(Scope::block(self.path(), name)),
            _ => Err(self),
        }
    }

    /// This file tightened to the old lines `start` through `end`.
    ///
    /// Any other kind is returned unchanged as the error. Its [`ScopeKind`] is the reason.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn at_lines(&self, start: usize, end: usize) -> Result<Scope, &Scope> {
        match &self.kind {
            ScopeKind::File => Ok(Scope::lines(self.path(), start, end)),
            _ => Err(self),
        }
    }

    /// This one old line tightened to a span from `start` up to `end`.
    ///
    /// `start` is where the text starts. `end` is the character just past the
    /// text. Both count one Rust `char`. A scope that is not one old line is
    /// returned unchanged as the error.
    pub(crate) fn at_span(&self, start: usize, end: usize) -> Result<Scope, &Scope> {
        match &self.kind {
            ScopeKind::Lines {
                start: line,
                end: line_end,
                ..
            } if line == line_end && end >= start => {
                Ok(Scope::span(self.path(), *line, start, end))
            }
            _ => Err(self),
        }
    }

    /// The compare error when `operation` cannot tighten this scope.
    ///
    /// The message names that operation, the scope text, and its [`ScopeKind`].
    pub(crate) fn tighten_error(&self, operation: &str) -> String {
        let kind = match &self.kind {
            ScopeKind::Global => "global scope",
            ScopeKind::Directory => "directory",
            ScopeKind::File => "file",
            ScopeKind::Block { .. } => "named block",
            ScopeKind::Lines { .. } => "line span",
            ScopeKind::Span { .. } => "span",
        };
        format!("cannot {operation}: scope {self} is a {kind}")
    }

    /// The scope written as `text`.
    ///
    /// A span is the characters on one old line. A line scope is old lines.
    /// A bracketed name is a named block. Any other path is a directory, and
    /// `.` is the whole tree. An empty path is an error.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        if is_span(text) {
            return parse_span(text);
        }
        if is_lines(text) {
            return parse_lines(text);
        }
        if let Some(block) = parse_block(text) {
            return Ok(block);
        }
        parse_directory(text)
    }

    /// The next wider scope.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn parent(&self) -> Scope {
        match &self.kind {
            ScopeKind::Global => Scope::global(),
            ScopeKind::Directory | ScopeKind::File => containing_directory(&self.scope_str),
            ScopeKind::Span { file, line, .. } => Scope::line(file, *line),
            ScopeKind::Block { file, .. } | ScopeKind::Lines { file, .. } => Scope::file(file),
        }
    }
}

/// The directory that contains `path`, or the whole tree when `path` is at the top.
#[cfg_attr(not(test), allow(dead_code))]
fn containing_directory(path: &str) -> Scope {
    match path.rsplit_once('/') {
        Some((directory, name)) if !directory.is_empty() && !name.is_empty() => {
            Scope::directory(directory)
        }
        _ => Scope::global(),
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl std::fmt::Display for Scope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl PartialEq<str> for Scope {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

/// Old lines of one file.
///
/// The lines are 1-based, and the end is not before the start.
pub(crate) fn parse_lines(scope: &str) -> Result<Scope, String> {
    let Some((path, lines)) = scope.rsplit_once(':') else {
        return Err(lines_scope_error(scope));
    };
    if path.is_empty() {
        return Err(lines_scope_error(scope));
    }
    let (start, end) = parse_line_span(lines).ok_or_else(|| lines_scope_error(scope))?;
    Ok(Scope::lines(path, start, end))
}

/// Whether `scope` is written as old lines of a file.
///
/// A zero, or a range whose end comes first, still has this form.
/// [`parse_lines`] rejects that text.
pub(crate) fn is_lines(scope: &str) -> bool {
    match scope.rsplit_once(':') {
        Some((_, lines)) => is_line_shaped(lines),
        None => false,
    }
}

/// A named block, when `scope` is written as one.
pub(crate) fn parse_block(scope: &str) -> Option<Scope> {
    let open = scope.rfind('[')?;
    let inside = scope[open + 1..].strip_suffix(']')?;
    if open == 0 || inside.is_empty() || inside.contains('[') {
        return None;
    }
    Some(Scope::block(&scope[..open], inside))
}

/// One file.
///
/// An empty path is an error. Text that also has the form of another kind is
/// still a file path.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn parse_file(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err("scope is empty".to_string());
    }
    Ok(Scope::file(scope))
}

/// A directory.
///
/// `.` is the whole tree. An empty path is an error. Text that also has the
/// form of another kind is still a directory path.
pub(crate) fn parse_directory(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err("scope is empty".to_string());
    }
    Ok(Scope::directory(scope))
}

/// Whether `scope` is written as characters on one old line.
///
/// A line of zero, or a range whose end comes first, still has this form.
/// [`parse_span`] rejects that text. A range of lines does not have this form.
fn is_span(scope: &str) -> bool {
    let Some((_, rest)) = scope.rsplit_once(':') else {
        return false;
    };
    let Some((line, range)) = rest.split_once('(') else {
        return false;
    };
    let Some(range) = range.strip_suffix(')') else {
        return false;
    };
    let Some((start, end)) = range.split_once('-') else {
        return false;
    };
    is_digits(line) && is_digits(start) && is_digits(end)
}

/// Characters on one old line.
///
/// The line is 1-based. `start` and `end` count Rust characters, and the end
/// is not before the start. `start` may be 0. The scope is not a range of lines.
fn parse_span(scope: &str) -> Result<Scope, String> {
    let Some((path, rest)) = scope.rsplit_once(':') else {
        return Err(span_scope_error(scope));
    };
    if path.is_empty() {
        return Err(span_scope_error(scope));
    }
    let Some((line, range)) = rest.split_once('(') else {
        return Err(span_scope_error(scope));
    };
    let Some(range) = range.strip_suffix(')') else {
        return Err(span_scope_error(scope));
    };
    let Some((start, end)) = range.split_once('-') else {
        return Err(span_scope_error(scope));
    };
    let line = line_number(line).ok_or_else(|| span_scope_error(scope))?;
    let start = character_offset(start).ok_or_else(|| span_scope_error(scope))?;
    let end = character_offset(end).ok_or_else(|| span_scope_error(scope))?;
    if end < start {
        return Err(span_scope_error(scope));
    }
    Ok(Scope::span(path, line, start, end))
}

fn character_offset(text: &str) -> Option<usize> {
    text.parse::<usize>().ok()
}

fn span_scope_error(scope: &str) -> String {
    format!("span scope must be path:line(start-end), not {scope}")
}

fn parse_line_span(lines: &str) -> Option<(usize, usize)> {
    let (start, end) = if let Some((start, end)) = lines.split_once('-') {
        (line_number(start)?, line_number(end)?)
    } else {
        let line = line_number(lines)?;
        (line, line)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn line_number(text: &str) -> Option<usize> {
    match text.parse::<usize>() {
        Ok(number) if number >= 1 => Some(number),
        _ => None,
    }
}

fn is_line_shaped(lines: &str) -> bool {
    let mut parts = lines.split('-');
    let Some(start) = parts.next() else {
        return false;
    };
    if !is_digits(start) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(end) => parts.next().is_none() && is_digits(end),
    }
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|character| character.is_ascii_digit())
}

fn lines_scope_error(scope: &str) -> String {
    format!("line scope must be path:line or path:start-end, not {scope}")
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::{
        is_lines, parse_block, parse_directory, parse_file, parse_lines, Scope, ScopeKind,
    };
    use crate::dialect::{ANSI_C, GO, JAVA, JAVASCRIPT, PYTHON, RUST};

    #[test]
    fn a_scope_reports_the_dialect_when_every_file_name_has_the_same_extension() {
        assert_eq!(Scope::file("src/main.rs").dialect(), Some(&RUST));
        assert_eq!(Scope::file("pkg/__init__.py").dialect(), Some(&PYTHON));
        assert_eq!(Scope::file("src/main.js").dialect(), Some(&JAVASCRIPT));
        assert_eq!(Scope::file("src/main.c").dialect(), Some(&ANSI_C));
        assert_eq!(Scope::file("src/fib.h").dialect(), Some(&ANSI_C));
        assert_eq!(Scope::file("src/Main.java").dialect(), Some(&JAVA));
        assert_eq!(Scope::file("src/main.go").dialect(), Some(&GO));
        assert_eq!(Scope::file("src/pkg/main.rs").dialect(), Some(&RUST));
        assert_eq!(Scope::file("foo.bar.rs").dialect(), Some(&RUST));
        assert_eq!(Scope::block("src/main.rs", "Count").dialect(), Some(&RUST));
        assert_eq!(Scope::lines("calc.py", 4, 6).dialect(), Some(&PYTHON));
        assert_eq!(Scope::line("src/main.go", 2).dialect(), Some(&GO));
        assert_eq!(Scope::directory("src/main.rs").dialect(), Some(&RUST));

        assert_eq!(Scope::file("notes.txt").dialect(), None);
        assert_eq!(Scope::file("notes.json").dialect(), None);
        assert_eq!(Scope::file("main.rs.bak").dialect(), None);
        assert_eq!(Scope::file("Makefile").dialect(), None);
        assert_eq!(Scope::file("Main.RS").dialect(), None);
        assert_eq!(Scope::block("notes.txt", "Count").dialect(), None);
        assert_eq!(Scope::lines("notes.txt", 1, 3).dialect(), None);
        assert_eq!(Scope::directory("src").dialect(), None);
        assert_eq!(Scope::global().dialect(), None);
    }

    #[test]
    fn a_line_scope_names_the_file_and_the_old_lines() {
        let scope = parse_lines("src/main.rs:37").unwrap();
        assert_eq!(scope.as_str(), "src/main.rs:37");
        assert_eq!(scope.path(), "src/main.rs");
        assert_eq!(scope.start(), 37);
        assert_eq!(scope.end(), 37);

        let range = parse_lines("src/main.rs:35-38").unwrap();
        assert_eq!(range.as_str(), "src/main.rs:35-38");
        assert_eq!(range.start(), 35);
        assert_eq!(range.end(), 38);

        let colon = parse_lines("weird:name.rs:4").unwrap();
        assert_eq!(colon.path(), "weird:name.rs");
        assert_eq!(colon.start(), 4);

        assert!(parse_lines("src/main.rs").is_err());
        assert!(parse_lines("src/main.rs:0").is_err());
        assert!(parse_lines("src/main.rs:46-37").is_err());
        assert!(parse_lines(":1").is_err());
        assert!(is_lines("src/main.rs:0"));
        assert!(is_lines("src/main.rs:46-37"));
        assert!(!is_lines("src/main.rs"));
        assert!(!is_lines("src/main.rs:abc"));
    }

    #[test]
    fn a_block_scope_names_the_file_and_the_block() {
        let scope = parse_block("src/main.rs[Count]").unwrap();
        assert_eq!(scope.as_str(), "src/main.rs[Count]");
        assert_eq!(scope.path(), "src/main.rs");
        match scope.kind() {
            ScopeKind::Block { name, .. } => assert_eq!(name, "Count"),
            other => panic!("named block parsed as {other:?}"),
        }
        assert!(parse_block("src/main.rs").is_none());
        assert!(parse_block("src/main.rs[Count").is_none());
    }

    #[test]
    fn a_file_scope_is_the_path_and_a_directory_scope_is_the_path() {
        assert_eq!(
            parse_file("src/main.rs").unwrap(),
            Scope::file("src/main.rs")
        );
        assert_eq!(
            parse_file("src/main.rs[Count").unwrap().as_str(),
            "src/main.rs[Count"
        );
        assert!(parse_file("").is_err());
        assert_eq!(parse_directory("src").unwrap(), Scope::directory("src"));
        assert_eq!(parse_directory(".").unwrap(), Scope::global());
        assert!(parse_directory("").is_err());
    }

    #[test]
    fn parse_reads_each_scope_kind_from_its_text() {
        assert!(matches!(
            Scope::parse("src/main.rs:4").unwrap().kind(),
            ScopeKind::Lines { .. }
        ));
        assert!(matches!(
            Scope::parse("src/main.rs[Count]").unwrap().kind(),
            ScopeKind::Block { .. }
        ));
        assert_eq!(Scope::parse("src").unwrap(), Scope::directory("src"));
        assert_eq!(Scope::parse(".").unwrap(), Scope::global());
        assert!(matches!(
            Scope::parse("src/main.rs:2(4-19)").unwrap().kind(),
            ScopeKind::Span {
                line: 2,
                start: 4,
                end: 19,
                ..
            }
        ));
        assert!(matches!(
            Scope::parse("src/main.rs:2-4").unwrap().kind(),
            ScopeKind::Lines { .. }
        ));
        assert!(Scope::parse("src/main.rs:0").is_err());
        assert!(Scope::parse("").is_err());
    }

    #[test]
    fn a_character_scope_names_the_characters_on_one_old_line() {
        let scope = Scope::parse("src/main.rs:2(4-19)").unwrap();
        assert_eq!(scope, Scope::span("src/main.rs", 2, 4, 19));
        assert_eq!(scope.path(), "src/main.rs");
        assert_eq!(scope.start(), 2);
        assert_eq!(scope.end(), 2);
        assert!(scope.is_single());
        assert_eq!(scope.character_range(), Some((4, 19)));
        assert_eq!(scope.parent(), Scope::line("src/main.rs", 2));
        assert!(matches!(scope.kind(), ScopeKind::Span { .. }));

        let at_start = Scope::parse("src/main.rs:2(0-3)").unwrap();
        assert_eq!(at_start.character_range(), Some((0, 3)));
        let empty = Scope::parse("weird:name.rs:2(4-4)").unwrap();
        assert_eq!(empty.path(), "weird:name.rs");
        assert_eq!(empty.character_range(), Some((4, 4)));
        assert_eq!(
            Scope::parse("src/main.rs:2(04-019)").unwrap().as_str(),
            "src/main.rs:2(4-19)"
        );

        assert!(Scope::parse("src/main.rs:0(1-2)").is_err());
        assert!(Scope::parse("src/main.rs:2(5-4)").is_err());
        assert!(Scope::parse(":2(1-2)").is_err());
        assert!(!is_lines("src/main.rs:2(4-19)"));
        assert_eq!(
            Scope::parse("src/main.rs:2").unwrap().character_range(),
            None
        );
        assert_eq!(Scope::line("src/main.rs", 2).as_str(), "src/main.rs:2");
    }

    #[test]
    fn a_scope_widens_to_its_parent_and_a_file_can_tighten() {
        let file = Scope::file("src/main.rs");
        assert_eq!(file.parent(), Scope::directory("src"));
        assert_eq!(
            Scope::file("src/pkg/main.rs").parent(),
            Scope::directory("src/pkg")
        );
        assert_eq!(
            Scope::directory("src/pkg").parent(),
            Scope::directory("src")
        );
        assert_eq!(Scope::file("main.rs").parent(), Scope::global());
        assert_eq!(Scope::directory("src").parent(), Scope::global());
        assert_eq!(Scope::global().parent(), Scope::global());

        let lines = file.at_lines(4, 6).expect("file");
        assert_eq!(lines, Scope::lines("src/main.rs", 4, 6));
        assert_eq!(lines.parent(), file);
        assert_eq!(
            file.at_lines(4, 4).expect("file"),
            Scope::line("src/main.rs", 4)
        );

        let block = file.at_block("Count").expect("file");
        assert_eq!(block, Scope::block("src/main.rs", "Count"));
        assert_eq!(block.parent(), file);

        let global = Scope::global();
        assert_eq!(global.at_block("Count"), Err(&global));
        let directory = Scope::directory("src");
        assert_eq!(directory.at_lines(4, 6), Err(&directory));
        let named = Scope::block("src/main.rs", "Count");
        assert_eq!(named.at_block("Other"), Err(&named));
        let line = Scope::line("src/main.rs", 4);
        assert_eq!(line.at_lines(4, 6), Err(&line));
        let characters = line.at_span(4, 19).expect("one line tightens to a span");
        assert_eq!(characters, Scope::span("src/main.rs", 4, 4, 19));
        assert_eq!(characters.as_str(), "src/main.rs:4(4-19)");
        assert_eq!(characters.character_range(), Some((4, 19)));
        assert_eq!(characters.start(), 4);
        assert_eq!(characters.end(), 4);
        assert!(characters.is_single());
        assert_eq!(characters.parent(), line);
        assert_eq!(characters.at_span(1, 2), Err(&characters));
        assert_eq!(file.at_span(4, 19), Err(&file));
        assert_eq!(lines.at_span(0, 2), Err(&lines));
        assert_eq!(line.at_span(5, 4), Err(&line));
        assert_eq!(
            Scope::directory("src").tighten_error("tighten to a named block"),
            "cannot tighten to a named block: scope src is a directory"
        );
        assert_eq!(
            characters.tighten_error("tighten to old lines"),
            "cannot tighten to old lines: scope src/main.rs:4(4-19) is a span"
        );
        assert_eq!(
            Scope::global().tighten_error("tighten to old lines"),
            "cannot tighten to old lines: scope . is a global scope"
        );
    }
}
