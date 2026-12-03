//! Python's extensions, comments, strings, names, keywords, imports, and boolean spellings.

use super::{
    Annotation, BlockCategory, BlockEdge, Dialect, Family, ImportPath, NamedBlockKeyword,
    StringDelimiter,
};

/// The Python dialect.
///
/// Python files use `.py`. A comment starts with `#` and ends at the end of
/// the line. Python is read by its own reader. It does not denote a multi-line
/// comment. A string runs between `"""`, `'''`, `"`, or `'`, and the longer
/// marker wins. `\` escapes the next character. A block starts by indenting
/// and ends when the indentation returns. An identifier starts with a letter
/// or `_` and continues with letters, digits, or `_`. A named block is opened
/// by `def` or `class`, which are a function and a class. `async` may
/// precede `def`, so `async def` is that same function. A `def` inside
/// `class` is a method, and so is `async def`. A `def` inside another `def`
/// is a function. `async for` and `async with` are not named blocks. A
/// decorator line opens with `@` and runs to the end of the line. The
/// boolean constants are `True` and `False`. `import` and `from` introduce
/// an import. The path after `import` is the whole import. The path after
/// `from` is the module before `import`, and the imported name stays on the line.
pub(crate) static PYTHON: Dialect = Dialect {
    family: Family::Python,
    extensions: &[".py"],
    line_comment: "#",
    block_comment: None,
    block_start: BlockEdge::Indentation,
    block_end: BlockEdge::Indentation,
    block_prefixes: &["async"],
    named_block_keywords: &[
        NamedBlockKeyword {
            keyword: "def",
            category: BlockCategory::Function,
        },
        NamedBlockKeyword {
            keyword: "class",
            category: BlockCategory::Class,
        },
    ],
    annotation: Some(Annotation {
        open: "@",
        close: None,
        except: &[],
    }),
    method_scopes: &["class"],
    string_delimiters: &[
        StringDelimiter {
            start: "\"\"\"",
            end: "\"\"\"",
        },
        StringDelimiter {
            start: "'''",
            end: "'''",
        },
        StringDelimiter {
            start: "\"",
            end: "\"",
        },
        StringDelimiter {
            start: "'",
            end: "'",
        },
    ],
    unary_minus_keywords: &[
        "return", "yield", "await", "not", "and", "or", "assert", "if", "elif", "while", "in",
    ],
    boolean_constants: &["True", "False"],
    import_keywords: &["import", "from"],
    import_path: ImportPath::Module,
    ..Dialect::baseline()
};
