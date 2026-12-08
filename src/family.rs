//! Reading named blocks in source, including where one opens, closes, and
//! continues.
//!
//! Brace-delimited languages share the C-family reader. Python has its own.
//! A function or procedure inside one of the dialect's method scopes is a method.

pub(crate) mod c_family;
pub(crate) mod python;

use crate::dialect::{
    dialect_for_path, BlockCategory, Dialect, Family, IdentifierCharacters, NamedBlockKeyword,
};
use crate::diff::span_changes::whitespace::trim_ascii_blank_start;
use crate::diff::span_changes::{keyword_at, next_word, qualifier_at, widen_negated, Span};

/// The name and category of one named block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NamedBlock {
    /// The shared category of this block.
    pub category: BlockCategory,
    /// The identifier that names this block.
    pub name: String,
    /// The enclosing type, when this block is a method and that type has a name.
    ///
    /// `Count` in `impl Count` is written on the method's scope as
    /// `src/main.rs[Count]`.
    pub enclosing: Option<String>,
}

/// How an open block affects a callable inside it.
pub(super) enum BlockRole {
    /// A function or procedure. An inner callable stays a function.
    Callable,
    /// A type block. The name is the identifier after its keyword, when it has one.
    Method(Option<String>),
}

/// The type block around a method.
///
/// `name` is the enclosing block's identifier. A method's scope is the file
/// and that name, as `src/main.rs[Count]`. The name is absent when the header
/// has no identifier.
pub(super) struct EnclosingBlock {
    pub name: Option<String>,
}

/// The listed qualifier that `rest` starts with.
///
/// A qualifier that is a keyword grows through the identifier characters, so
/// the finished word is the whole name. It matches when that name is one of
/// the listed spellings. `pub` matches `pub fn`. `public` is a different name.
/// A qualifier the dialect lists after that keyword extends it, so `pub(crate)`
/// is `pub` followed by `(crate)`. A negation prefix before a negatable keyword
/// extends the keyword back across the prefix.
pub(super) fn matching_qualifier<'a>(dialect: &Dialect, rest: &'a str) -> Option<&'a str> {
    listed_qualifier(dialect, rest).or_else(|| negated_qualifier(dialect, rest))
}

/// The keyword that `rest` starts with, plus a qualifier the dialect lists after it.
fn listed_qualifier<'a>(dialect: &Dialect, rest: &'a str) -> Option<&'a str> {
    let seed = rest.chars().next()?;
    let found = keyword_at(
        dialect,
        &dialect.identifier_characters,
        &Span::simple(rest, 0..seed.len_utf8()),
        dialect.block_prefixes,
    )?;
    if found.original_start != 0 {
        return None;
    }
    let keyword = found.original_text?;
    let qualifier = dialect
        .keyword_qualifiers
        .iter()
        .find(|item| item.keyword == keyword)
        .and_then(|item| qualifier_at(dialect, rest, found.range().end, item.qualifiers));
    let end = found.range().end + qualifier.map(str::len).unwrap_or(0);
    Some(&rest[..end])
}

/// The negation of a negatable keyword, when `rest` starts with that negation.
fn negated_qualifier<'a>(dialect: &Dialect, rest: &'a str) -> Option<&'a str> {
    let negation = dialect.keyword_negation?;
    if negation.prefix.is_empty() || !rest.starts_with(negation.prefix) {
        return None;
    }
    let at = negation.prefix.len();
    let seed = rest.get(at..)?.chars().next()?;
    let found = keyword_at(
        dialect,
        &dialect.identifier_characters,
        &Span::simple(rest, at..at + seed.len_utf8()),
        negation.keywords,
    )?;
    if found.original_start != at {
        return None;
    }
    let span = widen_negated(
        &dialect.identifier_characters,
        rest,
        found.range(),
        negation.prefix,
        negation.keywords,
    );
    (span.start == 0).then_some(&rest[span])
}

/// Whether `following` is still inside the block opened by `addition`.
///
/// `addition` is the text already included, from the header through the last
/// line that belongs to the block. A blank line is neither inside nor outside.
/// A brace block resumes while a `{` is still open. Python uses indentation,
/// so a further-indented line is still in the block.
pub(crate) fn block_resumes(path: &str, addition: &str, following: &str) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    match dialect.family {
        Family::CFamily => c_family::block_resumes(dialect, addition),
        Family::Python => python::block_resumes(addition, following),
    }
}

/// Whether `line` annotates the named block that follows it.
///
/// Leading spaces and tabs are skipped. The dialect's opener then has to
/// begin the line. A closer, when the dialect has one, has to appear later
/// on that same line. An excluded opener is not an annotation. A file with
/// no dialect, and a dialect with no annotation form, have none.
pub(crate) fn annotation_line(path: &str, line: &str) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    let Some(annotation) = dialect.annotation else {
        return false;
    };
    let rest = trim_ascii_blank_start(line);
    if annotation
        .except
        .iter()
        .any(|prefix| rest.starts_with(prefix))
    {
        return false;
    }
    let Some(after) = rest.strip_prefix(annotation.open) else {
        return false;
    };
    match annotation.close {
        Some(close) => !close.is_empty() && after.contains(close),
        None => true,
    }
}

/// Whether `word` is a callable keyword, such as `fn` or `def`.
///
/// A function or a procedure can become a method when it sits in a type's
/// block. The keyword's own category stays what the dialect configured.
pub(super) fn keyword_is_callable(dialect: &Dialect, word: &str) -> bool {
    dialect.named_block_keywords.iter().any(|item| {
        item.keyword == word
            && matches!(
                item.category,
                BlockCategory::Function | BlockCategory::Procedure
            )
    })
}

/// Whether `word` opens a block in which a callable is a method.
pub(super) fn keyword_is_method_scope(dialect: &Dialect, word: &str) -> bool {
    dialect.method_scopes.iter().any(|scope| *scope == word)
}

/// The identifier that follows a keyword, when an ASCII space or tab separates them.
///
/// `impl Count` yields `Count`. `implCount` and `impl {` yield nothing.
/// `class Count(Bar)` yields `Count`.
pub(super) fn identifier_after<'a>(
    dialect: &Dialect,
    characters: &IdentifierCharacters,
    after: &'a str,
) -> Option<&'a str> {
    let name_at = trim_ascii_blank_start(after);
    if name_at.len() == after.len() {
        return None;
    }
    next_word(dialect, characters, name_at).map(|(name, _)| name)
}

/// The category and name of the block opened by `line`.
///
/// Both readers use this. Each reader still decides where the block's body ends.
pub(super) fn block_name<'a>(dialect: &Dialect, line: &'a str) -> Option<OpenedBlock<'a>> {
    let mut rest = trim_ascii_blank_start(line);
    loop {
        if let Some((word, after)) = next_word(dialect, &dialect.identifier_characters, rest) {
            if let Some(category) = keyword_category(dialect.named_block_keywords, word) {
                let name_at = trim_ascii_blank_start(after);
                if name_at.len() == after.len() {
                    return None;
                }
                let (name, _) = next_word(dialect, &dialect.identifier_characters, name_at)?;
                return Some(OpenedBlock { category, name });
            }
        }
        let qualifier = matching_qualifier(dialect, rest)?;
        let after = &rest[qualifier.len()..];
        let next = trim_ascii_blank_start(after);
        if next.len() == after.len() {
            return None;
        }
        rest = next;
    }
}

/// A named block found on one line, before the name is copied.
pub(super) struct OpenedBlock<'a> {
    /// The category selected by the keyword.
    pub(super) category: BlockCategory,
    /// The identifier that follows the keyword.
    pub(super) name: &'a str,
}

fn keyword_category(keywords: &[NamedBlockKeyword], word: &str) -> Option<BlockCategory> {
    keywords
        .iter()
        .find(|item| item.keyword == word)
        .map(|item| item.category)
}

/// The named block in `text`, when the dialect's reader sees one.
///
/// `text` is one line record and may hold several lines. Each reader uses its
/// dialect's keywords, and the text has to be that one complete block. The
/// block is read as if it stood at the top of the file.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn named_block(path: &str, text: &str) -> Option<NamedBlock> {
    named_block_in(path, text, "")
}

/// The named block in `text`, read with the file above it.
///
/// `before` is the file above the block, without the block itself. An
/// addition uses the new file. A removal uses the old file. A function or
/// procedure becomes a method when the innermost open block that is a
/// callable or a method scope is one of the dialect's method scopes. The
/// method records that block's name. An empty `before` means the block is at
/// the top of the file.
pub(crate) fn named_block_in(path: &str, text: &str, before: &str) -> Option<NamedBlock> {
    let dialect = dialect_for_path(path)?;
    let enclosing = enclosing_block(dialect, before, text);
    let mut block = match dialect.family {
        Family::CFamily => c_family::named_block(dialect, text, enclosing.as_ref())?,
        Family::Python => python::named_block(dialect, text)?,
    };
    if can_be_a_method(block.category) {
        if let Some(enclosing) = enclosing {
            block.category = BlockCategory::Method;
            block.enclosing = enclosing.name;
        }
    }
    Some(block)
}

/// Whether a function or procedure inside a type's block is recorded as a method.
fn can_be_a_method(category: BlockCategory) -> bool {
    matches!(category, BlockCategory::Function | BlockCategory::Procedure)
}

/// The method scope around the addition, when `before` leaves it inside one.
fn enclosing_block(dialect: &Dialect, before: &str, addition: &str) -> Option<EnclosingBlock> {
    match dialect.family {
        Family::CFamily => c_family::enclosing_block(dialect, before),
        Family::Python => python::enclosing_block(dialect, before, addition),
    }
}

#[cfg(test)]
mod tests {
    use super::{named_block, named_block_in};
    use crate::dialect::BlockCategory;

    fn opened(path: &str, text: &str) -> Option<(BlockCategory, String)> {
        named_block(path, text).map(|block| (block.category, block.name))
    }

    #[test]
    fn a_rust_addition_names_the_block_it_opens() {
        assert_eq!(
            opened("src/main.rs", "fn fib() {}"),
            Some((BlockCategory::Function, "fib".to_string()))
        );
        assert_eq!(
            opened(
                "src/main.rs",
                "    fn fib() {\n        let value = 1;\n    }"
            ),
            Some((BlockCategory::Function, "fib".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "pub async fn run() {\n    work();\n}"),
            Some((BlockCategory::Function, "run".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "const fn ready() {}"),
            Some((BlockCategory::Function, "ready".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "pub(crate) fn hidden() {}"),
            Some((BlockCategory::Function, "hidden".to_string()))
        );
        assert_eq!(
            opened("src/Count.java", "non-sealed class Count {}"),
            Some((BlockCategory::Class, "Count".to_string()))
        );
        assert_eq!(
            opened("src/Count.java", "sealed class Count {}"),
            Some((BlockCategory::Class, "Count".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "pub(super) fn hidden() {}"),
            Some((BlockCategory::Function, "hidden".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "pub(self) async fn hidden() {}"),
            Some((BlockCategory::Function, "hidden".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "struct Point {\n    x: i32,\n}"),
            Some((BlockCategory::Structure, "Point".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "unsafe impl Foo {\n    fn ready() {}\n}"),
            Some((BlockCategory::Implementation, "Foo".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "pub enum Color {\n    Red,\n}"),
            Some((BlockCategory::Enumeration, "Color".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "union Raw {\n    n: u32,\n}"),
            Some((BlockCategory::Union, "Raw".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "trait Draw {\n    fn draw();\n}"),
            Some((BlockCategory::Interface, "Draw".to_string()))
        );
        assert_eq!(
            opened(
                "src/main.rs",
                "fn nested() {\n    if ready {\n        work();\n    }\n}"
            ),
            Some((BlockCategory::Function, "nested".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "fn noted() { // }\n}"),
            Some((BlockCategory::Function, "noted".to_string()))
        );
        assert_eq!(
            opened("src/main.rs", "fn noted() { /* } */ }"),
            Some((BlockCategory::Function, "noted".to_string()))
        );
        assert_eq!(
            opened("calc.py", "def fib():\n    return 1"),
            Some((BlockCategory::Function, "fib".to_string()))
        );
        assert_eq!(
            opened(
                "calc.py",
                "def fib():\n    if n:\n        return 1\n    return 0"
            ),
            Some((BlockCategory::Function, "fib".to_string()))
        );
        assert_eq!(
            opened("calc.py", "def fib():\n    return 1\n\n    return 2"),
            Some((BlockCategory::Function, "fib".to_string()))
        );
        assert_eq!(
            opened("calc.py", "class Point:\n    x = 1"),
            Some((BlockCategory::Class, "Point".to_string()))
        );
    }

    #[test]
    fn an_addition_has_to_be_one_complete_block() {
        assert_eq!(named_block("src/main.rs", "fn fib() {"), None);
        assert_eq!(
            named_block("src/main.rs", "fn fib() {\n    let value = 1;"),
            None
        );
        assert_eq!(named_block("src/main.rs", "fn fib() {\n    // }\n"), None);
        assert_eq!(named_block("src/main.rs", "struct Point {"), None);
        assert_eq!(
            named_block("src/main.rs", "struct Point {\n    x: i32,\n};"),
            None
        );
        assert_eq!(named_block("src/main.rs", "struct Unit;"), None);
        assert_eq!(named_block("src/main.rs", "fn one() {}\nfn two() {}"), None);
        assert_eq!(named_block("calc.py", "def fib():"), None);
        assert_eq!(named_block("calc.py", "class Point:"), None);
        assert_eq!(
            named_block(
                "calc.py",
                "def one():\n    return 1\ndef two():\n    return 2"
            ),
            None
        );
    }

    #[test]
    fn an_addition_that_does_not_open_a_named_block_stays_unnamed() {
        assert_eq!(named_block("src/main.rs", "let value = 1;"), None);
        assert_eq!(named_block("src/main.rs", "const VALUE: i32 = 1;"), None);
        assert_eq!(named_block("src/main.rs", "public fn hidden() {}"), None);
        assert_eq!(
            named_block("src/Count.java", "non-public class Count {}"),
            None
        );
        assert_eq!(
            named_block("src/main.rs", "pub(in crate::util) fn hidden() {}"),
            None
        );
        assert_eq!(named_block("src/main.rs", "pub(crate)fn hidden() {}"), None);
        assert_eq!(
            named_block("src/main.rs", "#[derive(Debug)]\nstruct Foo {}"),
            None
        );
        assert_eq!(named_block("src/main.rs", "impl<T> Foo {"), None);
        assert_eq!(named_block("src/main.rs", "// fn fake() {}"), None);
        assert_eq!(named_block("src/main.rs", "fn"), None);
        assert_eq!(named_block("src/main.rs", ""), None);
        assert_eq!(named_block("src/main.rs", "\nfn fib() {}"), None);
        assert_eq!(named_block("calc.py", "@decorator\ndef fib():"), None);
        assert_eq!(named_block("notes.txt", "fn fib() {}"), None);
        assert_eq!(named_block("src/main.rs", "foo() {}"), None);
        assert_eq!(
            named_block("src/main.js", "function* fib() {\n    return 1;\n}"),
            None
        );
        assert_eq!(
            named_block("src/main.js", "// note\nfunction fib() {}"),
            None
        );
        assert_eq!(
            named_block("src/main.c", "step() {\n    return 1;\n}"),
            None
        );
        assert_eq!(
            named_block("src/main.c", "if (n) {\n    return 1;\n}"),
            None
        );
        assert_eq!(
            named_block("src/main.js", "if (ready) {\n    work();\n}"),
            None
        );
        assert_eq!(
            named_block("src/main.js", "catch (error) {\n    work();\n}"),
            None
        );
    }

    #[test]
    fn a_keywordless_function_follows_the_dialect() {
        assert_eq!(
            opened("src/main.c", "int shifted(int n) {\n    return n + 1;\n}"),
            Some((BlockCategory::Function, "shifted".to_string()))
        );
        assert_eq!(
            opened("src/main.c", "static int step(int n) {\n    return n;\n}"),
            Some((BlockCategory::Function, "step".to_string()))
        );
        assert_eq!(
            opened("src/main.c", "int *step(void) {\n    return 1;\n}"),
            Some((BlockCategory::Function, "step".to_string()))
        );
        assert_eq!(
            opened("src/main.c", "int shifted(int n) {\n    return n + 1;\n};"),
            Some((BlockCategory::Function, "shifted".to_string()))
        );
        assert_eq!(
            opened("src/main.js", "step() {\n    return 1;\n}"),
            Some((BlockCategory::Function, "step".to_string()))
        );
        assert_eq!(
            opened_in(
                "src/main.js",
                "    step() {\n        return this.by;\n    }",
                "class Count {"
            ),
            Some((
                BlockCategory::Method,
                "step".to_string(),
                Some("Count".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "src/main.js",
                "    step() {\n        return 1;\n    }",
                "function outer() {"
            ),
            Some((BlockCategory::Function, "step".to_string(), None))
        );
    }

    #[test]
    fn a_go_declaration_names_the_block_it_opens() {
        assert_eq!(
            opened(
                "src/main.go",
                "func shifted(n int) int {\n    return n + 1\n}"
            ),
            Some((BlockCategory::Function, "shifted".to_string()))
        );
        assert_eq!(
            opened_in(
                "src/main.go",
                "func (count Count) step() int {\n    return count.by\n}",
                ""
            ),
            Some((
                BlockCategory::Method,
                "step".to_string(),
                Some("Count".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "src/main.go",
                "func (count *Count) step() int {\n    return count.by\n}",
                ""
            ),
            Some((
                BlockCategory::Method,
                "step".to_string(),
                Some("Count".to_string())
            ))
        );
        assert_eq!(
            opened("src/main.go", "type Step struct {\n    by int\n}"),
            Some((BlockCategory::Structure, "Step".to_string()))
        );
        assert_eq!(
            named_block("src/main.go", "type Reader interface {\n    Read()\n}"),
            None
        );
        assert_eq!(
            opened_in(
                "src/main.go",
                "    func inner() int {\n        return 1\n    }",
                "func outer() int {"
            ),
            Some((BlockCategory::Function, "inner".to_string(), None))
        );
    }

    #[test]
    fn a_word_after_the_name_is_separate_from_a_receiver() {
        use crate::dialect::{Dialect, FollowedName, NamedBlockKeyword};

        static ROW: &[FollowedName] = &[FollowedName {
            introducer: "type",
            word: "struct",
            category: BlockCategory::Structure,
        }];
        static KEYWORDS: &[NamedBlockKeyword] = &[NamedBlockKeyword {
            keyword: "func",
            category: BlockCategory::Function,
        }];
        let mut dialect = Dialect::baseline();
        dialect.followed_names = ROW;
        let structure = "type Step struct {\n    by int\n}";
        let block = super::c_family::named_block(&dialect, structure, None).unwrap();
        assert_eq!(block.category, BlockCategory::Structure);
        assert_eq!(block.name, "Step");
        assert_eq!(
            super::c_family::named_block(&dialect, "type Reader interface {\n    Read()\n}", None),
            None
        );

        let mut receivers = Dialect::baseline();
        receivers.func_receivers = true;
        receivers.named_block_keywords = KEYWORDS;
        assert_eq!(
            super::c_family::named_block(&receivers, structure, None),
            None
        );
    }

    #[test]
    fn an_ansi_c_struct_is_a_structure() {
        assert_eq!(
            opened("src/main.c", "struct Step {\n    int by;\n};"),
            Some((BlockCategory::Structure, "Step".to_string()))
        );
        assert_eq!(
            opened("src/main.c", "struct Step {\n    int by;\n}"),
            Some((BlockCategory::Structure, "Step".to_string()))
        );
        assert_eq!(
            opened("src/main.c", "static struct Step {\n    int by;\n};"),
            Some((BlockCategory::Structure, "Step".to_string()))
        );
        assert_eq!(
            named_block("src/main.c", "struct Step {\n    int by;\n};;"),
            None
        );
        assert_eq!(
            named_block("src/main.c", "struct Step {\n    int by;\n};\nint extra;"),
            None
        );
    }

    #[test]
    fn a_javascript_addition_names_the_block_it_opens() {
        assert_eq!(
            opened("src/main.js", "function fib() {\n    return 1;\n}"),
            Some((BlockCategory::Function, "fib".to_string()))
        );
        assert_eq!(
            opened(
                "src/main.js",
                "export async function run() {\n    work();\n}"
            ),
            Some((BlockCategory::Function, "run".to_string()))
        );
        assert_eq!(
            opened("src/main.js", "export default class Point {\n    x = 1;\n}"),
            Some((BlockCategory::Class, "Point".to_string()))
        );
        assert_eq!(
            opened("src/main.js", "function $fib() {}"),
            Some((BlockCategory::Function, "$fib".to_string()))
        );
        assert_eq!(
            opened_in(
                "src/main.js",
                "    function added() {\n        return 1;\n    }",
                "class Count {"
            ),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Count".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "src/main.js",
                "    step() {\n        return this.by;\n    }",
                "class Count {"
            ),
            Some((
                BlockCategory::Method,
                "step".to_string(),
                Some("Count".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "src/main.js",
                "    function added() {\n        return 1;\n    }",
                "function outer() {"
            ),
            Some((BlockCategory::Function, "added".to_string(), None))
        );
    }

    #[test]
    fn a_callable_inside_a_type_is_a_method() {
        assert_eq!(
            opened_in("src/main.rs", "    fn added() {}", "impl Foo {"),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Foo".to_string())
            ))
        );
        assert_eq!(
            opened_in("src/main.rs", "    fn added() {}", "impl Foo for Bar {"),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Foo".to_string())
            ))
        );
        assert_eq!(
            opened_in("src/main.rs", "    fn draw() {}", "pub unsafe trait Draw {"),
            Some((
                BlockCategory::Method,
                "draw".to_string(),
                Some("Draw".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "src/main.rs",
                "    fn added() {}",
                "impl Foo {\n    fn method() {\n        if ready {"
            ),
            Some((BlockCategory::Function, "added".to_string(), None))
        );
        assert_eq!(
            opened_in(
                "src/main.rs",
                "    fn added() {}",
                "fn outer() -> impl Bar {"
            ),
            Some((BlockCategory::Function, "added".to_string(), None))
        );
        assert_eq!(
            opened_in(
                "src/main.rs",
                "    struct Point {\n        x: i32,\n    }",
                "impl Foo {"
            ),
            Some((BlockCategory::Structure, "Point".to_string(), None))
        );
        assert_eq!(
            opened_in("src/main.rs", "    fn added() {}", "impl Foo { /* } */"),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Foo".to_string())
            ))
        );
        assert_eq!(
            opened_in("src/main.rs", "    fn added() {}", "impl {"),
            Some((BlockCategory::Method, "added".to_string(), None))
        );
        assert_eq!(
            opened_in(
                "calc.py",
                "    def added(self):\n        return 1",
                "class Foo:"
            ),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Foo".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "calc.py",
                "    def added(self):\n        return 1",
                "class Count(Bar):"
            ),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Count".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "calc.py",
                "        def added(self):\n            return 1",
                "class Foo:\n    if True:"
            ),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Foo".to_string())
            ))
        );
        assert_eq!(
            opened_in(
                "calc.py",
                "        def added():\n            return 1",
                "class Foo:\n    def method(self):"
            ),
            Some((BlockCategory::Function, "added".to_string(), None))
        );
        assert_eq!(
            opened_in(
                "calc.py",
                "        def added(self):\n            return 1",
                "def outer():\n    class Foo:"
            ),
            Some((
                BlockCategory::Method,
                "added".to_string(),
                Some("Foo".to_string())
            ))
        );
    }

    fn opened_in(
        path: &str,
        text: &str,
        before: &str,
    ) -> Option<(BlockCategory, String, Option<String>)> {
        named_block_in(path, text, before)
            .map(|block| (block.category, block.name, block.enclosing))
    }
}
