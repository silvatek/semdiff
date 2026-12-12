//! Identifiers on one line, and replacing one occurrence of a name.

use crate::dialect::{dialect_for_path, Dialect, IdentifierCharacters};

/// Replaces the one occurrence of `oldname` on this line.
///
/// The name has to occur once as a whole identifier. A missing name, a second
/// occurrence, or a file with no dialect is an error. Apply records each
/// occurrence's range instead, so several edits of one line can be applied
/// together.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn replace_name(
    path: &str,
    line: &str,
    oldname: &str,
    newname: &str,
) -> Result<String, String> {
    let dialect = dialect_for_path(path)
        .ok_or_else(|| format!("{path} has no dialect for an identifier rename"))?;
    let pieces = pieces(dialect, line);
    let mut found = None;
    for piece in &pieces {
        if piece.identifier && piece.text == oldname {
            if found.is_some() {
                return Err(format!("{oldname} does not occur once"));
            }
            found = Some((piece.start, piece.text.len()));
        }
    }
    let Some((start, length)) = found else {
        return Err(format!("{oldname} does not occur once"));
    };
    let mut replaced = String::new();
    replaced.push_str(&line[..start]);
    replaced.push_str(newname);
    replaced.push_str(&line[start + length..]);
    Ok(replaced)
}

/// The byte ranges of `name` as a whole identifier on this line.
///
/// Apply writes each range on the original line, so another edit of a
/// different span can be applied with them. An empty list means the name
/// does not occur. A file with no dialect is an error.
pub(crate) fn name_ranges(
    path: &str,
    line: &str,
    name: &str,
) -> Result<Vec<(usize, usize)>, String> {
    let dialect = dialect_for_path(path)
        .ok_or_else(|| format!("{path} has no dialect for an identifier rename"))?;
    Ok(pieces(dialect, line)
        .into_iter()
        .filter(|piece| piece.identifier && piece.text == name)
        .map(|piece| (piece.start, piece.start + piece.text.len()))
        .collect())
}

/// How many times `name` occurs as an identifier on this line.
///
/// `None` means the file has no dialect, so the line is not read for names.
pub(crate) fn occurrence_count(path: &str, line: &str, name: &str) -> Option<usize> {
    let dialect = dialect_for_path(path)?;
    Some(count_name(&pieces(dialect, line), name))
}

struct Piece<'a> {
    identifier: bool,
    text: &'a str,
    start: usize,
}

fn count_name(pieces: &[Piece<'_>], name: &str) -> usize {
    pieces
        .iter()
        .filter(|piece| piece.identifier && piece.text == name)
        .count()
}

/// Names and the gaps between them, in order.
///
/// A name starts with a character from `start` and continues with characters
/// from `continue_with`. A digit does not open a name, so `2foo` is a digit
/// followed by the name `foo`.
fn pieces<'a>(dialect: &Dialect, line: &'a str) -> Vec<Piece<'a>> {
    let mut found = Vec::new();
    let characters = &dialect.identifier_characters;
    let mut index = 0;
    while index < line.len() {
        let character = line[index..]
            .chars()
            .next()
            .expect("index is on a character");
        if characters.starts(character) {
            if let Some(name) = super::widen(
                &super::Span::simple(line, index..index + character.len_utf8()),
                super::name_acceptor(characters),
            ) {
                if let Some(text) = name.original_text {
                    found.push(Piece {
                        identifier: true,
                        text,
                        start: name.original_start,
                    });
                    index = name.original_start + text.len();
                    continue;
                }
            }
        }
        let end = index + character.len_utf8();
        push_other(&mut found, line, index, end);
        index = end;
    }
    found
}

fn push_other<'a>(pieces: &mut Vec<Piece<'a>>, line: &'a str, start: usize, end: usize) {
    if let Some(last) = pieces.last_mut() {
        if !last.identifier && last.start + last.text.len() == start {
            last.text = &line[last.start..end];
            return;
        }
    }
    pieces.push(Piece {
        identifier: false,
        text: &line[start..end],
        start,
    });
}

impl IdentifierCharacters {
    pub(crate) fn starts(&self, character: char) -> bool {
        self.start.contains(character)
    }

    pub(crate) fn continues(&self, character: char) -> bool {
        self.continue_with.contains(character)
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::replace_name;

    #[test]
    fn replace_writes_the_one_occurrence() {
        assert_eq!(
            replace_name("src/main.rs", "fn fibonacci(n: u32) {", "fibonacci", "fib").unwrap(),
            "fn fib(n: u32) {"
        );
        assert!(replace_name("src/main.rs", "foo(foo)", "foo", "bar").is_err());
        assert!(replace_name("src/main.rs", "foobar", "foo", "bar").is_err());
        assert!(replace_name("notes.txt", "fibonacci", "fibonacci", "fib").is_err());
    }
}
