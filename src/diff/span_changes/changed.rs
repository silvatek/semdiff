//! The changed character spans on one paired line.
//!
//! The two lines are paired one character at a time.
//!
//! 1. The cost of each pair of prefixes is counted first: how many characters
//!    must be added, removed, or replaced to turn that much of the original line
//!    into that much of the updated line.
//! 2. Alignment then keeps the pairing whose cost is smallest. A step is
//!    one character's place in the alignment: kept, replaced, removed, or
//!    added. A run is the steps that add, remove, or replace characters
//!    between kept characters. Characters that are the same on both lines
//!    fall between the runs. When two pairings have that cost, the one with
//!    fewer runs is kept.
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
pub(crate) fn find_changed_spans<'a>(
    original_line: &'a str,
    updated_line: &'a str,
) -> Vec<Span<'a>> {
    let lines = LineInfo::new(original_line, updated_line);
    let aligned = alignment(&lines);
    spans_from(&lines, &aligned.steps)
}

/// Both copies of one paired line, as text, characters, and byte offsets.
struct LineInfo<'a> {
    original_line: &'a str,
    updated_line: &'a str,
    original_offsets: Vec<usize>,
    updated_offsets: Vec<usize>,
    original_chars: Vec<char>,
    updated_chars: Vec<char>,
}

impl<'a> LineInfo<'a> {
    /// The characters and byte offsets of `original_line` and `updated_line`, with the text.
    fn new(original_line: &'a str, updated_line: &'a str) -> Self {
        Self {
            original_line,
            updated_line,
            original_offsets: character_offsets(original_line),
            updated_offsets: character_offsets(updated_line),
            original_chars: original_line.chars().collect(),
            updated_chars: updated_line.chars().collect(),
        }
    }
}

/// Whether one character was kept, replaced, removed, or added.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The character is on both lines.
    Same,
    /// The original character and the updated character differ.
    Change,
    /// The character is only on the original line.
    Removed,
    /// The character is only on the updated line.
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

/// The steps chosen for one paired line, with the cost and the run count those steps decide.
struct Alignment {
    steps: Vec<Step>,
    cost: usize,
    runs: usize,
}

/// The alignment that keeps the unchanged characters between runs.
///
/// Two alignments of equal cost leave the one with fewer runs.
fn alignment(lines: &LineInfo<'_>) -> Alignment {
    let prefixes = prefix_scores(lines);
    let steps = trace(lines, &prefixes);
    let score = chosen(&prefixes[lines.original_chars.len()][lines.updated_chars.len()]);
    Alignment {
        steps,
        cost: score.cost,
        runs: score.runs,
    }
}

/// The finished score and the open score of one pair of prefixes.
///
/// A finished score ends on a character kept on both lines. An open score
/// ends inside a run. A later change continues an open run and starts a run
/// after a finished score, so the two are counted apart.
#[derive(Clone, Copy)]
struct Scores {
    finished: Option<Score>,
    open: Option<Score>,
}

/// The cost and the run count for one pair of prefixes.
///
/// A character kept on both lines costs nothing. An added, removed, or
/// replaced character costs one.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Score {
    cost: usize,
    runs: usize,
}

/// The cheapest scores of every pair of prefixes.
fn prefix_scores(lines: &LineInfo<'_>) -> Vec<Vec<Scores>> {
    let original_len = lines.original_chars.len();
    let updated_len = lines.updated_chars.len();
    let mut prefixes = vec![
        vec![
            Scores {
                finished: None,
                open: None,
            };
            updated_len + 1
        ];
        original_len + 1
    ];
    prefixes[0][0].finished = Some(Score { cost: 0, runs: 0 });
    for original_index in 1..=original_len {
        prefixes[original_index][0] = one_run(original_index);
    }
    for updated_index in 1..=updated_len {
        prefixes[0][updated_index] = one_run(updated_index);
    }
    for original_index in 1..=original_len {
        for updated_index in 1..=updated_len {
            prefixes[original_index][updated_index] =
                scores_at(lines, &prefixes, original_index, updated_index);
        }
    }
    prefixes
}

/// One run of `count` characters, with nothing kept.
fn one_run(count: usize) -> Scores {
    Scores {
        finished: None,
        open: Some(Score {
            cost: count,
            runs: 1,
        }),
    }
}

/// The cheapest scores of the prefixes that end at these indexes.
///
/// A kept character costs nothing. An added, removed, or replaced character
/// costs one. The alignment with fewer runs is kept when the costs match.
fn scores_at(
    lines: &LineInfo<'_>,
    prefixes: &[Vec<Scores>],
    original_index: usize,
    updated_index: usize,
) -> Scores {
    let mut scores = Scores {
        finished: None,
        open: None,
    };
    let diagonal = &prefixes[original_index - 1][updated_index - 1];
    if lines.original_chars[original_index - 1] == lines.updated_chars[updated_index - 1] {
        scores.note_kept(diagonal);
    } else {
        scores.note_change(diagonal);
    }
    scores.note_change(&prefixes[original_index - 1][updated_index]);
    scores.note_change(&prefixes[original_index][updated_index - 1]);
    scores
}

impl Scores {
    /// Records one character kept on both lines.
    ///
    /// The character costs nothing and the score is finished, so a later change
    /// starts another run.
    fn note_kept(&mut self, earlier: &Scores) {
        Self::update_if_cheaper(&mut self.finished, earlier.finished);
        Self::update_if_cheaper(&mut self.finished, earlier.open);
    }

    /// Records one added, removed, or replaced character.
    ///
    /// The character continues an open run. After a finished score it starts
    /// a run.
    fn note_change(&mut self, earlier: &Scores) {
        Self::update_if_cheaper(&mut self.open, start_run(earlier.finished));
        Self::update_if_cheaper(&mut self.open, continue_run(earlier.open));
    }

    /// Updates `kept` when `candidate` costs less, or costs the same and has
    /// fewer runs.
    ///
    /// An empty score takes the candidate. An absent candidate leaves `kept`
    /// as it is.
    fn update_if_cheaper(kept: &mut Option<Score>, candidate: Option<Score>) {
        let Some(candidate) = candidate else {
            return;
        };
        *kept = Some(match *kept {
            Some(current) if !cheaper(candidate, current) => current,
            _ => candidate,
        });
    }
}

/// Whether `candidate` costs less, or costs the same and has fewer runs.
fn cheaper(candidate: Score, current: Score) -> bool {
    candidate.cost < current.cost
        || (candidate.cost == current.cost && candidate.runs < current.runs)
}

/// The score after a change that starts a run.
fn start_run(score: Option<Score>) -> Option<Score> {
    score.map(|score| Score {
        cost: score.cost + 1,
        runs: score.runs + 1,
    })
}

/// The score after a change that continues the open run.
fn continue_run(score: Option<Score>) -> Option<Score> {
    score.map(|score| Score {
        cost: score.cost + 1,
        runs: score.runs,
    })
}

/// The steps that produce `prefixes`, from the start of both lines.
fn trace(lines: &LineInfo<'_>, prefixes: &[Vec<Scores>]) -> Vec<Step> {
    let mut place = Place::at_end(lines, prefixes);
    let mut steps = Vec::new();
    while place.original_index > 0 || place.updated_index > 0 {
        steps.push(place.next_step());
    }
    steps.reverse();
    steps
}

/// The prefixes still to read, and which score is being followed.
///
/// An open score is inside a run. A finished score is on a kept character.
/// The two can share a cost and a run count. The next character tells them
/// apart, so one score is followed at a time.
struct Place<'a> {
    lines: &'a LineInfo<'a>,
    prefixes: &'a [Vec<Scores>],
    original_index: usize,
    updated_index: usize,
    open: bool,
}

impl<'a> Place<'a> {
    /// The end of both lines, on the cheaper score.
    fn at_end(lines: &'a LineInfo<'a>, prefixes: &'a [Vec<Scores>]) -> Self {
        let original_index = lines.original_chars.len();
        let updated_index = lines.updated_chars.len();
        Self {
            lines,
            prefixes,
            original_index,
            updated_index,
            open: open_is_cheaper(&prefixes[original_index][updated_index]),
        }
    }

    /// The step that reaches the score being followed.
    ///
    /// A kept or replaced pair is taken before a removal, and a removal before
    /// an addition, when that step reaches the score. The place is then left
    /// on the score the step came from.
    fn next_step(&mut self) -> Step {
        let current = &self.prefixes[self.original_index][self.updated_index];
        if let Some(open) = self.kept_both(current) {
            let same = self.lines.original_chars[self.original_index - 1]
                == self.lines.updated_chars[self.updated_index - 1];
            self.original_index -= 1;
            self.updated_index -= 1;
            self.open = open;
            return if same { Step::Same } else { Step::Change };
        }
        if let Some(open) = self.removed(current) {
            self.original_index -= 1;
            self.open = open;
            return Step::Removed;
        }
        let open = self.added(current);
        self.updated_index -= 1;
        self.open = open;
        Step::Added
    }

    /// The earlier score, when both characters reach the one being followed.
    fn kept_both(&self, current: &Scores) -> Option<bool> {
        if self.original_index == 0 || self.updated_index == 0 {
            return None;
        }
        let added_cost = usize::from(
            self.lines.original_chars[self.original_index - 1]
                != self.lines.updated_chars[self.updated_index - 1],
        );
        reached(
            &self.prefixes[self.original_index - 1][self.updated_index - 1],
            added_cost,
            current,
            self.open,
        )
    }

    /// The earlier score, when removing the original character reaches it.
    fn removed(&self, current: &Scores) -> Option<bool> {
        if self.original_index == 0 {
            return None;
        }
        reached(
            &self.prefixes[self.original_index - 1][self.updated_index],
            1,
            current,
            self.open,
        )
    }

    /// The earlier score reached by adding the updated character.
    fn added(&self, current: &Scores) -> bool {
        reached(
            &self.prefixes[self.original_index][self.updated_index - 1],
            1,
            current,
            self.open,
        )
        .expect("an alignment ends on a step")
    }
}

/// The cheaper of the finished score and the open score.
///
/// An equal cost with no fewer runs keeps the finished score.
fn chosen(scores: &Scores) -> Score {
    if open_is_cheaper(scores) {
        scores.open.expect("the open score is present")
    } else {
        scores.finished.expect("the finished score is present")
    }
}

/// Whether the open score costs less than the finished one.
///
/// Equal scores stay with the finished score.
fn open_is_cheaper(scores: &Scores) -> bool {
    match (scores.finished, scores.open) {
        (Some(finished), Some(open)) => cheaper(open, finished),
        (None, Some(_)) => true,
        _ => false,
    }
}

/// The earlier score that reaches `open` on `current` after one step.
///
/// A finished earlier score is asked first. `None` means this step does not
/// reach the score being followed. The bool is whether that earlier score
/// is open.
fn reached(earlier: &Scores, added_cost: usize, current: &Scores, open: bool) -> Option<bool> {
    if from_score(earlier.finished, false, added_cost, current, open) {
        return Some(false);
    }
    if from_score(earlier.open, true, added_cost, current, open) {
        return Some(true);
    }
    None
}

/// Whether one earlier score reaches the score being followed.
///
/// A kept character has cost 0 and reaches the finished score. Any other step
/// costs one and reaches the open score. An open score continues its run.
fn from_score(
    earlier: Option<Score>,
    earlier_open: bool,
    added_cost: usize,
    current: &Scores,
    open: bool,
) -> bool {
    let leaves_open = added_cost > 0;
    if leaves_open != open {
        return false;
    }
    let Some(earlier) = earlier else {
        return false;
    };
    let Some(target) = (if open { current.open } else { current.finished }) else {
        return false;
    };
    let produced = Score {
        cost: earlier.cost + added_cost,
        runs: earlier.runs + usize::from(leaves_open && !earlier_open),
    };
    produced == target
}

/// The spans for the runs of steps that differ.
fn spans_from<'a>(lines: &LineInfo<'a>, steps: &[Step]) -> Vec<Span<'a>> {
    let mut spans = Vec::new();
    let mut original_index = 0;
    let mut updated_index = 0;
    let mut span = None;
    for step in steps {
        if *step != Step::Same {
            grow_span(&mut span, lines, *step, original_index, updated_index);
        } else {
            add_span(&mut spans, &mut span);
        }
        consume(*step, &mut original_index, &mut updated_index);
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
    original_index: usize,
    updated_index: usize,
) {
    let (original_take, updated_take) = match step {
        Step::Change => (1, 1),
        Step::Removed => (1, 0),
        Step::Added => (0, 1),
        Step::Same => return,
    };
    let original_end = lines.original_offsets[original_index + original_take];
    let updated_end = lines.updated_offsets[updated_index + updated_take];
    if let Some(current) = span.as_mut() {
        let updated_start = current.updated_start;
        current.original_text = Some(&lines.original_line[current.original_start..original_end]);
        current.updated_text = Some(&lines.updated_line[updated_start..updated_end]);
        return;
    }
    let original_start = lines.original_offsets[original_index];
    let updated_start = lines.updated_offsets[updated_index];
    *span = Some(Span {
        original_line: lines.original_line,
        updated_line: lines.updated_line,
        original_start,
        updated_start,
        original_text: Some(&lines.original_line[original_start..original_end]),
        updated_text: Some(&lines.updated_line[updated_start..updated_end]),
        in_string: false,
        in_comment: false,
    });
}

/// Moves past the characters `step` consumed.
fn consume(step: Step, original_index: &mut usize, updated_index: &mut usize) {
    match step {
        Step::Same | Step::Change => {
            *original_index += 1;
            *updated_index += 1;
        }
        Step::Removed => *original_index += 1,
        Step::Added => *updated_index += 1,
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::{alignment, find_changed_spans, LineInfo, Span, Step};

    /// The original line with each span's updated side written over its original side.
    fn replay(original_line: &str, spans: &[Span<'_>]) -> String {
        let mut text = original_line.to_string();
        for span in spans.iter().rev() {
            text.replace_range(span.range(), span.updated_text.unwrap());
        }
        text
    }

    #[test]
    fn a_change_in_the_middle_is_one_span() {
        let original_line = "111 cat 222";
        let updated_line = "111 dog 222";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_line, original_line);
        assert_eq!(span.updated_line, updated_line);
        assert_eq!(span.original_start, original_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("dog"));
        assert_eq!(span.updated_start, span.original_start);
        assert!(!span.in_string);
        assert!(!span.in_comment);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_multibyte_change_is_that_character() {
        let original_line = "111 pré 222";
        let updated_line = "111 pró 222";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find('é').unwrap());
        assert_eq!(span.original_text, Some("é"));
        assert_eq!(span.updated_text, Some("ó"));
        assert!(original_line.is_char_boundary(span.original_start));
        assert!(original_line.is_char_boundary(span.range().end));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn an_insertion_has_an_empty_original_side() {
        let original_line = "111-222";
        let updated_line = "111-cat222";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_line, original_line);
        assert_eq!(span.updated_line, updated_line);
        assert_eq!(span.original_start, original_line.find("222").unwrap());
        assert_eq!(span.original_text, Some(""));
        assert_eq!(span.updated_text, Some("cat"));
        assert_eq!(span.original_len(), 0);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_deletion_has_an_empty_new_side() {
        let original_line = "111-cat222";
        let updated_line = "111-222";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some(""));
        assert_eq!(span.updated_start, updated_line.find("222").unwrap());
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn two_changes_on_one_line_stay_separate() {
        let original_line = "111 cat 222 pun 333";
        let updated_line = "111 dog 222 vim 333";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, original_line.find("cat").unwrap());
        assert_eq!(spans[0].original_text, Some("cat"));
        assert_eq!(spans[0].updated_text, Some("dog"));
        assert_eq!(spans[1].original_start, original_line.find("pun").unwrap());
        assert_eq!(spans[1].original_text, Some("pun"));
        assert_eq!(spans[1].updated_text, Some("vim"));
        assert!(spans[0].range().end < spans[1].original_start);
        let first_updated = spans[0].updated_text.unwrap();
        let second_updated = spans[1].updated_text.unwrap();
        let first_at = updated_line.find(first_updated).unwrap();
        let second_at = updated_line.find(second_updated).unwrap();
        assert!(first_at + first_updated.len() <= second_at);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn an_earlier_span_moves_the_updated_start() {
        let original_line = "The cat sat on the mat";
        let grown = "The mouse sat on a mat";
        let spans = find_changed_spans(original_line, grown);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].updated_start, spans[0].original_start);
        assert_eq!(spans[0].updated_start, grown.find("mouse").unwrap());
        assert_eq!(spans[0].updated_text, Some("mouse"));
        let later = &spans[1];
        let updated_at = later.updated_start;
        let updated_text = later.updated_text.unwrap();
        assert_eq!(later.original_start, original_line.find("the").unwrap());
        assert!(updated_at > later.original_start);
        assert_eq!(
            &grown[updated_at..updated_at + updated_text.len()],
            updated_text
        );
        assert!(grown.find(updated_text).unwrap() < updated_at);
        assert!(grown.is_char_boundary(updated_at));

        let shrunk_original = "The mouse sat on the mat";
        let shrunk = "The cat sat on a mat";
        let spans = find_changed_spans(shrunk_original, shrunk);
        assert_eq!(spans.len(), 2);
        let later = &spans[1];
        let updated_at = later.updated_start;
        let updated_text = later.updated_text.unwrap();
        assert_eq!(later.original_start, shrunk_original.find("the").unwrap());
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
        let original_line = "The cat sat on the mat";
        let updated_line = "The mouse sat on the mat";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_line, original_line);
        assert_eq!(span.updated_line, updated_line);
        assert_eq!(span.original_start, original_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("mouse"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_shorter_word_is_one_span() {
        let original_line = "The mouse sat on the mat";
        let updated_line = "The cat sat on the mat";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find("mouse").unwrap());
        assert_eq!(span.original_text, Some("mouse"));
        assert_eq!(span.updated_text, Some("cat"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn two_replacements_of_different_lengths_stay_separate() {
        let original_line = "The cat sat on the mat";
        let updated_line = "The mouse sat on a mat";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, original_line.find("cat").unwrap());
        assert_eq!(spans[0].original_text, Some("cat"));
        assert_eq!(spans[0].updated_text, Some("mouse"));
        assert_eq!(spans[1].original_start, original_line.find("the").unwrap());
        assert_eq!(spans[1].original_text, Some("the"));
        assert_eq!(spans[1].updated_text, Some("a"));
        assert!(spans[0].range().end < spans[1].original_start);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_longer_replacement_at_the_start_is_one_span() {
        let original_line = "cat sat on the mat";
        let updated_line = "mouse sat on the mat";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("mouse"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_longer_replacement_at_the_end_is_one_span() {
        let original_line = "The cat sat on the cat";
        let updated_line = "The cat sat on the mouse";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.rfind("cat").unwrap());
        assert_eq!(span.original_text, Some("cat"));
        assert_eq!(span.updated_text, Some("mouse"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_short_value_grows_in_one_span() {
        let original_line = "count = 9;";
        let updated_line = "count = 100;";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find('9').unwrap());
        assert_eq!(span.original_text, Some("9"));
        assert_eq!(span.updated_text, Some("100"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_long_value_shrinks_in_one_span() {
        let original_line = "total = 100;";
        let updated_line = "total = 9;";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find("100").unwrap());
        assert_eq!(span.original_text, Some("100"));
        assert_eq!(span.updated_text, Some("9"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn three_replacements_of_different_lengths_stay_separate() {
        let original_line = "The cat saw the yak";
        let updated_line = "The mouse saw an ox";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[0].original_start, original_line.find("cat").unwrap());
        assert_eq!(spans[0].original_text, Some("cat"));
        assert_eq!(spans[0].updated_text, Some("mouse"));
        assert_eq!(spans[1].original_start, original_line.find("the").unwrap());
        assert_eq!(spans[1].original_text, Some("the"));
        assert_eq!(spans[1].updated_text, Some("an"));
        assert_eq!(spans[2].original_start, original_line.find("yak").unwrap());
        assert_eq!(spans[2].original_text, Some("yak"));
        assert_eq!(spans[2].updated_text, Some("ox"));
        assert!(spans[0].range().end < spans[1].original_start);
        assert!(spans[1].range().end < spans[2].original_start);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_multibyte_change_stays_apart_from_a_longer_word() {
        let original_line = "pré cat";
        let updated_line = "pró mouse";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, original_line.find('é').unwrap());
        assert_eq!(spans[0].original_text, Some("é"));
        assert_eq!(spans[0].updated_text, Some("ó"));
        assert_eq!(spans[1].original_start, original_line.find("cat").unwrap());
        assert_eq!(spans[1].original_text, Some("cat"));
        assert_eq!(spans[1].updated_text, Some("mouse"));
        assert!(original_line.is_char_boundary(spans[0].original_start));
        assert!(original_line.is_char_boundary(spans[1].original_start));
        assert!(spans[0].range().end < spans[1].original_start);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn the_whole_line_grows_in_one_span() {
        let original_line = "a";
        let updated_line = "longer";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find('a').unwrap());
        assert_eq!(span.original_text, Some("a"));
        assert_eq!(span.updated_text, Some("longer"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn the_whole_line_shrinks_in_one_span() {
        let original_line = "longer";
        let updated_line = "a";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find("longer").unwrap());
        assert_eq!(span.original_text, Some("longer"));
        assert_eq!(span.updated_text, Some("a"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn the_spans_rebuild_the_updated_line_without_overlapping() {
        let pairs = [
            ("", "cat"),
            ("cat", ""),
            ("count", "total"),
            ("ab", "aXb"),
            ("aXb", "ab"),
            ("préfix", "prófix"),
        ];
        for (original_line, updated_line) in pairs {
            let spans = find_changed_spans(original_line, updated_line);
            assert_eq!(replay(original_line, &spans), updated_line);
            let mut previous_end = 0;
            for span in &spans {
                assert!(span.original_start >= previous_end);
                assert!(span.original_text.is_some());
                assert!(span.updated_text.is_some());
                previous_end = span.range().end;
            }
        }
    }

    #[test]
    fn a_shared_phrase_stays_between_two_spans() {
        let original_line = "let path = \"src/main.rs\".to_string();";
        let updated_line = "let path = Scope::file(\"src/main.rs\");";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, original_line.find('"').unwrap());
        assert_eq!(spans[0].original_text, Some(""));
        assert_eq!(spans[0].updated_text, Some("Scope::file("));
        assert_eq!(
            spans[0].updated_start,
            updated_line.find("Scope::file(").unwrap()
        );
        assert_eq!(
            spans[1].original_start,
            original_line.find(".to_string(").unwrap()
        );
        assert_eq!(spans[1].original_text, Some(".to_string("));
        assert_eq!(spans[1].updated_text, Some(""));
        let phrase = "\"src/main.rs\"";
        assert_eq!(
            &original_line[spans[0].range().end..spans[1].original_start],
            phrase
        );
        assert_eq!(
            spans[1].updated_start,
            updated_line.find(phrase).unwrap() + phrase.len()
        );
        assert!(spans[0].range().end < spans[1].original_start);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_method_call_is_one_insertion_after_the_name() {
        let original_line = "return item;";
        let updated_line = "return item.trim();";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find(';').unwrap());
        assert_eq!(span.original_text, Some(""));
        assert_eq!(span.updated_text, Some(".trim()"));
        assert_eq!(span.updated_start, updated_line.find(".trim()").unwrap());
        assert!(original_line[..span.original_start].ends_with("item"));
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn an_inserted_wrapper_stays_two_spans() {
        let original_line = "return None;";
        let updated_line = "return Ok(None);";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].original_start, original_line.find("None").unwrap());
        assert_eq!(spans[0].original_text, Some(""));
        assert_eq!(spans[0].updated_text, Some("Ok("));
        assert_eq!(spans[0].updated_start, updated_line.find("Ok(").unwrap());
        assert_eq!(spans[1].original_start, original_line.find(';').unwrap());
        assert_eq!(spans[1].original_text, Some(""));
        assert_eq!(spans[1].updated_text, Some(")"));
        assert_eq!(spans[1].updated_start, updated_line.find(')').unwrap());
        assert_eq!(
            &original_line[spans[0].range().end..spans[1].original_start],
            "None"
        );
        assert!(spans[0].range().end < spans[1].original_start);
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn a_replaced_operator_is_one_span() {
        let original_line = "foo + bar";
        let updated_line = "foo - bar";
        let spans = find_changed_spans(original_line, updated_line);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(span.original_start, original_line.find('+').unwrap());
        assert_eq!(span.original_text, Some("+"));
        assert_eq!(span.updated_text, Some("-"));
        assert_eq!(span.updated_start, updated_line.find('-').unwrap());
        assert_eq!(replay(original_line, &spans), updated_line);
    }

    #[test]
    fn the_alignment_records_the_cost_and_the_runs_of_its_steps() {
        let original_line = "let path = \"src/main.rs\".to_string();";
        let updated_line = "let path = Scope::file(\"src/main.rs\");";
        let lines = LineInfo::new(original_line, updated_line);
        let aligned = alignment(&lines);
        let cost = aligned
            .steps
            .iter()
            .filter(|step| **step != Step::Same)
            .count();
        assert_eq!(aligned.cost, cost);
        assert_eq!(
            aligned.runs,
            find_changed_spans(original_line, updated_line).len()
        );
    }
}
