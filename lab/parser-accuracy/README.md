# Parser accuracy: the shipped model on UD English EWT

How well the parsing model matra ships, `english-ewt-ud-2.5-191206`, scores
on the standard test set when matra runs it: raw text in through the public
surface (`Engine::new()`, `Input`, `analyze`), CoNLL-U out, scored by the
official CoNLL 2018 shared task script. The number exists so that a model
trained later (the roadmap's permissively licensed parsing model) can be
judged against it by the same method.

This file is the prediction and the method. One command, run from the
repository root, does the whole measurement and writes what it produced to
`results.txt` beside this file:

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
