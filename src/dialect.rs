//! What every language supplies, and which dialect a path selects.
//!
//! A dialect is configuration. It names the files it covers, how comments and
//! blocks are written, which characters form a name, which keywords open a
//! named block, and which keywords introduce an import and where that path
//! sits. `family` selects the
//! reader: brace-delimited languages share the C-family reader, and Python
//! has its own. Each language lives in its own file under `dialect/`.

#![cfg_attr(not(test), allow(dead_code))]

/// Every dialect semdiff knows.
///
/// Each static is defined in its language file.
const DIALECTS: &[&Dialect] = &[&RUST, &PYTHON, &JAVASCRIPT, &ANSI_C, &JAVA, &GO];

mod ansi_c;
mod go;
mod java;
mod javascript;
mod python;
mod rust;

pub(crate) use ansi_c::ANSI_C;
pub(crate) use go::GO;
pub(crate) use java::JAVA;
pub(crate) use javascript::JAVASCRIPT;
pub(crate) use python::PYTHON;
pub(crate) use rust::RUST;

/// The dialect for a file path, when semdiff knows that language.
///
/// The path's extension is matched. A file with no known extension has no
/// dialect, so its text is not read as Rust, Python, JavaScript, ANSI C, Java, or Go.
pub(crate) fn dialect_for_path(path: &str) -> Option<&'static Dialect> {
    DIALECTS.iter().copied().find(|dialect| {
        dialect
            .extensions
            .iter()
            .any(|extension| path.ends_with(extension))
    })
}

/// A prefix that negates a keyword.
///
/// The prefix sits immediately before the keyword. Java uses `non-` before
/// `sealed`, so `non-sealed` is one qualifier. A keyword that is not listed
/// is not negated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeywordNegation {
    /// The text immediately before the keyword.
    pub prefix: &'static str,
    /// Keywords this prefix can negate.
    pub keywords: &'static [&'static str],
}

/// A qualifier that follows a keyword.
///
/// The qualifier is written immediately after the keyword. Rust uses `(crate)`
/// after `pub`, so `pub(crate)` is that keyword followed by that qualifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeywordQualifier {
    /// The keyword this qualifier follows.
    pub keyword: &'static str,
    /// Qualifiers that may follow [`Self::keyword`].
    pub qualifiers: &'static [&'static str],
}

/// A language semdiff knows how to read.
///
/// The fields are the whole dialect. `baseline` fills every field a language
/// static leaves out. Extensions select its files. The
/// identifier characters say which runs of text are names. The expression
/// characters say which characters can sit in an expression. The line comment
/// marks a full-line comment. Block comments and block edges describe the
/// rest of a block. String delimiters say which spans sit inside a string.
/// The named-block keywords say which added runs are a new
/// function, method, or structure, and which shared category each keyword is.
/// The import keywords say which lines bring code in from somewhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dialect {
    /// Which reader interprets this dialect.
    pub family: Family,
    /// Extensions that identify this dialect, including the leading dot.
    pub extensions: &'static [&'static str],
    /// Characters that open a comment running to the end of the line.
    pub line_comment: &'static str,
    /// A comment that can span lines, when this language denotes one.
    pub block_comment: Option<BlockComment>,
    /// Delimiters that open and close a string.
    ///
    /// The longest opening delimiter wins, so `"""` is one Python string and
    /// not three `"` strings. `baseline` lists `"`. Python and JavaScript
    /// replace that list. Rust and ANSI C leave it.
    pub string_delimiters: &'static [StringDelimiter],
    /// The character that escapes the next character inside a string.
    ///
    /// `baseline` uses `\`, so `\"` does not close a `"` string. `None` means
    /// a delimiter ends the string even when a backslash precedes it.
    pub string_escape: Option<char>,
    /// How a block of code begins.
    pub block_start: BlockEdge,
    /// How a block of code ends.
    pub block_end: BlockEdge,
    /// Whether one semicolon may follow the token that closes a block.
    ///
    /// The semicolon is part of the block. Whitespace may sit on either side
    /// of it. A second semicolon, or any other text, is another statement, so
    /// the text is not one block. `baseline` leaves this clear. ANSI C sets
    /// it, so `struct Step { int by; };` is one structure. A keywordless function
    /// with the same tail is still that function.
    pub trailing_semicolon: bool,
    /// Characters that can appear in an identifier.
    pub identifier_characters: IdentifierCharacters,
    /// Characters that can sit in an expression.
    ///
    /// `baseline` lists the characters that continue a name, plus `.` `(` `)`
    /// `:` and the [operators](Self::operators). An operator joins the two
    /// parts of an expression. A blank between the operator and either part
    /// stays with the expression. `:` is part of an expression.
    pub expression_characters: &'static str,
    /// Characters that are an operator between two parts of an expression.
    ///
    /// Each one is also an [expression character](Self::expression_characters).
    /// `baseline` shares this list with every language.
    pub operators: &'static str,
    /// Qualifiers that may precede the keyword opening a named block.
    ///
    /// Each entry is a spelling. The word grows through the identifier
    /// characters, so the finished word is the whole name. It matches when
    /// that name is one of these spellings. `pub` matches `pub fn`. `public`
    /// is a different name. A qualifier that follows one of these words is
    /// [`Dialect::keyword_qualifiers`].
    pub block_prefixes: &'static [&'static str],
    /// Qualifiers that may follow one of [`Dialect::block_prefixes`].
    ///
    /// The qualifier sits immediately after that keyword. Rust lists `(crate)`,
    /// `(super)`, and `(self)` after `pub`. `pub(in path)` is not listed, so it
    /// stays unrecognized. A keyword with no entry takes none.
    pub keyword_qualifiers: &'static [KeywordQualifier],
    /// The prefix that negates a keyword, when this language has one.
    ///
    /// `None` means no keyword is negated. Java sets `non-` and lists
    /// `sealed`. `non-public` is not a negation, because `public` is not listed.
    pub keyword_negation: Option<KeywordNegation>,
    /// How a line annotates the named block that follows it.
    ///
    /// `None` means this dialect has no annotation form, so a line above a
    /// block stays a line edit. Rust uses `#[` … `]`. Python and JavaScript
    /// use `@` through the end of the line.
    pub annotation: Option<Annotation>,
    /// Keywords that open a named block, each with its category.
    ///
    /// The identifier after the keyword is the block's name. An empty list
    /// means this dialect does not record named blocks. A category that is
    /// absent here is one this dialect does not support.
    pub named_block_keywords: &'static [NamedBlockKeyword],
    /// Keywords whose block makes an inner callable a method.
    ///
    /// Rust lists `impl` and `trait`. Python and JavaScript list `class`. The
    /// innermost such block wins over an `if` or a bare brace, and loses to a
    /// callable wrapped around the new one. A `fn`, `def`, or `function`
    /// inside another callable stays a function.
    pub method_scopes: &'static [&'static str],
    /// Whether a function can be named by the identifier before `(`, with no block keyword.
    ///
    /// `baseline` leaves this clear, so Rust and Go leave the form out and a
    /// block of that shape stays a line edit. ANSI C, Java, and JavaScript set
    /// it. `step()` and `int step(int n)` are the two shapes.
    /// [`Dialect::function_type_prefix`] says which of them this dialect records.
    pub keywordless_functions: bool,
    /// Whether a keywordless function requires a type before its name.
    ///
    /// This applies when [`Dialect::keywordless_functions`] is set. `baseline`
    /// leaves it clear. JavaScript leaves it clear: `step() {` is a function,
    /// and a type before the name is not this form. ANSI C and Java set it:
    /// `int step(int n) {` is a function, and `step() {` is not. A method
    /// scope around either one records a method.
    pub function_type_prefix: bool,
    /// Whether a callable keyword may have a parenthesized receiver before the name.
    ///
    /// `baseline` leaves this clear. Go sets it. The method name is the identifier
    /// after the receiver. The receiver's type is the last identifier inside
    /// the parentheses, so `func (count Count) step()` and
    /// `func (count *Count) step()` are the method `step` on `Count`. A
    /// `func` with no receiver stays a function. The keyword is one this
    /// dialect already lists as a callable. A word that must follow a name is
    /// [`Dialect::followed_names`], not this flag.
    pub func_receivers: bool,
    /// Blocks whose name sits between an introducer and a required word.
    ///
    /// Each row is the introducer, the word that must follow the name, and the
    /// category. `baseline` lists none. Go lists `type`, `struct`, and
    /// structure, so `type Step struct` is a structure. `type Reader interface`
    /// stays a line edit, because `interface` is not the required word.
    pub followed_names: &'static [FollowedName],
    /// Words that take the shape of a keywordless function and are not one.
    ///
    /// `if (n) {` is a statement. ANSI C and JavaScript each list the words
    /// they use. `baseline` leaves the list empty.
    pub statement_keywords: &'static [&'static str],
    /// Words that do not produce a value, so a following `-` can start a negative integer.
    ///
    /// `return -1` is the integer `-1`. `count-1` is subtraction, because
    /// `count` is not listed. `baseline` lists `return`. A language with more
    /// such words replaces the list.
    pub unary_minus_keywords: &'static [&'static str],
    /// Spellings of the boolean constants.
    ///
    /// A change from one spelling to another is a constant change when that
    /// spelling is the whole name. `baseline` lists none. Rust and JavaScript
    /// list `true` and `false`. Python lists `True` and `False`. ANSI C lists
    /// none, so those words stay names.
    pub boolean_constants: &'static [&'static str],
    /// Keywords that introduce an import of code from somewhere else.
    ///
    /// A changed line that starts with one of these, after whitespace, can be
    /// recorded as an import move. The keyword is a whole word, so `use` does
    /// not match `useful`. `baseline` lists none. Rust lists `use`. Python
    /// lists `import` and `from`. Java, Go, and JavaScript list `import`.
    /// ANSI C has no import keyword; `#include` is a directive. Where the
    /// path sits on that line is
    /// [`Dialect::import_path`].
    pub import_keywords: &'static [&'static str],
    /// Where the import path sits on a line that starts with an import keyword.
    ///
    /// `baseline` takes the text after the keyword. Rust and Java keep that.
    /// Python takes the text after `import`, or the module between `from` and
    /// `import`. Go and ANSI C take the text inside the quotes or brackets.
    /// JavaScript takes the quoted string after `from`. The quotes, brackets,
    /// keyword, and any names beside the path stay on the line.
    pub import_path: ImportPath,
}

impl Dialect {
    /// Whether `character` is an operator between two parts of an expression.
    pub(crate) fn is_operator(&self, character: char) -> bool {
        self.operators.contains(character)
    }

    /// The values a language leaves unwritten.
    ///
    /// The shape is the C family: `//` and `/* */` comments, `{` `}` blocks,
    /// a `"` string escaped by `\`, and the shared identifier characters.
    /// Extensions are empty. Prefixes, the annotation form, named-block
    /// keywords, method scopes, keywordless functions, and function receivers are
    /// off. No keyword is negated. No keyword takes a following qualifier. No word is required after a name. A semicolon after a closing brace is not part of the block. `return` can precede a
    /// negative integer. Boolean constants and import keywords are unlisted.
    /// An import path is the text after its keyword. A language static
    /// replaces the fields that differ.
    pub(crate) const fn baseline() -> Self {
        Self {
            family: Family::CFamily,
            extensions: &[],
            line_comment: "//",
            block_comment: Some(BlockComment {
                start: "/*",
                end: "*/",
            }),
            string_delimiters: &[StringDelimiter {
                start: "\"",
                end: "\"",
            }],
            string_escape: Some('\\'),
            block_start: BlockEdge::Token("{"),
            block_end: BlockEdge::Token("}"),
            trailing_semicolon: false,
            identifier_characters: IdentifierCharacters {
                start: IDENTIFIER_START,
                continue_with: IDENTIFIER_CONTINUE,
            },
            expression_characters: EXPRESSION_CHARACTERS,
            operators: OPERATORS,
            block_prefixes: &[],
            keyword_qualifiers: &[],
            keyword_negation: None,
            annotation: None,
            named_block_keywords: &[],
            method_scopes: &[],
            keywordless_functions: false,
            function_type_prefix: false,
            func_receivers: false,
            followed_names: &[],
            statement_keywords: &[],
            unary_minus_keywords: &["return"],
            boolean_constants: &[],
            import_keywords: &[],
            import_path: ImportPath::AfterKeyword,
        }
    }
}

/// Where an import path sits on a line that starts with an import keyword.
///
/// The path is the text an import move records and replaces. The rest of the
/// line stays, including the keyword and the punctuation around the path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportPath {
    /// The path is the text after the keyword.
    ///
    /// Rust `use old::path::Item` records `old::path::Item`. Java
    /// `import old.pkg.Item` records `old.pkg.Item`. A trailing semicolon is
    /// statement punctuation, not part of the path.
    AfterKeyword,
    /// `import` takes the text after the keyword. `from` takes the module before `import`.
    ///
    /// Python `import old.pkg.name` records `old.pkg.name`. Python
    /// `from old.pkg import name` records `old.pkg`, and `name` stays on the line.
    Module,
    /// The path is the text inside the first pair of quotes or angle brackets.
    ///
    /// Go `import "old/pkg/item"` records `old/pkg/item`. ANSI C
    /// `#include "old/path.h"` and `#include <stdio.h>` record `old/path.h`
    /// and `stdio.h`. The quotes and brackets stay on the line.
    Delimited,
    /// The path is the quoted string after the word `from`.
    ///
    /// JavaScript `import { read } from "./old/path.js"` records
    /// `./old/path.js`. The bindings and the word `from` stay on the line.
    AfterFrom,
}

/// ASCII characters that can appear in an identifier.
///
/// `start` can open a name. `continue_with` is every valid character, including
/// `start` and the digits, which cannot open a name. A character outside this
/// list can still belong to a name when Unicode treats it as an identifier
/// character: `XID_Start` to open, `XID_Continue` to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IdentifierCharacters {
    /// ASCII characters that can begin an identifier.
    pub start: &'static str,
    /// ASCII characters that can continue an identifier, including `start`.
    pub continue_with: &'static str,
}

/// Which reader interprets a dialect.
///
/// Brace-delimited languages share one reader. Python is read on its own,
/// because its blocks are indentation rather than braces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    /// C, C++, Rust, Java, JavaScript, Go, and the other brace-delimited languages.
    CFamily,
    /// Python.
    Python,
}

pub(super) const IDENTIFIER_START: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_";
pub(super) const IDENTIFIER_CONTINUE: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_0123456789";

/// Operators between two parts of an expression.
const OPERATORS: &str = "+-*";

/// Characters that can sit in an expression: those that continue a name, then `.` `(` `)` `+` `-` `*` `:`.
const EXPRESSION_CHARACTERS: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_0123456789.()+-*:";

/// The opening and closing text of a string.
///
/// `start` and `end` are matched as written. A `"` string uses the same text
/// for both. A language can list several, and the longest opening text wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StringDelimiter {
    /// Characters that open the string.
    pub start: &'static str,
    /// Characters that close the string.
    pub end: &'static str,
}

/// The opening and closing text of a comment that can span lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BlockComment {
    /// Characters that open the comment.
    pub start: &'static str,
    /// Characters that close the comment.
    pub end: &'static str,
}

/// A kind of named block, shared by every dialect.
///
/// A dialect maps its keywords onto this list and leaves out the categories
/// it does not have. `procedure` is a callable that is not a function.
/// `method` is a function or procedure that belongs to a type. `interface`
/// covers a Rust trait and a language that spells the same idea `interface`.
/// `implementation` is a block that supplies a type's methods, such as Rust
/// `impl`. `enumeration` and `union` are type blocks that are not structures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockCategory {
    /// A callable that does not return a value.
    Procedure,
    /// A callable that returns a value and is not attached to a type.
    Function,
    /// A function or procedure that belongs to a type.
    Method,
    /// A product of named fields, such as a Rust or ANSI C struct.
    Structure,
    /// A type that combines data and the operations on it.
    Class,
    /// A type that is one of a fixed set of variants.
    Enumeration,
    /// A type whose fields share one storage location.
    Union,
    /// A set of operations a type can promise to provide.
    Interface,
    /// A block that supplies the operations of a type.
    Implementation,
}

/// Every category a dialect may assign to a named block.
pub(crate) const BLOCK_CATEGORIES: &[BlockCategory] = &[
    BlockCategory::Procedure,
    BlockCategory::Function,
    BlockCategory::Method,
    BlockCategory::Structure,
    BlockCategory::Class,
    BlockCategory::Enumeration,
    BlockCategory::Union,
    BlockCategory::Interface,
    BlockCategory::Implementation,
];

impl BlockCategory {
    /// The semdif value for this category.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Procedure => "procedure",
            Self::Function => "function",
            Self::Method => "method",
            Self::Structure => "structure",
            Self::Class => "class",
            Self::Enumeration => "enumeration",
            Self::Union => "union",
            Self::Interface => "interface",
            Self::Implementation => "implementation",
        }
    }

    /// The category named by a semdif value.
    ///
    /// An unknown word is rejected so a record cannot invent a category.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        BLOCK_CATEGORIES
            .iter()
            .copied()
            .find(|category| category.as_str() == text)
    }
}

/// How a line directly above a named block annotates that block.
///
/// The line matches after leading spaces and tabs. `open` has to begin the
/// line. `close`, when present, has to appear later on that same line. When
/// `close` is absent the annotation runs to the end of the line. `except`
/// lists openers that start like this form and are not annotations. Rust
/// lists `#![`, an inner attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Annotation {
    /// Characters that open the annotation, such as `#[` or `@`.
    pub open: &'static str,
    /// Characters that close the annotation on the same line.
    ///
    /// Absent when the annotation runs to the end of the line, as a Python
    /// or JavaScript decorator does.
    pub close: Option<&'static str>,
    /// Openers that are not this annotation, such as Rust `#![`.
    pub except: &'static [&'static str],
}

/// A keyword that opens a named block, and the category that keyword means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NamedBlockKeyword {
    /// The word in source, such as `fn` or `struct`.
    pub keyword: &'static str,
    /// The shared category that keyword selects.
    pub category: BlockCategory,
}

/// A named block whose category word follows the name.
///
/// The introducer, the name, and the required word are three separate words.
/// `type Step struct` uses the introducer `type` and the word `struct`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FollowedName {
    /// The word before the name, such as `type`.
    pub introducer: &'static str,
    /// The word that must follow the name, such as `struct`.
    pub word: &'static str,
    /// The category selected when that word follows the name.
    pub category: BlockCategory,
}

/// One edge of a block: where it starts, or where it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockEdge {
    /// A source token, such as `{` or `}`.
    Token(&'static str),
    /// A change of indentation.
    ///
    /// The block starts when a following line is indented further, and ends
    /// when indentation returns to the enclosing level.
    Indentation,
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::{
        dialect_for_path, BlockCategory, ANSI_C, BLOCK_CATEGORIES, GO, JAVA, JAVASCRIPT, PYTHON,
        RUST,
    };

    #[test]
    fn a_category_parses_back_from_its_name() {
        for category in BLOCK_CATEGORIES {
            assert_eq!(BlockCategory::parse(category.as_str()), Some(*category));
        }
        assert_eq!(BlockCategory::parse("widget"), None);
        assert_eq!(BlockCategory::parse("fn"), None);
    }

    #[test]
    fn expression_characters_extend_the_characters_that_continue_a_name() {
        let name = super::IDENTIFIER_CONTINUE;
        assert!(RUST.expression_characters.starts_with(name));
        assert_eq!(&RUST.expression_characters[name.len()..], ".()+-*:");
        for character in RUST.operators.chars() {
            assert!(
                RUST.expression_characters.contains(character),
                "{character}"
            );
        }
        assert_eq!(PYTHON.expression_characters, RUST.expression_characters);
        assert_eq!(PYTHON.operators, RUST.operators);
        assert_eq!(ANSI_C.expression_characters, RUST.expression_characters);
        assert_eq!(ANSI_C.operators, RUST.operators);
        assert_eq!(JAVASCRIPT.expression_characters, RUST.expression_characters);
        assert_eq!(JAVASCRIPT.operators, RUST.operators);
        assert_eq!(JAVA.expression_characters, RUST.expression_characters);
        assert_eq!(JAVA.operators, RUST.operators);
        assert_eq!(GO.expression_characters, RUST.expression_characters);
        assert_eq!(GO.operators, RUST.operators);
    }

    #[test]
    fn a_path_selects_its_dialect() {
        assert_eq!(dialect_for_path("src/main.rs"), Some(&RUST));
        assert_eq!(dialect_for_path("pkg/__init__.py"), Some(&PYTHON));
        assert_eq!(dialect_for_path("src/main.js"), Some(&JAVASCRIPT));
        assert_eq!(dialect_for_path("src/main.c"), Some(&ANSI_C));
        assert_eq!(dialect_for_path("src/fib.h"), Some(&ANSI_C));
        assert_eq!(dialect_for_path("src/Main.java"), Some(&JAVA));
        assert_eq!(dialect_for_path("src/main.go"), Some(&GO));
        assert_eq!(dialect_for_path("notes.txt"), None);
        assert_eq!(dialect_for_path("notes.json"), None);
        assert_eq!(dialect_for_path("main.rs.bak"), None);
        assert_eq!(dialect_for_path("main.js.bak"), None);
        assert_eq!(dialect_for_path("main.c.bak"), None);
        assert_eq!(dialect_for_path("Main.java.bak"), None);
        assert_eq!(dialect_for_path("main.go.bak"), None);
    }
}
