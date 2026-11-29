//! How widely a change applies, and how a semdif scope string is read back.

/// How widely a change applies.
///
/// `scope_str` is the text a semdif writes as `scope`. Every kind of scope
/// stores that text here, so a semdif and a sort can borrow it without asking
/// which kind this is. [`ScopeKind`] holds what differs. The whole tree is
/// written `.`. A directory is its path. A file is its path. A change inside
/// a named block is written `path[Name]`. A span is one old line, written
/// `path:line`, or a run of old lines, written `path:start-end`.
/// [`Scope::parent`] widens a scope. [`Scope::at_block`] and [`Scope::at_lines`]
/// tighten a file. Another kind is returned as that same scope, whose
/// [`ScopeKind`] says why it cannot be tightened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    scope_str: String,
    kind: ScopeKind,
}

/// What distinguishes one scope from another.
///
/// The semdif text lives on [`Scope`]. A directory and a file use that text
/// as their path. A named block and a line span also name the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ScopeKind {
    /// The whole tree. The scope text is `.`.
    Global,
    /// A directory that holds the files a change covers.
    Directory,
    /// One file.
    File,
    /// A change inside a named block. `name` is that block.
    Block { file: String, name: String },
    /// Old lines of one file. `start` and `end` are 1-based lines in the old file.
    Lines {
        file: String,
        start: usize,
        end: usize,
    },
}

impl Scope {
    /// The whole tree, written `.`.
    pub(crate) fn global() -> Self {
        Scope {
            scope_str: ".".to_string(),
            kind: ScopeKind::Global,
        }
    }

    /// A directory scope.
    ///
    /// `.` is [`ScopeKind::Global`], the whole tree.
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

    /// A change inside a named block, written `path[Name]`.
    ///
    /// `name` is that block.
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
    pub(crate) fn line(path: &str, line: usize) -> Self {
        Self::lines(path, line, line)
    }

    /// A span on the old lines `start` through `end` of `path`.
    ///
    /// One line is written `path:line`. A run is written `path:start-end`.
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

    /// The text written as `scope` in a semdif.
    pub(crate) fn as_str(&self) -> &str {
        &self.scope_str
    }

    /// What distinguishes this scope from the others.
    pub(crate) fn kind(&self) -> &ScopeKind {
        &self.kind
    }

    /// The path this scope names.
    ///
    /// A file, a named block, and a line span name the file. A directory names
    /// itself. [`ScopeKind::Global`] is `.`.
    pub(crate) fn path(&self) -> &str {
        match &self.kind {
            ScopeKind::Block { file, .. } | ScopeKind::Lines { file, .. } => file,
            ScopeKind::Global | ScopeKind::Directory | ScopeKind::File => &self.scope_str,
        }
    }

    /// The directory this scope covers, when it is not limited to one file.
    ///
    /// [`ScopeKind::Global`] covers the whole tree and is written `.`.
    pub(crate) fn directory_path(&self) -> Option<&str> {
        match &self.kind {
            ScopeKind::Global | ScopeKind::Directory => Some(&self.scope_str),
            _ => None,
        }
    }

    /// The first old line, when this scope names lines.
    ///
    /// A scope with no lines reports 0. A directory-scoped rename uses that
    /// same position.
    pub(crate) fn start(&self) -> usize {
        match &self.kind {
            ScopeKind::Lines { start, .. } => *start,
            _ => 0,
        }
    }

    /// The last old line, when this scope names lines.
    ///
    /// A scope with no lines reports 0. A single line has the same start and end.
    pub(crate) fn end(&self) -> usize {
        match &self.kind {
            ScopeKind::Lines { end, .. } => *end,
            _ => 0,
        }
    }

    /// Whether this scope names exactly one old line.
    pub(crate) fn is_single(&self) -> bool {
        match &self.kind {
            ScopeKind::Lines { start, end, .. } => start == end,
            _ => false,
        }
    }

    /// This file tightened to the named block `name`, written `path[Name]`.
    ///
    /// Any other kind is returned unchanged. Its [`ScopeKind`] is the reason.
    /// A line span widens with [`Scope::parent`] before it can name a block.
    pub(crate) fn at_block(&self, name: &str) -> Result<Scope, &Scope> {
        match &self.kind {
            ScopeKind::File => Ok(Scope::block(self.path(), name)),
            _ => Err(self),
        }
    }

    /// This file tightened to the old lines `start` through `end`.
    ///
    /// One line is written `path:line`. A run is written `path:start-end`.
    /// Any other kind is returned unchanged. Its [`ScopeKind`] is the reason.
    ///
    /// The diff still builds the first line scope from a path, so a caller
    /// that already holds a file scope is what tightens through this.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn at_lines(&self, start: usize, end: usize) -> Result<Scope, &Scope> {
        match &self.kind {
            ScopeKind::File => Ok(Scope::lines(self.path(), start, end)),
            _ => Err(self),
        }
    }

    /// The compare error when this scope cannot be tightened.
    ///
    /// The message names the scope text and its [`ScopeKind`].
    pub(crate) fn tighten_error(&self) -> String {
        let kind = match &self.kind {
            ScopeKind::Global => "global scope",
            ScopeKind::Directory => "directory",
            ScopeKind::File => "file",
            ScopeKind::Block { .. } => "named block",
            ScopeKind::Lines { .. } => "line span",
        };
        format!("scope {self} is a {kind}")
    }

    /// The next wider scope.
    ///
    /// A named block and a line span widen to their file. A file widens to
    /// the directory that contains it, and a directory widens to its parent.
    /// A file or directory at the top of the tree widens to the whole tree.
    /// The whole tree stays as it is.
    ///
    /// The diff still builds the first scope from a path, so a caller that
    /// already holds a scope is what widens through this.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn parent(&self) -> Scope {
        match &self.kind {
            ScopeKind::Global => Scope::global(),
            ScopeKind::Directory | ScopeKind::File => containing_directory(&self.scope_str),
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

/// The file and old lines named by a span scope.
///
/// The scope is `path:line` or `path:start-end`. The lines are 1-based lines
/// in the old file, and the end is not before the start. The last `:` separates
/// the path from the lines, so a colon in the path stays in the path.
pub(crate) fn parse_span_scope(scope: &str) -> Result<Scope, String> {
    let Some((path, lines)) = scope.rsplit_once(':') else {
        return Err(span_scope_error(scope));
    };
    if path.is_empty() {
        return Err(span_scope_error(scope));
    }
    let (start, end) = parse_line_span(lines).ok_or_else(|| span_scope_error(scope))?;
    Ok(Scope::lines(path, start, end))
}

/// Reads an identifier-rename or import-moved scope.
///
/// `path:line` and `path:start-end` are line spans. A scope with no line
/// numbers is the directory those files share. `.` is [`ScopeKind::Global`], the
/// whole tree. A line number that is not a real line is an error.
pub(crate) fn parse_rename_scope(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err(span_scope_error(scope));
    }
    if let Some((_, lines)) = scope.rsplit_once(':') {
        if is_line_shaped(lines) {
            return parse_span_scope(scope);
        }
    }
    Ok(Scope::directory(scope))
}

/// A file scope, or a named block written `path[Name]`.
///
/// The name in brackets is the block. Any other text is the file path, kept
/// as it was written.
pub(crate) fn parse_file_scope(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err("scope is empty".to_string());
    }
    if let Some(parsed) = parse_block_scope(scope) {
        return Ok(parsed);
    }
    Ok(Scope::file(scope))
}

/// Reads a scope written on a file or directory change.
///
/// [`ScopeKind::Global`] is the usual scope, written `.`. A path with no line numbers is
/// a directory, so the change can be limited to the directory that contains
/// its path. A line span is `path:line` or `path:start-end`. A named block is
/// `path[Name]`.
pub(crate) fn parse_scope(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err("scope is empty".to_string());
    }
    if let Some((_, lines)) = scope.rsplit_once(':') {
        if is_line_shaped(lines) {
            return parse_span_scope(scope);
        }
    }
    if let Some(parsed) = parse_block_scope(scope) {
        return Ok(parsed);
    }
    Ok(Scope::directory(scope))
}

fn parse_block_scope(scope: &str) -> Option<Scope> {
    let open = scope.rfind('[')?;
    let inside = scope[open + 1..].strip_suffix(']')?;
    if open == 0 || inside.is_empty() || inside.contains('[') {
        return None;
    }
    Some(Scope::block(&scope[..open], inside))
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

fn span_scope_error(scope: &str) -> String {
    format!("span scope must be path:line or path:start-end, not {scope}")
}

#[cfg(test)]
mod tests {
    use super::{parse_file_scope, Scope, ScopeKind};

    #[test]
    fn a_method_scope_names_the_file_and_the_block() {
        let scope = parse_file_scope("src/main.rs[Count]").unwrap();
        assert_eq!(scope.as_str(), "src/main.rs[Count]");
        assert_eq!(scope.path(), "src/main.rs");
        match scope.kind() {
            ScopeKind::Block { name, .. } => assert_eq!(name, "Count"),
            other => panic!("named block parsed as {other:?}"),
        }
        assert_eq!(
            parse_file_scope("src/main.rs").unwrap(),
            Scope::file("src/main.rs")
        );
        assert_eq!(
            parse_file_scope("src/main.rs[Count").unwrap().as_str(),
            "src/main.rs[Count"
        );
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
        assert_eq!(
            Scope::directory("src").tighten_error(),
            "scope src is a directory"
        );
        assert_eq!(Scope::global().tighten_error(), "scope . is a global scope");
    }
}
