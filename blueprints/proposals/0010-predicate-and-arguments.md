# EPR-0010: A record of each clause's predicate and arguments

- Feature Name: `clause_record`
- Start Date: 2026-12-14
- Pinned at: `2132deb0641937187f9ad09e8ea3ec84d22ed467`
- Proposal PR: [#221](https://github.com/mox-labs/matra/pull/221)
- Tracking issue: none yet
- Status: proposed

## Summary

matra gains one outcome, `clauses`: a record of who did what in each clause the parse marks. Each holds the predicate, the subject, objects and obliques with their spans, the negation cues, modal auxiliaries and adverbs, whether the clause is passive, and the clause it hangs from. It is read off the parse matra already makes, with no new model and no new dependency. matra reports the structure; the caller decides which clauses are claims and whether any is true.

<pragmatics>

<ask>

Rule on the three decisions under [Unresolved questions](#unresolved-questions), then accept by merging the status change.

</ask>

<will>

On acceptance, run the measurement under [Reference-level explanation](#reference-level-explanation) in `lab/`: the first milestone, before anything joins the public surface.

</will>

<needs>

Your ruling on decision 3 first: it orders the milestones.

</needs>

<wont>

Certify a claim, ship a word list of hedges or reporting verbs, read PDFs, or state an accuracy figure that was not measured.

</wont>

<silence>

Nothing is built, and callers keep walking the arcs themselves.

</silence>

</pragmatics>

## Motivation

Three callers, each working over prose such as research papers:

1. **A literature-review tool** collects candidate findings: what was said to do what to what, each kept with its span so a reader can return to the sentence.
2. **A fact-checking pipeline** must know how far a sentence commits before comparing it with anything: "might improve" is not "improves", "did not vanish" is not "vanished", and a clause under "Smith reported that" is Smith's.
3. **A methods checker** asks of each passive who acted: "The sample was collected" names nobody.

matra ships the parse (each token's head and relation, [domain.rs:728](../../src/domain.rs#L728 "pub dep: String,")) and seven facts derived from it per sentence ([domain.rs:1409](../../src/domain.rs#L1409 "pub passive: bool,") to [domain.rs:1453](../../src/domain.rs#L1453 "pub root_mood: Option")). None records a verb's objects or obliques. Only one names a subject, and only for a verb governing a clause ([domain.rs:1095](../../src/domain.rs#L1095 "pub subject_id: Option")). Mood and adverbials are read for the root clause alone ([domain.rs:1049](../../src/domain.rs#L1049 "The read is of the root clause only"), [domain.rs:1169](../../src/domain.rs#L1169 "whose head is the root")), and `passive` is one flag per sentence, so it cannot say which clause.

So each caller walks `head` and `dep` in its own language and makes its own choices about copulas and coordination. One tool built on matra already does, for the root clause only and by lemma; that code is private, so this is not checkable here.

## Guide-level explanation

```rust
let found = matra::clauses(&doc);
```

```python
found = matra.clauses(doc)
for c in found.clauses:
    print(c.predicate.head_lemma, c.subject.text if c.subject else None)
```

`matra clauses paper.md --json` writes the same value. For "The sample was collected by the authors in 2020." it holds one clause:

```json
{ "sentence": 0, "span": { "byte_start": 0, "byte_end": 47 }, "parent": null,
  "predicate": { "relation": "root", "head_id": 4, "head_lemma": "collect",
                 "text": "collected", "span": { "byte_start": 15, "byte_end": 24 } },
  "copular": false, "passive": true,
  "subject": { "relation": "nsubj:pass", "head_id": 2, "head_lemma": "sample",
               "text": "The sample", "span": { "byte_start": 0, "byte_end": 10 } },
  "objects": [],
  "obliques": [
    { "relation": "obl", "head_id": 7, "head_lemma": "author",
      "text": "by the authors", "span": { "byte_start": 25, "byte_end": 39 } },
    { "relation": "obl", "head_id": 9, "head_lemma": "2020",
      "text": "in 2020", "span": { "byte_start": 40, "byte_end": 47 } } ],
  "adverbs": [], "negations": [], "modals": [] }
```

The relations are the parser's own on that sentence at the pinned commit. The passive's subject is what was acted on, and the actor, when stated, is an oblique whose text begins "by": matra reports both and names neither "agent".

In "Smith reported that the effect did not vanish." there are two clauses. The second has `parent` 0, relation `ccomp`, subject "the effect" and one negation, so the caller can attribute it to Smith and keep the "not".

## Reference-level explanation

The sketch. Every public struct is `#[non_exhaustive]`; Python reads the same fields; `spec/schema/v2/clauses.schema.json` is the serde form, every key always present, `parent` and `subject` null when absent, `relation` an open set.

```rust
pub fn clauses(doc: &Document) -> Clauses;

pub struct Clauses { pub provenance: Provenance, pub clauses: Vec<Clause> }

pub struct Clause {
    pub sentence: usize,          // position among Document::sentences, from 0
    pub span: Span,               // first to last word under the predicate
    pub parent: Option<usize>,    // position in `clauses` of the clause it hangs from
    pub predicate: Phrase,        // the word alone; its relation is how the clause attaches
    pub copular: bool,            // "is small": the predicate is `small`
    pub passive: bool,
    pub subject: Option<Phrase>,
    pub objects: Vec<Phrase>,
    pub obliques: Vec<Phrase>,
    pub adverbs: Vec<Phrase>,     // all of them; which ones hedge is the caller's list
    pub negations: Vec<Negation>, // the existing type
    pub modals: Vec<Modal>,       // the existing type
}

pub struct Phrase {
    pub relation: String,         // as the parser emitted it
    pub head_id: usize,           // token id within the sentence
    pub head_lemma: String,
    pub text: String,
    pub span: Span,
}
```

**Layer.** The types join `domain.rs`; the function is `src/extraction/clauses.rs`, a plain function over `domain` that boundary rule 5 already scopes ([rule5-pure.yml:17](../../.semgrep/rule5-pure.yml#L17 "/src/extraction/**/*.rs")), re-exported as `summarize` is ([mod.rs:120](../../src/extraction/mod.rs#L120 "pub fn summarize(doc: &Document, n: usize)")). It needs no parser, and it cannot fail.

**Rule.** A token heads a clause when it is a verb, unless attached as an adjective (`amod`), or when it has a copula under it. Its children fill the slots by relation: subject, object, oblique, adverb. A child that heads a clause becomes its own entry with `parent` set. Negations and modals are those matra already detects ([domain.rs:913](../../src/domain.rs#L913 "pub struct Negation"), [domain.rs:963](../../src/domain.rs#L963 "pub struct Modal")) whose head is the predicate or one of its arguments. Adverbs follow the standing rule that matra ships no open word list ([domain.rs:1149](../../src/domain.rs#L1149 "reports every root-attached adverbial and ships no lexicon")).

**Invariants**, each a conformance fixture: every span lies inside its sentence's; every id names a token of that sentence; `parent` names another entry of the same sentence and never loops; Rust, Python and the CLI agree.

**Corner.** A document written at `--depth sentence` has no tokens ([domain.rs:1385](../../src/domain.rs#L1385 "document reads back into this type")) and yields no clauses.

**Measurement, the first milestone.** A Lab experiment, its predictions recorded before the run:

1. The function over the gold trees of the UD English EWT test set against the function over matra's parse of the same text: the share of gold clauses reproduced. This isolates parser error and needs no labelling.
2. About 200 sentences of openly licensed research prose, labelled by hand for predicate and argument heads before the function sees them: precision and recall per construction below. This measures the rule.

## Drawbacks

What reading clauses off dependencies gets wrong. Nine sentences were parsed for this proposal at the pinned commit; three came back wrong.

- **Parser error.** The shipped model's labelled attachment score is 77.22 on its own test set, web text ([results.txt:29](../../lab/parser-accuracy/results.txt#L29 "LAS")); research prose is unmeasured. A wrong arc gives a wrong clause that looks right. "The drug reduced pain and improved sleep." came back as a noun phrase: no clause at all.
- **Coordination.** A second verb has no subject of its own, and the column that would supply it is empty ([domain.rs:729](../../src/domain.rs#L729 "Enhanced dependency graph (CoNLL-U column 9). Always")). `subject` is null and `parent` names the first verb; matra does not copy it.
- **Relative clauses and control.** The argument is "that", not what it stands for; "tends to overfit" gives `overfit` no subject. In "The method that Smith proposed may fail", the parser made `fail` the relative clause.
- **Copulas.** The predicate is the adjective or noun. Identity and class membership look alike.
- **Nominalisations.** "The reduction of pain by the drug was large" yields `large`; the reducing goes unrecorded.
- **Pronouns and sentence breaks.** Nothing resolves "it", and "et al." splits a sentence ([domain.rs:1110](../../src/domain.rs#L1110 "not caution: UDPipe splits")).

## Rationale and alternatives

Claim extraction proper needs a language model ([ROADMAP.md:143](../../ROADMAP.md#L143 "unlike claim atomization, which needs an LLM")), and certification stays out ([ROADMAP.md:20](../../ROADMAP.md#L20 "claim or fallacy certification")). This is the part beneath both that is deterministic. Left in caller code, it is written once per language and nobody measures it. One list of arguments keyed by relation was considered: smaller, but every caller would then learn the relation names to find a subject.

## Prior art

Open information extraction (ReVerb, ClausIE, Stanford OpenIE) builds triples from the same arcs and reports the same failures. Semantic role labelling (PropBank) names roles; it needs a trained model, so it is out.

## Unresolved questions

<decision id="names" title="1. What are the record and its function called?" reversible="costly">

<choice key="a" title="Clause, Clauses, clauses">

The grammatical unit.

</choice>

<choice key="b" title="Predication, Predications, predications">

The predicate with its arguments.

</choice>

<recommendation choice="a">

It is the word a caller already knows, and the three follow `Keyphrase`, `Keyphrases`, `keyphrases`. `Proposition` was set aside: it implies something true or false.

</recommendation>

<against>

`Clause` promises every clause, so one the parser missed reads as a bug. But `Predication` sits a suffix from `Predicate`, reserved for a rule's test ([ROADMAP.md:39](../../ROADMAP.md#L39 "The vocabulary is locked by RFC-0006")). The field `predicate` shares that word either way; `head` is the alternative.

</against>

</decision>

<decision id="home" title="2. An outcome function, or a field on every sentence?" reversible="costly">

<choice key="a" title="An outcome: clauses(doc)">

Computed when asked for, as a flat list.

</choice>

<choice key="b" title="A field: Sentence.clauses">

Filled at analysis, as Hearst pairs are ([lib.rs:584](../../src/lib.rs#L584 "sentence.hearst_pairs = hearst::hypernymy_pairs(&sentence.tokens);")).

</choice>

<recommendation choice="a">

It is the largest derived structure per sentence, and (b) puts it in every document's JSON for callers who never ask.

</recommendation>

<against>

The existing detections are sentence fields, so structure would live in two places.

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

Out of scope: the order of this work against EPR-0007. If TypeScript lands first, the record is bound in three languages.

## Future possibilities

Cut to keep this reviewable:

- A citation marker on the clause. Citation styles are patterns in text, not in the parse; in "improve memory [12]" the marker already lies inside the object's span.
- Copying a shared subject across coordinated verbs, and resolving a relative pronoun, each marked as inferred.
- Explicit connectives between clauses ("because", "however").
- A limit on the outcome, and a `Sentence` view over it.

A PDF reader stays the caller's, plugged in with `with_reader` ([lib.rs:421](../../src/lib.rs#L421 "pub fn with_reader(")).
