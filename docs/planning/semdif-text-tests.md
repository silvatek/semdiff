# Tests that compare semdif document text

## Context

Steve said `tests/` is the integration suite. Those tests compare, apply, or round-trip. They do not read a `ChangeList`, and they do not depend on the code structure. Unit tests inside `src/` build a `ChangeList` and verify that list. Only tests whose purpose is writing the semdif should compare semdif text.

This list is a search of `origin/main` at `df869f1` (merge of [PR 269](https://github.com/silvatek/semdiff/pull/269)). A test is listed when it builds or writes a semdif document, or writes one record's fields, and then asserts on that written text (`contains`, equality, or a snapshot of the written records). Tests whose purpose is writing the semdif are kept separate. Diff tests that currently assert on written text are marked **should assert ChangeList**. Those list checks belong in unit tests under `src/`.

`tree.compare` and `compare_sources` both return the written semdif text. Integration tests then search that text.

## Progress

Done:

- `tests/change/line.rs`: `replays_a_modification_a_removal_and_an_addition`, `merges_adjacent_removed_lines_into_one_span`, `merges_adjacent_additions_and_modifications`, `a_comment_does_not_merge_with_an_adjacent_code_edit`, `a_blank_line_inside_a_python_function_joins_the_block`. These compare trees, apply the written document, and check the resulting files. They do not read the list.
- The same five comparisons now assert the `ChangeList` in `src/change/line.rs`: `a_modification_a_removal_and_an_addition_are_recorded`, `adjacent_removed_lines_merge_into_one_span`, `adjacent_additions_and_modifications_merge`, `a_comment_stays_apart_from_an_adjacent_code_edit`, `a_blank_line_inside_an_added_python_function_joins_the_block`.
- Named-block promotion tests in `src/change/line.rs` that previously wrote fields and compared text. They now assert kind, scope, line text, line counts, category, and name on the `ChangeList`.
- Items this branch had made `pub` for the integration tests are `pub(crate)` again. `compare_changes` was added only for those tests and is gone.

Remaining:

- The other diff tests that assert on written semdif text. Move the list checks into unit tests under `src/`. Leave the integration tests as compare, apply, or round-trip.
- The other diff tests that write one record's fields and assert on that text.

Leave as they are:

- Tests whose purpose is writing the semdif.

## Diff tests that assert on written semdif text

These compare two trees, write a semdif, and check the written records. The list checks belong in unit tests under `src/`. An integration test stays as compare, apply, or round-trip.

### `tests/change/line.rs`

- `replays_a_modification_a_removal_and_an_addition` — compares, applies, and checks the file. The list is asserted in `src/change/line.rs`.
- `merges_adjacent_removed_lines_into_one_span` — compares, applies, and checks the files. The list is asserted in `src/change/line.rs`.
- `merges_adjacent_additions_and_modifications` — compares, applies, and checks the files. The list is asserted in `src/change/line.rs`.
- `a_comment_does_not_merge_with_an_adjacent_code_edit` — compares, applies, and checks the file. The list is asserted in `src/change/line.rs`.
- `a_blank_line_inside_a_python_function_joins_the_block` — compares, applies, and checks the file. The list is asserted in `src/change/line.rs`.

### `tests/change/span.rs`

- `merges_renames_of_one_name_across_files_in_one_directory` — `contains` directory-scoped `identifier-renamed` `foo`→`bar`; `!contains` file scopes `src/a.rs:`, `src/b.rs:`, `tests/c.rs`. **should assert ChangeList**
- `a_tree_rename_leaves_a_binary_file_to_its_own_record` — `contains` tree-scoped `identifier-renamed`, `scope: "data.bin"`, `encoding: "base64"`. **should assert ChangeList**
- `keeps_file_renames_when_the_directory_still_has_the_name` — `contains` two file-scoped `identifier-renamed` records; `!contains` `scope: "src"`. **should assert ChangeList**
- `merges_renames_of_one_name_when_the_gap_does_not_keep_that_name` — `contains` range rename `src/main.rs:1-3` and later `src/main.rs:5`; `!contains` the unmerged line scopes. **should assert ChangeList**

### `tests/diff/directory_changes.rs`

- `a_gitkeep_file_holds_an_added_directory` — `contains` `directory-added` `vacant`, `file-added`, `path: "vacant/.gitkeep"`. **should assert ChangeList**
- `records_empty_directories_added_and_removed` — equality of the whole `changes:` section (four directory records); `!contains` `target`. **should assert ChangeList**
- `ignores_the_target_path_and_keeps_a_nested_directory_named_target` — `!contains` `target/skip.txt`; `contains` `src/target/lib.rs` and `targeting/note.txt`; without ignores, `contains` `target/skip.txt`. **should assert ChangeList**
- `replaces_a_directory_with_a_different_file` — equality of the whole `changes:` section: two `file-deleted`, two `directory-deleted`, one `file-added`, with hashes. **should assert ChangeList**
- `removes_a_directory_left_empty_by_a_rename` — `contains` `file-renamed` and `directory-deleted`; `!contains` `directory-added`. **should assert ChangeList**

### `tests/diff/file_change.rs`

- `writes_a_file_renamed_change` — equality of the whole `changes:` section: `file-deleted`, `file-added`, `file-renamed`, with hashes and contents. **should assert ChangeList**
- `hashes_past_the_first_buffer` — `contains` deleted-file and renamed-file records with hashes; then finds the added-file contents line and checks `\u0002` quoting. The hash and rename checks **should assert ChangeList**. The quoting check is document writing.
- `detects_a_rename_between_individual_files` — equality of the whole `changes:` section: one `file-renamed`. **should assert ChangeList**
- `records_a_whole_file_when_only_the_final_newline_differs` — `contains` `hash-check` plus `file-changed` with contents and hash. **should assert ChangeList**
- `records_a_file_moved_when_one_name_keeps_most_lines_in_order` — equality of the whole `changes:` section: `file-moved`, `hash-check`, `line-modified`, `directory-deleted`. **should assert ChangeList**
- `an_unchanged_file_with_the_same_name_stays_a_rename` — `contains` `type: file-renamed`; `!contains` `file-moved`. **should assert ChangeList**
- `half_the_lines_or_a_reordering_stays_a_deletion_and_an_addition` — `contains` `file-deleted` and `file-added`; `!contains` `file-moved`, on two documents. **should assert ChangeList**
- `several_files_with_one_name_or_a_different_name_are_not_a_move` — `contains` the three paths, then the two renamed-path records; `!contains` `file-moved`. **should assert ChangeList**
- `a_binary_file_with_the_same_name_is_not_a_move` — `contains` `file-deleted`, `file-added`, `encoding: "base64"`; `!contains` `file-moved`. **should assert ChangeList**
- `records_a_method_removed_from_a_moved_file` — `contains` `named-block-removed` on `new/types.rs[Foo]`; `!contains` `scope: "old/types.rs`. **should assert ChangeList**
- `joins_identifier_renames_across_moved_files` — `contains` tree-scoped `identifier-renamed`; `!contains` the per-file scopes. **should assert ChangeList**
- `records_a_whole_file_when_a_move_only_changes_the_final_newline` — `contains` `file-moved` and `file-changed` with contents and hash; `!contains` `line-modified`. **should assert ChangeList**

### `tests/diff/import_moved.rs`

- `merges_import_moves_of_one_import_when_the_gap_does_not_import_it` — `contains` range `import-moved` `src/main.rs:1-3`; `!contains` the single-line scopes. **should assert ChangeList**
- `keeps_import_moves_apart_when_an_import_of_that_name_stays` — `contains` two line-scoped `import-moved` records; `!contains` `src/main.rs:1-3`. **should assert ChangeList**
- `merges_import_moves_of_one_import_across_files_in_one_directory` — `contains` directory-scoped `import-moved`; `!contains` the file scopes. **should assert ChangeList**
- `keeps_file_import_moves_when_the_directory_still_imports_that_name` — `contains` two file-scoped `import-moved` records; `!contains` `scope: "src"`. **should assert ChangeList**
- `keeps_an_added_files_import_when_the_directory_moves_that_import` — `contains` directory-scoped `import-moved` and `type: file-added`. **should assert ChangeList**

### `tests/diff/line_changes.rs`

- `records_line_changes_for_a_pair_whose_contents_differ` — `!contains` `same.txt`; `contains` hash-check and line records for `drop.txt`, `note.txt`, and `data.bin`; `contains` `encoding: "base64"` and `type: file-changed`; the raw document bytes do not contain `0xff`. **should assert ChangeList**
- `flags_a_line_that_opens_with_the_dialect_line_comment` — `contains` comment and non-comment `line-added` / `line-removed` records for Rust, Python, and plain text; `!contains` `isComment` on the block comment, the attribute, and the `.txt` line. **should assert ChangeList**
- `a_new_method_keeps_its_own_closing_brace` — `contains` whitespace `line-added` and method `named-block-added`; `!contains` a separate closing-brace addition. **should assert ChangeList**
- `a_deleted_function_keeps_its_own_closing_brace` — `contains` whitespace `line-removed` and function `named-block-removed`. **should assert ChangeList**
- `an_edit_above_a_new_function_keeps_both` — `contains` `constant-changed`, whitespace `line-added`, and function `named-block-added`. **should assert ChangeList**
- `an_attribute_joins_the_added_function` — `contains` whitespace `line-added` and `named-block-added` whose text includes `#[test]`; `!contains` a separate `text: "#[test]"`. **should assert ChangeList**

### `tests/diff/span_changes/constant.rs`

- `repeated_constants_name_their_characters` — `contains` two span-scoped `constant-changed` records and three line-scoped records; `!contains` span scopes on lines 3 and 4. **should assert ChangeList**

### `tests/diff/span_changes/identifier.rs`

- `a_rename_inside_a_function_stays_a_rename` — `contains` `identifier-renamed` `to`→`dest`; `!contains` `type: named-block`. **should assert ChangeList**

### `tests/family.rs`

Each of these compares trees and searches the written document for named-block or line records. All **should assert ChangeList**.

- `records_named_blocks_in_the_samples` — `contains` many `named-block-added` / `named-block-removed` and `constant-changed` records from the Rust and Python samples; `!contains` `name: "inner"`.
- `successive_functions_are_named_blocks_and_a_blank_inside_one_stays_inside` — `contains` five `named-block-added` records.
- `records_a_method_added_inside_a_type` — `contains` method and nested-function `named-block-added` records.
- `records_an_added_rust_function_as_a_named_block` — `contains` named-block and plain `line-added` records; `!contains` `line-added` on the function files.
- `records_a_removed_named_block` — `contains` named-block and plain `line-removed` records; `!contains` `line-removed` on the function file.
- `records_an_async_def_as_a_named_block` — `contains` async named-block records and a plain `line-added` for `async for` / `async with`; `!contains` the type scope and a named block on `plain.py`.
- `allman_headers_stay_line_edits` — `contains` `line-added` records; `!contains` `named-block-added` for those files.
- `a_crlf_function_is_a_named_block` — `contains` `named-block-added` whose text keeps `\r\n`.
- `if_n_blocks_stay_line_edits` — `contains` `line-added`; `!contains` `named-block-added`.
- `a_method_after_a_closed_nested_block_belongs_to_the_type` — `contains` method `named-block-added` on `src/nested.rs[Foo]`.
- `java_int_step_in_class_count_is_a_method` — `contains` method `named-block-added` on `Count.java[Count]`.
- `qualifiers_are_skipped_when_naming_a_block` — `contains` named-block and `line-added` records; `!contains` a named block on the glued qualifier.
- `trailing_space_after_a_closing_brace_still_names_the_block` — `contains` `named-block-added` whose text keeps the trailing spaces.
- `comments_that_contain_braces_keep_the_named_block` — `contains` named-block and comment `line-added` records; `!contains` named blocks for the comment-only additions.
- `a_url_inside_a_string_does_not_hide_a_one_line_function` — `contains` `named-block-added` with the escaped URL string.
- `a_function_after_an_impl_with_a_url_string_is_not_a_method` — `contains` function `named-block-added`; `!contains` `src/count.rs[Count]`.
- `a_block_comment_marker_inside_a_string_does_not_hide_the_function` — `contains` `named-block-added` with the escaped `/*` string.
- `a_javascript_function_inside_a_keywordless_method_is_a_function` — `contains` function `named-block-added`; `!contains` `main.js[Count]`.
- `a_function_inside_a_same_line_method_header_is_a_function` — `contains` function `named-block-added`; `!contains` `src/same.rs[Foo]`.

### `tests/samples.rs`

- `the_samples_include_every_change_type` — concatenates the written semdif of every sample dialect and `contains` `type: <kind>` for each change type. **should assert ChangeList**

### `tests/args.rs`

- `an_ignore_file_hides_those_paths_from_compare_and_apply` — `!contains` ignored paths in the written document; `contains` `src/main.rs` and `src/target/lib.rs`. Also checks the command listing. **should assert ChangeList** for the recorded paths.

### `src/diff.rs`

- `a_word_in_another_file_joins_the_rename_and_applies` — writes `semdif::document` from `find_differences`, then `contains` `scope: "src"` and `!contains` `word-changed`. It then parses that text to apply. **should assert ChangeList**

### `tests/html.rs`

- `shows_a_renamed_file_and_a_deleted_file_without_painting_them` — after writing the comparison, `contains` `type: file-renamed` and `type: file-deleted` in the semdif, then checks the HTML page. The two document checks **should assert ChangeList**. The HTML checks stay.

## Diff tests that write one record's fields and assert on that text

These already hold a `ChangeList`. They then call `write_fields` and search or compare the written details. The written-text checks should move onto the list. They are not tests of document writing.

### `src/change/line.rs`

Each of these promotes named blocks and asserts the `ChangeList`:

- `a_function_addition_becomes_a_named_block` — **asserts ChangeList**
- `a_function_inside_the_new_file_type_becomes_a_method` — **asserts ChangeList**
- `a_function_removal_becomes_a_named_block` — **asserts ChangeList**
- `a_method_removal_inside_the_old_file_type_names_that_type` — **asserts ChangeList**
- `a_python_removal_split_by_a_blank_line_is_one_block` — **asserts ChangeList**
- `a_python_addition_split_by_a_blank_line_is_one_block` — **asserts ChangeList**
- `a_python_comment_inside_the_block_is_part_of_the_addition` — **asserts ChangeList**
- `a_rust_addition_split_by_a_blank_line_is_one_block` — **asserts ChangeList**
- `a_rust_removal_split_by_a_blank_line_is_one_block` — **asserts ChangeList**
- `successive_rust_functions_are_separate_blocks` — **asserts ChangeList**
- `an_attribute_line_joins_the_following_function` — **asserts ChangeList**
- `stacked_attributes_and_arguments_join_the_function` — **asserts ChangeList**
- `an_annotated_function_leaves_the_next_function` — **asserts ChangeList**
- `an_inner_attribute_stays_outside_the_function` — **asserts ChangeList**
- `a_new_function_under_an_existing_attribute_leaves_the_attribute` — **asserts ChangeList**
- `an_attribute_that_spans_lines_stays_outside_the_function` — **asserts ChangeList**
- `a_removed_attribute_joins_the_removed_function` — **asserts ChangeList**
- `a_python_decorator_joins_the_following_function` — **asserts ChangeList**
- `a_decorator_with_arguments_joins_a_method` — **asserts ChangeList**
- `a_decorator_that_spans_lines_stays_outside_the_function` — **asserts ChangeList**
- `a_javascript_decorator_joins_the_following_function` — **asserts ChangeList**

### `src/diff/span_changes/classify.rs`

- `classify_spans_keeps_one_repeated_change` — list checks, then `write_fields` and `!contains` `spans`. **should assert ChangeList**
- `classify_spans_lists_a_boolean` — same `!contains` `spans`. **should assert ChangeList**
- `a_word_that_cannot_be_an_identifier_is_a_word` — equality of written comment-word fields; `contains` `inString: true`; `!contains` `inComment`. **should assert ChangeList**
- `classify_spans_lists_an_identifier` — equality of written `originalName` / `updated` / `updatedName`. **should assert ChangeList**
- `classify_spans_keeps_one_repeated_identifier` — equality of those written rename fields. **should assert ChangeList**
- `expressions_widen_to_one_record` — helper `listed_expression` writes fields and `!contains` `spans`, `occurrence`, `position`. **should assert ChangeList**
- `expressions_widen_through_calls_strings_and_names` — same helper, same omitted-field checks. **should assert ChangeList**
- `import_paths_widen_to_a_move` — helper `import_moves` writes fields and `!contains` `position`, `occurrence`. **should assert ChangeList**
- `classify_spans_keeps_one_repeated_import` — equality of written import fields. **should assert ChangeList**
- `an_inserted_blank_run_is_whitespace_added` — equality of `written()` details (`start`, `text`, `updated`). **should assert ChangeList**
- `a_deleted_blank_run_is_whitespace_removed` — equality of `written()` details (`count`, `start`, `updated`). **should assert ChangeList**
- `a_character_before_the_blank_counts_once` — equality of `written()` details. **should assert ChangeList**
- `a_blank_run_beside_another_kind_is_listed` — equality of `written()` whitespace details. **should assert ChangeList**
- `two_blank_runs_on_one_line_are_both_listed` — equality of both `written()` details. **should assert ChangeList**

## Tests whose purpose is writing the semdif

Leave these as they are.

### `src/semdif/write.rs`

- `an_empty_change_list_is_only_the_header` — equality of the written document with the header; `!contains` `summary:` and `changes:`.

### `src/semdif.rs`

These parse a document, then write the record fields back and check the written names and omitted fields.

- `a_span_scope_round_trips_and_old_place_fields_are_ignored` — written details omit `occurrence` and `position`
- `a_one_line_rename_needs_no_position` — written details omit `position`
- `a_comment_flag_round_trips_and_defaults_to_false` — written `isComment` present or omitted
- `a_whitespace_flag_round_trips_and_defaults_to_false` — written `isWhitespace` present or omitted
- `a_line_can_be_a_comment_and_whitespace` — both flags written
- `a_constant_change_records_the_digits` — written `originalValue` / `updatedValue`; omitted place fields
- `an_expression_change_records_its_text` — written `originalText` / `updatedText`; omitted place fields
- `a_whitespace_span_records_where_it_starts` — written `updated`, `start`, `text`, `count`
- `a_named_block_records_its_category_and_name` — written `category` and `name`
- `a_named_block_removal_records_its_category_and_name` — written `lines`, `category`, `name`
- `the_header_names_the_hash_and_both_encodings` — equality of the written header

### `src/change/directory.rs`

- `both_kinds_keep_their_semdif_names` — writes `document(&changes)` and equality-checks the written `directory-added` / `directory-deleted` records, including quoting of `say "hi"`.

### `tests/semdif.rs`

- `prints_name_and_version_when_comparing_directories` — reads the written file and checks header lines, version, and timestamp shape.
- `a_dash_writes_the_semdif_to_stdout_and_reads_it_from_stdin` — stdout starts with `header:`, `contains` `text: "new"`, `!contains` `Semdiff `.
- `writes_a_summary_between_the_header_and_the_changes` — `contains` line-change types in the document; equality of the summary section.
- `counts_each_changed_file_and_leaves_a_directory_out` — `contains` file and directory types; equality of the summary.
- `counts_a_moved_file_once_when_its_line_is_modified` — `contains` move, line, and directory types; equality of the summary.
- `sums_the_lines_a_named_block_record_stores` — `contains` named-block types and scopes; equality of the summary.

### `tests/main.rs`

- `compares_individual_files` — written document of two identical files `!contains` `changes:`.

### `tests/diff/file_change.rs`

- `adds_a_file_and_restores_contents_that_yaml_cannot_hold_literally` — finds the written contents line and checks YAML escapes (`\"`, `\\`, `\n`, `\r`, `\t`, `\u0000`, `\u2028`); `contains` empty contents, `encoding: "base64"`, and the binary path; the document bytes do not contain `0xff`.

## Tests that already compare the recorded changes

These inspect a `ChangeList` or a change record. They do not assert on written semdif text.

### `src/diff/line_changes.rs`

- `a_call_joined_onto_the_previous_line_is_the_whole_line` — kinds on the list. Apply still writes and reparses a document inside `applied`, then checks the rebuilt file.
- `a_comment_word_of_the_same_text_joins_the_renames_and_applies` — list length, kind, scope.
- `a_comment_word_of_different_text_stays_and_applies` — list length, kinds, scope.
- `a_string_beside_its_rename_stays_a_word_and_applies` — list length and kinds.

### `src/diff/span_changes/classify.rs`

These read `classify_spans` results: kind, scope, replaced text, covered place, line position, span count.

- `digits_widen_to_an_integer`
- `an_integer_grows_from_an_empty_side`
- `booleans_widen_to_a_constant`
- `identical_lines_return_nothing`
- `an_unclassified_line_is_modified`
- `a_span_inside_a_line_comment_is_a_word`
- `a_boolean_inside_a_line_comment_is_a_word`
- `classify_spans_lists_each_place`
- `classify_spans_lists_an_integer`
- `classify_spans_lists_one_modified_line_for_a_mix`
- `names_widen_to_an_identifier`
- `a_shortened_name_is_an_identifier`
- `an_identifier_inside_a_string_or_comment_is_a_word`
- `a_change_that_is_not_one_word_stays_out`
- `an_empty_side_of_the_wrong_kind_is_modified`
- `an_identifier_beside_another_kind_is_listed`
- `classify_spans_lists_nothing_for_identical_text`
- `a_name_that_is_not_an_import_stays`
- `an_import_beside_another_kind_is_listed`
- `a_name_beside_a_quoted_import_is_listed`
- `a_quoted_word_that_is_not_an_import_is_a_word`
- `a_quoted_import_the_dialect_does_not_read_is_a_word`
- `an_import_in_a_comment_is_a_word`
- `a_blank_replacement_is_modified`
- `a_blank_inside_a_string_or_comment_is_modified`
- `a_blank_in_the_same_span_as_another_edit_is_modified`
- `an_unclosed_call_or_a_non_call_argument_stays_modified`

The mixed classify tests in the previous section also check the list, and then check written fields.

### `src/change/line.rs`

These promote or merge a list and check kind, length, scope, or line text. They do not write fields.

- `a_whitespace_line_stays_apart_from_a_line_that_is_not_whitespace`
- `adjacent_whitespace_lines_merge_and_keep_the_flag`
- `an_unclosed_or_paired_function_stays_a_line_removal`
- `an_unclosed_or_paired_function_stays_a_line_addition`
- `a_matched_line_inside_a_block_stays_a_line_change`
- `a_blank_line_keeps_the_attribute_outside_the_function`
- `an_attribute_on_a_function_that_stays_is_a_line_addition`
- `an_attribute_on_the_header_line_stays_a_line_addition`
- `an_ansi_c_line_above_a_function_stays_a_line_addition`
- `a_blank_line_between_python_functions_leaves_each_one`
- `a_comment_or_plain_addition_stays_a_line_addition`
- `a_modification_a_removal_and_an_addition_are_recorded`
- `adjacent_removed_lines_merge_into_one_span`
- `adjacent_additions_and_modifications_merge`
- `a_comment_stays_apart_from_an_adjacent_code_edit`
- `a_blank_line_inside_an_added_python_function_joins_the_block`
- `a_blank_match_moves_to_the_blank_that_ends_the_following_addition`
- `a_blank_match_moves_to_the_blank_that_ends_the_following_removal`
- `a_blank_match_moves_before_the_first_run_when_that_joins_the_runs`
- `both_ends_join_one_run_and_the_match_stays_before_the_first`
- `a_repeated_closing_brace_keeps_the_match_the_matcher_chose`

### `src/change/span.rs`

Rename and import merge tests check list length, kind, scope, and the rename or import names. None of them write a semdif.

- `renames_of_one_name_merge_across_a_gap_that_lacks_that_name`
- `a_different_rename_between_a_pair_does_not_keep_the_later_line`
- `two_renames_on_the_same_lines_keep_a_later_rename`
- `an_uncovered_name_between_renames_keeps_them_apart`
- `a_word_of_the_same_text_joins_a_rename`
- `a_word_of_different_text_keeps_renames_apart`
- `words_without_a_rename_stay_word_changes`
- `a_word_on_the_renamed_line_stays_when_the_name_occurs_twice`
- `a_different_new_name_stays_apart`
- `renames_in_one_directory_merge_when_that_directory_is_covered`
- `an_uncovered_name_in_the_directory_keeps_the_files_apart`
- `a_word_in_another_file_joins_the_directory_rename`
- `a_word_of_different_text_keeps_the_files_apart`
- `words_in_two_files_without_a_rename_stay_word_changes`
- `a_covered_directory_merges_and_a_later_file_stays_apart`
- `import_moves_of_one_import_merge_across_a_gap_that_lacks_that_import`
- `an_uncovered_import_between_moves_keeps_them_apart`
- `a_different_new_import_stays_apart`
- `import_moves_in_one_directory_merge_when_that_directory_is_covered`
- `an_uncovered_import_in_the_directory_keeps_the_files_apart`

### `src/semdif.rs`

- `repeated_constants_name_characters_from_where_they_start` — builds a list, disambiguates, checks scopes. No written text.

## Built a semdif, did not assert on its text

- `tests/apply.rs` `applies_a_rename_inside_a_directory` — compares, applies, checks the tree.
- `tests/round_trip.rs` — seven sample round trips; compare, apply, tree equality.
- `tests/change/file.rs` `changed_note` — compares only to obtain a document for apply rejection tests.
- `tests/html.rs` `shows_the_values_written_by_a_comparison` — reads header and summary values from the document, then asserts the HTML page.
- `tests/main.rs` `prints_paths_present_in_both_directories` — writes a semdif file and checks the command listing, not the document text.
