//! Java's extensions, comments, strings, names, keywords, imports, and boolean spellings.

use super::{
    Annotation, BlockCategory, Dialect, IdentifierCharacters, KeywordNegation, NamedBlockKeyword,
};

const IDENTIFIER_START: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";
const IDENTIFIER_CONTINUE: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$0123456789";

/// The Java dialect.
///
/// Java files use `.java`. A line comment starts with `//`. A block comment
/// runs from `/*` to `*/`. A string runs between `"` or `'`, and `\` escapes
/// the next character. Java is a C-family language. A block of code starts
/// with `{` and ends with `}`. An identifier starts with a letter, `_`, or
/// `$` and continues with letters, digits, `_`, or `$`. A named block is
/// opened by `class`, which is a class, optionally after a listed qualifier
/// such as `public`, `protected`, `private`, `static`, `final`, or
/// `abstract`. `sealed` is a qualifier, and `non-` before it is `non-sealed`.
/// A method is a keywordless function with a type before its name, as
/// in `int step()` or `static int shifted(int n)`. Inside `class` it is a
/// method. `Count()` has no type, so a constructor stays a line edit.
/// `interface`, `enum`, and `record` stay line edits. `if`, `while`, `for`,
/// `switch`, `catch`, and `do` stay line edits. An annotation line opens with
/// `@` and runs to the end of the line. The boolean constants are `true` and
/// `false`. `import` introduces an import, and the path is the text after
/// `import`.
pub(crate) static JAVA: Dialect = Dialect {
    extensions: &[".java"],
    identifier_characters: IdentifierCharacters {
        start: IDENTIFIER_START,
        continue_with: IDENTIFIER_CONTINUE,
    },
    block_prefixes: &[
        "protected",
        "private",
        "public",
        "abstract",
        "synchronized",
        "strictfp",
        "static",
        "final",
        "native",
        "sealed",
        "default",
    ],
    annotation: Some(Annotation {
        open: "@",
        close: None,
        except: &[],
    }),
    named_block_keywords: &[NamedBlockKeyword {
        keyword: "class",
        category: BlockCategory::Class,
    }],
    method_scopes: &["class"],
    keywordless_functions: true,
    function_type_prefix: true,
    statement_keywords: &["if", "while", "for", "switch", "catch", "do"],
    unary_minus_keywords: &["return", "throw", "case", "if", "while"],
    boolean_constants: &["true", "false"],
    import_keywords: &["import"],
    keyword_negation: Some(KeywordNegation {
        prefix: "non-",
        keywords: &["sealed"],
    }),
    ..Dialect::baseline()
};
