# Parser accuracy: the shipped model on UD English EWT

How well the parsing model matra ships, `english-ewt-ud-2.5-191206`, scores
on the standard test set when matra runs it: raw text in through the public
surface (`Engine::new()`, `Input`, `analyze`), CoNLL-U out, scored by the
official CoNLL 2018 shared task script. The number exists so that a model
trained later (the roadmap's permissively licensed parsing model) can be
judged against it by the same method.

This file is the prediction, the method and the result. One command, run
from the repository root, does the whole measurement and writes what it
produced to `results.txt` beside this file:

    lab/parser-accuracy/run.sh

## Prediction

Recorded 2026-11-29, before the first scoring run, and committed before
`run.sh` existed.

**What the publisher reports.** UFAL publishes the accuracy of this exact
model on this test set, in the Model Performance table of the Universal
Dependencies 2.5 models
(<https://ufal.mff.cuni.cz/udpipe/1/models#universal_dependencies_25_models_performance>;
the section names 191206 as the latest version). The raw text row, quoted:

| Treebank | Mode | Words | Sents | UPOS | XPOS | UFeats | AllTags | Lemma | UAS | LAS | MLAS | BLEX |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| English-EWT | Raw text | 98.9% | 77.4% | 93.3% | 92.8% | 94.2% | 91.3% | 95.5% | 80.2% | 77.0% | 67.7% | 69.5% |

The table has no Tokens column. The page describes the setting as "using
raw text only", measured "on the testing portion of the data".

**What I expect from matra.** The gold test text has no multiword tokens
and no `# newpar` marks, so its raw text (`en_ewt-ud-test.txt`) is one
paragraph per document: 316 paragraphs separated by blank lines, each
wrapped at about 80 characters. matra's plain text reader cuts at blank
lines, so in the `plain` mode matra hands the parser each document whole,
which is what UDPipe's own tokenizer sees when given the file, since a blank
line ends a paragraph and a sentence there too (inferred from the UDPipe
manual, which processes input in blocks ending at an empty line because
such a block is "guaranteed to contain whole sentences").

1. `plain` (matra's plain text reader, the way a caller would run a text
   file): every metric the table publishes rounds to the published figure.
   Tokens equals Words, because neither side has multiword tokens. Two
   things could move a figure: the published numbers were presumably made
   with UDPipe 1.2 (the page says only that the models work in 1.2 and
   later), while matra's binding compiles UDPipe 1.4.1-dev, whose changelog fixes
   newline handling after URLs and e-mail addresses (1.3.0) and a char
   signedness error on aarch64, the architecture this runs on; and the
   published figures are rounded to a tenth. I expect neither to move a
   figure by more than 0.2 points. A difference larger than that on any
   metric is the finding, to be explained rather than tuned away.
2. `whole` (the whole file as one paragraph, so UDPipe sees it in one call,
   as the published evaluation did): the same scores as `plain`, within
   0.05 points. A difference would mean the tokenizer reads context across
   a blank line.
3. `lines` (every line of the file its own paragraph): sentences cannot
   span the file's wrapping, so Sentences falls far below 77.4, to under
   60, and UAS and LAS fall by at least 2 points; Tokens and Words stay
   within 0.3 points of `plain`.
4. Two runs of the same mode write byte-identical CoNLL-U.

## Method

- **Gold.** `en_ewt-ud-test.conllu` from UD_English-EWT at tag `r2.5`
  (commit `d66085c1146283328dd503e6cc8da64d72149131`), fetched by that
  commit and checked against a recorded SHA-256. The repository at that tag
  holds no `.txt`: the release builds it with `conllu_to_text.pl` from the
  UD tools at tag `r2.5` (commit `cb47733ddc2aece67c0c958a67def635193ef9b6`),
  so `run.sh` regenerates it that way and checks the result against the
  SHA-256 of the `.txt` inside the official release archive
  (`ud-treebanks-v2.5.tgz`, <http://hdl.handle.net/11234/1-3105>). That
  match, and the match of the archive's `.conllu` with the one fetched by
  commit, were checked once against the 355 MB archive; the digests are in
  `run.sh`. The treebank is CC BY-SA 4.0 and is not committed.
- **System.** `examples/parse_to_conllu.rs` reads the text, cuts it by the
  mode, runs `Engine::new()` and `analyze`, and writes every sentence matra
  returns as CoNLL-U, each column as matra holds it. The model is the one
  `Engine::new()` provisions and verifies; its digest is read back from
  `provenance.parser`.
- **Scorer.** `conll18_ud_eval.py`, version 1.2, the CoNLL 2018 shared task
  release (`ufal/conll2018` commit
  `37bc4d70bf415f188dc82a2e2600a38971d1137c`), fetched by that commit and
  checked against a recorded SHA-256, run with `python3 -I`.
- **Downloads** go to a cache outside the repository (`$MATRA_LAB_CACHE`,
  default `~/.cache/matra-lab`), each in its own directory, and are
  verified before use.

## Result

Run at commit `2109c5cfbd4d77e9e9f6bb2e3ba35dda82674dcd`, which is on
`main`; every number and digest is in [`results.txt`](results.txt). F1 in
percent:

| Metric | Published | plain | whole | lines |
|---|---|---|---|---|
| Tokens | - | 98.90 | 98.90 | 98.89 |
| Sentences | 77.4 | 78.60 | 78.55 | 29.50 |
| Words | 98.9 | 98.90 | 98.90 | 98.89 |
| UPOS | 93.3 | 93.30 | 93.32 | 92.74 |
| XPOS | 92.8 | 92.77 | 92.79 | 92.13 |
| UFeats | 94.2 | 94.27 | 94.26 | 93.51 |
| AllTags | 91.3 | 91.34 | 91.36 | 90.40 |
| Lemmas | 95.5 | 95.45 | 95.45 | 95.31 |
| UAS | 80.2 | 80.41 | 80.45 | 68.43 |
| LAS | 77.0 | 77.22 | 77.25 | 65.65 |
| MLAS | 67.7 | 67.89 | 67.93 | 57.50 |
| BLEX | 69.5 | 69.76 | 69.81 | 60.15 |

Against the prediction:

1. `plain`: the prediction fails. Tokens equals Words, and Words, UPOS,
   XPOS and AllTags round to the published figures; Lemmas, at 95.45, sits
   on the rounding edge of the published 95.5. Six metrics do not round to
   them, all of them higher: Sentences by 1.20 points, BLEX by 0.26, LAS by
   0.22, UAS by 0.21, MLAS by 0.19 and UFeats by 0.07. Four of the six pass
   the 0.2 points the prediction allowed: Sentences, BLEX, LAS and UAS.
2. `whole`: within 0.05 points of `plain` on every metric, as predicted,
   but not identical. One call over the whole file finds the same number of
   sentences, 1,816, with some boundaries in other places, and three more
   tokens, 25,078 against 25,075, so the tokenizer does read some context
   across a blank line.
3. `lines`: as predicted. Sentences falls to 29.50, UAS by 11.98 points and
   LAS by 11.57, Tokens and Words by 0.01.
4. As predicted. Two runs of each mode wrote byte-identical CoNLL-U, and two
   runs of `run.sh` at this commit wrote byte-identical `results.txt`.

**Why the scores are above the published row: the UDPipe version.** The
published row is what the UDPipe of December 2019 does with this model, and
matra runs UDPipe 1.4.1-dev. The UDPipe command line was built from its
source (<https://github.com/ufal/udpipe>) at two commits and run on the
shipped model over the release's text file (`udpipe --tokenize --tag
--parse`), its output scored with the same CoNLL 2018 script. The first
commit, `413ea85`, is the last one made before 2019-12-06, the date in the
model's name, and reports itself as 1.2.1-devel; the second, `a0e72fc`, is
the 1.4.0 release. Run by hand on 2026-11-29, and not part of `run.sh`:

| Metric | Published | 1.2.1-devel (`413ea85`) | 1.4.0 (`a0e72fc`) | `whole` |
|---|---|---|---|---|
| Sentences | 77.4 | 77.40 | 78.55 | 78.55 |
| Words | 98.9 | 98.90 | 98.90 | 98.90 |
| UPOS | 93.3 | 93.26 | 93.32 | 93.32 |
| XPOS | 92.8 | 92.75 | 92.79 | 92.79 |
| UFeats | 94.2 | 94.23 | 94.26 | 94.26 |
| AllTags | 91.3 | 91.30 | 91.36 | 91.36 |
| Lemmas | 95.5 | 95.45 | 95.45 | 95.45 |
| UAS | 80.2 | 80.22 | 80.45 | 80.45 |
| LAS | 77.0 | 77.03 | 77.25 | 77.25 |
| MLAS | 67.7 | 67.67 | 67.93 | 67.93 |
| BLEX | 69.5 | 69.54 | 69.81 | 69.81 |

- The December 2019 build reproduces the published row: every figure
  rounds to it, XPOS and Lemmas from the rounding edge. Which build the
  publisher ran is not stated on any page read; the archive asks for "at
  least UDPipe 1.2.1".
- UDPipe 1.4.0 gives the `whole` column to the hundredth, so matra's
  binding does what the UDPipe 1.4.0 command line does, and the difference
  from the published row is not matra's.
- The sentence splitter is what changed. On this file the 2019 build finds
  1,773 sentences and 1.4.0 finds 1,816, with 25,078 tokens in both. The
  change lies between `413ea85` and the 1.3.0 release (`14a5ba7`), whose
  output is byte-identical to 1.4.0's; which commit makes it was not
  looked for. The 1.2.0 release (`3fd3a2c`) finds 1,774 and scores
  Sentences 77.49.

An earlier version of this record inferred that the published table was
made by UDPipe's own evaluator, which the archive's `train.sh` calls
(`./udpipe --accuracy --tokenize --tag --parse`, reading the gold file).
That inference was wrong. That evaluator prints no MLAS or BLEX, which the
published table has, and on UDPipe 1.4.0 it gives the `plain` column's
figures (Sentences 78.60, UAS 80.41, LAS 77.22), not lower ones; on
`413ea85`, and on 1.2.0, it gives Sentences 77.93, UAS 80.26 and LAS
77.08, which are not the published ones. The two scorers differ only on
UFeats and AllTags, by about 0.1 points.

The text file is not the cause either: the archive's own copy of
`conllu_to_text.pl`, run with `--language=en_ewt` on the gold file as the
archive's `get.sh` does, writes a file with the same SHA-256 as the one
`run.sh` checks. Two earlier probes, run by hand and not part of `run.sh`,
ruled out two other causes:

- The file's line wrapping does not matter. Joining each paragraph's lines
  with a space (`perl -0777 -pe 's/([^\n]) *\n(?=[^\n])/$1 /g'`) and
  parsing in the `plain` mode gives the same thirteen scores to the
  hundredth.
- Hiding the document boundaries does not reproduce the published figure.
  Collapsing every blank line to one newline (`perl -0777 -pe
  's/\n\n+/\n/g'`) and parsing in the `whole` mode gives Sentences 74.05
  and LAS 76.57, below the published row and not on it.

For judging a trained model, the reference is the `plain` column of
`results.txt` measured by this script, not the published row: it is what
matra does today, by the method a candidate will be scored with.
