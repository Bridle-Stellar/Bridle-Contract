# Writing good first issues

This page is for maintainers posting work for Wave contributors. The goal
is issues a newcomer can pick up, finish, and get merged without a long
back-and-forth. Bugs and feature requests still use the other templates in
`.github/ISSUE_TEMPLATE/`; the **Wave task** template is for scoped,
claimable work.

## The Wave task template

Post wave tasks with the **Wave task** issue template. It has six parts:

- **Context** — why this matters and where it fits in the contract. One
  or two sentences is enough.
- **Scope** — what is in, and explicitly what is out. Write "Out:
  Anything not listed above. Open a separate issue instead of widening
  this one." unless there is a real boundary to name.
- **Acceptance criteria** — a checklist a reviewer can verify without
  re-deriving the task. Almost every task should include:
  - Tests added in `src/test.rs`
  - `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` pass
  - `docs/INTERFACE.md` updated if any public type or event changed
- **Complexity** — `trivial`, `medium`, or `high` (see below). Add
  "(suggested N points; set the final value in the Wave dashboard)" so
  the Wave score can be set later.
- **Required background** — what a contributor needs to know already,
  e.g. Rust, `soroban-sdk` storage and auth, Soroban events, property
  testing. Be honest: this is what keeps mismatched contributors from
  stalling.
- **Pointers** — files, functions, or docs to start from, e.g.
  `src/policy.rs`, `docs/THREAT_MODEL.md`.

End every wave task with the standard footer so contributors know how to
claim it:

> To claim this, comment with a one-line approach and wait to be assigned
> (see CONTRIBUTING.md). Questions are welcome in the issue thread.

## Complexity guide

Pick the level a competent contributor with the listed background would
need, not the time you think it takes.

- **trivial** — mechanical or docs-only work: greps, tables, runbooks,
  config files, small CI tweaks. A newcomer should finish in a day.
  Suggested ~100 points.
- **medium** — a focused code or test change with a clear shape: a new
  test module, a script, a policy edge case. Needs the listed background
  and care, but no design decisions. Suggested ~300 points.
- **high** — work that needs design judgment or unfamiliar territory:
  fuzzing, reproducible builds, changes to the spend path, anything a
  reviewer will want to discuss. Suggested ~500 points.

When in doubt, go one level up — an over-scored easy issue wastes less
contributor time than an under-scored hard one.

## Labels

Apply the `Stellar Wave` label to every wave task, plus:

- `good-first-issue` if a newcomer with the listed background can do it
- `complexity:trivial` / `complexity:medium` / `complexity:high`
- topical labels (`docs`, `testing`, `ci`, `security`, `tooling`, …)
  matching the files it touches

## Examples from this repo

- **#138 — automatic issue labeler** (`complexity:trivial`,
  `good-first-issue`): tight scope, five checkable acceptance criteria,
  "Required background: GitHub Actions", pointer at `.github/`.
- **#127 — document every panic path** (`complexity:trivial`): a table
  committed in docs, plus an explicit "out" that sends real fixes to a
  separate issue.
- **#125 — replayed authorization double-spend test**
  (`complexity:medium`, `testing`): names the behavior to guarantee and
  points at the spend path.
- **#124 — cargo-fuzz target for spend inputs** (`complexity:high`,
  `testing`, `security`): genuinely needs design judgment, scored high.

The pattern across all of them: one task per issue, acceptance criteria
a reviewer can tick off, and enough background that nobody has to guess
what "done" looks like.
