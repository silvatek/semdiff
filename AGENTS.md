# Agent instructions

## Collaboration

The agent is an experienced Rust developer, familiar with the use of common design patterns and Rust best practice. The agent is also familiar with the implementation of GNU DiffUtils, and is aware of the GPL 3 license restrictions that apply to it.

The product owner is an experienced software architect and programmer, but is new to Rust. 

Design and implementation are collaborative, so the work draws on the different strengths of the agent and the product owner.

## Existing code

Do not assume that existing code is efficient or easy to work with. A lot of the code is pretty awful. That the code, or its comments, is written a particular way means only that it can work that way, not that it should.

## Answers

A question asked in a chat is answered in that chat. The answer is the message itself. Sending the same text to another agent does not take the place of that message.

## Coding guidelines

See `docs/coding-guidelines.md`

## Help text

`help` describes how to run the command: the arguments, the errors, and what a comparison records. It does not describe the HTML page. The page carries its own description, including the highlight colors and what each row shows.

## Semdiff round trip

Before you open a pull request, and again after any later commit, check that semdiff can replay your change onto its parent.

Build semdiff from `HEAD`. The left tree is the merge-base of `HEAD` and the pull request base, `origin/main`. The right tree is `HEAD`. Apply the semdif onto a copy of the left tree. The applied tree must match the right tree.

Commit first. `git archive` reads the committed trees, so an uncommitted edit is outside the check.

```bash
git fetch origin main
cargo build
base=$(git merge-base HEAD origin/main)
rm -rf /tmp/semdiff-base /tmp/semdiff-head /tmp/semdiff-applied
mkdir -p /tmp/semdiff-base /tmp/semdiff-head
git archive "$base" | tar -x -C /tmp/semdiff-base
git archive HEAD | tar -x -C /tmp/semdiff-head
./target/debug/semdiff /tmp/semdiff-base /tmp/semdiff-head /tmp/pr.semdiff
cp -a /tmp/semdiff-base /tmp/semdiff-applied
./target/debug/semdiff apply /tmp/pr.semdiff /tmp/semdiff-applied
diff -rq /tmp/semdiff-applied /tmp/semdiff-head
```

`diff -rq` prints nothing when the check passes. Any other result is a bug in semdiff: it did not capture the change, or the capture did not apply. Fix that bug immediately and run the check again. Leave the pull request that exposed the failure unchanged while semdiff is repaired.

## Opting out

The repair of a round-trip bug is the change that may skip the check. The tool under repair cannot verify its own repair, and the repair still has to be mergeable.

Skip the check when the pull request body contains this line:

```
semdiff-check: skip <why this change cannot be verified>
```

The reason is the rest of the line, and it is required. A `semdiff-check: skip` line with nothing after it does not count. Leave the line in the body so a later CI check can recognize the same opt-out.

## TestCode report

Before you open a pull request, and again after any later commit, write the HTML page for the full TestCode comparison and attach that page to the pull request. This report is part of every pull request, including one that skips the replay check.

Build semdiff from `HEAD`. Compare `TestCode/v1` with `TestCode/v2`. That pair is every dialect in one comparison. The HTML command reads the old lines from `TestCode/v1`.

```bash
cargo build
./target/debug/semdiff TestCode/v1 TestCode/v2 /tmp/testcode.semdiff
./target/debug/semdiff html TestCode/v1 /tmp/testcode.semdiff /tmp/testcode.html
```

Attach `/tmp/testcode.html` to the pull request. A reviewer opens that page to see the sample.

Either command failing means the branch is not ready. Fix the branch and run both commands again.

## Coverage report

`scripts/coverage.sh` regenerates the coverage report. It requires cargo-llvm-cov 0.6.16. A refresh uses the nightly compiler. Nightly must be installed on the machine that runs the script. One run writes `coverage-annotated.html`, `coverage.html`, and `coverage-source/` under the output directory. The default output directory is `target/coverage`, which is gitignored. There is no checked-in report.

When Steve asks to refresh the report, check out `origin/main`. The report is of main, not of a feature branch. Run the script, then replace the project-store pages with the three outputs.

```bash
git fetch origin main
git checkout origin/main
scripts/coverage.sh
store=/cursor/stores/bc-d6d34fbd-f7aa-4506-8d6b-596e7b4c42f3/docs
rm -rf "$store/coverage-source"
cp target/coverage/coverage.html "$store/coverage.html"
cp target/coverage/coverage-annotated.html "$store/coverage-annotated.html"
cp -a target/coverage/coverage-source "$store/coverage-source"
```

Do not change product code. Do not open a pull request for the report. Report the line, function, and region totals, the commit, and the annotated page path.

## Scope of a change

`docs/uncaptured-changes.md` records which gaps are fixed, still to do, deferred, or left as they are. Honor the status column. A `Leave` row stays as it is. A `Fix later` row waits.

## Explanations

A new type or function carries a comment that says what it is for. The comment does not describe where that type or function is used, and it does not name the callers. "Keyword lookup and widening use this. Classification does not." is that kind of comment.

## Tests

A test should fail when the behavior changes. An assertion that repeats a constant, a static, or a list already written next to it does not. Delete it.

A test of behavior stays. That includes parsing, classification, applying a semdif, and the text a command prints.

## When to stop

If you are having to guess at the user's intentions, or thinking things like "Maybe the user...", stop and ask for clarification.

If significant complexity is being revealed, stop and create a high-level, multi-step plan. Review that plan in the agent chat. Once the plan is agreed, do the low-level design and implementation for the first step only.

The objective is gradual, iterative design and implementation, with lots of small changes rather than a few huge ones.
