---
name: review
description: Multi-agent review of the current PR or branch state
allowed-tools: Read, Glob, Grep, Bash(git diff:*), Bash(git status:*), Bash(git log:*), Bash(gh pr view:*), Bash(gh pr diff:*)
---

Convene the relevant practitioner agents to review the current change. Fan out
in parallel; collect only noteworthy feedback; then filter again before surfacing
the report.

## Who to invoke

Always:

- **reviewer**: a cold re-read by a model of the same family as the author,
  not independent verification; `just check` and the required CI checks are
  the verification. Runs the boundary-compliance audit (rules 1-8),
  public-surface integrity check, error-tier discipline, cost discipline (no
  silent O(n²)), docs lockstep, test coverage.
  ACES is Gate 0 — does the change make the system more adaptable / composable
  / extensible, or less?

Conditionally:

- **portsmith**: if the diff touches `src/source/`, `src/decompose/`, `src/nlp/`,
  `src/embed/`, or any port trait. Audits the port contract, pre/post-conditions, object-safety,
  Pattern 6 criterion.
- **ffi-keeper**: if the diff touches `src/python/`, `pyproject.toml`,
  `python/matra/`, `src/wasm/`, `typescript/`, the `pyo3` / `pythonize` / `maturin` /
  `wasm-bindgen` deps. Audits the dual-publish
  contract, error routing per variant, 4 pythonize blind spots, the 3-axis pin rule.
- **resilience**: if the diff adds I/O, external library calls, user-input handling,
  file writes, hash verification, or graph-walk algorithms. Audits the six
  antifragility disciplines (entry-point size cap, symlink rejection, atomic file
  write, TOCTOU closure, catch_unwind boundary, cycle-safety). The one agent
  that blocks on these; the reviewer does not repeat them.
- **archivist**: if the diff touches the public surface, the boundary rules, or
  `blueprints/`. Audits CHANGELOG.md `[Unreleased]`, the blueprints index and
  statuses, the tracking issue, and the docsite page that describes the change.

## What to filter for

Each invoked agent provides **only noteworthy feedback** — concerns that would
block merge, suggest a structural change, or surface a non-obvious tradeoff.
Skip nits already caught by clippy / fmt / boundary script.

After the agents report, surface only the feedback **you also deem noteworthy**.
Drop:

- Duplicate findings across agents (the boundary violation that reviewer + portsmith
  both caught — say it once).
- Style preferences not encoded in `cargo fmt` or clippy.
- "I'd do it differently" without a structural argument behind it.

Keep:

- Anything that blocks merge under the boundary rules or ACES.
- Anything where the diff drifts from a stated invariant (`#[non_exhaustive]`,
  domain purity, single UDPipe importer).

## Report format

Group findings by severity:

1. **Block merge** — boundary violation, missing regression test on a fix, new
   public surface without rustdoc, new error variant unrouted at the PyO3
   boundary, aspirational claim in shipping docs.
2. **Suggest** — non-blocking but worth addressing now (an enhancement proposal that should have
   been written, a CHANGELOG entry missing, a pythonize blind spot the new type
   needs to internalize).
3. **Nit** — small clarifications the author may take or leave.

For each finding: file:line, the specific concern, the corpus Frame or proposal it
grounds in. No paraphrase; quote the offending code if it helps.

End with a **ship / return** verdict per the reviewer agent's standard.
Ship if all blockers clear. Return with the specific changes required if not.
A PR that sets a proposal's status to `accepted` is never shipped on this verdict: it goes
to the owner, who alone merges it. A `proposed` proposal ships like any other PR.

If no findings: say so explicitly. Do not invent issues.
