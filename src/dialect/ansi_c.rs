//! ANSI C's extensions, comments, strings, names, keywords, and imports.
//! Boolean spellings stay empty.

use super::{BlockCategory, Dialect, ImportPath, NamedBlockKeyword};

/// The ANSI C dialect.
///
/// ANSI C files use `.c` and `.h`. A line comment starts with `//`. That form
/// is a C99 feature. ANSI C and C99 share these extensions, so this dialect
/// treats `//` as a comment. A block comment runs from `/*` to `*/`. ANSI C
/// is a C-family language. A string runs from `"` to `"`, and `\` escapes the
/// next character. A block of code starts with `{` and ends with
/// `}`. An identifier starts with a letter or `_` and continues with letters,
/// digits, or `_`. A keywordless function has a type before its name, as in
/// `int fib(int n) {`, optionally after `static` or `extern`. `step() {` stays
/// a line edit. `if`, `while`, `for`, and `switch` stay line edits. A named
/// block is also opened by `struct`, which is a structure. A listed qualifier
/// may precede that keyword, so `static struct` is the same structure. One
/// semicolon after the closing brace is part of the block, as in
/// `struct Step { int by; };`. ANSI C lists no boolean constants, so `true`
/// and `false` stay names. `#include` introduces an import. The path is the
/// text inside the quotes or brackets, and those marks stay on the line.
pub(crate) static ANSI_C: Dialect = Dialect {
    extensions: &[".c", ".h"],
    block_prefixes: &["static", "extern"],
    named_block_keywords: &[NamedBlockKeyword {
        keyword: "struct",
        category: BlockCategory::Structure,
    }],
    keywordless_functions: true,
    function_type_prefix: true,
    trailing_semicolon: true,
    statement_keywords: &["if", "while", "for", "switch"],
    unary_minus_keywords: &["return", "case", "sizeof", "if", "while"],
    import_keywords: &["#include"],
    import_path: ImportPath::Delimited,
    ..Dialect::baseline()
};
