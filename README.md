# semdiff

## Overview

SemDiff, short for "Semantic Difference" is a tool for comparing two versions of a source code tree and collating a list of differences.

The output is one "semdif" file containing all the changes for the entire source tree. A comparison that found changes writes a summary between the header and the changes. The summary counts the change records, the files those records name, and the lines those records add and remove.

Where possible, the differences are captured as semantic changes such as "this identifier was renamed" or "a new function with this name was added". Where that is not possible the differences are described as inserts/deletions/modifications to individual directories/files/lines.

Each change is classified on its own. The more semantic record is tried first: a named block or an identifier change, then a line change, then a file change.

An "apply" feature is provided which applies the changes described in a semdif file to the original revision, to produce another copy of the revised source.

Note: "semdiff" is the tool, "semdif" is the file format used by the tool.

For information about using the tool, see `help.rs`

SemDiff is built in Rust.

## Scopes

Each change has a "scope" which defines how widely the change applies. Changes generally use the narrowest scope that contains all the changes while excluding anything that might be unintentionally changed. No changes should be applied outside of a change's scope.

For changes to a single item, the scope is simply the parent of the item being changed: a line's parent is the file it is in, a file's parent is the directory it is in.

Other changes, such as renaming identifiers, apply to all occurrences in the defined scope.

## Dialects

A dialect describes one language: which files belong to it, how comments are written, and how a block of code starts and ends. Rust, Python, JavaScript, ANSI C, Java, and Go have dialects. Rust, JavaScript, ANSI C, Java, and Go are read by the C-family reader, shared with other brace-delimited languages. Python is read by its own reader. Classification and merging will use that description.

- A paired line whose only difference is inserted spaces or tabs is `whitespace-added`. A paired line whose only difference is deleted spaces or tabs is `whitespace-removed`. The scope is the file and that old line. `start` is how many characters of the old line come before the edit, counting from 0. An addition records `text`, the spaces and tabs that were inserted. A removal records `count`, how many characters were removed. A line that also changes something else is not one of these records yet. Replacing spaces with tabs, or tabs with spaces, stays a line modification until a conversion record exists.
- A change whose only difference is insignificant whitespace, and that is not one of those records, is flagged as whitespace. Rust, JavaScript, ANSI C, Java, and Go mark blocks with `{` and `}`, so an indent that is not a pure insertion or deletion is whitespace. Python marks blocks by indentation, so an indent that replaces spaces with tabs stays a line modification. A pure insertion or deletion of that indent is `whitespace-added` or `whitespace-removed`.
- A line whose only change is one integer is `constant-changed`. The integer is a sequence of digits, with a leading `-` when that minus starts the number. A minus after a value, as in `count-1` or `a[i]-1`, is subtraction. A `--` glued to the digits stays an operator. The digits are not inside a string or a comment. A sequence that continues a name stays an identifier rename. An integer inside a comment stays a line modification.
- A line whose only change is one boolean constant is `constant-changed` as well. The dialect lists the spellings: Rust, JavaScript, Java, and Go use `true` and `false`, Python uses `True` and `False`, and ANSI C lists none. The spelling is the whole name, and the change is from one spelling to the other. A spelling inside a string or a comment stays an identifier rename.
- A line modification that starts with an import keyword is `import-moved` when only the import path changed. The record stores `oldPath` and `newPath`. Rust `use` and Java `import` take the text after the keyword, without a trailing semicolon. Python `import` takes the text after the keyword, and Python `from` takes the module before `import`. Go `import` and ANSI C `#include` take the text inside the quotes or brackets. JavaScript takes the quoted string after `from`. A trailing line comment stays outside the path. The quotes, brackets, keyword, and any names beside the path stay on the line. The same move joins across lines and files the way an identifier rename does. One renamed name inside the import stays an identifier rename. A line that does not start with the keyword, such as Rust `pub use`, is not an import move.
- A paired line that is not a whitespace addition or removal, not a comment, not only whitespace, and not a Python indent change is then split into spans. A span that is a rename or a constant is recorded as that. Spans that remain are joined when the text between them is punctuation, whitespace, or one string, and each joined range is `expression-changed`. The record stores the old text, the new text, and which occurrence of the old text on the line changed. Several records on one line are applied together. A line with no dialect stays a line modification. An added or removed line stays a line record.
- A change that touches only comments is flagged as a comment. Rust, JavaScript, ANSI C, Java, and Go comments start with `//`, or run from `/*` to `*/`. The `//` form in ANSI C is a C99 feature. Python comments start with `#` and end at the end of the line. A triple-quoted string is a string, so editing one is a string edit.
- A blank between two runs of additions, or two runs of removals, is paired with the same blank before the first run or after the second, whichever leaves fewer contiguous runs. Only whitespace lines are considered. An added or removed line is classified before adjacent line edits are merged. It is `named-block-added` or `named-block-removed` when that line starts a named block in the new file or the old file. The block is the file's text from that header through the block's end, and the line changes inside it are removed. A block that still contains a matched line stays a line change. A blank line or a comment inside the block is part of it. An annotation line directly above the header is part of the block. Rust opens one with `#[` and closes it with `]` on that line. Python, JavaScript, and Java open one with `@` and run it to the end of the line. Several annotation lines join the same block, and a removed block keeps the annotation lines removed with it. A blank line, a comment, or any other line before the header stays a line change. The next block is its own record. A function nested inside the block stays in that record. A header without its body stays a line change. A blank line between two blocks stays its own line addition. The record has `category` and `name`. Every dialect uses the same categories: procedure, function, method, structure, class, enumeration, union, interface, and implementation. A dialect maps only the categories it has. Rust maps `fn` to function, `struct` to structure, `enum` to enumeration, `union` to union, `trait` to interface, and `impl` to implementation, with a listed qualifier in front, such as `pub`, `pub(crate)`, `async`, `unsafe`, or `const`. Python maps `def` to function and `class` to class. `async` may precede `def`, so `async def ready():` is a function. `async for` and `async with` stay line edits. JavaScript maps `function` to function and `class` to class, with a listed qualifier in front, such as `export`, `default`, `async`, or `static`. Java maps `class` to class, with a listed qualifier in front, such as `public`, `protected`, `private`, `static`, `final`, or `abstract`. A Java method is a c-style function with a type before its name, so `static int shifted(int n)` inside `class` is a method, and `Count()` stays a line edit. `interface`, `enum`, and `record` stay line edits. Go maps `func` to function. `func (count Count) step()` is a method named `step` on `Count`, and `func (count *Count) step()` is the same method. The receiver's type is the last identifier inside the parentheses. `type Step struct` is a structure. `type Reader interface` and a type alias stay line edits. Go has no annotation form. A `fn` inside `impl` or `trait` is a method, a `def` or `async def` inside `class` is a method, and a JavaScript `function` inside `class` is a method. A JavaScript method written as `step() {` is a c-style function with no type before the name: inside `class` it is a method, and outside `class` it is a function. ANSI C requires the type, so `int step(int n) {` is a function and `step() {` stays a line edit. `static` or `extern` may precede that type. ANSI C maps `struct` to structure, with the same qualifiers in front. One semicolon after the closing `}` is part of that block, so `struct Step { int by; };` is one structure. A second semicolon, or any other statement after the brace, stays a line edit. Rust, JavaScript, Java, and Go leave that semicolon out of the block. `if`, `while`, `for`, and `switch` stay line edits in both, and so does JavaScript `catch`. A method's scope names the file and the enclosing block, as in `src/main.rs[Count]`. A callable inside another callable stays a function. A removed run is `named-block-removed` on the same terms, read from the old file, and apply deletes those lines.
- Adjacent line edits that remain are then merged. A comment stays apart from a line that is not a comment, and a whitespace edit stays apart from a line that is not whitespace.

## TestCode

The TestCode directory contains code used for testing the semantic diff utility, and is not part of the implementation of that utility.

`v1` and `v2` are the two revisions. Under each revision there is a directory for each supported dialect, and one for plain text.

## License

Licensed under the [Apache License 2.0](LICENSE).
