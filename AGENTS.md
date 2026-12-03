# AGENTS.md

## Code style

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` before committing, the same three CI runs.

- `if` and `match` bodies go on their own lines, never squeezed onto the line
  with the condition. `rustfmt` keeps it that way, so don't fight it.
- Share a helper at its third copy, not its second. A helper that only fills in
  a `format!` string isn't worth it, write the string out.
- Every new test fails with the line it covers broken. Break it, see it go red,
  then keep it.
- A rule written in two places gets a test that the two agree, over every
  input, never against a third copy written in the test.
- Required config, env vars included, is read once at start, with one error
  naming everything missing. Never start without it and fail on each event.
- No fallbacks the types already rule out: no `unwrap_or_default()` or
  `unwrap_or(0)` on a value that's always there. Drop it, or fix the type.
- `pub` only on what another module uses, and delete what nothing uses,
  dependencies included. No wrappers that hide nothing: a one-line function
  that passes its arguments straight on goes, and callers call the real thing.
- Wrap Markdown prose at 80 columns. Tables, headings, URLs and code blocks
  stay on one line.
