# Mutant proposals

## Context

These proposals came from a cargo-mutants run on `origin/main` at `9c8ba90e7c95f93e9dda23f563d4bce8cd01ec9e`. That run recorded 386 missed mutants and 50 timeouts. Product code was not changed for the original ranking. Counts come from reading the missed list against the tests of that commit. They were not re-measured with cargo-mutants.

Each proposal is one behavior test, or one small set of tests, that would fail if the clustered mutants were present. Proposals that would close only one or two mutants are omitted. Tests that only repeat a constant already written next to the implementation are not proposed.

The ranked proposals account for 317 of the 386 missed mutants. The other 69 are listed after the ranking.

## Progress

Done:

- **1. Expression widening.** Tests merged in [PR 268](https://github.com/silvatek/semdiff/pull/268).
- **2. C-family block scanning.** Tests merged in [PR 269](https://github.com/silvatek/semdiff/pull/269). That pull request also named the blocks the new tests asked for, including strings that hide comment markers.

Remaining:

- Ranked proposals 3 through 31.
- The 50 timeouts stay timeouts. None of the proposals turns those timeouts into caught mutants.
- The 69 missed mutants left out of the ranking stay as recorded.

## Ranked proposals

### 1. Expression widening — 40 missed

**Status.** Done in [PR 268](https://github.com/silvatek/semdiff/pull/268).

**Where.** `src/diff/span_changes/expressions.rs`: `blank_beside_operator`, `expression_beside`, `string_covers`, `delimiter_opened_at`, `name_or_call`, `parenthesized`, `digits`, `extends_opening_name`.

**What to test.** Classify lines and assert the recorded `expression-changed` text, as `expressions_widen_to_one_record` already does for four cases. Add a nested call, a call whose argument is only digits, a quoted string whose quotes belong to the expression, a blank at the start of the line beside an operator, a dotted name that stays one expression, and a digit that continues an opening name only while a name-start character remains further left.

**Why they survive.** The current test checks `item` to `item.trim()`, a quoted call, `foo + bar`, and `item + "!"`. Those lines never nest parentheses, never use a digit-only argument, and never start a blank beside an operator at column 0. A mutant that stops widening early, or that treats a broken parenthesized run as a call, still records one of those four expressions, or falls through to a line modification.

### 2. C-family block scanning — 29 missed

**Status.** Done in [PR 269](https://github.com/silvatek/semdiff/pull/269).

**Where.** `src/family/c_family.rs`: `block_header`, `keyword_block`, `line_contains_block_start`, `skip_prefixes`, `one_block`, `is_block_whitespace`, `brace_still_open`, `enclosing_block`.

**What to test.** Compare brace-language files and assert the named-block record, or that the change stayed a line edit. Cover a brace inside a string, an unclosed `/*` with and without an open brace, a carriage return after the closing brace, a qualifier glued to the next word, a header with no `{` on the first line, Java and ANSI C `if (n) {` staying a line edit, a method added after a nested block has closed, and Java `int step()` inside `class Count`.

**Why they survive.** Named-block tests cover complete Rust and Python blocks, comments, and prefixes. The Java sample round-trips, and `tests/samples.rs` only checks that some kinds appear. A scanner that ignores comment state, treats every line as a block start, or never skips a qualifier still names the blocks the current tests look for.

### 3. Blank-match adjustment — 24 missed

**Status.** Remaining.

**Where.** `src/change/line.rs`: `whitespace_match_adjustment`, `adjust_blank`, `run_edge`, `occupies_line`, `covers_line`.

**What to test.** Build the change list, run the blank-match pass, and assert the line numbers afterwards. Cover a gap that a multi-line modification already occupies, two candidate blanks that leave the same number of runs, a move to the later blank, a run that starts on line 1, and a non-blank line that must stay put.

**Why they survive.** The unit tests cover several successful moves. They do not occupy the gap with another change, do not offer two equal candidates, and do not start a run on line 1. A mutant that skips the occupancy check, or that shifts the wrong slice, still produces the positions those tests assert.

### 4. Import path edges — 23 missed

**Status.** Remaining.

**Where.** `src/diff/import_line.rs`: `import_occurrence`, `remainder_path`, `module_path`, `delimited_path`, `string_after_from`, `quoted_path`, `whole_word`.

**What to test.** Classify import lines and assert the path and its place. Cover spaces after `#include`, one line that contains both `"` and `<`, an empty `""` or `<>` path, Python `fromage` against `from old.mod import name`, JavaScript `import { from } from "./path.js"`, a JavaScript path with an escaped quote, and a path that is a prefix of a longer name.

**Why they survive.** Import tests cover a Rust `use`, a quoted `#include`, an angle `#include`, and a comment after the path. Quote and angle are never on the same line, and `whole_word` is never asked to reject `fromage`. A mutant that always takes the quote, or that matches `from` inside a longer name, still records the paths the current tests check.

### 5. File order, rename lookup, and summary names — 19 missed

**Status.** Remaining.

**Where.** `src/change/file.rs`: `FileRenamed::sort_key`, `relocates_to`, `changed_file`; `FileMoved::sort_key`, `changed_file`; `FileDeleted::sort_key`, `changed_file`; `FileAdded::changed_file`; `FileChanged::changed_file`.

**What to test.** Compare two renames whose `from` paths would change order if every rename sorted as `xyzzy`, and assert the written order. The current rename document still leaves `quote.txt` last when the key becomes `xyzzy`. Compare two moves and assert their order: a single move is written first whatever its sort key is. Apply a rename together with a hash-check at the new path, which looks up `relocates_to`. Compare two renames, and a moved file with no line edit, and assert the summary file count. `changed_file` returning `xyzzy` still counts as one file when only one rename is present. A moved file with a line modification is still counted by that line record. A binary `file-changed` is still counted by its hash-check, so the HTML file section is the observation for `FileChanged::changed_file`.

**Why they survive.** The rename document checks order, but the surviving sort keys still sort after the other paths in that fixture. Summary tests check the file count, not the names, and a companion hash-check or line record still names the file.

### 6. HTML row placement and line numbers — 17 missed

**Status.** Remaining.

**Where.** `src/html.rs`: `place_rows`, `covered`, `write_number`, `line_sides`.

**What to test.** Render a page from the original source and assert the updated line numbers after a two-line addition, a two-line removal, and an insertion before line 1. Include a multi-line modification whose updated side covers two lines. Reject a span whose scope starts at line 0, or whose end is before its start.

**Why they survive.** HTML tests check some line numbers and the order of an early comment addition. They do not check that a multi-line insertion advances the updated counter by the number of lines that row covers. `covered` returning 1 still numbers a one-line row correctly. A `line_sides` guard changed from `||` to `&&` still accepts the in-range spans the tests render.

### 7. Dialect fields that fall back to the baseline — 15 missed

**Status.** Remaining.

**Where.** `src/dialect/java.rs` (9), `ansi_c.rs` (2), `javascript.rs` (1), `python.rs` (2), `rust.rs` (1). Deleting a field leaves `Dialect::baseline()`.

**What to test.** Compare files of that dialect and assert the record. For Java: a rename of `$count`, an `@Override` line that joins the method, `int step()` inside `class Count`, `if (n) {` staying a line edit, `true` to `false`, and an `import` move. For a unary minus, use a keyword only that dialect lists: Java `throw -1`, ANSI C `sizeof -1`, JavaScript `typeof -1`, Python `not -1`, Rust `match -1`. Baseline already lists `return`, so `return -1` still classifies after the field is deleted. For Python, a `/*` `*/` pair is not a comment. For ANSI C, `if (n) {` stays a line edit.

**Why they survive.** The Java sample round-trips, and the sample test does not assert those records. Java `$` is never classified. Unary-minus checks use a minus after `=`, or after `return`, which the baseline still accepts.

### 8. Widen, qualifier, and name edges — 14 missed

**Status.** Remaining.

**Where.** `src/diff/span_changes.rs`: `occurrence_starts`, `stepped_sides`, `widened_range`, `step_beside`, `qualifier_at`, `widen_negated`, `directive_at`, `name_acceptor`, `preceding_name`.

**What to test.** Classify lines and assert the span. Cover a repeated piece at the end of the line, an insertion whose empty side steps beside the other side, a span that starts at column 0 or ends at the last character, `pub(crate)` and `non-sealed`, `#include` against `#includefoo`, `foo2` against `2foo`, and C `int *step(void)`.

**Why they survive.** Widen tests cover `#include <stdio.h>` and a few keyword places. They do not step an empty side, do not end a span at the last character, and do not read `int *step`. A mutant that stops one character early still widens the interiors those tests check.

### 9. Span apply rejects a bad line range — 11 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `IdentifierRenamed::rebuild_scoped_lines`, `ImportMoved::rebuild_scoped_lines`, `ConstantChanged::apply_content`, `WhitespacePlace::line`. `src/apply/line_plan.rs`: `LinePlan::substitute_line`.

**What to test.** Apply a hand-written semdif and assert the error, leaving the file unchanged. Use a rename or import whose start is 0, whose end is before its start, and whose end is past the last line, as three separate records. Use a constant or whitespace change whose scope covers two lines, and one whose line is past the end. Substitute on line 0 and on a line past the end. Include a multi-line rename whose range contains a line without the old name, so a zero count must not mark the range as found.

**Why they survive.** One test rejects an identifier rename whose line is zero. The guards are `start == 0 || end < start || end > len`. Changing `||` to `&&` means every part must hold before the apply errors, so a line-zero record with a valid end no longer errors. The other kinds have no apply test for a line outside the file.

### 10. Strings, comments, and escapes — 10 missed

**Status.** Remaining.

**Where.** `src/diff/span_changes.rs`: `line_regions`, `closing_string`, `character_is_escaped`.

**What to test.** Classify a change inside a string or a comment and assert the record. Cover a line comment on the last character, an empty `/**/`, a block comment that runs to the end of the line, a string that ends at the last character, `\"` inside a string, and `\\"` where the quote does close the string.

**Why they survive.** Comment and string tests cover a few full-line comments and quoted words. They do not put the comment marker or the closing quote on the last character, and they do not distinguish an odd escape run from an even one. A region that ends one byte early still marks the words the current tests classify.

### 11. Word-changed on the HTML page — 10 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `WordChanged::direction`, `content`, `original_ranges`, `LineEdit::position`.

**What to test.** Render a word-changed record with the original source. Assert that only the word is marked, that both sides use the modified color, and that the updated line number is the one the record stored.

**Why they survive.** HTML tests mark renames, constants, expressions, imports, and whitespace. None of them render `word-changed`. `original_ranges` returning no ranges never reaches the page. `content` returning none makes `changed_file` none, and the row is skipped. Apply still works because `WordChanged::edits_file` is its own method.

### 12. Comment flag, blank seed, import path, integer, and word — 10 missed

**Status.** Remaining.

**Where.** `src/diff/span_changes/classify.rs`: `modified_line`, `seed_holds`, `is_the_import_path`, `try_integer`, `try_word`, `is_one_word`.

**What to test.** A comment line whose leading margin changes stays a semantic modification only when both sides are comments. A blank run starts at the seed boundary. A changed name beside an import path is not the path. An integer change on a line that also has a non-integer span stays an integer only when both widened sides are integers. A word with no letter, or with a character that is not a word character, is not one word.

**Why they survive.** Whitespace classification is tested on code lines. Import tests change the path itself. Word tests use ordinary words inside strings and comments. A classifier that accepts a wider seed, or that treats a neighboring name as the import path, still records the changes those tests name.

### 13. Constant scanning — 8 missed

**Status.** Remaining.

**Where.** `src/diff/span_changes/constant.rs`: `boolean_tokens`, `digit_runs`, `extends_to_sign`, `minus_is_unary`, `continues_identifier`.

**What to test.** Classify and assert `constant-changed` or the fallback. Cover `true` at the end of the line, `true_flag` staying a name, a digit run at the end of the line, `return -1` and `a > -1` including the sign, `count-1` staying subtraction, and the `1` in `count1` staying part of the name.

**Why they survive.** Constant tests change `10` to `20` and `true` to `false` in the middle of a line. A walk that stops one character early still finds those two values. Unary minus is not classified after a listed keyword or after `>`.

### 14. Scope text the parser accepts — 8 missed

**Status.** Remaining.

**Where.** `src/change/scope.rs`: `PartialEq<str>`, `parse_block`, `is_span`, `span_scope_error`, `is_line_shaped`.

**What to test.** Load a semdif and assert the stored scope or the error. Reject `src/main.rs[]`, `src/main.rs[Count[Inner]]`, `src/main.rs:1(0-a)`, `src/main.rs:x(0-1)`, and `src/main.rs:1-2-3`. Assert that a rejected span scope names the text that was rejected, and that a scope is not equal to a different path.

**Why they survive.** Scope tests parse a well-formed block and reject a missing bracket. They do not reject an empty name or a nested bracket. `is_span` changing `&&` to `||` still accepts the well-formed spans the loader uses. No test reads the span error text. Production compares scopes with each other, and the tests compare `as_str`.

### 15. Unclassified or overlapping spans that still rebuild the line — 8 missed

**Status.** Remaining.

**Where.** `src/diff/span_changes/classify.rs`: `classify_spans`, `all_spans_classified`, `overlaps`.

**What to test.** Classify a line whose kept span records, applied alone, already rebuild the updated line, and assert one line modification when a span was left unclassified or two kept changes overlap. The existing mix `let n = 12 + x` to `let n = 13 - x` does not do this: applying only the integer change does not rebuild the line, so the fallback still writes a line modification after the guard is mutated.

**Why they survive.** `all_spans_classified` returning true, or `overlaps` returning false, still ends at `modified_line` whenever `rebuilds_line` fails. The overlap comparisons miss the same way unless the overlapping records rebuild the line.

### 16. Identifier and import merge across a gap — 7 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `merge_line_moves`, `occurrences_covered`, `shift_past`.

**What to test.** Compare a file with the same rename on line 1 and line 3. Merge when the gap does not contain the old name. Keep the records apart when the gap contains the old name once and is not renamed, and when the gap contains the old name twice. Allow a range that ends on the last line. Merge twice in one list, so a later index is shifted past the records the first merge removed.

**Why they survive.** Merge tests cover a gap that does not import the name, and a gap that still imports it. They do not put two copies of the name on the gap line, do not end a range on the last line, and do not merge twice in one list. `shift_past` with `<=` still moves an index that sits strictly after a removal, which is the only case a single merge needs.

### 17. Character offsets and repeated spans — 6 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `character_offsets`, `disambiguate_file`.

**What to test.** Compare a line with a multi-byte character before a repeated name, and assert the span scope counts characters. Compare two files that reuse the same line number, and assert each file's repeated change is tightened on its own line. Include a change on the last line of the file.

**Why they survive.** Disambiguation tests use ASCII lines in one file. A byte offset that is not a character boundary is never passed in. `disambiguate_file` changing `&&` to `||` still tightens the one-file cases, because those changes are both on the named path and on a single line.

### 18. Python block and margin rules — 6 missed

**Status.** Remaining.

**Where.** `src/family/python.rs`: `margin_whitespace`, `one_block`, `enclosing_block`, `opens_block`.

**What to test.** Compare Python files and assert the record. A leading indent change on a code line is not margin whitespace. Two blank lines, and two comment lines, with different indents are margin whitespace. A `def` whose body returns to the header indent is not one block. A method added after an `if` block has closed is still a method of the class. A line that does not end with `:` does not open a block.

**Why they survive.** Python named-block tests cover a blank inside a function, a nested `def`, `async def`, and a decorator. They do not change the indent of a blank line, and they do not close an `if` before a later method. `opens_block` returning true still finds the class and `def` headers the tests add, because those lines do end with `:`.

### 19. Line-record validation — 6 missed

**Status.** Remaining.

**Where.** `src/change/line.rs`: `require_added_lines`, `require_removed_lines`, `require_modified_lines`, `annotation_change`.

**What to test.** Load a semdif and assert the error. Reject `line-added` with `lines: +2` and one line of text, and with `lines: +0`. Reject `line-removed` whose text line count does not match, and whose old line plus the removed count overflows. Reject `line-modified` with `lines: +1`. Leave an annotation out of a named block when the line above the header is a different change, or holds a newline.

**Why they survive.** One test rejects `line-removed` with `lines: 2`. Added-line and modified-line mismatches are not loaded. `require_added_lines` returning success accepts those records. The removed-line overflow check still accepts the ordinary removals the tests apply.

### 20. HTML marked ranges — 5 missed

**Status.** Remaining.

**Where.** `src/html.rs`: `marked_line`.

**What to test.** Render a span with the original source where the marked piece is at the start of the line, at the end of the line, and where two ranges sit on one line. Assert the unmarked text before, between, and after the marks.

**Why they survive.** Span HTML tests mark a name in the middle of the line, or a whole constant. A range that starts at the cursor, or that ends at the last byte, is never the case those pages show.

### 21. Repeated text names its characters — 5 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `ImportMoved::limit_to_characters`, `ExpressionChanged::limit_to_characters`, `ConstantChanged::text_is_repeated`, `ExpressionChanged::text_is_repeated`.

**What to test.** Compare a line where the same import path, constant, or expression text occurs twice, and assert each record's scope names the characters. A single occurrence keeps the line scope.

**Why they survive.** Disambiguation tests cover a repeated identifier. A constant or expression whose text occurs twice can keep a line scope if `text_is_repeated` returns false or compares with `<`. `limit_to_characters` replaced with `()` leaves the line scope, and a test that only checks the written kind still passes when the text occurs once.

### 22. HTML counter-side colors — 4 missed

**Status.** Remaining.

**Where.** `src/html.rs`: `highlight_class` (`>` to `==`, `<` to `==`, and the deleted minus), `recorded_lines` (`<` to `>`).

**What to test.** Render a comment-line addition and a comment-line removal with the original source. Assert the original cell of the addition uses the removed color, and the updated cell of the removal uses the added color. Assert a removed line has an original number and no updated number.

**Why they survive.** The named-block snapshot checks the holding side and leaves the other cell blank. The comment-addition test checks the updated class only. Whitespace tests check the holding-side span color and leave the original cell's class unasserted. `>` to `>=` and `<` to `<=` are equivalent for directions `-1`, `0`, and `1`, and are not counted here.

### 23. One replacement on a line — 4 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `one_edit`.

**What to test.** Take the changed stretch of two lines that share a prefix and a suffix, including a multi-byte character on the boundary, and assert the replaced text. Identical lines have no stretch. A stretch that would split a character is rejected.

**Why they survive.** Classification tests compare whole ASCII lines and read the recorded change. The suffix walk and the character-boundary checks can change without changing those replacements.

### 24. Ordering line edits of one file — 4 missed

**Status.** Remaining.

**Where.** `src/change/changelist.rs`: `sort_scoped_line_edits`, `sort_by_line`.

**What to test.** After a blank match moves a line, assert the file's line edits are ordered by old line, then new line, and that another file's edits keep their places. Compare a file whose later line change is found before an earlier one, and assert the written order.

**Why they survive.** Written-document tests often use `contains`. The blank-match tests read positions after the pass, and a missed sort can still leave those positions correct when the list was already in order. `move_change` with `<=` is equivalent, because `from == to` already returns, and is not counted.

### 25. The real filesystem — 4 missed

**Status.** Remaining.

**Where.** `src/filesystem.rs`: `StdFileSystem::kind`, `remove_dir`, `create_parent`.

**What to test.** Use a real directory. A symlink or other non-file, non-directory node is not reported as a file. A missing path is absent, and a path that cannot be read is an error. Removing a directory actually removes it. Writing `dir/file` creates `dir`, and writing a file in the source root does not try to create the root.

**Why they survive.** Most tests use the in-memory filesystem. `HASH_BUFFER_SIZE` changing `*` to `+` still hashes every byte, so that mutant is equivalent and is not counted.

### 26. Summary line counts — 4 missed

**Status.** Remaining.

**Where.** `src/change/line.rs`: `LineAdded::lines_added`, `LineRemoved::lines_removed`, `plain_line_removal`, `plain_line_change`.

**What to test.** Compare a file that adds two adjacent code lines, and one that removes two, and assert the summary counts. Compare a modified line that looks like a function header, and assert it stays a line modification.

**Why they survive.** Summary tests add or remove one line, or they add a named block whose own line count was not mutated. `LineAdded::lines_added` returning 1 still matches a one-line addition. `> 0` changed to `>= 0` treats a modification as an addition or removal, and the current promotion tests start from a real addition or removal.

### 27. Whitespace apply errors — 4 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `WhitespaceAdded::apply_content`, `removed_bytes`, `whitespace_error`.

**What to test.** Apply a whitespace addition whose text is empty or is not spaces and tabs, and a whitespace removal whose slice is letters. Assert the error names the action, the line, and the file, and that the file is unchanged.

**Why they survive.** Whitespace apply tests insert and delete real spaces. An empty addition, or a removal of letters, is not applied. The error-text mutants survive because no test reads that message.

### 28. Directory depth and a file that replaces a directory — 3 missed

**Status.** Remaining.

**Where.** `src/diff/directory_changes.rs`: `place_replacement_files`, `directory_depth`.

**What to test.** Remove `a/b/c` and `a/b`, and assert the deeper directory is deleted first. Add `a` and `a/b`, and assert the parent is created first. Replace a directory with a file of the same path, including two such replacements in one comparison, and assert apply removes each directory before writing the file.

**Why they survive.** Directory tests add or remove one empty directory. Depth returning 0 or 1 still orders a single directory. The replacement index can move the wrong way and still place a single replacement at the end.

### 29. Recovering common lines — 3 missed

**Status.** Remaining.

**Where.** `src/diff/line_changes.rs`: `recover_common_lines`.

**What to test.** Compare a file where a repeated line, such as `}`, can pair with an earlier or a later copy, and assert which copy stayed matched. A closing brace removed with its function stays in that function's hunk.

**Why they survive.** Line-change tests check merged removals and named blocks. They do not pin which copy of a repeated brace was matched. The other recover mutants timed out rather than missing.

### 30. Joining non-name pieces — 3 missed

**Status.** Remaining.

**Where.** `src/diff/span_changes/identifier.rs`: `push_other`.

**What to test.** Count occurrences of a name on a line with punctuation between names, and on a line with a multi-byte character between names. The pieces between names have to join, or the occurrence count and the rename place change.

**Why they survive.** Identifier tests rename a name in `let foo = foo`. Adjacent punctuation can still form one piece if the join check is wrong, as long as the name ranges stay correct.

### 31. Constant pairs — 3 missed

**Status.** Remaining.

**Where.** `src/change/span.rs`: `constant_pair`, `constant_value`.

**What to test.** Load a `constant-changed` whose old value is an integer and whose new value is a boolean, and one whose value is a name. Apply rejects the record. A boolean pair and an integer pair still apply.

**Why they survive.** Apply tests change `1` to `2` and `true` to `false`. `constant_pair` changing `&&` to `||` still accepts those pairs. `constant_value` returning false is not observed by a test that loads a mixed pair.

## Timeouts

The 50 timeouts are loop-progress mutants: `+=` to `*=`, `-=` to `/=`, `+` to `*`, and a function that returns a constant index and never advances. The mutated code does not finish, so cargo-mutants records a timeout. None of the proposals above turns those timeouts into caught mutants. A test that still enters the loop hangs on the mutant and stays a timeout.

Timeouts by file: `src/family.rs` 4, `src/filesystem.rs` 1, `src/html.rs` 2, `src/change/changelist.rs` 1, `src/change/line.rs` 8, `src/change/span.rs` 1, `src/diff/import_line.rs` 2, `src/diff/line_changes.rs` 7, `src/diff/span_changes.rs` 14, `src/diff/span_changes/changed.rs` 2, `src/diff/span_changes/constant.rs` 4, `src/diff/span_changes/expressions.rs` 1, `src/diff/span_changes/identifier.rs` 3.

## Missed mutants left out of the ranking

### Only one or two at a time — 30

- `src/apply.rs` `updated_contents`: a directory-scoped rename of a file that is not text. 2.
- `src/args.rs` `parse_apply`: an unknown `-` argument. 1.
- `src/family.rs` `negated_qualifier` and `annotation_line`. 2.
- `src/html.rs` `header_time`: a timestamp whose date or clock has the wrong length. 1.
- `src/html.rs` `continues`: a run of unchanged lines that is not consecutive. 2. The abbreviation test already checks the skipped-line notes for consecutive runs.
- `src/html.rs` `nonzero`: line 0 shown as a line number. 1. Loaded line numbers are already rejected below 1.
- `src/apply/line_plan.rs` `changes_line`, `removes_line`, and `substituted_lines`. 5. The overlapping-edit tests cover a substitution on a modified or removed line. The remaining mutants need a substitution that starts past its end, or past the current limit, or on a non-boundary, and those records are not loaded.
- `src/change.rs` `Change::path`: a scope of `.` used as a file path. 1.
- `src/change/line.rs` `extend_following`, `merge_adjacent`, `promote_named_blocks`, and `named_block_replacing`. 5.
- `src/change/scope.rs` `containing_directory`. 2. The function is unused outside tests.
- `src/change/span.rs` `WordChanged::from` and `one_place` empty arm. 2.
- `src/diff/file_change.rs` `file_changes` and `file_name`. 2.
- `src/semdif/changes.rs` the `details` key. 1.
- `src/semdif/fields.rs` `set_lines` and `get_line`. 2.
- `src/diff/span_changes/changed.rs` `open_is_cheaper`. 1.

These 30, the 39 equivalent or unobserved mutants below, and the 317 ranked mutants are the 386 missed mutants.

### Equivalent or unobserved — 39

These mutants do not change a result the current consumers read. A test that asserted the default return value would repeat the implementation.

- `src/change.rs` trait defaults, 27 mutants: `direction` (2), `sort_key` (4), `original_path` (2), `original_hash` (2), `relocates_to` (2), `word_change` (4), `original_ranges` (5), `span_replacement` (2), `is_semantic` (1), `LineEdit::text` (2), `LineEdit::append_text` (1). `Change::path` is the one default in the list above. Hash checks require both `original_path` and `original_hash`, so mutating one default still leaves the other as none and the check continues. File changes are not painted, and named-block merge does not use the default `text` or `append_text`. Content changes are appended after the file-level sort and are not sorted again, so the default `sort_key` does not change the written order.
- `src/html.rs` `highlight_class` `>` to `>=` and `<` to `<=`, and `added_or_removed` `>` to `>=` and `<` to `<=`. 4. Direction is `-1`, `0`, or `1`. A modification that is treated as a counter-side still has direction 0 after the sign flip.
- `src/html.rs` `abbreviate` match guard forced true or false. 2. The first arm still gathers a consecutive unchanged run when the second guard is forced, and the abbreviation test checks the skipped-line notes.
- `src/filesystem.rs` `HASH_BUFFER_SIZE` `*` to `+`. 1. Hashing still reads every byte.
- `src/change/changelist.rs` `move_change` `<` to `<=`. 1. `from == to` already returns.
- `src/change/line.rs` named-block `line_edit_mut` and `start` returning none. 4. Named blocks do not merge. The HTML page reads `line_edit` and `text`.
