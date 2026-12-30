# A permissively licensed parsing model: what is established, and the first run

The parsing model matra ships, `english-ewt-ud-2.5-191206`, is licensed CC
BY-NC-SA 4.0, so a parse made with it cannot go into commercial work. The
roadmap plans a model trained on the same treebank under terms that allow
that. Five have been trained, by the publisher's recipe: they
[parse about as well as the shipped model](#five-runs), and may find
negations slightly less well. None is shipped, and no licence has been
chosen. This page holds what was established before the runs, each fact beside the page it was read on, and then
[the first run](#the-first-run) and [the repeats](#five-runs), so the
proposal that adds a model can cite both.

Every quoted line was read at its address on 2026-11-29. None of this is
legal advice, and the licence a trained model is released under is the
owner's decision.

## The treebank allows it, and the model's publisher added the restriction

- UD English EWT is CC BY-SA 4.0, at release 2.5 and today. Its README
  carries the line "License: CC BY-SA 4.0" at both
  (<https://raw.githubusercontent.com/UniversalDependencies/UD_English-EWT/r2.5/README.md>,
  and the same path at `master`).
- Of the texts under the annotation the README says only: "Some parts are in
  the public domain. Portions may be © 2012 Google Inc., © 2011 Yahoo! Inc.,
  © 2012 Trustees of the University of Pennsylvania and/or © other original
  authors." On what terms those texts are passed on: not found.
- The non-commercial term comes from the model's publisher, not the data:
  "Universal Dependencies 2.5 Models are distributed under the CC BY-NC-SA
  licence. The models are based solely on Universal Dependencies 2.5
  treebanks." (<https://ufal.mff.cuni.cz/udpipe/1/models>). Why they chose
  it: not found on any page read.

## Which licence a trained model must take is not settled

Whether a model trained on share-alike data is itself bound by share-alike
is an open question, and this page does not answer it.

- Creative Commons, in "Using CC-licensed Works for AI Training" (2025,
  <https://creativecommons.org/wp-content/uploads/2025/05/Using-CC-licensed-Works-for-AI-Training.pdf>),
  says both that "there are many scenarios where compliance with CC license
  conditions is not required when using CC-licensed works for AI training",
  and, as its most cautious course: "When training data is subject to the
  ShareAlike condition, model outputs and the model itself, if shared
  publicly, should be made available under the same CC license as the
  original works when taking this conservative approach."
- Projects that publish a model trained on this treebank differ. Stanza's
  English model is marked `license: apache-2.0`
  (<https://huggingface.co/stanfordnlp/stanza-en>) and is trained on "EWT,
  GUM, GUMReddit, PUD, Pronouns"
  (<https://stanfordnlp.github.io/stanza/combined_models.html>). COMBO's is
  marked `license:cc-by-sa-4.0`
  (<https://huggingface.co/clarin-pl/combo-nlp-xlm-roberta-base-english-ewt-ud2.17>).
  UDPipe 2's models are CC BY-NC-SA, as UDPipe 1's are
  (<https://ufal.mff.cuni.cz/udpipe/2/models>). None of the three states its
  reasoning on a page that was read.

So there are two candidates: CC BY-SA 4.0, which follows the cautious course
and still allows commercial use, with the model itself staying share-alike;
or a permissive licence, as Stanza does.

## The publisher's recipe is public

The archive `udpipe-ud-2.5-191206-reproducible_training.zip` on the model's
record (<http://hdl.handle.net/11234/1-3131>; 165,501,278 bytes, SHA-256
`53f795c6305f98be4e0f1c412eef4104f13c5a314e8f103e5767e522bbfe9947`) holds
the training script and every parameter. Its README says "To train the
udpipe-ud-2.5-191206 models, at least UDPipe 1.2.1 is needed." The command,
from `models-ud-2.5/train.sh`:

```
./udpipe --train --tokenizer=`grep "^$lang " params_tokenizer | sed "s/^$lang //"` --tagger=`grep "^$lang " params_tagger | sed "s/^$lang //"` --parser=`grep "^$lang " params_parser | sed "s/^$lang //"` --heldout=../ud-2.5/$lang/$lang-ud-dev.conllu $lang/$lang.model ../ud-2.5/$lang/$lang-ud-train.conllu
```

The `en_ewt` lines of `params_tokenizer`, `params_tagger` and
`params_parser`, in that order:

```
dimension=64;epochs=100;segment_size=200;initialization_range=0.2;batch_size=50;learning_rate=0.005;learning_rate_final=0;dropout=0.3;early_stopping=1
models=2;templates_1=tagger;guesser_suffix_rules_1=10;guesser_enrich_dictionary_1=6;guesser_prefixes_max_1=0;use_lemma_1=0;use_xpostag_1=1;use_feats_1=1;provide_lemma_1=0;provide_xpostag_1=1;provide_feats_1=1;prune_features_1=0;templates_2=lemmatizer;guesser_suffix_rules_2=6;guesser_enrich_dictionary_2=4;guesser_prefixes_max_2=4;use_lemma_2=1;use_xpostag_2=0;use_feats_2=0;provide_lemma_2=1;provide_xpostag_2=0;provide_feats_2=0;prune_features_2=0
iterations=30;embedding_upostag=20;embedding_feats=20;embedding_xpostag=0;embedding_form=50;embedding_form_file=../ud-2.5-embeddings/en_ewt.skip.forms.50.vectors;embedding_lemma=0;embedding_deprel=20;learning_rate=0.01;learning_rate_final=0.001;l2=0.3;hidden_layer=200;batch_size=10;transition_system=projective;transition_oracle=dynamic;structured_interval=10
```

The one input beyond the treebank is the word vectors the parser line names,
and they are made from the treebank too: "we use word2vec with -cbow 0 -size
50 -window 10 -negative 5 -hs 0 -sample 1e-1 -threads 12 -binary 0 -iter 15
-min-count 2 options to pre-train on the UD data after converting it to the
horizontal format" (<https://ufal.mff.cuni.cz/udpipe/1/users-manual>). The
archive holds the vectors themselves, so they need not be made again:
`ud-2.5-embeddings/en_ewt.skip.forms.50.vectors`, 4,786,395 bytes.

After training, `train.sh` scores the model with UDPipe's own evaluator
(`./udpipe --accuracy --tokenize --tag --parse`, reading the gold `.conllu`),
which is not the method the baseline below uses.

## Other English treebanks

Each is the repository `UD_English-<name>` under
<https://github.com/UniversalDependencies>, read at `master`. The licence is
the README's own `License:` line, and it covers the annotation; whether the
repository holds the text is a separate fact, counted here from the word
form column of every `.conllu` file it has.

| Treebank | Licence | Files | Word forms |
|---|---|---|---|
| EWT | CC BY-SA 4.0 | train, dev, test | present |
| Atis | CC BY-SA 4.0 | train, dev, test | present |
| ESLSpok | CC BY-SA 4.0 | train, dev, test | present |
| PUD | CC BY-SA 3.0 | test only | present |
| Pronouns | CC BY-SA 4.0 | test only | present |
| CTeTex | CC BY-SA 4.0 | test only | present |
| ESL | CC BY-SA 4.0 | train, dev, test | absent: every form is `_` |
| GUMReddit | CC BY 4.0 | train, dev, test | absent: every form is `_` |
| UniDive | CC BY-SA 4.0 | no treebank file | none to count |

So beside EWT, only Atis and ESLSpok offer training data with its text
under a licence that allows commercial use. ESL and GUMReddit publish the
annotation alone and say so: "Due to FCE licensing restrictions, the
annotations are released without the text", and "This repository only
contains annotations, without the underlying textual data from Reddit".
Each carries a script (`merge.py`, `get_text.py`) that restores the text
from that source, on that source's terms, which were not read. On what
terms the texts under Atis and ESLSpok are passed on: not read either.

CC BY-NC-SA, so of no use here: GUM, LinES, ParTUT and GENTLE (4.0) and
PCEDT (3.0).

## What a trained model is judged against

The `plain` column of [`results.txt`](../parser-accuracy/results.txt), by
the same command. matra loads only the model whose digest it pins, so
scoring a candidate through matra needs a second pin, and that is a proposal
of its own under [Blueprints](../../blueprints/README.md).

The first run is the publisher's recipe on the release the shipped model was
trained on, UD 2.5, so that a difference from the baseline is meant to be
the training run and nothing else. A newer release of the treebank is a
second question, asked after the first is answered.

The published row is not the reference. The publisher's scores for the
shipped model come from the UDPipe of December 2019, whose sentence splitter
differs from the one matra runs (see
[parser accuracy](../parser-accuracy/README.md#result)). A trained model and
the baseline are scored by the same UDPipe, so the scoring version does not
enter the comparison. The training version does: the first run trained with
UDPipe 1.4.0, the publisher trained with 1.2.1 or later.

## The first run

Run by hand on 2026-11-30, and not yet a script in this directory. The
UDPipe 1.4.0 command line (`a0e72fc`), built from its source
(<https://github.com/ufal/udpipe>), ran the publisher's command above on the
UD 2.5 release's `en_ewt-ud-train.conllu`, with `en_ewt-ud-dev.conllu` as
the held-out file, the three `en_ewt` parameter lines as quoted and the
archive's vectors. The one change to those lines is that
`embedding_form_file` is an absolute path.

- UDPipe 1.4.0 accepted every parameter.
- Training took 6 hours 3 minutes on an Apple M1 Max (04:55 to 10:58 UTC).
- Each stage kept its best pass on the held-out file. The tokenizer stopped
  after 82 of its 100 epochs and kept epoch 51; the two tagger models kept
  iterations 15 and 9 of 20; the parser kept iteration 21 of 30.
- The model is 16,318,966 bytes, SHA-256
  `d4fa82eb5a4079ef197ec2ef32d4be10fd374a9339f9715f0c5025223e2ba14c`. The
  shipped model is 16,309,608 bytes. The trained model is not in this
  repository and is published nowhere.

Inputs, by SHA-256:

| File | SHA-256 |
|---|---|
| `en_ewt-ud-train.conllu` | `c923047728114b1fc876d9d83534da8b1aa7f8fe0c687b39c2696abb3c32f908` |
| `en_ewt-ud-dev.conllu` | `415e698131802a2fa760899de7dc618659f9e4a6184bc64bb07e5da992c6e180` |
| `en_ewt.skip.forms.50.vectors` | `233f722e3fee60382885376be763a58b1769441fa44758bb61e09d5dc2f85867` |

**Scores.** Both models were run by the same UDPipe 1.4.0 command line over
the release's test text (`udpipe --tokenize --tag --parse`), and each output
was scored against the gold file with the CoNLL 2018 script; the gold file,
the text and the script are the ones
[`run.sh`](../parser-accuracy/run.sh) pins. The shipped column equals the
`whole` column of [`results.txt`](../parser-accuracy/results.txt) to the
hundredth. F1 in percent:

| Metric | Shipped | Trained | Difference |
|---|---|---|---|
| Tokens | 98.90 | 98.97 | +0.07 |
| Sentences | 78.55 | 77.96 | -0.59 |
| Words | 98.90 | 98.97 | +0.07 |
| UPOS | 93.32 | 93.41 | +0.09 |
| XPOS | 92.79 | 92.87 | +0.08 |
| UFeats | 94.26 | 94.30 | +0.04 |
| AllTags | 91.36 | 91.42 | +0.06 |
| Lemmas | 95.45 | 95.52 | +0.07 |
| UAS | 80.45 | 80.59 | +0.14 |
| LAS | 77.25 | 77.49 | +0.24 |
| MLAS | 67.93 | 68.21 | +0.28 |
| BLEX | 69.81 | 70.14 | +0.33 |

The trained model is lower on sentence splitting and higher on everything
else. It finds 1,856 sentences where the shipped model finds 1,816 and the
gold file has 2,077: it splits more often, and a smaller share of its sentences
match the gold ones (precision 82.60 against 84.20), though it finds
slightly more of them (recall 73.81 against 73.62).

UDPipe's own evaluator, which the recipe calls, gives the trained model
Sentences 77.77, UAS 80.54 and LAS 77.46 on the test file from raw text; for
the shipped model on UDPipe 1.4.0 it gives 78.60, 80.41 and 77.22. By that
scorer the trained model is 0.83 lower on sentence splitting, the largest
difference either scorer finds, and 0.13 and 0.24 higher on UAS and LAS.

### Field by field

On 2026-12-29 the trained model's output was compared with the shipped
parser's on every field matra returns, by resampling the 316 test documents
for both at once ([method](../field-accuracy/README.md#comparing-two-parsers)):

    d=~/.cache/matra-lab/permissive-model/en_ewt-ud2.5-udpipe1.4.0-20261130
    lab/field-accuracy/run.sh $d/trained.test.conllu
    lab/field-accuracy/run.sh $d/trained.test.conllu $d/shipped.test.conllu

**The cut.** The trained output was made by the UDPipe command line over the
whole file (`whole`), while matra gives the parser one document at a time
(`plain`), so the first command mixes a change of model with a change of cut.
The second command removes that: its baseline is the shipped model's output
from the same command line and the same cut. Comparing the shipped model's two
cuts with each other shows what the cut does alone: no token or sentence field
is told apart, but the sentence boundary moves by 0.05, `passive` by 0.91,
and three rows for single relations and one document number are told apart.
The second command is the fair comparison of the models. Neither says what matra would return with the
trained model, since matra has not run it.

Change in F1, trained less shipped, with its 95% interval:

| Field | Same cut (`whole`) | Against matra's `plain` |
|---|---|---|
| sentence boundary | -0.60 (-2.02 to 0.75) | -0.65 (-2.12 to 0.80) |
| `head and dep` | +0.21 (-0.42 to 0.86) | +0.24 (-0.35 to 0.86) |
| `lemma` | +0.07 (-0.09 to 0.22) | +0.06 (-0.08 to 0.21) |
| `pos` | +0.09 (-0.06 to 0.24) | +0.11 (-0.04 to 0.27) |
| `negations` | -0.59 (-2.66 to 1.18) | -0.59 (-2.66 to 1.18) |
| `modals` | +0.25 (-0.76 to 1.42) | +0.25 (-0.76 to 1.42) |
| `passive` | -3.64 (-8.34 to 0.65) | -2.73 (-7.61 to 2.81) |
| `clausal_complements` | -0.06 (-4.43 to 4.35) | -0.24 (-4.78 to 3.96) |

- **No token field and no sentence field is told apart**, on either
  comparison, so the overall scores in the table above do not show that either
  model is better.
- Told apart on both: `NumType` (+3.10), the relation `parataxis` (+8.76 alone
  and +7.49 with its head, same cut) and `obl` (+1.92), all better. Told apart
  on one only: `ccomp` better and the error of `sentence_length_std` worse on
  the same cut, `discourse` with its head worse against `plain`. These are a
  few of the 104 rows with enough cases to judge, where some are expected by
  chance.
- `passive` is the one to watch. It is not shown worse, but the interval
  reaches a loss of 8 points. [Five runs](#five-runs) later, it is not a
  pattern.

By the acceptance [suggested there](../field-accuracy/README.md#what-acceptance-could-look-like),
this model would not pass yet: it has not been run through matra on the `plain`
cut, and the sentence boundary could be lower by 2 points, where the
suggestion allows 1.

**What this does not show.**

- Whether the trained model is good enough to ship. No threshold was set
  before the run, so the table is a measurement and not a passed test.
- How the trained model scores through matra. Its parse was made by the
  UDPipe command line on the `whole` cut, not the `plain` one a caller gets.
  matra derived the fields from that parse and did not run the model.

## Five runs

On 2026-12-30 the recipe was run five times at once, one thread each, to
separate the model from the luck of training. One run used the recipe's own
random seeds; four set both the tokenizer's and the parser's generator to
43, 44, 45 and 46, through a two-line change to UDPipe's source that reads
the seed from the environment. Everything else was as in the first run. The
five took 7 to 8 hours together.

**Training repeats exactly.** The run on the recipe's own seeds gave the first
run's model byte for byte (`d4fa82eb...`).

Here each of the 316 test documents is parsed on its own, as matra does it.
Made this way, the shipped model's parse equals matra's own in every token,
so this is the `plain` cut. F1 in percent:

| Field | Shipped | Recipe | 43 | 44 | 45 | 46 |
|---|---|---|---|---|---|---|
| `head and dep` | 77.04 | 77.26 | **78.05** | **77.86** | 77.55 | 77.20 |
| `head` | 80.41 | 80.54 | **81.32** | **81.24** | 80.85 | 80.47 |
| `pos` | 93.30 | 93.42 | 93.43 | **93.50** | 93.36 | 93.40 |
| `lemma` | 95.45 | 95.54 | 95.52 | **95.60** | 95.46 | 95.52 |
| sentence boundary | 78.60 | 77.77 | 79.06 | 77.70 | 77.81 | 78.43 |
| `passive` | 79.09 | 78.18 | 80.18 | 78.73 | 80.00 | 77.68 |
| `negations` | 92.90 | 92.31 | 91.19 | 92.28 | 92.90 | 92.13 |
| `modals` | 94.12 | 94.37 | 94.37 | 94.62 | 94.25 | 94.50 |

Bold is told apart from the shipped model by the
[document resampling](../field-accuracy/README.md#comparing-two-parsers).
In this table nothing is told apart as worse. Among the other rows `ccomp` is
better in all five runs, by 3.59 to 5.95, and four runs have one to three
rows that are worse, `mark` in two of them.

The development set, scored the same way, is a second reading. It is not
unseen: every run, the shipped model's by the same recipe, kept its best pass
on it. Change in F1 from the shipped model:

| Field, development set | Shipped | Recipe | 43 | 44 | 45 | 46 |
|---|---|---|---|---|---|---|
| `head and dep` | 77.71 | -0.36 | +0.12 | -0.19 | -0.18 | -0.49 |
| `pos` | 93.75 | -0.06 | -0.06 | **-0.10** | -0.10 | **-0.11** |
| sentence boundary | 82.48 | +0.10 | +0.17 | -0.25 | -0.86 | +0.17 |
| `passive` | 78.06 | -1.78 | -1.14 | +1.30 | -0.50 | +0.78 |
| `negations` | 90.58 | -1.20 | -0.62 | +0.22 | -2.00 | **-2.63** |
| `modals` | 93.24 | **-0.82** | 0.00 | -0.41 | +0.56 | +0.28 |
| `root_mood` | 84.05 | -0.42 | -1.10 | -0.97 | **-1.63** | **-1.49** |

- **The gain on the test set does not repeat.** `head and dep` is higher in
  all five runs on the test set, and lower in four of five here. `pos` and
  `root_mood` are lower in all five here, each told apart as worse twice;
  on the test set they are higher in five and in four. `ccomp` is higher in
  all five on both sets, told apart here only in 43.
- **`negations` is probably a small loss.** It is lower in eight of the ten
  comparisons, level in one and higher in one, and told apart as worse once.
- **The loss on `passive` was one run on one cut.** Across the ten it is
  higher in four and lower in six, never told apart.
- **The seed matters.** The five runs span 0.85 points on `head and dep` and
  2.5 on `passive` on the test set, so one run says little about a recipe.

**Which one would be kept.** Choosing by the test scores would inflate them,
so the rule is the highest development LAS from raw text, set before those
scores were read. The shipped model has 77.92 and the five, in the order of
the table, 77.55, 78.03, 77.73, 77.72 and 77.45. That is run 43, 16,318,664
bytes, SHA-256
`d011e09ebebff11e69ef3c4d979bd898bc5537e4d3e49ab5d0559d1b92e43077`. It is in
no repository and published nowhere.

It does not pass the suggested acceptance yet: it has not been run through
matra, and its sentence boundary could be lower by 1.35, where the suggestion
allows 1.

**To repeat it.** UDPipe 1.4.0 (`a0e72fc`) with these two lines changed, and
`UDPIPE_SEED` set for each run:

```
src/morphodita/tokenizer/gru_tokenizer_network_trainer.h:92
  mt19937 generator{getenv("UDPIPE_SEED") ? mt19937::result_type(atoi(getenv("UDPIPE_SEED"))) : mt19937::default_seed};
src/parsito/parser/parser_nn_trainer.cpp:36
  mt19937 generator(getenv("UDPIPE_SEED") ? atoi(getenv("UDPIPE_SEED")) : 42);
```

Then split the raw text at blank lines, parse each document as its own file,
join the output and pass it to `lab/field-accuracy/run.sh`.

## Not established

- Whether the trained model loads in matra. It loads in the UDPipe 1.4.0
  command line, and matra's binding compiles UDPipe 1.4.1-dev, so it is
  expected to. Not run: matra loads only the model whose digest it pins.
- Which licence the trained model is released under. That is the principal's
  decision.
