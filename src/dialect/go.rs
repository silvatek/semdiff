//! Go's extensions, comments, strings, names, keywords, imports, and boolean spellings.

use super::{BlockCategory, Dialect, FollowedName, ImportPath, NamedBlockKeyword};

/// The Go dialect.
///
/// Go files use `.go`. A line comment starts with `//`. A block comment runs
/// from `/*` to `*/`. A string runs from `"` to `"`, and `\` escapes the next
/// character. A raw string between backticks and a rune between `'` stay
/// ordinary text. Go is a C-family language. A block of code starts with `{`
/// and ends with `}`. An identifier starts with a letter or `_` and continues
/// with letters, digits, or `_`. A named block is opened by `func`, which is
/// a function. `func (count Count) step()` is a method named `step` on
/// `Count`, and `func (count *Count) step()` is the same method. The
/// receiver's type is the last identifier inside the parentheses. `type Step
/// struct` is a structure. `type Reader interface` and a type alias stay line
/// edits. A function inside another function stays a function, so a local
/// `type` stays inside that function. Go has no annotation form. The boolean
/// constants are `true` and `false`. `import` introduces an import. The path
/// is the text inside the quotes, and the quotes stay on the line.
pub(crate) static GO: Dialect = Dialect {
    extensions: &[".go"],
    named_block_keywords: &[NamedBlockKeyword {
        keyword: "func",
        category: BlockCategory::Function,
    }],
    func_receivers: true,
    followed_names: &[FollowedName {
        introducer: "type",
        word: "struct",
        category: BlockCategory::Structure,
    }],
    boolean_constants: &["true", "false"],
    import_keywords: &["import"],
    import_path: ImportPath::Delimited,
    ..Dialect::baseline()
};
