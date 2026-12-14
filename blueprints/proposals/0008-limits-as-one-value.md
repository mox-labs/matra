# EPR-0008: The limits as one value with a default

- Feature Name: `limits_value`
- Start Date: 2026-11-19
- Pinned at: `beb07edc5967be0e0a7ed6cfee1fc9602ffbfb04` (every code citation below opens at this commit)
- Proposal PR: [#195](https://github.com/mox-labs/matra/pull/195)
- Tracking issue: [#196](https://github.com/mox-labs/matra/issues/196)
- Status: accepted

## Summary

matra holds its work to eleven bounds, each a constant compiled into the crate, and no caller can change one. This proposal makes six of them, the input cap and the five caps the outcome functions check, one value inside the crate, `Limits`, whose default is today's numbers, with every enforcement point reading the value it is handed. Nothing a caller writes changes. It then closes the gap that was measured, a document matra analyses and will not summarise, by measuring the methods whose cost is linear and raising their defaults, each raise its own pull request.

Publishing the value, so that a server can ask for less and a batch job for more, is the first question below, and Claude recommends waiting for a caller who asks. The design for that day is written out under [When the value is published](#when-the-value-is-published), so the question is judged against something concrete, and decisions 2 to 7 settle its parts. The other five bounds are not caps on a call: three decide whether a metric is measured, and two guard matra's own reads.

Two independent design reviews, 2026-12-14, read this proposal against the code. They changed three recommendations (decisions 1, 2 and 3) and the domain of decision 5's, corrected a sentence about a cap of zero, and found defects in today's code, listed under [Requirements from review](#requirements-from-review).

<pragmatics>

<ask>

Rule on the seven decisions under [Unresolved questions](#unresolved-questions), the first of which is whether the value is published now or kept inside the crate. Then accept the proposal by merging a pull request that changes its status to `accepted`.

</ask>

<will>

- Record each ruling in its decision, as a named step in a pull request.
- Keep the tracking issue, [#196](https://github.com/mox-labs/matra/issues/196), current with the [milestones](#milestones).
- Build milestone 2 without waiting for a ruling: it is bug fixes in today's code, each a plain pull request.
- After acceptance, build milestone 1 whatever decision 1 says, since it changes nothing a caller sees, and what follows it only as decision 1 rules.
- Repeat the measurements under [What was measured](#what-was-measured) in a test or a recorded script when the milestone that relies on them lands.

</will>

<needs>

- Your rulings. Decision 1 decides how much of the rest is built.
- A reading with one caveat in mind: the measurements below are single runs of the command line on one machine, taken by Claude for this proposal. Until a milestone records them where a reader can rerun them, they are a reading, not a test.

</needs>

<wont>

- Build anything this proposal designs while it is `proposed`, change its status, or merge a pull request that does. Milestone 2's bug fixes design nothing and are not held by this.
- Change a default value without measuring it. Milestone 2 changes none, milestone 1 keeps every default the number it is today; a new default is its own measured change, and under decision 1's (b) the linear methods' are the first.
- Edit EPR-0007. Where this proposal changes what EPR-0007 sketches, it says so here, and the change is made in EPR-0007 when the owner has ruled on both.

</wont>

<silence>

The proposal stays `proposed` and nothing is built. The limits stay constants, and EPR-0007's TypeScript sketch keeps its `limits` constant. Claude raises it again at the start of the next session that works on EPR-0007's milestones 4 or 5, which build the TypeScript core and engine, because those would publish the constants in a fourth language.

</silence>

</pragmatics>

<changed date="2026-12-14" since="the text of 2026-11-20">

<was>

The value was to be published now, in Rust, Python, the configuration file and then TypeScript.

</was>

<now>

It stays inside the crate, and the linear methods' defaults are measured and raised ([decision 1](#decision-publish)). The measured gap is a default: TF-IDF's cap is TextRank's number without TextRank's cost [domain.rs:76](../../src/domain.rs#L76 "but not the cost model").

</now>

<was>

The outcome functions would take the limits as one more argument of their `_with` forms.

</was>

<now>

On the day the value is published they take an options value, so the method and the limits stay independent in Rust as they are in Python's keywords ([decision 2](#decision-outcome-arrival)).

</now>

<was>

A cap of zero refused every input.

</was>

<now>

The gates refuse only what is strictly over a cap [lib.rs:46](../../src/lib.rs#L46 "if len > MAX_INPUT_BYTES"), and TF-IDF, for one, answers an empty document before it reaches its gate [tfidf.rs:21](../../src/extraction/tfidf.rs#L21 "if sentences.is_empty() || n == 0 {"), so zero admits an empty input. [Decision 5](#decision-no-limit) states the order for every gate.

</now>

<was>

A published cap was a `usize`, whatever the target and whatever the language.

</was>

<now>

It is a `u32`, the same whole numbers in Rust, `wasm32`, TOML, Python and JavaScript ([decision 5](#decision-no-limit)). A `usize` is a different set of numbers on each, and at its top the command line's stdin read overflows [cli/mod.rs:1160](../../src/cli/mod.rs#L1160 ".take(MAX_INPUT_BYTES as u64 + 1)").

</now>

<was>

The five bounds that are not caps were to leave the public surface together.

</was>

<now>

They are two kinds. The two guards on matra's own reads leave; the three thresholds that decide whether a metric is measured stay public, because the methodology reference already publishes them [methodology.md:74](../../site/content/reference/methodology.md#L74 "whose `word_count` is above 10") ([decision 3](#decision-tunable-set)).

</now>

</changed>

## Motivation

### The bounds today

Every bound is a constant in one module, `domain::limits`. <claim id="constants-not-settings" basis="observed">Its documentation says so in as many words: "Constants, not settings: no configuration, argument or environment variable changes any of them" [domain.rs:24](../../src/domain.rs#L24 "Constants, not settings: no configuration, argument or environment")</claim>. <claim id="error-shape" basis="observed">A cap that is exceeded returns `InputTooLarge`, whose details are `what`, `limit` and `actual`, with `what` a label fixed in the source [domain.rs:303](../../src/domain.rs#L303 "what: &'static str,") [domain.rs:425](../../src/domain.rs#L425 ".integer(\"limit\", *limit)")</claim>.

| Bound | Value | Defined at | Checked at | Over it |
|---|---|---|---|---|
| `MAX_INPUT_BYTES` | 8 MiB (8,388,608) | [domain.rs:50](../../src/domain.rs#L50 "pub const MAX_INPUT_BYTES") | the engine, on the bytes handed in and on the analysed text [lib.rs:46](../../src/lib.rs#L46 "if len > MAX_INPUT_BYTES"), called from [lib.rs:545](../../src/lib.rs#L545 "check_input_size(text.len())?;"), [lib.rs:561](../../src/lib.rs#L561 "check_input_size(text.len())?;") and [lib.rs:602](../../src/lib.rs#L602 "check_input_size(bytes.len())?;"); the file source, on the file's size before reading [file.rs:62](../../src/source/file.rs#L62 "if len > MAX_INPUT_BYTES as u64"); the command line, on stdin as it arrives [cli/mod.rs:1160](../../src/cli/mod.rs#L1160 ".take(MAX_INPUT_BYTES as u64 + 1)") | error, `what` is `input` or `file_read` |
| `MAX_TFIDF_SENTENCES` | 2,000 | [domain.rs:78](../../src/domain.rs#L78 "pub const MAX_TFIDF_SENTENCES") | [tfidf.rs:24](../../src/extraction/tfidf.rs#L24 "if sentences.len() > MAX_SENTENCES") | error, `tfidf` |
| `MAX_TEXTRANK_SENTENCES` | 2,000 | [domain.rs:85](../../src/domain.rs#L85 "pub const MAX_TEXTRANK_SENTENCES") | [textrank.rs:32](../../src/extraction/textrank.rs#L32 "if sentences.len() > MAX_SENTENCES") | error, `textrank` |
| `MAX_CLUSTER_SENTENCES` | TextRank's, by definition | [domain.rs:94](../../src/domain.rs#L94 "pub const MAX_CLUSTER_SENTENCES: usize = MAX_TEXTRANK_SENTENCES;") | before anything is embedded [lib.rs:811](../../src/lib.rs#L811 "texts.len() > domain::limits::MAX_CLUSTER_SENTENCES"), and on the vectors [semantic.rs:47](../../src/extraction/semantic.rs#L47 "if embeddings.len() > MAX_SENTENCES") | error, `clusters` |
| `MAX_RAKE_TOKENS` | 200,000 | [domain.rs:103](../../src/domain.rs#L103 "pub const MAX_RAKE_TOKENS") | [rake.rs:37](../../src/extraction/rake.rs#L37 "if total_tokens > MAX_TOKENS") | error, `rake` |
| `MAX_YAKE_TOKENS` | 200,000 | [domain.rs:112](../../src/domain.rs#L112 "pub const MAX_YAKE_TOKENS") | [yake.rs:31](../../src/extraction/yake.rs#L31 "if total_tokens > MAX_TOKENS") | error, `yake` |
| `MAX_CONFIG_FILE_BYTES` | 64 KiB (65,536) | [domain.rs:58](../../src/domain.rs#L58 "pub const MAX_CONFIG_FILE_BYTES") | on the file's size before reading [config.rs:765](../../src/config.rs#L765 "if metadata.len() > MAX_CONFIG_BYTES") | error, `config_file_read` |
| `MAX_DOWNLOAD_BYTES` | 64 MiB (67,108,864) | [domain.rs:69](../../src/domain.rs#L69 "pub const MAX_DOWNLOAD_BYTES") | the parsing model's download [udpipe.rs:325](../../src/nlp/udpipe.rs#L325 "if bytes.len() > MAX_MODEL_BYTES") and each embedding artifact's [model2vec.rs:999](../../src/embed/model2vec.rs#L999 "if bytes.len() > MAX_ARTIFACT_BYTES") | error, `parser_model_download` or `embedding_model_download` |
| `MAX_COMPRESSION_PARAGRAPH_BYTES` | 256 KiB (262,144) | [domain.rs:121](../../src/domain.rs#L121 "pub const MAX_COMPRESSION_PARAGRAPH_BYTES") | [compression.rs:35](../../src/metrics/compression.rs#L35 "para.text.len() <= MAX_COMPRESSION_PARAGRAPH_BYTES") | no error: `compression_ratio` stays `None` |
| `MIN_READABILITY_WORDS` | 11 | [domain.rs:127](../../src/domain.rs#L127 "pub const MIN_READABILITY_WORDS") | [readability.rs:11](../../src/metrics/readability.rs#L11 "para.word_count() >= MIN_READABILITY_WORDS") | no error: `readability_grade` stays `None` |
| `MIN_COMPRESSION_WORDS` | 51 | [domain.rs:133](../../src/domain.rs#L133 "pub const MIN_COMPRESSION_WORDS") | [compression.rs:33](../../src/metrics/compression.rs#L33 "para.word_count() >= MIN_COMPRESSION_WORDS") | no error: `compression_ratio` stays `None` |

<claim id="python-limits" basis="observed">Python re-exports all eleven as `matra.limits`, read from the extension so a value cannot drift [mod.rs:59](../../src/python/mod.rs#L59 "fn add_limits(") [limits.py:20](../../python/matra/limits.py#L20 "MAX_INPUT_BYTES: Final[int] = _core.MAX_INPUT_BYTES")</claim>. The command line has no flag for any of them and the configuration file no key: <claim id="config-keys" basis="observed">the file's sections are `models`, `summary`, `keyphrases` and `clusters`, and an unknown key fails to load [config.rs:491-497](../../src/config.rs#L491-L497 "deny_unknown_fields")</claim>. <claim id="skill-limits" basis="observed">The agent skill states the caps as fixed numbers [SKILL.md:121](../../skills/matra/SKILL.md#L121 "Input is capped at 8 MiB")</claim>.

### Why the caps exist, and what is recorded about their cost

<claim id="floor-bounded" basis="observed">The resilience floor's rule is that unbounded input is unbounded resource use, and "the cap is a feature, not a limitation" [SKILL.md:174](../../.claude/skills/resilience-floor/SKILL.md#L174 "The cap is a feature, not a limitation.")</claim>. Each constant's documentation gives the cost model behind its value: <claim id="cost-models" basis="observed">TF-IDF about 2 MiB at its cap, TextRank's dense matrix about 32 MB, RAKE about 3 MiB and YAKE about 40 MiB [domain.rs:75](../../src/domain.rs#L75 "60k entries (~2 MiB) at this size") [domain.rs:83](../../src/domain.rs#L83 "quadratic in sentences: about 32 MB of") [domain.rs:102](../../src/domain.rs#L102 "about 3 MiB") [domain.rs:110](../../src/domain.rs#L110 "about 40 MiB")</claim>. These are estimates written beside the code. No measurement of them, with a method and a machine, was found in the repository.

<claim id="gib-stated" basis="observed">The input cap's reason is stated in three places, each saying that past 8 MiB UDPipe's allocations cross about a gigabyte resident [domain.rs:49](../../src/domain.rs#L49 "per-token allocations cross ~1 GiB resident at this size).") [0008-pipeline-surface.md:31](../legacy/eps/0008-pipeline-surface.md#L31 "roughly a gigabyte resident") [test_size_cap.py:10-11](../../python/tests/test_size_cap.py#L10-L11 "cross roughly a gigabyte resident")</claim>. None of them records how it was measured, on what, or when, so this proposal does not rest on it. It measured instead ([What was measured](#what-was-measured)): <claim id="rss-one-mib" basis="observed">analysing an 18 KB input through the command line peaked at 219 MB resident with the model loaded, a 1 MiB input at 463 MB, and an input just under 8 MiB at 2,663 MB, taking 522 seconds [measured](#what-was-measured)</claim>. <claim id="rss-rate" basis="inferred">That is about 245 to 305 MB for each MiB of input beyond the model, close to linear, so the cost at the cap is more than twice the gigabyte the code states. The command line holds the document and writes its JSON, so part of the difference may be the command line's own; how much the library alone holds was not measured</claim>.

<claim id="raise-deferred" basis="observed">EPR-0006 published the constants and left raising one out of 0.3.0, because "the resilience floor keeps safe defaults until its own reviewer rules" [EPR-0006:532](0006-the-0-3-0-surface.md#L532 "Raising a cap is left out of this release")</claim>. This proposal runs that review ([The boundary test and the resilience floor](#the-boundary-test-and-the-resilience-floor)). It also changes two things EPR-0006 decided: that the bounds are constants, and that <claim id="published-ruling" basis="observed">every one of them is published, which the owner ruled because "a caller needs them before the call" [EPR-0006:150](0006-the-0-3-0-surface.md#L150 "The limits are published because a caller needs them before the call")</claim>. Decision 3 keeps that reason for the six caps and the three metric thresholds, and argues it does not hold for the two guards on matra's own reads.

### A document matra analyses and will not summarise

<claim id="novel-promise" basis="observed">The input cap is sized so that "8 MiB holds book-length English" [domain.rs:46](../../src/domain.rs#L46 "8 MiB holds book-length English")</claim>. The outcome caps are not. <claim id="summarize-refused" basis="observed">A 1,037,098-byte text, analysed without complaint, was refused by `matra summarize` with `tfidf input too large: 5104 > limit 2000`, at the end of a 66-second run [measured](#what-was-measured)</claim>, and <claim id="keyphrases-refused" basis="observed">a 1,072,860-byte text was refused by `matra keyphrases` with `rake input too large: 200820 > limit 200000` [measured](#what-was-measured)</claim>. <claim id="cap-in-bytes" basis="inferred">Over the twelve example texts in `site/inputs/` (34,236 bytes, 195 sentences, 6,529 tokens) a sentence averages about 176 bytes and a byte about 0.19 tokens, so the summary caps are reached near 350 KB of such prose and the keyphrase caps near 1 MB, against an input cap of 8 MiB</claim>. A caller who has measured their machine and can afford more has no way to say so: only matra can raise a cap.

### Who needs a different limit

Use cases first. Each was tested against the question "could the caller do this without matra's help?"

| Caller | Wants | Without matra's help |
|---|---|---|
| A server analysing text from strangers | A lower input cap, so one request costs at most what a worker's memory and time allow; lower outcome caps for the same reason | Mostly possible: it can check a text's length, a file's size or a document's sentence count before the call. But it restates matra's own measures (tokens counted with punctuation, sentences across every paragraph) in its own code, and its refusal is not matra's error. Over `Inputs::dir` it cannot check a file before the engine reads and parses it, because <claim id="input-path-private" basis="observed">an `Input`'s path is private [lib.rs:171](../../src/lib.rs#L171 "fn path(&self) -> Option<&Path>")</claim>; it would have to list the directory itself. |
| A batch job on a large machine | Higher caps, to summarise and extract keyphrases from book-length documents | Impossible. A cap only matra checks only matra can raise. |
| A browser build (EPR-0007) | A lower default, because a page's memory is tighter than a workstation's | Impossible for the package's own default; a page could check lengths itself. How much lower is not measured ([What was not measured](#what-was-not-measured)). |
| Someone running the command line on one large file | A higher input cap for that run or that machine | Impossible today. |

Nothing in the repository's issues asks for any of these: <claim id="no-issue" basis="observed">none of the repository's issues, open or closed, asks for a different limit [issues](https://github.com/mox-labs/matra/issues?q=is%3Aissue)</claim>. The batch row is the measured gap above. The other two are reasoned: <claim id="server-case" basis="assumed">a caller serving strangers would set a lower cap through matra if it could, rather than checking sizes in its own code</claim>, and <claim id="browser-case" basis="assumed">a browser build will need a lower default than a workstation's</claim>.

### Why now

<claim id="epr7-constants" basis="observed">EPR-0007, proposed, sketches TypeScript's `limits` as constants "generated from the Rust constants when the package is built" [EPR-0007:319](0007-typescript-and-webassembly.md#L319 "const limits: { readonly maxInputBytes: number") [EPR-0007:330](0007-typescript-and-webassembly.md#L330 "is generated from the Rust constants when the package is built")</claim>. If the limits are going to become a value, the cheapest moment is before a fourth language publishes them as constants.

## Guide-level explanation

### What is built now

Nothing a caller writes changes. Inside the crate, the six caps that refuse a call become one value, `Limits`, whose default is today's numbers, and every check reads the value it is handed instead of a constant it imports. The constants stay published, and each is still the number its gate enforces.

Then the defaults of the methods whose cost is linear are raised, one at a time. Each raise is its own pull request, rests on a recorded measurement of that method at the new value, and is reviewed against the resilience floor before it merges. A caller sees it as a larger number in `domain::limits`, a `limit` detail that reads higher, and a document that was refused a summary getting one.

| Cap | Default today | `what` when exceeded | Counts | Raised now |
|---|---|---|---|---|
| `MAX_INPUT_BYTES` | 8,388,608 | `input`, `file_read` | bytes of the input and of the analysed text; a file's size before it is read | no |
| `MAX_TFIDF_SENTENCES` | 2,000 | `tfidf` | sentences in the document | after measuring: linear |
| `MAX_TEXTRANK_SENTENCES` | 2,000 | `textrank` | sentences in the document | no: quadratic |
| `MAX_CLUSTER_SENTENCES` | 2,000 | `clusters` | sentences in the document, and the vectors | no: quadratic |
| `MAX_RAKE_TOKENS` | 200,000 | `rake` | tokens across every sentence, punctuation included | after measuring: linear |
| `MAX_YAKE_TOKENS` | 200,000 | `yake` | tokens, as for RAKE | after measuring: linear |

### What a limit never changes

A limit decides whether a call runs, never what it returns. A document analysed under a raised limit is the same document, byte for byte, as one analysed under the old one, whenever both succeed, and a summary is the same summary. That is why a document does not record the limits it was made under, and why the bounds that would change a document's content are not limits.

### Three kinds of bound

| Kind | Bounds | What becomes of them |
|---|---|---|
| Caps that refuse a call | the input cap and the five outcome caps | one value inside the crate now; a caller's to set on the day the value is published |
| Thresholds that decide whether a metric is measured | the fewest words for a readability grade (11) and for a compression ratio (51), and the largest paragraph measured for compression (256 KiB) | fixed, and public as constants. Moving one changes what a document says, not whether it is made, so none is a limit. The methodology reference states each as the metric's applicability, and a caller explaining a `None` reads the number from the library |
| Guards on matra's own reads | the largest model download (64 MiB) and the largest configuration file (64 KiB) | fixed. No caller's work moves either, and the second guards the file a setting would come from. Public today; crate-private on the day the value is published ([decision 3](#decision-tunable-set)) |

## Reference-level explanation

### The value inside the crate

```rust
// domain.rs, crate-private, beside the constants its default reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) input_bytes: usize,
    pub(crate) tfidf_sentences: usize,
    pub(crate) textrank_sentences: usize,
    pub(crate) cluster_sentences: usize,
    pub(crate) rake_tokens: usize,
    pub(crate) yake_tokens: usize,
}
impl Default for Limits { /* each field reads its public constant */ }
```

A cap is a field named for the gate it holds and the unit it counts, and the gate is the `what` an error already names. The value sits in the domain so that `extraction/` may read it under boundary rule 5. No signature outside the crate changes, and no port does.

| Cap | Read by | How it gets there |
|---|---|---|
| `input_bytes` | the engine's size check, at the three places it runs today | the engine's own field, set to the default |
| `input_bytes` | the file source, before reading | the engine builds its file source with the cap; the port is unchanged |
| the five outcome caps | the four method modules and both cluster checks | an argument the outcome function fills with the default |
| the input cap, on stdin | the command line's read | the public constant, as today: boundary rule 7 holds the command line to the public surface |

<claim id="annotate-only-route" basis="observed">The engine's reading stage is the only route from text to the parser [lib.rs:541](../../src/lib.rs#L541 "pub(crate) fn annotate(")</claim>, so the input cap stays a property of the pipeline: one value, read at one choke point. Nothing moves; each check reads a value it is handed instead of a constant it imports. <claim id="epr7-new-check" basis="observed">EPR-0007 proposes one more check, holding a document's block texts together to the input cap [EPR-0007:271](0007-typescript-and-webassembly.md#L271 "The cap on what reaches the parser.")</claim>; if it is accepted, it reads `input_bytes` too, and whichever of the two lands second moves it.

### The invariant, and its test

A limit decides whether, never what. Two tests hold it from milestone 1:

- Each gate, under a `Limits` lowered below a fixture's size, fails with that gate's `what` and with `limit` equal to the lowered value. This is the test that every enforcement point reads the value: a check still reading a constant fails it.
- The same input analysed and then summarised, under the default and under every cap raised, gives equal documents and equal summaries.

The second is why the three metric thresholds are outside `Limits`. <claim id="compression-is-content" basis="observed">The compression bound and the two minimums decide whether a paragraph's metric has a value [compression.rs:33-35](../../src/metrics/compression.rs#L33-L35 "MIN_COMPRESSION_WORDS") [readability.rs:11](../../src/metrics/readability.rs#L11 "MIN_READABILITY_WORDS")</claim>, so moving one would make two documents of one text differ, and the invariant would not hold. <claim id="methodology-states" basis="observed">The methodology reference states them as each metric's applicability [methodology.md:74](../../site/content/reference/methodology.md#L74 "whose `word_count` is above 10") [methodology.md:110](../../site/content/reference/methodology.md#L110 "whose `word_count` is above 50, and whose text is at most 262,144 bytes")</claim>.

### Raising a default

A raise changes one constant, and it is the one change in this proposal a caller sees. Each goes through the same steps:

1. The method is measured in the library alone, not through the command line, at today's cap and at the proposed one: time and peak memory, with the input, the machine and the commands recorded under `lab/`.
2. The constant changes, and the cost figure in its documentation is replaced by the measured one.
3. The pull request convenes the resilience review, because a default is the protection of every caller who set nothing.
4. The CHANGELOG names the old value and the new.

The public constant stays the default on every target. A build that needs another number, a browser's for one, gets it by the constant itself differing on that target, so the crate-private default and the published constant cannot disagree, and the TypeScript `limits` that EPR-0007 generates reads the constants of the build it ships. No target-specific number is proposed here, because none is measured: <claim id="browser-unmeasured" basis="observed">EPR-0007 measured a 181.5 MB parser with the model loaded and a 3,347-word essay, and lists as unmeasured whether memory an engine agrees to reserve can be committed on a small device [EPR-0007:389](0007-typescript-and-webassembly.md#L389 "181.5 MB after one model load") [EPR-0007:443](0007-typescript-and-webassembly.md#L443 "A phone's limit is unknown.")</claim>. If a browser held a document at the native rate measured here, an input at the cap would need about 2 GB or more beyond the model.

### Requirements from review

Two independent design reviews, 2026-12-14, read this proposal against the code. These are defects in today's code or its comments. They hold whatever decision 1 says, need no proposal, and are plain pull requests, each with its regression test.

- **The file source bounds its own read.** <claim id="file-source-const" basis="observed">It compares the file's recorded size with the constant [file.rs:62](../../src/source/file.rs#L62 "if len > MAX_INPUT_BYTES as u64")</claim> and <claim id="file-read-unbounded" basis="observed">then reads the whole file, with no bound on the read [file.rs:61-70](../../src/source/file.rs#L61-L70 "std::fs::read(input)")</claim>. A file that grows between the two is read whole and only then refused by the engine. The read takes at most one byte more than the cap, as the command line's stdin read does.
- **The configuration file's read is bounded the same way.** <claim id="config-read-unbounded" basis="observed">It checks the recorded size, casts it with `as usize`, and then reads the whole file [config.rs:765-772](../../src/config.rs#L765-L772 "match std::fs::read_to_string(path) {")</claim>. The read is bounded, and the cast becomes `usize::try_from`.
- **Blocks are measured before they are joined.** <claim id="blocks-joined-first" basis="observed">`Input::blocks` joins the blocks into the analysed text, copying each block's text as it goes, and the size check runs afterwards [blocks.rs:52](../../src/decompose/blocks.rs#L52 "pub(crate) fn assemble(") [lib.rs:557-561](../../src/lib.rs#L557-L561 "check_input_size(text.len())?;")</claim>. The blocks are already in the caller's memory, so the excess is bounded, at about twice their size. The lengths are summed first.
- **A cost figure is measured, or says it is an estimate.** The four figures beside the outcome constants are estimates, and the input cap's "~1 GiB" stands against the one measurement taken here, 2,663 MB through the command line just under the cap, with the command line's own share unmeasured ([Why the caps exist](#why-the-caps-exist-and-what-is-recorded-about-their-cost)). Each raise replaces its method's figure with a measured one. The input cap's comment in `domain.rs` is corrected or qualified in a pull request of its own.
- **The minimums count parsed words.** <claim id="minimum-doc-wrong" basis="observed">The two minimums' documentation says the words are "counted by whitespace", and the readability module's says "whitespace-counted words" [domain.rs:124](../../src/domain.rs#L124 "(more than 10), counted by whitespace.") [readability.rs:7](../../src/metrics/readability.rs#L7 "whitespace-counted words"), but both checks call `word_count`, which counts the parse's non-punctuation tokens [domain.rs:1474](../../src/domain.rs#L1474 "let word_count = tokens.iter().filter(|t| !t.is_punct).count();"), as the methodology reference says [methodology.md:58](../../site/content/reference/methodology.md#L58 "A gate stated in `word_count` terms is not a gate on whitespace words.")</claim>. Both comments are corrected.

### What was measured

One machine: Apple M1 Max, 64 GB, macOS 26.5. matra 0.3.0 at commit `fc15104`, whose source is the pinned commit's, built with `cargo build --release --features cli`, with the pinned English model on disk. Each input is `site/inputs/federalist-10.txt` (17,880 bytes) repeated, each copy followed by one newline, which leaves a blank line between copies, read from a file, with `--json`; time and peak resident memory from the system's `time -l`. One run each.

| Input | Command | Result | Wall time | Peak resident |
|---|---|---|---|---|
| 17,881 bytes (1 copy), 88 sentences | `analyze` | a document | 2.1 s | 219 MB |
| 1,037,098 bytes (58 copies), 5,104 sentences | `analyze` | a document | 70 s | 463 MB |
| 1,037,098 bytes (58 copies) | `summarize` | `tfidf input too large: 5104 > limit 2000` | 66 s | 305 MB |
| 1,072,860 bytes (60 copies) | `keyphrases` | `rake input too large: 200820 > limit 200000` | 68 s | 361 MB |
| 8,386,189 bytes (469 copies), 41,272 sentences | `analyze` | a document | 522 s | 2,663 MB |

The peak is the command line's, which holds the document and writes its JSON; the library alone may hold less, by an amount not measured. The `summarize` and `keyphrases` runs ran beside the 8 MiB run, which affects their times and not their memory. Over the twelve texts in `site/inputs/`: 34,236 bytes, 195 sentences, 5,855 words and 6,529 tokens, by the command line's own counts.

### What was not measured

- What the library holds, as distinct from the command line, at any size.
- Memory and time on a second machine, or under the Python binding.
- Any input's memory in WebAssembly beyond EPR-0007's essay, and what a phone's browser allows.
- The outcome methods' memory at their caps or above them. The figures beside the constants (2 MiB, 32 MB, 3 MiB, 40 MiB) are estimates.
- Text other than one essay repeated: sentence length, and so the bytes at which a sentence cap is reached, varies by text.

### The boundary test and the resilience floor

The ACES boundary test, on what is built now: the value inside the crate, and the raised defaults.

| Question | More | Less |
|---|---|---|
| Adaptable | Six constants are read through one value, so a default is raised by changing one number, a build can carry its own, and publishing later adds names without moving a check. | No caller can set a cap. A server that wants less and a batch job that wants more than the new defaults are where they are today. |
| Composable | Every check stays at its choke point and reads a value it is handed. No port and no public signature changes. | The engine builds the file source it ships with its cap, which works for that source alone; a caller's source still reads a constant from the contract's prose. |
| Extensible | One type lists every cap, its unit and its gate, and a seventh cap is a field. | A contributor meets a value none of whose fields a caller can set, and has to read this record to learn why. |

The resilience floor, discipline by discipline:

| Discipline | Here |
|---|---|
| Size caps at the entry point | Unchanged in place: every cap is checked where it is today, before the work it bounds, and every cap is still a number. What changes is the number, for three methods: each raise is its own pull request, rests on a recorded measurement of that method at the new value, and convenes the resilience review before it merges. Two reads that check a size and then read without a bound are bounded ([Requirements from review](#requirements-from-review)). |
| Symlink rejection | Unchanged. |
| Atomic writes | Unchanged. |
| Verified bytes are the bytes loaded | Unchanged, and the download cap that guards those bytes stays fixed. |
| Panic boundary at foreign code | Unchanged, and one honest limit of it: a default raised past what a machine holds turns an `InputTooLarge` into memory exhaustion, and a failed allocation in Rust aborts the process, which no panic boundary converts. That is why a raise rests on a measurement, and why the quadratic methods' defaults stay. |
| Cycle-safe walks | Unchanged. |
| Trust anchors pinned, not configurable | Not affected: a cap is not a trust anchor. The pinned digest and size stay constants. |

On the day the value is published the test is run again on that design. Its costs are known already: every outside `Source` changes signature, the `_with` forms change, and a raised cap becomes the caller's to have measured.

### Milestones

Smallest first. Each is one pull request with its documentation and CHANGELOG entry. Milestones 1 and 3 wait for acceptance; milestone 2 is bug fixes and waits for nothing.

1. **One value, no behaviour change.** `Limits` in the domain, crate-private, its `Default` reading the six public constants, so the public surface is unchanged. The engine holds one, set to the default; the engine's size check, the file source (built with the engine's cap, the port unchanged), the four method modules and both cluster checks read the value they are handed. The two invariant tests above. Every existing test passes unchanged. Built whatever decision 1 says.
2. **The defects.** Each item of [Requirements from review](#requirements-from-review), a plain pull request with its regression test.
3. **The raises.** One pull request for each of TF-IDF, RAKE and YAKE, by the steps under [Raising a default](#raising-a-default). Built if decision 1 says (b).

If decision 1 says (a), milestone 1 is followed by the two milestones under [When the value is published](#when-the-value-is-published), and a raise becomes a change any caller can make for themselves.

### When the value is published

Nothing in this section is built under decision 1's (b). A later API change proposal publishes the value when a caller asks for a different limit, and this is the design it starts from, with decisions 2 to 7 as recommended. It is written out so that decision 1 is judged against something concrete.

#### The signatures

```rust
// domain.rs. Published as `matra::Limits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    pub input_bytes: u32,
    pub tfidf_sentences: u32,
    pub textrank_sentences: u32,
    pub cluster_sentences: u32,
    pub rake_tokens: u32,
    pub yake_tokens: u32,
}
impl Default for Limits { /* the defaults of the day, each with its measured cost in its doc */ }

// extraction/mod.rs, beside the selectors. Published at the crate root, as they are.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct SummaryOptions { pub method: SummaryMethod, pub limits: Limits }
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct KeyphraseOptions { pub method: KeyphraseMethod, pub limits: Limits }
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct ClusterOptions { pub limits: Limits }

// lib.rs
impl Engine {
    pub fn with_limits(self, limits: Limits) -> Engine;
    pub fn limits(&self) -> Limits;
}
pub fn summarize(doc: &Document, n: usize) -> Result<Summary>;                    // the defaults
pub fn summarize_with(doc: &Document, n: usize, options: SummaryOptions) -> Result<Summary>;
pub fn keyphrases(doc: &Document, n: usize) -> Result<Keyphrases>;               // the defaults
pub fn keyphrases_with(doc: &Document, n: usize, options: KeyphraseOptions) -> Result<Keyphrases>;
pub fn clusters(doc: &Document, embedder: &dyn Embedder, threshold: f64) -> Result<Clusters>;   // the defaults
pub fn clusters_with(doc: &Document, embedder: &dyn Embedder, threshold: f64, options: ClusterOptions) -> Result<Clusters>;

// source/mod.rs: the port is told the cap it may refuse at (decision 7).
pub trait Source: Send {
    fn read(&self, path: &Path, limit: u32) -> Result<Vec<u8>>;
}

// config.rs
impl Config { pub fn limits(&self) -> Limits; }   // the [limits] table over the default
```

```rust
use matra::{Engine, Input, Limits, SummaryOptions};

// A batch job: more than the default, for a book.
let mut limits = Limits::default();
limits.input_bytes = 32 * 1024 * 1024;
limits.tfidf_sentences = 50_000;
let engine = Engine::new()?.with_limits(limits);
let doc = engine.analyze(Input::file("novel.txt"))?;

let mut options = SummaryOptions::default();   // the default method, followed if it changes
options.limits = engine.limits();
let summary = matra::summarize_with(&doc, 10, options)?;
```

- **`matra::Limits`, not `matra::domain::Limits`.** The type is defined in `domain.rs`, because `extraction/` has to read it and boundary rule 5 lets it import the domain and nothing above it. It is published at the crate root, and that is the path the guides write: <claim id="block-at-root" basis="observed">`Block` and the method selectors are re-exported there, beside the functions that take them [lib.rs:29](../../src/lib.rs#L29 "pub use domain::Block;")</claim>, and `Limits` is an argument of an `Engine` method and a field of three root types. `matra::domain::Limits` names the same item, as `matra::domain::Block` does.
- **The options types live with the selectors.** <claim id="selectors-in-extraction" basis="observed">`SummaryMethod` and `KeyphraseMethod` are defined in `extraction/`, a private module, and reach callers through the crate root [extraction/mod.rs:37](../../src/extraction/mod.rs#L37 "pub enum SummaryMethod {") [lib.rs:32-34](../../src/lib.rs#L32-L34 "KeyphraseMethod, SummaryMethod, keyphrases, keyphrases_with, summarize, summarize_with,")</claim>. The domain cannot hold a type with a selector in it, since the domain imports nothing else in matra. So the three options types sit in `extraction/mod.rs`, which imports `domain::Limits` and so keeps rule 5, and are re-exported with the selectors. `ClusterOptions` is there too, beside the cluster check it feeds, though `clusters` itself is in the composition root. `SummaryMethod` and `KeyphraseMethod` gain a `Default`, the method the plain form already runs.
- **Options are passed by value.** Each is small and `Copy`, as `Limits` and the selectors are, so a borrow buys nothing.
- **`n` and `threshold` stay arguments.** They are what the call asks for; the options are how it is done.
- **A struct a caller cannot write as a literal.** Every type here is `#[non_exhaustive]` with public fields, so a caller outside the crate starts from a default and sets fields, and the next cap or the next option is an addition. No setters: a public field already is one. None carries a method a caller needs across a language boundary, which is what lets Python and TypeScript mirror each as attributes and an object.
- **Names carry no implementation** beyond the selectors' own: each cap is named for the gate a caller selects and the unit the caller can count (decision 4).
- **The six constants are removed** from `domain::limits`, and with them the question of a constant that differs by target: a build's default is one line where `Default` is written.

#### The number a cap may be

A cap is a `u32`: every whole number from 0 to 4,294,967,295, and the same set in Rust on every target, in TOML, in Python and in JavaScript ([decision 5](#decision-no-limit)). A gate compares by widening the cap, never by narrowing the count, and the two reads that take one byte more than the cap add in 64 bits, so no arithmetic on a cap can overflow. A test runs every gate with every cap at `u32::MAX`.

Zero is a cap like any other, and what it refuses follows from the order of each gate, which today's code already has:

| Gate | Answered before the gate | Refused at the gate |
|---|---|---|
| the input | nothing | more bytes than the cap; an empty input is under a cap of zero |
| TF-IDF, TextRank, YAKE | a document with no sentences, or `n` of 0: an empty result | more sentences than the cap (tokens, for YAKE) |
| RAKE | `n` of 0: an empty result | more tokens than the cap; a document with no tokens is under a cap of zero |
| clusters | nothing | more sentences than the cap, before anything is embedded, and more vectors than the cap after |

<claim id="gates-strict" basis="observed">Each gate refuses only what is strictly over its cap, and the early answers are in the code today [lib.rs:46](../../src/lib.rs#L46 "if len > MAX_INPUT_BYTES") [tfidf.rs:21-24](../../src/extraction/tfidf.rs#L21-L24 "if sentences.len() > MAX_SENTENCES {") [rake.rs:33](../../src/extraction/rake.rs#L33 "if n == 0 {") [lib.rs:811](../../src/lib.rs#L811 "texts.len() > domain::limits::MAX_CLUSTER_SENTENCES") [semantic.rs:47](../../src/extraction/semantic.rs#L47 "if embeddings.len() > MAX_SENTENCES")</claim>. So a cap of zero refuses every document that holds a sentence, unless the call asks for no results, which every outcome but clusters answers first; and clusters, with no early answer, hands an empty document's no sentences to the embedder. The reference states this table. It does not change with the value.

#### Where the value arrives

The engine's limits govern everything the engine reads: every `Input`, every file a source reads for it, every analysed text. The outcome functions take no engine, so they cannot read the engine's: the plain forms use the default, and the `_with` forms take the limits in their options. A caller who raised the engine's caps and then calls a plain form is refused by the plain form's default cap, with an error naming that gate; passing `engine.limits()` in the options is the remedy.

<sketch-figure id="arrival" seed="8" title="Where the one value is read: the engine for what it reads, the outcome functions for what they rank">

```text
width 400
state proposed proposed "one value, passed to the engine and, in its options, to each outcome call"
box caller "Caller's code,\nor the config\nfile's [limits]" 2 52 104 56
box limits "Limits\nsix caps,\na default" 132 52 104 56
box engine "Engine\ninput_bytes:\nevery input, file\nand analysed text" 262 2 136 62
box outcomes "_with forms\noptions carry\nthe outcome caps" 262 92 136 56
edge caller limits
edge limits engine
edge limits outcomes
```

</sketch-figure>

#### The fixed bounds

The three metric thresholds stay public constants, in `domain::limits` and in Python's `matra.limits`, which keeps those three names. `MAX_CONFIG_FILE_BYTES` and `MAX_DOWNLOAD_BYTES` become crate-private, with their documentation and their value test kept; the errors reference states both with their gates ([decision 3](#decision-tunable-set)).

#### The source port

<claim id="source-contract" basis="observed">The `Source` contract tells an implementation that the engine refuses bytes over `MAX_INPUT_BYTES` after `read` returns, "so a source that can learn a size first should refuse there" [source/mod.rs:33-35](../../src/source/mod.rs#L33-L35 "The engine refuses bytes over")</claim>, and the file source does, against the constant. Once the cap is the engine's, a source can only keep that contract if it is told the cap. `read` gains a `limit` argument, the value of `input_bytes`, and the contract reads: a source that can learn a document's size before reading refuses one over `limit` with `InputTooLarge`, its own `what` and `limit` set to the argument; the engine refuses past it regardless. A source that cannot learn a size first ignores the argument and loses nothing.

#### The configuration file and the command line

```toml
[limits]
input_bytes = 33554432
tfidf_sentences = 50000
```

`config/default.toml` gains a `[limits]` table holding the six defaults, and a test holds the table to `Limits::default()`, as <claim id="default-test" basis="observed">a test already holds the outcome defaults to the same file [extraction/mod.rs:89](../../src/extraction/mod.rs#L89 "a test holds the two")</claim>. Each key is optional and overrides its default. A value outside the cap's domain (a negative, a fraction, a number over `u32::MAX`) fails to load with `invalid_input`, as a malformed key does today.

`Config::limits()` returns the table over the default. `Engine::from_config` applies it, and so does `Engine::from_config_with_notice`: <claim id="notice-builds-directly" basis="observed">it builds its engine directly and not through `from_config` [lib.rs:700-704](../../src/lib.rs#L700-L704 "Ok(Engine::with_parser(")</claim>, so it would drop the table without a line of its own. `Engine::new()`, which reads no configuration file, uses the default.

<claim id="config-keys-named" basis="observed">`Config::sources` lists each setting by a `section.key` name with where its value came from [config.rs:474](../../src/config.rs#L474 "pub fn sources(&self)") [config.rs:266](../../src/config.rs#L266 '"summary.n",')</claim>. The six are `limits.input_bytes`, `limits.tfidf_sentences`, `limits.textrank_sentences`, `limits.cluster_sentences`, `limits.rake_tokens` and `limits.yake_tokens`, and `matra config show` lists those. `Config::sources` reports how the configuration resolved. It does not see a `with_limits` made in code, so the caps in force are the engine's own accessor's to report, and each one's documentation says which it is.

The command line reads stdin under `cfg.limits().input_bytes` and passes `cfg.limits()` in the options of every outcome call. No flag: the use cases are properties of a machine or a deployment, and the configuration file is where those live. No environment variable: an ambient variable would let a process's environment change a safety bound without the caller's code or file saying so, and the library reads its environment only to find its files.

Boundary rule 7's list of the public surface the command line and Python may use gains `clusters_with`, `Limits` and the three options types, in `site/content/reference/boundary-rules.md`, the boundary check's allowlist and the project instructions.

#### Python

```python
import matra

engine = matra.Engine(limits=matra.Limits(input_bytes=1024 * 1024))
doc = engine.analyze(text)
summary = matra.summarize(doc, 10, method="tfidf", limits=engine.limits)

matra.Limits().input_bytes   # the default, read from the extension
```

```python
@final
class Limits:
    def __init__(self, *, input_bytes: int = ..., tfidf_sentences: int = ..., textrank_sentences: int = ...,
                 cluster_sentences: int = ..., rake_tokens: int = ..., yake_tokens: int = ...) -> None: ...
    @property
    def input_bytes(self) -> int: ...   # and the other five, each read-only

class Engine:
    def __new__(cls, *, limits: Limits | None = None) -> Engine: ...
    @staticmethod
    def from_config(config_file=None, *, limits: Limits | None = None) -> Engine: ...
    @property
    def limits(self) -> Limits: ...

def summarize(doc, n=3, *, method=None, limits: Limits | None = None) -> Summary: ...
def keyphrases(doc, n=10, *, method=None, limits: Limits | None = None) -> Keyphrases: ...
def clusters(doc, embedder, threshold=0.85, *, limits: Limits | None = None) -> Clusters: ...
```

`matra.Limits` is a final extension class over `domain::Limits`, its constructor taking every cap as an optional keyword, its attributes read-only. Python needs no options types: `method=` and `limits=` are two keywords, each of which a caller may leave out, and that independence is what the Rust options types copy.

The constructor checks each value itself, before any conversion. A `bool`, a `float`, a negative and a number over `u32::MAX` are each refused with `InvalidInputError`, the library's `invalid_input`, naming the keyword. Without the check a `True` would pass as 1, since Python's `bool` is an `int`, and an out-of-range number would raise an `OverflowError` that is none of matra's errors.

<claim id="python-from-config" basis="observed">`Engine.from_config` takes a configuration file and nothing else today [engine.rs:57](../../src/python/engine.rs#L57 "fn from_config(py: Python<'_>, config_file: Option<PathBuf>)")</claim>. It gains `limits=` beside `Engine(...)`, and the keyword wins over the file's table, so a Python caller with a configuration file can override one cap in code as a Rust caller chains `with_limits`. `engine.limits` is the engine's, so the configured caps can be passed on. `matra.limits` keeps the three metric thresholds and loses the other eight names; the guide's "Size limits" section is rewritten around `matra.Limits()`.

#### TypeScript and a browser's default

If EPR-0007 is accepted, its package inherits the value: an optional `limits` on `Engine.load` and on each outcome's options, its fields the Rust names in TypeScript's case (`inputBytes`), and the default exported as one frozen object generated from `Limits::default()` when the package is built, in place of EPR-0007's `limits` constant. A cap there is a JavaScript number, checked on arrival to be a whole number in the same domain. The wrapper refuses an oversized input against the engine's `limits` before copying it to the worker, and the core refuses it again. The package's default is `Limits::default()` until a measurement says a browser needs less.

#### Errors

No kind, detail or label changes. `limit` is the cap in force for the call, which is the default unless the caller set one. The message is unchanged: `{what} input too large: {actual} > limit {limit}`, except at the main gate, whose label is `input` already, so it reads `input too large: {actual} > limit {limit}`.

#### Its milestones

After milestone 1, and in place of the raises as the only remedy:

1. **The value, in Rust and Python.** `Limits` and the three options types public, `Engine::with_limits` and `Engine::limits`, the `_with` forms and `clusters_with` taking options, `Source::read` taking `limit`, the six constants removed and the two guards crate-private; `matra.Limits` with its checks, the `limits` keywords and `engine.limits` in Python; rule 7's list; the errors, domain-types and design references and the Rust and Python guides. Every cost figure in `Limits`' documentation is measured for the library alone, or says it is an estimate.
2. **The configuration file and the command line.** `[limits]` in `config/default.toml` and its test, `Config::limits`, both `from_config` constructors applying it, the command line's stdin read and outcome calls, `matra config show`, the CLI guide and the agent skill.

TypeScript inherits the value when EPR-0007's milestones build it; nothing here builds TypeScript.

## Drawbacks

- **No caller can set a cap.** A server that wants less, and a batch job that wants a TextRank summary of a book, are where they are today.
- **A raised default is every caller's.** A server gets a higher worst case from three methods and has no way to lower it.
- **The gap stays open until the measurements exist.** A published field would close it the day it shipped.
- **The evidence is single runs on one machine,** through the command line, not the library.
- **On the day the value is published,** its own costs come due: every outside `Source` changes, the `_with` forms change for every caller who passes a method today, three options types and `Limits` join the surface, the value is set in two places, and Python's `matra.limits` shrinks to three names.

## Rationale and alternatives

### Do nothing

The limits stay constants. The batch caller stays unable to summarise a book the engine accepts, the browser build has no seam for its own default, and EPR-0007 publishes the constants in TypeScript.

### Raise the defaults instead

Make the linear methods' defaults large enough for anything the input cap admits, and leave the quadratic ones. It serves every caller with no new name. It needs the cost models measured first, which they are not, and it still serves no server that wants less or browser that needs less: one default does not fit three machines. It is complementary, not an alternative: once the value exists, a better default is a one-line, measured change. Decision 1's (b) takes this route for the linear methods, after the measurement, and leaves the server and the browser where they are until one of them asks.

### A memory budget

One number, `max_memory_bytes`, from which each method derives its own cap. Every use case above is about memory, so it is the unit the callers think in. It would promise a bound matra cannot check: the cost models are estimates, and the parser's memory per input byte is measured here once, through the command line, on one machine.

### The limits recorded on the document

The engine writes its limits into the document, and the outcome functions read them there, so one value set once governs everything. <claim id="document-is-data" basis="observed">A document is data: it can come from the engine, from JSON a caller saved, or from the public constructors, "and nothing tells those apart" [domain.rs:2007-2010](../../src/domain.rs#L2007-L2010 "nothing tells those")</claim>. A document from a stranger would then carry the caps it is summarised under, which moves a resource bound from the process into its input, the one place the resilience floor says it must not be. Skipping the field when serialising instead makes a document behave differently after a round trip through JSON.

### A process-wide setting

A static the caller sets once, as Python's integer limit is (below). Two engines in one process, a server's tenants or a test suite, could not hold different caps, and a library's behaviour would change from a distance.

### Keep every bound a limit

Make all eleven settable. The metric bounds would break the invariant that a limit never changes a document; the download cap guards pinned bytes no caller's work moves; the configuration cap cannot live in the file it guards.

## Prior art

- **matra itself.** EPR-0006 published the constants so a caller can size work before a call, and left raising one for the resilience floor's review; the outcome defaults already live both in the signatures and in `config/default.toml`, held together by a test. This proposal follows both patterns.
- **Python's integer conversion limit.** Checked on Python 3.14.5: converting an integer of more than 4,300 digits to a string raises `ValueError`, whose message names the call that raises the limit; the limit is process-wide; 0 means no limit; and any other value below 640 is refused. A safety bound with a default, a floor, and an explicit way to remove it, with the remedy in the error.
- **serde_json's nesting limit.** matra's own dependency, version 1.0.149: parsing stops past 128 levels of nesting, and the only way past it is to remove the limit entirely, through a method that exists only when a Cargo feature is enabled, documented with the stack overflow it risks. A bound that is either on at a fixed number or off by a deliberate, compiled-in act.

Neither is a reason to adopt anything here. Both show the question decision 5 answers being answered both ways by careful projects.

## Unresolved questions

Decision 1 is ruled: the value stays inside the crate. Decisions 2 to 7 describe the published value, which is not being built, so they carry no ruling and stay open: each is deferred until a caller needs the value published, and is ruled on then.

<decision id="publish" title="1. Is the value published now, or kept inside the crate?" reversible="costly" grounds="summarize-refused keyphrases-refused no-issue server-case browser-case epr7-constants raise-deferred tfidf-default-shared">

<choice key="a" title="Published now">

Milestone 1 and the two under [When the value is published](#when-the-value-is-published): `Limits` in Rust and Python, the engine and the outcome functions taking it, the configuration file and the command line reading it. TypeScript inherits it.

</choice>

<choice key="b" title="Inside the crate, with the linear defaults measured and raised; published later">

Milestone 1: one value, its default and every check reading it, all crate-private; the constants stay published as today. A browser build can still carry its own default. Then the defaults of the methods whose cost grows in a line with their input (TF-IDF's sentences, RAKE's and YAKE's tokens) are measured at and above today's values and raised to what the measurement supports, each in its own pull request with the measurement recorded. The quadratic ones, TextRank's and clustering's, stay. A later API change proposal publishes the value when a caller asks for a different limit. The crate-private value is undone freely; a raised default is not, since lowering it again refuses documents that callers have come to summarise, which is what makes (b) costly to reverse. Decisions 2 to 7 describe that published value and apply only if and when it is published: nothing they describe is built under (b).

</choice>

<recommendation choice="b">

The measured gap is a default, not a missing setting. <claim id="tfidf-default-shared" basis="observed">TF-IDF's cap of 2,000 sentences is the number TextRank's holds, and its own documentation says it shares the value "but not the cost model" [domain.rs:75-77](../../src/domain.rs#L75-L77 "but not the cost model")</claim>: a method whose cost is linear carries the bound of one whose cost is quadratic, which is how a 1 MiB text is analysed and then refused a summary. A measured default closes that for every caller, with no new name. Publishing closes it only for the caller who finds the field and takes on the cost of the number.

Everything else (a) offers answers a caller nobody has met. The repository's issues hold no request for a different limit, and the server and browser cases are reasoned, not reported. Against that, (a) is six fields in Rust, Python, the configuration file and then TypeScript, a changed `Source` port, and cost figures nobody has measured, published as guidance for raising a cap. A public name can be added later and not taken back, and the shape a first real caller needs is not known: [decision 2](#decision-outcome-arrival) changed in review for that reason. (b) delivers everything matra itself needs (a per-build default, one place for every cap, checks that read a value) and keeps every new public name unwritten until a caller's case shapes it. It fits the rule that a capability waits for its consumer.

</recommendation>

<against>

The case for (a). The one thing a caller cannot do without matra is raise a cap, and under (b) no caller can do anything they cannot do today. A batch job that wants a TextRank summary of a book, or more than the new linear defaults allow, still has no route at all, and a server and a browser each restate matra's measures in their own code. The raise also moves the server the wrong way: every caller gets higher outcome costs by default, and under (b) none has a way to lower them. (b)'s raise waits on measurements that do not exist yet, so the gap stays open until they do, where a published field closes it the day it ships. The keyphrase refusal is not a shared default either: RAKE's cap is RAKE's own number, so raising it rests on the measurement alone. And (b) leaves EPR-0007 to publish the limits as constants in a fourth language, which a later proposal would then replace in four. Before 1.0 that replacement costs little, but it is a cost.

</against>

<ruling response="accept" date="2026-12-14">

The principal chose (b) in a working session: the value is not published and stays inside the crate. Claude's summary of its recommendations named this one ("don't publish"), and the principal answered "yeah recs sound good actually". Decisions 2 to 7 describe the published value, which is not being built, so they carry no ruling: each is deferred until a caller needs the value published, and is ruled on then.

</ruling>

</decision>

<decision id="outcome-arrival" title="2. Where do the outcome functions get their caps?" reversible="costly" depends="publish" grounds="document-is-data summarize-refused python-method-keyword">

<choice key="a" title="An argument on the `_with` forms">

`summarize_with(&doc, n, method, limits)`, the same for `keyphrases_with`, and a new `clusters_with(&doc, embedder, threshold, limits)`. The plain forms use the default. In Python, a `limits=` keyword on each function; in TypeScript, a field of each options object.

</choice>

<choice key="b" title="Recorded on the document">

The engine writes its limits into the document it returns, and the outcome functions read them there.

</choice>

<choice key="c" title="Fixed">

Only the engine's input cap is a setting; the outcome caps stay constants.

</choice>

<choice key="d" title="An options value on the `_with` forms">

Each `_with` form takes an options value where (a) adds an argument: `summarize_with(&doc, n, options)`, the same for `keyphrases_with`, and `clusters_with(&doc, embedder, threshold, options)`, each passed by value since each is `Copy`. There is one options type for each outcome, three in all, because each outcome's method is a different type and clustering has none. `n` and `threshold` stay where they are, as what the call asks for; the options hold how it is done. Working names, fixed when built. Each type is `#[non_exhaustive]` with a `Default`. The summary's and the keyphrases' hold the method and the limits as two fields, so a caller sets the one they mean and leaves the other at its default; clustering's holds the limits alone. The plain forms use the default of both. It is Rust's spelling of what Python's keywords and TypeScript's options object already are.

</choice>

<recommendation choice="d">

For the day the value is published; under [decision 1](#decision-publish)'s (b) nothing here is built.

(b) is the one a caller would least have to think about and the one that fails worst: a document is data from anywhere, so a document from a stranger would choose its own caps, and a resource bound would move from the process into its input. (c) leaves the measured gap open, since the refusals are the outcome caps', not the input cap's. (a) and (d) are both explicit, and under either a caller who forgets the limits is refused loudly by the default with the gate named, not served a wrong answer.

Between those two, (a) makes the method and the limits two required positions of one call. A Rust caller who wants only another method passes `Limits::default()`; a caller who wants only other limits has to name the default method, and stops following it if it changes; and `clusters_with` is a `_with` form with no method to select. (d) keeps the two independent, which is what the other languages already have: <claim id="python-method-keyword" basis="observed">Python's `method` is a keyword a caller may leave out [_core.pyi:437](../../python/matra/_core.pyi#L437 "method: SummaryMethodName | None = None")</claim>, and `limits=` would be a second one beside it. The next option after these two is then a field, not a changed signature in three languages.

</recommendation>

<against>

The value is set in two places, and the common mistake (raise the engine's caps, call `summarize`) costs a full analysis before the refusal: the 1 MiB run parsed for 66 seconds before TF-IDF refused it. That holds under (a) and (d) alike. (d) adds a public type for each outcome, changes `summarize_with` and `keyphrases_with` for every caller who passes a method today, and makes their commonest use, choosing a method, a value built and a field set where it is one argument now. Under (a) a caller who changes a cap named for a method already knows the method, so naming it costs nothing new, and no new type is written for a need no caller has reported.

</against>

</decision>

<decision id="tunable-set" title="3. Which bounds can a caller set?" reversible="costly" grounds="compression-is-content methodology-states constants-not-settings python-limits published-ruling">

<choice key="a" title="The six caps that refuse a call; the other five fixed and no longer public">

`Limits` holds the input cap and the five outcome caps. The metric bounds, the download cap and the configuration cap become crate-private, documented in the methodology and errors references.

</choice>

<choice key="b" title="The six caps; the other five fixed and still published">

As (a), with the five kept as public constants, in Rust and in a smaller `matra.limits`.

</choice>

<choice key="c" title="All eleven">

Every bound a field of `Limits`.

</choice>

<choice key="d" title="The six caps; the three metric thresholds fixed and still public; the two guards crate-private">

`Limits` holds the input cap and the five outcome caps. The fewest words for a readability grade and for a compression ratio, and the largest paragraph measured for compression, stay public constants, fixed, outside `Limits`. The download cap and the configuration cap become crate-private, documented in the errors reference.

</choice>

<recommendation choice="d">

The eleven bounds are three kinds, not two. A limit decides whether a call runs and never what it returns; the metric thresholds decide what a document says, so (c) breaks the one invariant that lets a document omit its limits. That much (a) already says. Where (a) goes wrong is in treating the other five alike.

The two guards have no caller: the download cap guards pinned bytes, and the configuration cap guards the file a setting would come from. Nobody sizes work by either, and (b) keeps both public for no use. The three thresholds are different. They are part of what a metric means, the methodology reference publishes each number as the metric's applicability, and a caller or a tool explaining why a paragraph's `readability_grade` is `None` needs the number that decided it. Under (a) that caller copies 11, 51 and 262,144 out of documentation, and the copies drift the first time one changes. (d) keeps them where a program can read them and keeps them out of `Limits`, so they stay fixed.

</recommendation>

<against>

<claim id="python-sizing-use" basis="observed">The use Python's module documents for a minimum, "skipping a paragraph too short to grade" before a call [limits.py:9](../../python/matra/limits.py#L9 "skipping a paragraph too short to grade")</claim>, does not work: the count is of parsed words, known only after the analysis. What is left is explaining a `None` afterwards, and a `None` already says the metric did not apply. Under (d) three public names stay for a need no caller has reported, where (a) leaves none, and Python keeps a module called `matra.limits` beside a class called `matra.Limits`, holding things that by this proposal's own definition are not limits. (a) is the smaller surface, and the methodology reference states each number for a reader who wants it.

</against>

</decision>

<decision id="cap-division" title="4. Is there one cap per method, or one per outcome?" reversible="costly" depends="tunable-set" grounds="cost-models error-shape">

<choice key="a" title="One per method">

`tfidf_sentences`, `textrank_sentences`, `rake_tokens`, `yake_tokens` and `cluster_sentences`, each named for the gate its error already names.

</choice>

<choice key="b" title="One per outcome">

`summary_sentences`, `keyphrase_tokens` and `cluster_sentences`, whatever method runs.

</choice>

<recommendation choice="a">

The methods' costs differ in kind, not degree: TF-IDF is linear in sentences and TextRank quadratic, so a summary cap raised for TF-IDF would raise TextRank's to the same number, and at ten times the sentences TextRank's matrix grows a hundredfold, from the estimated 32 MB to about 3.2 GB, where TF-IDF's working set grows tenfold. The error's `what` already names the method, so the field to raise is the one the refusal names. And only (a) lets each default later follow its own method's measured cost, which today's identical defaults do not.

</recommendation>

<against>

Four of the six names are algorithm names, against the rule that the API names use cases, not implementations. A caller of plain `summarize` never chose TF-IDF and has to learn that it is the default before raising its cap. (b) is three fields where (a) is five, and a caller who raises the summary cap to 20,000 sentences has asked for what TextRank at 20,000 sentences costs.

</against>

</decision>

<decision id="no-limit" title="5. Can a caller remove a cap?" reversible="yes" depends="publish" grounds="floor-bounded rss-one-mib rss-rate">

<choice key="a" title="No: every cap is a number, the same numbers in every language">

A field is a `u32` with no sentinel, so a gate always exists, and the domain is one set everywhere: the whole numbers from 0 to 4,294,967,295. A caller may write a very large number; nothing names "unbounded". Zero is in the domain, and [The number a cap may be](#the-number-a-cap-may-be) states exactly what it refuses at each gate.

</choice>

<choice key="b" title="Yes: a field may say none">

`Option<usize>`, or a named constant, meaning no cap.

</choice>

<choice key="c" title="No, and matra refuses a value above a ceiling">

Each cap has a highest value matra accepts.

</choice>

<recommendation choice="a">

The resilience floor's rule is a cap at every entry; (b) writes the opposite into the type and documents it as an option. An `Option` also reads two ways, "use the default" or "no cap", and a reader who takes the other reading is wrong about a safety bound. (c) would need a ceiling for each cap that is right for every machine, and the one measurement here is one machine.

The number is a `u32` and not a `usize`, because a `usize` is not one domain. It is 64 bits natively and 32 under `wasm32`; its native top is past what a TOML integer holds and past what a JavaScript number holds exactly; and it is the one value at which today's stdin read overflows. A `u32` is the same set on every target and in every language this value reaches, it is far past any cap a machine can honour (4 GiB of input, four billion sentences), and widening it to compare cannot overflow.

Zero stays in the domain, so that the domain is exactly the type. The fields are public, so a caller can write any `u32` into one, and a domain that left zero out would need either a field type that cannot hold it, which every caller would then construct by hand, or an `Engine::with_limits` that can fail. Both are a cost on every caller for a mistake the first call reports, by name, with `limit: 0` in the error.

</recommendation>

<against>

(a) does not stop a caller removing a cap: `u32::MAX` bytes of input is a cap no machine this runs on will reach, so (a) only makes the act less obvious to the next reader than a named "none" would. (c) is the only choice that actually enforces the floor, and Python's integer limit shows a careful project choosing a floor and an explicit "no limit" together. A zero written by mistake, in a configuration file most of all, is accepted when the value is built and refuses work only when a call is made; a domain starting at 1 would fail it at load. And the counts a cap is compared with are `usize`, so every gate converts, where a `usize` cap compares as it is.

</against>

</decision>

<decision id="provenance" title="6. Does a document record the limits it was made under?" reversible="yes" depends="tunable-set" grounds="compression-is-content document-is-data">

<choice key="a" title="No">

A limit decides only whether a call runs, which the invariant test holds, so two successful results under different limits are equal and record nothing that differs.

</choice>

<choice key="b" title="Yes">

`provenance` records the caps in force, as it records `n` and the method.

</choice>

<recommendation choice="a">

Provenance records what made a result what it is, so that a reader can tell two results apart. Limits make no result different: a run under other limits either gives the same bytes or no result. Recording them would make two equal documents compare unequal, against the determinism the conformance suite relies on, and would invite a reader to treat a recorded cap as a fact about the content.

</recommendation>

<against>

A reader trying to reproduce a run of a large document cannot tell from the document that it needs raised limits; they learn it from a refusal, and only after the parse it took to get there.

</against>

</decision>

<decision id="source-port" title="7. How does a source learn the engine's cap?" reversible="costly" depends="publish" grounds="source-contract file-source-const">

<choice key="a" title="`Source::read` takes it">

`read(&self, path, limit)`. The contract says a source that can learn a size first refuses above `limit`.

</choice>

<choice key="b" title="The engine builds its file source with the cap; the port is unchanged">

`with_limits` replaces the cap on the shipped file source when it is the engine's source. A caller's source is never told.

</choice>

<recommendation choice="a">

The contract already asks a source to refuse early; once the cap is the engine's, a source can only do that if the engine tells it, and the argument is the smallest way to tell it. (b) works only for the source matra ships, makes `with_limits` and `with_source` depend on the order they are called, and leaves the port's documentation naming a constant that no longer decides anything.

</recommendation>

<against>

<claim id="provider-freezes" basis="observed">The engine's own design notes that a provider interface "freezes once implemented" [lib.rs:296](../../src/lib.rs#L296 "freezes once implemented")</claim>, and every outside `Source` must change for an argument most of them ignore. (b) costs nothing outside the crate, and a caller's source that reads too much is still refused by the engine after it returns.

</against>

</decision>

What the owner should confirm or strike, collected from the claims above that stand on no grounds yet:

<assumptions />

## Future possibilities

- **A measured default for the WebAssembly build.** Milestone 3 measures the native defaults. With the value in place, the WebAssembly build can follow a measurement of its own, one line and its own pull request.
- **A flag for one run,** if a command-line caller asks for a cap that differs from their file's for a single command.
- **The field in the error's message.** Python's limit names its remedy in the error; `InputTooLarge`'s message could name the field to raise. It is text for a person, so it changes no contract.
- **A cap on time.** Every cap here is on size, and the 1 MiB run took 70 seconds. A server's real budget may be time; matra has no cancellation today.
