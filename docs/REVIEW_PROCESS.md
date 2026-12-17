# How reviews work

This page is for contributors who have opened, or are about to open, a pull
request. It covers how long a review takes, what reviewers look for, and
what happens when PRs conflict. The setup, branch and commit rules are in
[CONTRIBUTING.md](../CONTRIBUTING.md); read that first.

## Security comes first

Bridle decides whether an AI agent may spend money, so **security work
always goes ahead of everything else**, including the targets below:

- A suspected vulnerability is never a public PR or issue. Report it
  privately as described in [SECURITY.md](../SECURITY.md); those reports
  get their own timeline (acknowledged within 3 days, assessed within 7).
- A PR that touches auth, ownership or the spend path
  (`check_and_record_spend` and the rules it runs) gets a slower, closer
  review, and may need a second maintainer to approve it.
- When there is a choice between merging quickly and merging safely, the
  reviewer picks safely.

## Response targets

These are the times the maintainers commit to. They are counted in
working days and are for the *first* response, not for the merge.

| What | Target |
|---|---|
| Comment on an issue asking to be assigned | Reply within 3 working days |
| First review of a new PR | Within 5 working days |
| Re-review after you push changes | Within 5 working days |
| PR touching auth, ownership or the spend path | First review within 7 working days |

If a target passes with no response, leave a comment on the PR to bring it
back to the top. That is welcome, not rude.

The same rule applies the other way. If a PR waits on you for 7 days with
no update, it may be closed and the issue unassigned (see "Picking up an
issue" in CONTRIBUTING.md). Say so on the PR if you need more time.

## What a good PR contains

Reviews are fastest when the PR already answers the reviewer's questions:

- **One issue, one change.** Link it with `Closes #N`. Unrelated fixes go
  in their own PR.
- **The [PR template](../.github/pull_request_template.md), filled in.**
  Say what changed and why, and how you tested it.
- **Green CI.** `cargo fmt --all -- --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test` and the wasm
  build all pass. A red PR isn't reviewed until it's green.
- **Tests for new behavior** in `src/test.rs`, named for the behavior they
  guarantee (e.g. `rejects_every_spend_while_kill_switch_is_on`).
- **The contract's invariants kept.** Policy declines still return
  `SpendOutcome::Rejected` and never panic, and `check_and_record_spend` is
  still the only writer of the spend counter.
- **Docs in the same PR.** If a public type, event, error or signature
  changes, update [INTERFACE.md](INTERFACE.md) too.
- **No secrets.** No keys, seeds or `.env` files in the diff.

## What reviewers check

1. Can this let a spend through that the policy should reject, or let
   anyone other than the owner change policy?
2. Does it do what the linked issue asks, and nothing outside its scope?
3. Do the tests prove the behavior, including the boundary cases?
4. Is it clear to the next reader: names, comments and docs?

Reviewers mark each comment as either a required change or a suggestion.
Resolve the required ones (or reply explaining why not); suggestions are
your call.

## When PRs conflict

- **Merge conflicts.** The PR author rebases onto the latest `main` and
  resolves them. Reviewers don't edit your branch for you.
- **Two PRs for the same thing.** The PR from the contributor assigned to
  the issue is reviewed; an unassigned duplicate is closed. This is why
  CONTRIBUTING.md asks you to wait for assignment before starting.
- **Disagreement with a review.** Explain your reasoning on the PR. If you
  and the reviewer still disagree, another maintainer makes the call, and
  for anything touching security the more conservative option wins.
