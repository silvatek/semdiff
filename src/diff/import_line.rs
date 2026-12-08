//! Recognizing an import on one line, and replacing its path.
//!
//! A dialect lists the keywords that introduce an import, and where the path
//! sits on that line. Replacing that path is how an import move is replayed.

use crate::dialect::{dialect_for_path, Dialect, IdentifierCharacters, ImportPath, ANSI_C};
use crate::diff::span_changes::{
    character_is_escaped, directive_at, keyword_at, line_comment_marker, widen, Edge, Span,
    WidenContext,
};

/// The old and new import paths, when replacing the old path yields `new_line`.
///
/// Both lines have to start with an import keyword. The paths have to differ.
/// Anything else on the line, including the keyword, the spacing, the quotes
/// or brackets around a path, a trailing semicolon, and a trailing line
/// comment, has to stay. `None` leaves the edit as a line modification.
pub(crate) fn import_move(path: &str, old_line: &str, new_line: &str) -> Option<(String, String)> {
    let dialect = dialect_for_path(path)?;
    let old = located_import(dialect, old_line)?;
    let new = located_import(dialect, new_line)?;
    if old.path == new.path {
        return None;
    }
    let replaced = splice(old_line, old.start, old.end, new.path);
    if replaced != new_line {
        return None;
    }
    Some((old.path.to_string(), new.path.to_string()))
}

/// The byte range of `path` when it is the import path on this line.
///
/// `Ok(None)` means the line does not import `path`. A file with no dialect
/// is an error, so a highlight does not mark a different piece.
pub(crate) fn import_range(
    file: &str,
    line: &str,
    import_path: &str,
) -> Result<Option<(usize, usize)>, String> {
    let dialect = dialect_for_path(file)
        .ok_or_else(|| format!("{file} has no dialect for an import move"))?;
    let Some(import) = located_import(dialect, line) else {
        return Ok(None);
    };
    if import.path != import_path {
        return Ok(None);
    }
    Ok(Some((import.start, import.end)))
}

/// How many times `import_path` is the import path on this line.
///
/// A line has one import or none, so the count is 1 or 0. `None` means the
/// file has no dialect, so the line is not read for imports.
pub(crate) fn import_occurrence(file: &str, line: &str, import_path: &str) -> Option<usize> {
    let dialect = dialect_for_path(file)?;
    match located_import(dialect, line) {
        Some(import) if import.path == import_path => Some(1),
        _ => Some(0),
    }
}

/// Replaces the import path on this line when it is `old_path`.
///
/// A line that is not that import is an error, so apply does not write a
/// different edit. A file with no dialect is an error for the same reason.
pub(crate) fn replace_import(
    file: &str,
    line: &str,
    old_path: &str,
    new_path: &str,
) -> Result<String, String> {
    let dialect = dialect_for_path(file)
        .ok_or_else(|| format!("{file} has no dialect for an import move"))?;
    let Some(import) = located_import(dialect, line) else {
        return Err(format!("{old_path} is not the import on this line"));
    };
    if import.path != old_path {
        return Err(format!("{old_path} is not the import on this line"));
    }
    Ok(splice(line, import.start, import.end, new_path))
}

/// Replaces the import path on this line when it is `old_path`.
///
/// A line that is not that import stays as it is. A file with no dialect is
/// an error, so apply does not write a different edit.
pub(crate) fn replace_import_every(
    file: &str,
    line: &str,
    old_path: &str,
    new_path: &str,
) -> Result<String, String> {
    let dialect = dialect_for_path(file)
        .ok_or_else(|| format!("{file} has no dialect for an import move"))?;
    let Some(import) = located_import(dialect, line) else {
        return Ok(line.to_string());
    };
    if import.path != old_path {
        return Ok(line.to_string());
    }
    Ok(splice(line, import.start, import.end, new_path))
}

/// The import path on one line, and where it sits.
struct LocatedImport<'a> {
    path: &'a str,
    start: usize,
    end: usize,
}

/// The import path on `line`, when the line starts with one of the dialect's keywords.
///
/// Leading whitespace is skipped. The keyword grows through the characters of
/// the dialect's import keywords. Where the path sits is [`ImportPath`]. An
/// empty path is not an import.
fn located_import<'a>(dialect: &Dialect, line: &'a str) -> Option<LocatedImport<'a>> {
    let content_end = line_comment_marker(dialect, line).unwrap_or(line.len());
    let head = &line[..content_end];
    let skipped = head.len() - head.trim_start().len();
    let body = head.trim_start();
    let keyword = matching_keyword(dialect, body)?;
    let after_keyword = skipped + keyword.len();
    match dialect.import_path {
        ImportPath::AfterKeyword => remainder_path(line, after_keyword, content_end),
        ImportPath::Module => module_path(
            dialect,
            &dialect.identifier_characters,
            keyword,
            line,
            after_keyword,
            content_end,
        ),
        ImportPath::Delimited => delimited_path(dialect, line, after_keyword, content_end),
        ImportPath::AfterFrom => string_after_from(dialect, line, after_keyword, content_end),
    }
}

/// The path after the keyword, without a trailing semicolon.
fn remainder_path<'a>(
    line: &'a str,
    after_keyword: usize,
    content_end: usize,
) -> Option<LocatedImport<'a>> {
    let rest = &line[after_keyword..content_end];
    let start = after_keyword + (rest.len() - rest.trim_start().len());
    let tail = &line[start..content_end];
    let path_len = import_path_len(tail.trim_end());
    if path_len == 0 {
        return None;
    }
    Some(LocatedImport {
        path: &line[start..start + path_len],
        start,
        end: start + path_len,
    })
}

/// The module before `import` when the keyword is `from`, otherwise the remainder.
fn module_path<'a>(
    dialect: &Dialect,
    characters: &IdentifierCharacters,
    keyword: &str,
    line: &'a str,
    after_keyword: usize,
    content_end: usize,
) -> Option<LocatedImport<'a>> {
    if keyword != "from" {
        return remainder_path(line, after_keyword, content_end);
    }
    let rest = &line[after_keyword..content_end];
    let start = after_keyword + (rest.len() - rest.trim_start().len());
    let body = &line[start..content_end];
    let import_at = whole_word(dialect, characters, body, "import", 0)?;
    let before = body[..import_at].trim_end();
    if before.is_empty() {
        return None;
    }
    let end = start + before.len();
    Some(LocatedImport {
        path: &line[start..end],
        start,
        end,
    })
}

/// The text inside the first `"` `"` or `<` `>` after the keyword.
fn delimited_path<'a>(
    dialect: &Dialect,
    line: &'a str,
    after_keyword: usize,
    content_end: usize,
) -> Option<LocatedImport<'a>> {
    let clause = &line[after_keyword..content_end];
    let quote = clause.find('"');
    let angle = clause.find('<');
    let (mark, closer) = match (quote, angle) {
        (Some(quote_at), Some(angle_at)) if angle_at < quote_at => (angle_at, ">"),
        (Some(quote_at), _) => (quote_at, "\""),
        (None, Some(angle_at)) => (angle_at, ">"),
        (None, None) => return None,
    };
    let interior = after_keyword + mark + 1;
    let inside = line.get(interior..content_end).unwrap_or("");
    if inside.starts_with(closer) {
        return None;
    }
    let character = inside.chars().next()?;
    let end = widen(
        &Span::simple(line, interior..interior + character.len_utf8()),
        &WidenContext::new(dialect),
        |_, context| match context.edge {
            Edge::Start => context.span.start > interior,
            Edge::End => {
                context.span.end < content_end
                    && !context.line[context.span.end..content_end].starts_with(closer)
            }
        },
    )?
    .range()
    .end;
    if end == interior || !line[end..content_end].starts_with(closer) {
        return None;
    }
    Some(LocatedImport {
        path: &line[interior..end],
        start: interior,
        end,
    })
}

/// The quoted string after the first `from` that introduces one.
///
/// A binding named `from` is skipped, because the path follows the keyword.
fn string_after_from<'a>(
    dialect: &Dialect,
    line: &'a str,
    after_keyword: usize,
    content_end: usize,
) -> Option<LocatedImport<'a>> {
    let clause = &line[after_keyword..content_end];
    let mut search = 0;
    while let Some(at) = whole_word(
        dialect,
        &dialect.identifier_characters,
        clause,
        "from",
        search,
    ) {
        let after_from = after_keyword + at + "from".len();
        if let Some(import) = quoted_path(dialect, line, after_from, content_end) {
            return Some(import);
        }
        search = at + "from".len();
    }
    None
}

/// The interior of the string that `line[from..limit]` opens, after whitespace.
fn quoted_path<'a>(
    dialect: &Dialect,
    line: &'a str,
    from: usize,
    limit: usize,
) -> Option<LocatedImport<'a>> {
    let rest = &line[from..limit];
    let start_search = from + (rest.len() - rest.trim_start().len());
    let text = &line[start_search..limit];
    let delimiter = dialect
        .string_delimiters
        .iter()
        .filter(|delimiter| !delimiter.start.is_empty() && text.starts_with(delimiter.start))
        .max_by_key(|delimiter| delimiter.start.len())?;
    let interior = start_search + delimiter.start.len();
    if delimiter.end.is_empty() {
        return None;
    }
    let inside = line.get(interior..limit).unwrap_or("");
    if inside.starts_with(delimiter.end) {
        return None;
    }
    let character = inside.chars().next()?;
    let end = widen(
        &Span::simple(line, interior..interior + character.len_utf8()),
        &WidenContext::new(dialect),
        |character, context| {
            if context.edge == Edge::Start {
                return context.span.start > interior;
            }
            if context.span.end >= limit {
                return false;
            }
            if let Some(escape) = dialect.string_escape {
                if character == escape
                    || character_is_escaped(context.line, context.span.end, escape)
                {
                    return true;
                }
            }
            !context.line[context.span.end..limit].starts_with(delimiter.end)
        },
    )?
    .range()
    .end;
    if end == interior || !line[end..limit].starts_with(delimiter.end) {
        return None;
    }
    Some(LocatedImport {
        path: &line[interior..end],
        start: interior,
        end,
    })
}

/// The length of the import path at the start of `tail`.
///
/// `tail` has already had its trailing whitespace removed. One trailing
/// semicolon is statement punctuation, not part of the path, and whitespace
/// before that semicolon is not either.
fn import_path_len(tail: &str) -> usize {
    let Some(without_semicolon) = tail.strip_suffix(';') else {
        return tail.len();
    };
    without_semicolon.trim_end().len()
}

/// The import introducer that `text` starts with.
///
/// The word grows through the identifier characters, so the finished word is
/// the whole name. It matches when that name is one of the import keywords.
/// `use` does not match `useful`. ANSI C has no import keyword; its
/// introducer is the directive `#include`.
fn matching_keyword<'a>(dialect: &Dialect, text: &'a str) -> Option<&'a str> {
    if let Some(seed) = text.chars().next() {
        if let Some(found) = keyword_at(
            dialect,
            &dialect.identifier_characters,
            &Span::simple(text, 0..seed.len_utf8()),
            dialect.import_keywords,
        ) {
            if found.original_start == 0 {
                return found.original_text;
            }
        }
    }
    if std::ptr::eq(dialect, &ANSI_C) {
        return directive_at(
            dialect,
            &dialect.identifier_characters,
            text,
            0,
            "include",
            '#',
        )
        .filter(|directive| text.starts_with(directive));
    }
    None
}

/// The offset of `word` in `text`, at or after `from`.
///
/// The match is the whole name. A longer name is not `word`. `from` does not
/// match `fromage`.
fn whole_word(
    dialect: &Dialect,
    characters: &IdentifierCharacters,
    text: &str,
    word: &str,
    from: usize,
) -> Option<usize> {
    if word.is_empty() || from > text.len() {
        return None;
    }
    let mut search = from;
    while let Some(found) = text[search..].find(word) {
        let at = search + found;
        if let Some(found) = keyword_at(
            dialect,
            characters,
            &Span::simple(text, at..at + word.len()),
            &[word],
        ) {
            if found.original_text == Some(word) {
                return Some(found.original_start);
            }
        }
        let next = at + word.len();
        if next <= search {
            break;
        }
        search = next;
    }
    None
}

/// `line` with `line[start..end]` replaced by `path`.
fn splice(line: &str, start: usize, end: usize, path: &str) -> String {
    let mut replaced = String::new();
    replaced.push_str(&line[..start]);
    replaced.push_str(path);
    replaced.push_str(&line[end..]);
    replaced
}

#[cfg(test)]
mod tests {
    use super::import_move;

    fn paths(file: &str, old_line: &str, new_line: &str) -> Option<(String, String)> {
        import_move(file, old_line, new_line)
    }

    #[test]
    fn a_line_that_starts_with_an_import_keyword_names_the_path() {
        assert_eq!(
            paths(
                "src/main.rs",
                "use old::path::Item;",
                "use new::place::Item;"
            ),
            Some((
                "old::path::Item".to_string(),
                "new::place::Item".to_string()
            ))
        );
        assert_eq!(
            paths(
                "src/main.rs",
                "    use old::path::Item;",
                "    use new::place::Item;"
            ),
            Some((
                "old::path::Item".to_string(),
                "new::place::Item".to_string()
            ))
        );
        assert_eq!(
            paths("pkg/app.py", "import old.pkg.name", "import new.mod.name"),
            Some(("old.pkg.name".to_string(), "new.mod.name".to_string()))
        );
        assert_eq!(
            paths(
                "pkg/app.py",
                "from old.pkg import name",
                "from new.mod import name"
            ),
            Some(("old.pkg".to_string(), "new.mod".to_string()))
        );
        assert_eq!(
            paths(
                "src/app.js",
                "import { read } from \"./old/path.js\";",
                "import { read } from \"./new/place.js\";"
            ),
            Some(("./old/path.js".to_string(), "./new/place.js".to_string()))
        );
        assert_eq!(
            paths(
                "src/app.js",
                "import { from } from \"./old/path.js\";",
                "import { from } from \"./new/place.js\";"
            ),
            Some(("./old/path.js".to_string(), "./new/place.js".to_string()))
        );
        assert_eq!(
            paths(
                "src/main.c",
                "#include \"old/path.h\"",
                "#include \"new/place.h\""
            ),
            Some(("old/path.h".to_string(), "new/place.h".to_string()))
        );
        assert_eq!(
            paths(
                "src/main.c",
                "#include <old/path.h>",
                "#include <new/place.h>"
            ),
            Some(("old/path.h".to_string(), "new/place.h".to_string()))
        );
        assert_eq!(
            paths(
                "src/main.c",
                "#include \"http://old/a.h\"",
                "#include \"http://new/b.h\""
            ),
            Some(("http://old/a.h".to_string(), "http://new/b.h".to_string()))
        );
        assert_eq!(
            paths(
                "src/main.go",
                "import \"old/pkg/item\"",
                "import \"new/place/item\""
            ),
            Some(("old/pkg/item".to_string(), "new/place/item".to_string()))
        );
    }

    #[test]
    fn a_trailing_comment_stays_outside_the_import_path() {
        assert_eq!(
            paths(
                "src/main.rs",
                "use old::path::Item; // keep",
                "use new::place::Item; // keep"
            ),
            Some((
                "old::path::Item".to_string(),
                "new::place::Item".to_string()
            ))
        );
        assert!(paths(
            "src/main.rs",
            "use old::path::Item; // keep",
            "use new::place::Item; // changed"
        )
        .is_none());
        assert!(paths(
            "pkg/app.py",
            "import old.pkg.name  # keep",
            "import new.mod.name  # changed"
        )
        .is_none());
    }

    #[test]
    fn a_line_that_does_not_introduce_an_import_stays_out() {
        assert!(paths("src/main.rs", "useful tool;", "useful tools;").is_none());
        assert!(paths("pkg/app.py", "important = 1", "important = 2").is_none());
        assert!(paths(
            "src/main.rs",
            "see old::path::Item;",
            "see new::place::Item;"
        )
        .is_none());
        assert!(paths("pkg/app.py", "class old:", "class new:").is_none());
        assert!(paths(
            "src/main.rs",
            "pub use old::path::Item;",
            "pub use new::place::Item;"
        )
        .is_none());
        assert!(paths(
            "src/main.rs",
            "// use old::path::Item;",
            "// use new::place::Item;"
        )
        .is_none());
        assert!(paths("src/main.rs", "use", "use new::place::Item;").is_none());
        assert!(paths("src/main.rs", "use ;", "use new::place::Item;").is_none());
        assert!(paths(
            "src/main.rs",
            "use old::path::Item;",
            "use old::path::Item;"
        )
        .is_none());
        assert!(paths("pkg/app.py", "from old.pkg import name", "import old.pkg").is_none());
        assert!(paths(
            "pkg/app.py",
            "from old.pkg import name",
            "from new.mod import other"
        )
        .is_none());
        assert!(paths(
            "src/app.js",
            "import { read } from \"./old/path.js\";",
            "import { write } from \"./new/place.js\";"
        )
        .is_none());
        assert!(paths("notes.txt", "use old::path::Item;", "use new::place::Item;").is_none());
        assert!(paths(
            "src/main.rs",
            "use old::path::Item;",
            "use  new::place::Item;"
        )
        .is_none());
    }
}
