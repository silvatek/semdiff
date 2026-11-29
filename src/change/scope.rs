//! How widely a change applies, and how a semdif scope string is read back.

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
    /// Old lines of one file. `start` and `end` are 1-based lines in the old file.
    Lines {
        file: String,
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
    ///
    /// A caller that already holds a file scope tightens it with [`Scope::at_lines`].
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

    /// The semdif text for this scope.
    pub(crate) fn as_str(&self) -> &str {
        &self.scope_str
    }

    /// What distinguishes this scope from the others.
    pub(crate) fn kind(&self) -> &ScopeKind {
        &self.kind
    }

    /// The path this scope names.
    pub(crate) fn path(&self) -> &str {
        match &self.kind {
            ScopeKind::Block { file, .. } | ScopeKind::Lines { file, .. } => file,
            ScopeKind::Global | ScopeKind::Directory | ScopeKind::File => &self.scope_str,
        }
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

    /// The first old line, when this scope names lines.
    ///
    /// A scope with no lines reports 0.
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
        };
        format!("cannot {operation}: scope {self} is a {kind}")
    }

    /// The next wider scope.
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
/// The lines are 1-based lines in the old file, and the end is not before the
/// start.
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

/// A file, or a named block in that file.
pub(crate) fn parse_file_scope(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err("scope is empty".to_string());
    }
    if let Some(parsed) = parse_block_scope(scope) {
        return Ok(parsed);
    }
    Ok(Scope::file(scope))
}

/// Reads the scope of a file or directory change.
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
            Scope::directory("src").tighten_error("tighten to a named block"),
            "cannot tighten to a named block: scope src is a directory"
        );
        assert_eq!(
            Scope::global().tighten_error("tighten to old lines"),
            "cannot tighten to old lines: scope . is a global scope"
        );
    }
}
