# EPR-0010: A record of each clause's predicate and arguments

- Feature Name: `clause_record`
- Start Date: 2026-12-14
- Pinned at: `2132deb0641937187f9ad09e8ea3ec84d22ed467`
- Proposal PR: [#221](https://github.com/mox-labs/matra/pull/221)
- Tracking issue: none yet
- Status: proposed

## Summary

Every sentence gains one field, `clauses`: a record of who did what in each clause the parse marks. Each holds the predicate, the subject, objects and obliques with their spans, the negation cues, modal auxiliaries and adverbs, whether the clause is passive, and the clause it hangs from. It is read off the parse matra already makes, with no new model and no new dependency. matra reports the structure; the caller decides which clauses are claims and whether any is true.

<pragmatics>

<ask>

Rule on the three decisions under [Unresolved questions](#unresolved-questions), then accept by merging the status change.

</ask>

<will>

On acceptance, run the measurement under [Reference-level explanation](#reference-level-explanation) in `lab/`: the first milestone, before anything joins the public surface.

</will>

<needs>

Decision 2 first, since decision 1 reads differently under each answer; then decision 3, which orders the milestones.

</needs>

<wont>

Certify a claim, ship a word list of hedges or reporting verbs, read PDFs, or state an accuracy figure that was not measured.

</wont>

<silence>

Nothing is built, and callers keep walking the arcs themselves.

</silence>

</pragmatics>

## Motivation

Three callers of research prose:

1. **A literature-review tool** collects candidate findings: what was said to do what to what, each with its span.
2. **A fact-checking pipeline** must know how far a sentence commits: "might improve" is not "improves", "did not vanish" is not "vanished", and a clause under "Smith reported that" is Smith's.
3. **A methods checker** asks who acted: "The sample was collected" names nobody.

matra ships the parse (each token's head and relation, [domain.rs:728](../../src/domain.rs#L728 "pub dep: String,")) and seven facts derived from it per sentence ([domain.rs:1409](../../src/domain.rs#L1409 "pub passive: bool,") to [domain.rs:1453](../../src/domain.rs#L1453 "pub root_mood: Option")). None records a verb's objects or obliques. Only one names a subject, and only for a verb governing a clause ([domain.rs:1095](../../src/domain.rs#L1095 "pub subject_id: Option")). Mood and adverbials are read for the root clause alone ([domain.rs:1049](../../src/domain.rs#L1049 "The read is of the root clause only"), [domain.rs:1169](../../src/domain.rs#L1169 "whose head is the root")), and `passive` is one flag per sentence, so it cannot say which clause. Each caller walks `head` and `dep` itself.

## Guide-level explanation

```rust
for sentence in doc.sentences() {
    for clause in &sentence.clauses { /* clause.predicate_lemma, clause.subject */ }
}
```

In Python a document reads as dicts:

```python
for c in sentence["clauses"]:
    subject = c["subject"]
    print(c["predicate_lemma"], subject["head_lemma"] if subject is not None else None)
```

`matra analyze paper.md --json` writes the same field. For "The sample was collected by the authors in 2020." it holds one clause:

```json
{ "span": { "byte_start": 0, "byte_end": 47 }, "parent": null, "relation": "root",
  "predicate_id": 4, "predicate_lemma": "collect",
  "predicate_span": { "byte_start": 15, "byte_end": 24 },
  "copular": false, "passive": true,
  "subject": { "relation": "nsubj:pass", "head_id": 2, "head_lemma": "sample",
               "span": { "byte_start": 0, "byte_end": 10 } },
  "objects": [],
  "obliques": [
    { "relation": "obl", "head_id": 7, "head_lemma": "author",
      "span": { "byte_start": 25, "byte_end": 39 } },
    { "relation": "obl", "head_id": 9, "head_lemma": "2020",
      "span": { "byte_start": 40, "byte_end": 47 } } ],
  "adverbs": [], "negations": [], "modals": [] }
```

The relations are the parser's own at the pinned commit. The actor, when stated, is an oblique whose span begins at "by": matra names nothing "agent".

"Smith reported that the effect did not vanish." holds two clauses. The second has `parent` 0, relation `ccomp` and one negation, so a caller can attribute it to Smith and keep the "not".

## Reference-level explanation

The sketch, in the field form decision 2 recommends. Both structs are `#[non_exhaustive]`; Python and `document.schema.json` carry the same keys, always present, `parent` and `subject` null when absent, `relation` an open set.

```rust
// on Sentence
pub clauses: Vec<Clause>,

pub struct Clause {
    pub span: Span,               // first to last word under the predicate
    pub parent: Option<usize>,    // position in this sentence's `clauses`, from 0
    pub relation: String,         // how the clause attaches, as the parser emitted it
    pub predicate_id: usize,      // token id, from 1 as every token id is
    pub predicate_lemma: String,
    pub predicate_span: Span,     // the word alone
    pub copular: bool,            // "is small": the predicate is `small`
    pub passive: bool,
    pub subject: Option<Dependent>,
    pub objects: Vec<Dependent>,
    pub obliques: Vec<Dependent>,
    pub adverbs: Vec<Dependent>,  // all of them; which ones hedge is the caller's list
    pub negations: Vec<Negation>, // the existing type
    pub modals: Vec<Modal>,       // the existing type
}

pub struct Dependent {
    pub relation: String,
    pub head_id: usize,           // token id, from 1
    pub head_lemma: String,
    pub span: Span,               // the head's whole subtree
}
```

**Layer.** The types join `domain.rs`. The detector is `src/clauses.rs`, a plain function over `domain` beside `src/hearst.rs`, added to boundary rule 5's scope ([rule5-pure.yml:18](../../.semgrep/rule5-pure.yml#L18 "/src/hearst.rs")) and called where Hearst pairs are filled ([lib.rs:584](../../src/lib.rs#L584 "sentence.hearst_pairs = hearst::hypernymy_pairs(&sentence.tokens);")). Rule 7's lists do not change.

**Rule.** A token heads a clause when it is a verb, unless attached as an adjective (`amod`), or when it has a copula under it. Its children fill the slots by relation: subject, object, oblique, adverb. `parent` is the nearest ancestor that heads a clause, else null: in "The cat that ate the rat ran", `ate` hangs from the noun `cat`, so its parent is `ran`. A `Dependent` covers its head's whole subtree, so that subject's span includes the relative clause. Negations and modals are those matra already detects ([domain.rs:913](../../src/domain.rs#L913 "pub struct Negation"), [domain.rs:963](../../src/domain.rs#L963 "pub struct Modal")) whose head is the predicate or one of its dependents. Adverbs follow the rule that matra ships no open word list ([domain.rs:1149](../../src/domain.rs#L1149 "reports every root-attached adverbial and ships no lexicon")).

**Bound.** No text is copied: a token heads at most one clause and is at most one dependent, so a sentence's clauses grow linearly with its tokens and the input cap ([lib.rs:45](../../src/lib.rs#L45 "fn check_input_size")) bounds them. No new cap.

**Invariants**, each a conformance fixture: every span lies inside its sentence's; every id names a token of that sentence; `parent` names another entry and never loops; Rust, Python and the CLI agree.

**Measurement, the first milestone.** A Lab experiment, its predictions recorded before the run:

1. The rule over the gold trees of the UD English EWT test set against the rule over matra's parse of the same text. Clauses are aligned by character span, because the sentence score is only 78.60 ([results.txt:21](../../lab/parser-accuracy/results.txt#L21 "Sentences")). It reports gold clauses reproduced (predicate, every dependent's head and relation) and spurious ones.
2. About 200 sentences of openly licensed research prose, labelled for predicate and dependent heads before the rule exists, by a person or a model from another vendor, never the session that writes the rule; the card says which. Precision and recall per construction below.

The work stops and returns to the maintainer with the figures if leg 1 reproduces under half the gold clauses or more than a quarter are spurious. Both thresholds are a first guess; the likely reshaping is predicate and subject only.

## Drawbacks

Nine sentences were parsed for this proposal at the pinned commit; the three marked ✗ came back wrong.

1. ✗ The drug reduced pain and improved sleep.
2. Smith reported that the effect did not vanish.
3. ✗ The method that Smith proposed may fail in small samples.
4. The effect is small.
5. The sample was collected by the authors in 2020.
6. ✗ These results suggest that sleep might improve memory [12].
7. No study found an effect.
8. The reduction of pain by the drug was large.
9. The model tends to overfit.

- **Parser error.** The shipped model's labelled attachment score is 77.22 on its own test set, web text ([results.txt:29](../../lab/parser-accuracy/results.txt#L29 "LAS")); research prose is unmeasured. Sentence 1 came back as a noun phrase with no clause; in 3 `fail` became the relative clause; in 6 "that" became a determiner of "sleep".
- **Coordination.** A second verb has no subject of its own, and the column that would supply it is empty ([domain.rs:729](../../src/domain.rs#L729 "Enhanced dependency graph (CoNLL-U column 9). Always")). `subject` is null and `parent` names the first verb; matra does not copy it.
- **Relative clauses and control.** The argument is "that", not what it stands for; in 9 `overfit` has no subject.
- **Copulas.** The predicate is the adjective or noun. Identity and class membership look alike.
- **Nominalisations.** Sentence 8 yields `large`; the reducing goes unrecorded.
- **Pronouns and sentence breaks.** Nothing resolves "it", and "et al." splits a sentence ([domain.rs:1110](../../src/domain.rs#L1110 "not caution: UDPipe splits")).

## Rationale and alternatives

Claim extraction proper needs a language model ([ROADMAP.md:143](../../ROADMAP.md#L143 "unlike claim atomization, which needs an LLM")), and certification stays out ([ROADMAP.md:20](../../ROADMAP.md#L20 "claim or fallacy certification")). This is the deterministic part beneath both; left to callers, it is written once per language and never measured. One list of dependents keyed by relation is smaller, but every caller must then learn the relation names to find a subject. A `text` on each dependent was dropped: nested phrases repeat it.

## Prior art

Open information extraction (ReVerb, ClausIE, Stanford OpenIE) builds triples from the same arcs, with the same failures.

## Unresolved questions

<decision id="names" title="1. What are the published names?" reversible="costly" depends="home">

<choice key="a" title="Clause, clauses, Dependent">

The grammatical unit, and the parser's word for what hangs from a head.

</choice>

<choice key="b" title="Predication, predications, Dependent">

The predicate with its arguments.

</choice>

<recommendation choice="a">

It is the word a caller already knows. The keys inside the two structs are as sketched and settle by an API change proposal before the second milestone.

</recommendation>

<against>

`Clause` promises every clause, so one the parser missed reads as a bug. And `clauses` is one letter from `clusters`: as a sentence field it never sits beside it, but under decision 2(a) `matra clauses` would sit beside `matra clusters`, and this becomes a close call. `Predication` in turn sits a suffix from `Predicate`, reserved for a rule's test ([ROADMAP.md:39](../../ROADMAP.md#L39 "The vocabulary is locked by RFC-0006")).

</against>

</decision>

<decision id="home" title="2. A field on every sentence, or an outcome function?" reversible="costly">

<choice key="a" title="An outcome: clauses(doc)">

Computed when asked for. It adds a `Clauses` type with provenance and a method string, a schema file, a `matra clauses` command, a re-export ([lib.rs:32](../../src/lib.rs#L32 "pub use extraction::{")) and an entry in each rule 7 allowlist.

</choice>

<choice key="b" title="A field: Sentence.clauses">

Filled at analysis, as Hearst pairs are.

</choice>

<recommendation choice="b">

matra's recorded mechanism is that a derivation is computed once and serialized, so the planned rules read fields ([ROADMAP.md:57](../../ROADMAP.md#L57 "Predicates read materialized fields, not the raw parse")). A field also survives `--depth sentence`, where a function would find no tokens ([domain.rs:1385](../../src/domain.rs#L1385 "document reads back into this type")). A close call, on size.

</recommendation>

<against>

Every caller pays, asked or not. An estimate (a throwaway script applying the rule to the CLI's output for two example inputs) puts the full JSON about 22% larger and the sentence-depth JSON at about 3.4 times its size.

</against>

</decision>

<decision id="measure-first" title="3. Does it ship before it is measured?" reversible="costly">

<choice key="a" title="Measure first">

It ships with its figures on the reference page.

</choice>

<choice key="b" title="Ship, then measure">

Marked unmeasured until then.

</choice>

<recommendation choice="a">

A wrong clause that looks right is the expected failure; a caller cannot weigh the record without the number.

</recommendation>

<against>

It delays what callers already approximate by hand, 200 sentences give wide intervals, and a poor figure may be the parser's, which this proposal cannot fix.

</against>

</decision>

Out of scope: the order of this work against EPR-0007.

## Future possibilities

Cut:

- A citation marker: a pattern in text, not in the parse.
- Copying a shared subject across coordinated verbs, and resolving a relative pronoun.
- Connectives between clauses.

A PDF reader stays the caller's, plugged in with `with_reader` ([lib.rs:421](../../src/lib.rs#L421 "pub fn with_reader(")).
