---
name: architecture
description: >-
  Matra's hex mechanics: the boundary rules in practice, port design, the composition root, the
  adapter pattern, and the canonical patterns (deployment shape, trait stability, orthogonal
  dispatch). Use when adding modules or adapters, wiring the composition root, or making structural
  changes, after aces and resilience-floor. Not for: why each boundary rule exists
  (site/content/reference/boundary-rules.md is canonical), or PyO3 specifics (ffi-surface).
---

# architecture

Architectural disciplines for matra. This skill codifies the hex layout, the boundary rules, and the canonical patterns that apply at matra's scale.

## When to invoke

- Adding a new module.
- Creating a new adapter for an existing port.
- Designing a new port.
- Evaluating whether a port should be extracted into its own crate.
- Auditing a structural change for boundary compliance.

## The non-negotiable foundation — ACES

Before any architectural decision, run the boundary test from `.claude/plugins/matra-dev/skills/aces/SKILL.md`. ACES (Adaptable, Composable, Extensible) is the design philosophy matra is built on. It is non-negotiable. The three questions:

1. Does the change make the system more adaptable, or less?
2. More composable, or less?
3. More extensible, or less?

A change that's good engineering but violates ACES is not good for matra. The hex layout below *is* the ACES discipline made concrete; understand the philosophy before applying the structure.

## The hex layout

`domain.rs` at the centre. One `mod.rs` per port declaring one trait. One adapter per port responsibility, each implementing its port and nothing else. `metrics/` and `extraction/` as plain functions over `domain` and `stopwords`. `lib.rs` as the composition root.

Dependencies point inward. Adapters know about `domain` and the port they implement. Ports know only about `domain`. Domain knows nothing. Composition root knows everything.

## The eight boundary rules

These are non-negotiable:

1. `domain.rs` depends only on `serde`, `thiserror`, `std`. Any further dep requires an enhancement proposal.
2. Port modules (`source/mod.rs`, `decompose/mod.rs`, `nlp/mod.rs`, `embed/mod.rs`) import only from `domain`.
3. No port module imports another port module.
4. `nlp/udpipe.rs` is the only file that imports `udpipe_rs`.
5. `metrics/` and `extraction/` import only from `domain` and `stopwords`.
6. `cargo check --no-default-features` must compile.
7. The composition root (`lib.rs`) is the only place that knows all adapters and ports.
8. `tracing` is forbidden in `domain.rs` and port modules (Burner amendment, 2026-04-28).

Motivation, failure modes, and review guidance for each rule live in `site/content/reference/boundary-rules.md`. Read it before applying a rule you cannot justify from memory.

Enforcement covers forms, not intent. Rule 6 is verified by compiling. Rules 1, 2, 3, 4, 5, 7 (its `src/cli/` part) and 8 are semgrep checks in `.semgrep/`, tested against fixtures and run by `scripts/check-boundaries.sh` from `just check`, the opt-in pre-commit hook and the `Boundary check` CI job; they read use lines, brace groups and inline paths. Review still reads what an import cannot show: a port trait shaped around one adapter, a metric taking text instead of structure, and wiring outside `lib.rs` beyond the CLI. `blueprints/legacy/eps/0014-architecture-guardrails.md` lists what each check covers and misses.

When you break a rule, you're either:

- Fixing a bug in the rules (write an enhancement proposal explaining why),
- Or making a structural mistake (fix the structure, not the rule).

## Adding a new adapter

The recipe:

1. **Pick the port.** Source, Decomposer, or NlpProvider — usually obvious from the verb.
2. **Create the file** in the port's module: `src/source/<name>.rs` or equivalent.
3. **Implement the port trait** for your new adapter struct.
4. **Don't import other adapters.** Other adapters live in sibling files; do not reach across.
5. **Translate external errors** to `domain::Error` variants. Never propagate external crate errors through the boundary.
6. **Document contract overrides** inline. If your adapter's behavior differs from the port's documented postconditions (e.g., FileSource's refusal of a directory with `InvalidInput` naming `Inputs::dir`), document the override at the impl site.
7. **Add unit tests** for the adapter's contract: what it accepts, what it rejects, what it returns under each input class.
8. **Wire it into the composition root.** An adapter matra ships is registered in `lib.rs` (`standard_readers`, the `Engine` constructors); an adapter a caller writes reaches the engine through `Engine::with_parser`, `with_reader` or `with_source`, and an `Embedder` is the caller's to pass to `clusters`. Either way the engine checks what a parser or a reader returns (`src/conform.rs`), so a new adapter's output must pass those checks; run it through `Engine::analyze` over real inputs.

## Adding a new port

The bar is high. From `portsmith.md`:

1. Real adapter need (not anticipated need).
2. Trait is small (one or two methods).
3. Imports only `domain`.
4. There's at least one consumer in the composition root.

Four ports today (`Source`, `Decomposer`, `NlpProvider`, `Embedder`), each added for a real adapter; `Embedder` was the fourth, pulled in by semantic clustering. Adding one without that pull raises coordination cost without adding composability.

## Applying canonical patterns from the corpus

Four canonical patterns apply here. Each has a specific application criterion at matra's scale:

### Pattern 5 — deployment-shape via feature flags

Matra is library-shaped, capability-composition flavor. Two feature flags (`udpipe`, `python`), each adds a capability without changing the core library. Adding a third flag is fine if it adds a new capability axis (e.g., `wasm` for the future WASM crust, `pdf` for a hypothetical PDF decomposer).

Watch for the lancedb leakage failure mode: external dep's default features pulling in unwanted backends (issues #2865, #2567 in lancedb). Matra's deps are small enough today that this isn't an active risk, but audit `default-features = false` discipline on any new dep that could transitively pull in optional backends.

### Pattern 6 — trait-stability via separately published minimal crate

Criterion: separate a port trait into its own minimal crate IFF an **external implementor ecosystem** exists who needs to pin the contract independently.

Today, matra has no external `NlpProvider` implementor crates. Keep `NlpProvider` in-crate.

If a third-party `matra-stanza`, `matra-spacy`, etc. emerges, extract `matra-nlp-api` as a minimal crate (domain types + the trait, no other deps), and rewrite `matra` to depend on `matra-nlp-api`. Write an enhancement proposal superseding `0004-stay-single-crate.md` at that point.

### Pattern 10 — orthogonal-dispatch axes

The engine holds its three parts as values: a `Box<dyn NlpProvider>`, a table from `Format` to `Box<dyn Decomposer>`, and a `Box<dyn Source>`, each replaceable by a caller. Which reader runs is one dispatch, the detected format looked up in the table; the parser and the source are chosen at construction, not per call. `Inputs::dir` lists with `DirectorySource`, which reads nothing, and the engine's source reads each listed file.

This is appropriate at matra's scale. The corpus shows N=4 axes only at search-engine scale (tantivy). Resist adding dispatch inside a call (several parsers per document, a source chosen per path) until there's a concrete need.

### Pattern 11 — incremental computation

Not applicable. Matra is a one-shot pipeline (annotate → compose → return), not an incremental system. Memoizing parse results across calls is fine at the consumer level (and is what annotate-once, read-the-tree enables), but the library is stateless.

## Cross-language considerations

Every type in `domain.rs` appears in Rust today, in Python via `pythonize`, and in TypeScript via `serde-wasm-bindgen` when the WASM crust lands. Architectural implications:

- **Methods do not cross FFI. Only fields do.** Methods (e.g., `Document::sentences()`) are not visible to Python consumers in serialized output. If you need them visible, materialize as a field on a derived summary type.
- **Names cross.** Every public type/field/enum-variant name is a contract across at least two languages. When picking a name, ask: does it read clearly as a Python dict key? As a TypeScript interface field?
- **`#[non_exhaustive]` on every public enum and every public struct with public fields.** Forward compatibility across all three languages — additive changes are minor-version, not major.


## What this skill won't tell you

- Specific Rust patterns (which combinator, which iterator method) — case-by-case.
- FFI surface choices — `ffi-surface` skill.
- Failure mode design — `resilience-floor` skill.
- Documentation sync — `docs-lockstep` skill.
