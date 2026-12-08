//! The changed character spans on one paired line.
//!
//! The two lines are paired one character at a time.
//!
//! 1. The cost of each pair of prefixes is counted first: how many characters
//!    must be added, removed, or replaced to turn that much of the old line
//!    into that much of the new line.
//! 2. Alignment then keeps the pairing whose cost is smallest, so characters
//!    that are the same on both lines fall between the spans. A step is
//!    one character's place in the alignment: kept, replaced, removed, or
//!    added.
//! 3. Trace reads that pairing from the end of both lines back to the start,
//!    one step at a time, and turns the steps around so they run from the left.
//! 4. Consume walks those steps from the left and moves past the characters
//!    each step has taken.
//!
//! A run of steps that add, remove, or replace characters becomes one span,
//! closed when a character is kept or the lines end. The span holds the original
//! characters and the updated characters.
//!
//! Inserted text has an empty original side. Deleted text has an empty updated side.

#![cfg_attr(not(test), allow(dead_code))]

use super::Span;

/// The changed character spans on one paired line.
pub(crate) fn find_changed_spans<'a>(old_line: &'a str, new_line: &'a str) -> Vec<Span<'a>> {
    let lines = LineInfo::new(old_line, new_line);
    let steps = alignment(&lines);
    spans_from(&lines, &steps)
}

/// Both copies of one paired line, as text, characters, and byte offsets.
struct LineInfo<'a> {
    old_line: &'a str,
    new_line: &'a str,
    old_offsets: Vec<usize>,
    new_offsets: Vec<usize>,
    old_chars: Vec<char>,
    new_chars: Vec<char>,
}

impl<'a> LineInfo<'a> {
    /// The characters and byte offsets of `old_line` and `new_line`, with the text.
    fn new(old_line: &'a str, new_line: &'a str) -> Self {
        Self {
            old_line,
            new_line,
            old_offsets: character_offsets(old_line),
            new_offsets: character_offsets(new_line),
            old_chars: old_line.chars().collect(),
            new_chars: new_line.chars().collect(),
        }
    }
}

/// Whether one character was kept, replaced, removed, or added.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The character is on both lines.
    Same,
    /// The old character and the new character differ.
    Change,
    /// The character is only on the old line.
    Removed,
    /// The character is only on the new line.
    Added,
}

/// The byte offset of each character in `line`, followed by `line`'s length.
///
/// A span starts and ends on a character.
fn character_offsets(line: &str) -> Vec<usize> {
    let mut offsets: Vec<usize> = line.char_indices().map(|(offset, _)| offset).collect();
    offsets.push(line.len());
    offsets
}

/// The alignment that keeps the unchanged characters between spans.
fn alignment(lines: &LineInfo<'_>) -> Vec<Step> {
    let costs = alignment_costs(lines);
    trace(lines, &costs)
}

/// The cost of aligning each pair of prefixes.
struct Costs {
    rows: Vec<Vec<usize>>,
}

/// The cost of aligning each pair of prefixes.
fn alignment_costs(lines: &LineInfo<'_>) -> Costs {
    let mut costs = Costs {
        rows: vec![vec![0; lines.new_chars.len() + 1]; lines.old_chars.len() + 1],
    };
    for (old_index, row) in costs.rows.iter_mut().enumerate() {
        row[0] = old_index;
    }
    for (new_index, cost) in costs.rows[0].iter_mut().enumerate() {
        *cost = new_index;
    }
    for old_index in 1..=lines.old_chars.len() {
        for new_index in 1..=lines.new_chars.len() {
            let cost = prefix_cost(lines, &costs, old_index, new_index);
            costs.rows[old_index][new_index] = cost;
        }
    }
    costs
}

/// The cost of the prefixes that end at these indexes.
fn prefix_cost(lines: &LineInfo<'_>, costs: &Costs, old_index: usize, new_index: usize) -> usize {
    let replace = replace_cost(lines, costs, old_index, new_index);
    let remove = costs.rows[old_index - 1][new_index] + 1;
    let add = costs.rows[old_index][new_index - 1] + 1;
    replace.min(remove).min(add)
}

/// The cost of taking both characters at these indexes.
fn replace_cost(lines: &LineInfo<'_>, costs: &Costs, old_index: usize, new_index: usize) -> usize {
    let changed = usize::from(lines.old_chars[old_index - 1] != lines.new_chars[new_index - 1]);
    costs.rows[old_index - 1][new_index - 1] + changed
}

/// The alignment that produces `costs`, from the start of both lines.
fn trace(lines: &LineInfo<'_>, costs: &Costs) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut old_index = lines.old_chars.len();
    let mut new_index = lines.new_chars.len();
    while old_index > 0 || new_index > 0 {
        steps.push(next_step(lines, costs, &mut old_index, &mut new_index));
    }
    steps.reverse();
    steps
}

/// The step that ends at these indexes.
fn next_step(
    lines: &LineInfo<'_>,
    costs: &Costs,
    old_index: &mut usize,
    new_index: &mut usize,
) -> Step {
    if took_both(lines, costs, *old_index, *new_index) {
        let same = lines.old_chars[*old_index - 1] == lines.new_chars[*new_index - 1];
        *old_index -= 1;
        *new_index -= 1;
        return if same { Step::Same } else { Step::Change };
    }
    if *old_index > 0
        && costs.rows[*old_index][*new_index] == costs.rows[*old_index - 1][*new_index] + 1
    {
        *old_index -= 1;
        return Step::Removed;
    }
    *new_index -= 1;
    Step::Added
}

/// Whether the cheapest alignment takes both characters at these indexes.
fn took_both(lines: &LineInfo<'_>, costs: &Costs, old_index: usize, new_index: usize) -> bool {
    old_index > 0
        && new_index > 0
        && costs.rows[old_index][new_index] == replace_cost(lines, costs, old_index, new_index)
}

/// The spans for the runs of steps that differ.
fn spans_from<'a>(lines: &LineInfo<'a>, steps: &[Step]) -> Vec<Span<'a>> {
    let mut spans = Vec::new();
    let mut old_index = 0;
    let mut new_index = 0;
    let mut span = None;
    for step in steps {
        if *step != Step::Same {
            grow_span(&mut span, lines, *step, old_index, new_index);
        } else {
            add_span(&mut spans, &mut span);
        }
        consume(*step, &mut old_index, &mut new_index);
    }
    add_span(&mut spans, &mut span);
    spans
}

/// Appends the held span to the list.
///
/// An empty run adds nothing.
fn add_span<'a>(spans: &mut Vec<Span<'a>>, span: &mut Option<Span<'a>>) {
    if let Some(closed) = span.take() {
        spans.push(closed);
    }
}

/// Adds the characters `step` took to the current span.
///
/// Inserted text has an empty original side. Deleted text has an empty updated side.
fn grow_span<'a>(
    span: &mut Option<Span<'a>>,
    lines: &LineInfo<'a>,
    step: Step,
    old_index: usize,
    new_index: usize,
) {
    let (old_take, new_take) = match step {
        Step::Change => (1, 1),
        Step::Removed => (1, 0),
        Step::Added => (0, 1),
        Step::Same => return,
    };
    let old_end = lines.old_offsets[old_index + old_take];
    let new_end = lines.new_offsets[new_index + new_take];
    if let Some(current) = span.as_mut() {
        let updated_start = current.updated_start;
        current.original_text = Some(&lines.old_line[current.original_start..old_end]);
        current.updated_text = Some(&lines.new_line[updated_start..new_end]);
        return;
    }
    let old_start = lines.old_offsets[old_index];
    let updated_start = lines.new_offsets[new_index];
    *span = Some(Span {
        line: lines.old_line,
        original_start: old_start,
        updated_start,
        original_text: Some(&lines.old_line[old_start..old_end]),
        updated_text: Some(&lines.new_line[updated_start..new_end]),
        in_string: false,
        in_comment: false,
    });
}

/// Moves past the characters `step` consumed.
fn consume(step: Step, old_index: &mut usize, new_index: &mut usize) {
    match step {
        Step::Same | Step::Change => {
            *old_index += 1;
            *new_index += 1;
        }
        Step::Removed => *old_index += 1,
        Step::Added => *new_index += 1,
    }
}

#[cfg(test)]
mod tests {
    use super::{find_changed_spans, Span};

    /// The original line with each span's updated side written over its original side.
    fn replay(old_line: &str, spans: &[Span<'_>]) -> String {
        let mut text = old_line.to_string();
        for span in spans.iter().rev() {
            text.replace_range(span.range(), span.updated_text.unwrap());
        }
        text
    }

    #[test]
    fn a_change_in_the_middle_is_one_span() {
        let old_line = "111 cat 222";
        let new_line = "111 dog 222";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.line, old_line);
        assert_eq!(span.original_start, old_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("dog"));
        assert_eq!(span.updated_start, span.original_start);
        assert!(!span.in_string);
        assert!(!span.in_comment);
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_multibyte_change_is_that_character() {
        let old_line = "111 pré 222";
        let new_line = "111 pró 222";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find('é').unwrap());
        assert_eq!(span.original_text, Some("é"));
        assert_eq!(span.updated_text, Some("ó"));
        assert!(old_line.is_char_boundary(span.original_start));
        assert!(old_line.is_char_boundary(span.range().end));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn an_insertion_has_an_empty_original_side() {
        let old_line = "111-222";
        let new_line = "111-cat222";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.line, old_line);
        assert_eq!(span.original_start, old_line.find("222").unwrap());
        assert_eq!(span.original_text, Some(""));
        assert_eq!(span.updated_text, Some("cat"));
        assert_eq!(span.original_len(), 0);
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_deletion_has_an_empty_updated_side() {
        let old_line = "111-cat222";
        let new_line = "111-222";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some(""));
        assert_eq!(span.updated_start, new_line.find("222").unwrap());
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn two_changes_on_one_line_stay_separate() {
        let old_line = "111 cat 222 pun 333";
        let new_line = "111 dog 222 vim 333";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, old_line.find("cat").unwrap());
        assert_eq!(spans[0].original_text, Some("cat"));
        assert_eq!(spans[0].updated_text, Some("dog"));
        assert_eq!(spans[1].original_start, old_line.find("pun").unwrap());
        assert_eq!(spans[1].original_text, Some("pun"));
        assert_eq!(spans[1].updated_text, Some("vim"));
        assert!(spans[0].range().end < spans[1].original_start);
        let first_new = spans[0].updated_text.unwrap();
        let second_new = spans[1].updated_text.unwrap();
        let first_at = new_line.find(first_new).unwrap();
        let second_at = new_line.find(second_new).unwrap();
        assert!(first_at + first_new.len() <= second_at);
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn an_earlier_span_moves_the_updated_start() {
        let old_line = "The cat sat on the mat";
        let grown = "The mouse sat on a mat";
        let spans = find_changed_spans(old_line, grown);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].updated_start, spans[0].original_start);
        assert_eq!(spans[0].updated_start, grown.find("mouse").unwrap());
        assert_eq!(spans[0].updated_text, Some("mouse"));
        let later = &spans[1];
        let updated_at = later.updated_start;
        let updated_text = later.updated_text.unwrap();
        assert_eq!(later.original_start, old_line.find("the").unwrap());
        assert!(updated_at > later.original_start);
        assert_eq!(
            &grown[updated_at..updated_at + updated_text.len()],
            updated_text
        );
        assert!(grown.find(updated_text).unwrap() < updated_at);
        assert!(grown.is_char_boundary(updated_at));

        let shrunk_old = "The mouse sat on the mat";
        let shrunk = "The cat sat on a mat";
        let spans = find_changed_spans(shrunk_old, shrunk);
        assert_eq!(spans.len(), 2);
        let later = &spans[1];
        let updated_at = later.updated_start;
        let updated_text = later.updated_text.unwrap();
        assert_eq!(later.original_start, shrunk_old.find("the").unwrap());
        assert!(updated_at < later.original_start);
        assert_eq!(
            &shrunk[updated_at..updated_at + updated_text.len()],
            updated_text
        );
        assert!(shrunk.find(updated_text).unwrap() < updated_at);
        assert!(shrunk.is_char_boundary(updated_at));
    }

    #[test]
    fn an_unchanged_line_has_no_spans() {
        let line = "111 cat 222";
        let spans = find_changed_spans(line, line);
        assert!(spans.is_empty());
        assert_eq!(replay(line, &spans), line);
    }

    #[test]
    fn a_longer_word_is_one_span() {
        let old_line = "The cat sat on the mat";
        let new_line = "The mouse sat on the mat";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.line, old_line);
        assert_eq!(span.original_start, old_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("mouse"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_shorter_word_is_one_span() {
        let old_line = "The mouse sat on the mat";
        let new_line = "The cat sat on the mat";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find("mouse").unwrap());
        assert_eq!(span.original_text, Some("mouse"));
        assert_eq!(span.updated_text, Some("cat"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn two_replacements_of_different_lengths_stay_separate() {
        let old_line = "The cat sat on the mat";
        let new_line = "The mouse sat on a mat";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, old_line.find("cat").unwrap());
        assert_eq!(spans[0].original_text, Some("cat"));
        assert_eq!(spans[0].updated_text, Some("mouse"));
        assert_eq!(spans[1].original_start, old_line.find("the").unwrap());
        assert_eq!(spans[1].original_text, Some("the"));
        assert_eq!(spans[1].updated_text, Some("a"));
        assert!(spans[0].range().end < spans[1].original_start);
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_longer_replacement_at_the_start_is_one_span() {
        let old_line = "cat sat on the mat";
        let new_line = "mouse sat on the mat";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("mouse"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_longer_replacement_at_the_end_is_one_span() {
        let old_line = "The cat sat on the cat";
        let new_line = "The cat sat on the mouse";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.rfind("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("mouse"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_short_value_grows_in_one_span() {
        let old_line = "count = 9;";
        let new_line = "count = 100;";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find('9').unwrap());
        assert_eq!(span.original_text, Some("9"));
        assert_eq!(span.updated_text, Some("100"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_long_value_shrinks_in_one_span() {
        let old_line = "total = 100;";
        let new_line = "total = 9;";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find("100").unwrap());
        assert_eq!(span.original_text, Some("100"));
        assert_eq!(span.updated_text, Some("9"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn three_replacements_of_different_lengths_stay_separate() {
        let old_line = "The cat saw the yak";
        let new_line = "The mouse saw an ox";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[0].original_start, old_line.find("cat").unwrap());
        assert_eq!(spans[0].original_text, Some("cat"));
        assert_eq!(spans[0].updated_text, Some("mouse"));
        assert_eq!(spans[1].original_start, old_line.find("the").unwrap());
        assert_eq!(spans[1].original_text, Some("the"));
        assert_eq!(spans[1].updated_text, Some("an"));
        assert_eq!(spans[2].original_start, old_line.find("yak").unwrap());
        assert_eq!(spans[2].original_text, Some("yak"));
        assert_eq!(spans[2].updated_text, Some("ox"));
        assert!(spans[0].range().end < spans[1].original_start);
        assert!(spans[1].range().end < spans[2].original_start);
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn a_multibyte_change_stays_apart_from_a_longer_word() {
        let old_line = "pré cat";
        let new_line = "pró mouse";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, old_line.find('é').unwrap());
        assert_eq!(spans[0].original_text, Some("é"));
        assert_eq!(spans[0].updated_text, Some("ó"));
        assert_eq!(spans[1].original_start, old_line.find("cat").unwrap());
        assert_eq!(spans[1].original_text, Some("cat"));
        assert_eq!(spans[1].updated_text, Some("mouse"));
        assert!(old_line.is_char_boundary(spans[0].original_start));
        assert!(old_line.is_char_boundary(spans[1].original_start));
        assert!(spans[0].range().end < spans[1].original_start);
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn the_whole_line_grows_in_one_span() {
        let old_line = "a";
        let new_line = "longer";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find('a').unwrap());
        assert_eq!(span.original_text, Some("a"));
        assert_eq!(span.updated_text, Some("longer"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn the_whole_line_shrinks_in_one_span() {
        let old_line = "longer";
        let new_line = "a";
        let spans = find_changed_spans(old_line, new_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, old_line.find("longer").unwrap());
        assert_eq!(span.original_text, Some("longer"));
        assert_eq!(span.updated_text, Some("a"));
        assert_eq!(replay(old_line, &spans), new_line);
    }

    #[test]
    fn the_spans_rebuild_the_new_line_without_overlapping() {
        let pairs = [
            ("", "cat"),
            ("cat", ""),
            ("count", "total"),
            ("ab", "aXb"),
            ("aXb", "ab"),
            ("préfix", "prófix"),
        ];
        for (old_line, new_line) in pairs {
            let spans = find_changed_spans(old_line, new_line);
            assert_eq!(replay(old_line, &spans), new_line);
            let mut previous_end = 0;
            for span in &spans {
                assert!(span.original_start >= previous_end);
                assert!(span.original_text.is_some());
                assert!(span.updated_text.is_some());
                previous_end = span.range().end;
            }
        }
    }
}
