# Field accuracy: how often each fact matra returns is right

The [parser accuracy](../parser-accuracy/README.md) record scores the parse.
A caller of matra reads fields built from the parse: whether a sentence is
passive, what its negations are, which verb governs a clause. This record
scores those fields, one by one, against text annotated by people.

matra runs twice over the same text through its public surface: once on the
annotation of the parser being judged, once on the human annotation, handed
in by a replay parser (`Engine::with_parser`). Both documents come out of
the same matra code, so a field that differs differs because the parse does.

This file is the prediction, the method and the result. One command, run
from the repository root, writes [`results.txt`](results.txt). Given a
CoNLL-U file over the same text, it prints how that parse
[differs from the shipped one](#comparing-two-parsers) and then its scores:

    lab/field-accuracy/run.sh
    lab/field-accuracy/run.sh PARSE.conllu
    lab/field-accuracy/run.sh PARSE.conllu BASELINE.conllu

## Prediction

Recorded 2026-12-29, before the first scoring run on the test set and before
the code that does it was written. The figures in `parser-accuracy/results.txt`
were known, and nothing about the derived fields was.

**What counts as a match**, since the predictions depend on it. A fact is a
value at a place in the text. It is right when the other side has the same
value at the same bytes; a fact about several tokens (a negation and the
word it attaches to) is right when every one is. Every fact on either side is
counted, so a fact in a sentence whose boundary moved is still looked for by
the place of its tokens. A fact about a whole sentence (passive, tree depth)
has the sentence as its place, so it is wrong on both sides when the boundary
moved. All figures are F1 in percent.

1. The figures that the CoNLL 2018 scorer also computes agree with it to the
   last count: tokens 98.90, sentences 78.60, pos 93.30, xpos 92.77, lemma
   95.45, head 80.41, and head with the relation 77.22. A difference would
   mean the alignment is wrong.
2. `features`, the whole map, is at or just below the scorer's 94.27, since
   the scorer drops features outside the universal list and matra keeps them.
   By name, those carried by closed classes (`Definite`, `PronType`, `Poss`)
   are above 95. `Mood`, `Tense`, `VerbForm` and `Voice` need the right
   reading of an open-class verb and are lower, `Voice` lowest, 75 to 88.
3. `dep`, the relation alone, 84 to 89: above head and relation together,
   because a wrong head often keeps its label. `det`, `case` and `aux` are
   above 93; `parataxis`, `appos`, `list` and `vocative` are below 60.
4. `is_punct`, 96 to 99: a closed set of forms.
5. `modals`, 87 to 94, and `negations`, 77 to 88, each as a whole record. The
   cue is a closed set of lemmas and is found above 94 in both; what is lost
   is the word it attaches to, which is nearer and plainer for a modal.
6. `clausal_complements`, 52 to 66 as a whole record, and 60 to 72 when the
   subject is ignored. Choosing between `ccomp`, `xcomp`, `parataxis` and
   `advcl` is where parsers of this kind are weak, and a record is wrong when
   any one of three tokens is.
7. `root_adverbials`, 58 to 72, and `root_mood`, 70 to 80. Both need the right
   root, and a moved boundary changes the root of at least one sentence.
8. `passive`, 62 to 74, mostly lost to boundaries: among sentences whose
   boundary agrees, 84 to 92.
9. `tree_depth`, 40 to 52: one wrong attachment on the longest path changes
   it. Among sentences whose boundary agrees, 52 to 66 percent are exact.
10. `hearst_pairs`: too few in the human annotation to judge, under 50.
11. Of the document metrics, `total_words` and `vocabulary_ttr` are nearly
    right (mean error under 1 percent of the mean value).
    `mean_sentence_length` is too high on average, because the parser finds
    1,816 sentences where people marked 2,077. The paragraph metrics
    (`readability_grade`, `lexical_density`, `compression_ratio`) read the text and not the parse,
    and do not differ except where the word count gates them.
12. The weakest field with enough cases is `tree_depth`, then
    `clausal_complements`. The strongest are `is_punct`, `pos` and `lemma`.

**An independent check, for `modals` only.** The gold treebank says whether
the parse is right, not whether matra's rule is. A rule can be checked
against the treebank only through a column the rule does not read. For
`modals` there is one: the rule reads the lemma, the relation and `pos`, and
the tag `MD` in `xpos` was given to modals by the annotators. On the human
parse I expect the rule to agree with `MD` at 97 or above.

## Method

- **Data.** The gold file, its raw text and the CoNLL 2018 scorer are the
  ones [parser accuracy](../parser-accuracy/README.md) pins, through its
  `fetch.sh`: 316 documents, 2,077 sentences, 25,096 tokens. No development
  set was on the machine, so the code was written against small hand-made
  cases (the tests in `examples/field_accuracy.rs`) and then run on the test
  set. It was later rewritten to compare two parsers, and gives the same
  scores, apart from `negations`, whose rule changed (see the result).
- **Two documents.** `examples/field_accuracy.rs` gives each of the 316 texts
  to `Engine::analyze` under both parsers. The judged parse is the shipped
  parser's, or any CoNLL-U file. The replay is checked on every default run:
  the shipped parser run directly, and its own CoNLL-U replayed, must give
  the same report.
- **Matching** is as stated in the prediction. In the tables, *same boundary*
  rows count only sentences both sides have, and stand beside the row that
  counts them all. *cue only*, *auxiliary only*, *subject ignored* and
  *pattern and heads* score part of a record; the plain row needs all of it,
  lemmas included.
- **Agreement with the official scorer.** `run.sh` runs both and stops unless
  the gold, predicted and matched counts are equal for tokens, sentences,
  pos, xpos, features, lemma, head, and head with relation. Two definitions
  differ, so those rows are computed twice: the scorer drops features outside
  the universal list and relation subtypes (`nmod:poss` is `nmod`), and
  matra's fields keep both.
- **Intervals** are 95%, from 1,000 resamplings of the 316 documents with a
  fixed seed. A row with fewer than 50 human cases is marked `few` and is not
  judged, whatever its interval: for a handful of cases in a handful of
  documents the interval is not to be trusted either.
- **Numbers** reported per document (`mean_sentence_length` and the like) are
  scored by the size of the error, the predicted value less the human one.

A run takes about 20 seconds once the example is built.

## Result

Measured on matra 0.4.0 with its shipped model; the commit is in
`results.txt`, with every field, every feature name and every relation. The
first run found a gap in the rule for `negations`, described below, which has
since been closed. The table and `results.txt` are from after that; only the
two `negations` rows changed.

| Field | Human cases | Precision | Recall | F1 | 95% interval |
|---|---|---|---|---|---|
| `is_punct` | 3,106 | 98.52 | 98.36 | 98.44 | 97.86 to 98.98 |
| `lemma` | 25,096 | 95.49 | 95.41 | 95.45 | 94.93 to 95.96 |
| `features` | 25,096 | 94.21 | 94.13 | 94.17 | 93.59 to 94.63 |
| `modals` | 400 | 94.24 | 94.00 | 94.12 | 91.54 to 96.57 |
| `pos` | 25,096 | 93.34 | 93.26 | 93.30 | 92.61 to 93.89 |
| `negations` | 259 | 92.37 | 93.44 | 92.90 | 89.30 to 96.12 |
| `xpos` | 25,096 | 92.81 | 92.73 | 92.77 | 92.08 to 93.34 |
| `dep` | 25,096 | 86.09 | 86.01 | 86.05 | 84.77 to 87.03 |
| `root_mood` | 1,075 | 85.85 | 81.86 | 83.81 | 81.64 to 85.74 |
| `root_adverbials` | 518 | 81.93 | 80.50 | 81.21 | 77.73 to 84.28 |
| `head` | 25,096 | 80.45 | 80.38 | 80.41 | 78.55 to 81.87 |
| `passive` | 109 | 78.38 | 79.82 | 79.09 | 71.72 to 85.96 |
| sentence boundary | 2,077 | 84.25 | 73.66 | 78.60 | 74.77 to 82.22 |
| `clausal_complements` | 206 | 51.14 | 65.53 | 57.45 | 50.23 to 63.64 |
| `tree_depth` | 2,077 | 59.47 | 52.00 | 55.48 | 52.36 to 58.51 |
| `hearst_pairs` | 12 | | | too few to judge | |

Read with it:

- `tree_depth` and `clausal_complements` are the weakest, and their intervals
  overlap, so which is weaker is not settled. About half of the clausal
  complements matra reports are not in the human parse as reported.
- Where the boundary agrees, `tree_depth` is exact for 70.59% of sentences
  and `passive` scores 89.69.
- The number of a document that is most wrong is `mean_sentence_length`: 1.21
  words too long on average, against a mean of 10.43. `total_words` is off by
  0.41 words in 69.59, and `vocabulary_ttr` by 0.0061 in 0.7923. These
  documents are short, and errors on long ones may differ.

Against the prediction:

1. Holds. All eight counts are the official scorer's, and the parse is byte
   for byte the `plain` one in `parser-accuracy/results.txt`, whose figures
   the prediction quoted.
2. Holds except for `Voice`, which is lowest, as predicted, but at 67.37 and
   not 75 to 88. The annotation is the likely cause: it gives `Voice=Pass` to
   78 of the 115 words that have a passive auxiliary, and the parser gives it
   to 112 words.
3. Holds. `vocative` is below 60 too, on too few cases to count.
4. Holds, at 98.44.
5. Fails: I expected too little of both. `modals` is 94.12, just above the range, and
   `negations` 92.84 (257 cases, before the rule changed), well above 77 to 88. The cue is found above 98 in both,
   as predicted, and with it the word it attaches to is right about 95 times
   in 100.
6. Holds: 57.45, and 63.83 with the subject ignored.
7. Fails: `root_adverbials` is 81.21 and `root_mood` 83.81, both above their
   ranges.
8. Fails: `passive` is 79.09, above 62 to 74. It is 89.69 where the boundary
   agrees, as predicted. "Mostly lost to boundaries" barely holds: of 22
   passive sentences missed, 12 had a moved boundary.
9. Fails: `tree_depth` is 55.48, above 40 to 52, and 70.59 where the boundary
   agrees, above 52 to 66.
10. Holds: 12 cases.
11. Holds. `readability_grade` and `compression_ratio` are each present on one
    side only in one document, which is the word count gate.
12. Half holds: the two weakest are as named. `pos` is not among the three
    strongest in the table, which are `is_punct`, `lemma` and `features`.
    A token's `span`, not in the table, is above them at 98.90.

Every miss on a derived field was in one direction: the fields are better than
the overall attachment score suggested. I had reasoned from the average
word. The attachments these fields read are easier than the average: `aux`
scores 94.51 with its head and `aux:pass` 88.24, against 77.04 for all
relations.

**The independent check.** On the human parse, matra's rule for modals finds
exactly the 400 tokens the annotators tagged `MD`. That is weaker than it
looks: the rule's word list was drawn up from what the treebank's model tags
`MD`, so it shows that the list is complete on this text, not that the class
is the right one. The same check was looked at for the other two and dropped:

- `passive`: all 78 words marked `Voice=Pass` in the human annotation have an
  `aux:pass` child, and none lacks one. The feature follows the relation the
  rule reads, so agreement would say nothing.
- `negations`: this version of the treebank has no `Polarity` feature.

**One gap in a rule.** Looking at those columns showed that `neither` in
"neither X nor Y" is annotated `cc:preconj`, which the rule for `negations`
did not list, so matra missed it under either parse. "Please note that
neither the e-mail address nor name of the sender have been verified." is one
of two cases in the test set. No score showed it, since both sides missed it
alike. The rule lists that relation now, and finds both cases under both
parses.

## Comparing two parsers

Two parsers read the same documents, and a hard document is hard for both. So
the comparison resamples the documents once per draw, scores both parsers on
that draw and keeps the difference in F1. The draws are the ones used above.
Each field gets the change, its 95% interval and a word:

- **better** or **worse**: the whole interval is on one side of zero.
- **not told apart**: it is not. This is not a finding that the two are equal,
  and the interval says how large a loss could be hidden in it.

The document numbers are compared the same way on the mean size of their
error, where less is better. A document where a parser gives no value is left
out of that parser's mean only, so the two means can differ by a document or
two. The same-boundary rows are left out, since each
parser has its own sentences there. A row marked `few` is not to be judged.
A parser compared with itself gives zero in every row, and a test holds that.

Two things the interval does not cover. It covers the choice of documents and
not the luck of a training run: a second run of the same recipe could move a
score too. And with 25 or so fields in the main tables, one shown better or
worse by chance alone is not a surprise, so one verdict just clear of zero is
weaker than several that agree.

### What acceptance could look like

A suggestion for the principal, not a decision, and written before the first
comparison was run. The scores of the one trained model were already known.
A candidate replaces the shipped model when:

1. It is run through matra on the `plain` cut, as a caller runs it, and
   compared with the shipped model on this test set. Choosing between
   candidates is done on the development set, so that the test set is read
   once per release and not tuned to.
2. No field in the first two tables is shown worse.
3. The fields that matter most are not merely "not told apart": the low end of
   their interval is no lower than -1 point. These are the sentence boundary
   and `head and dep`, which every derived field rests on, and `lemma` and
   `pos`, which the vocabulary measures and the word lists of `negations` and
   `modals` read.
4. For `negations`, `modals`, `passive` and `clausal_complements` a loss
   matters as much, since a caller reads them as statements about the text. But
   they have 100 to 400 cases here and the interval will often be wider than a
   point, so the rule is only that none is shown worse, and the low end is
   written down for whoever decides.
5. `xpos`, `tree_depth`, `hearst_pairs` and the rows for single features and
   relations explain a result and do not decide it.

The first use of it, on the one trained model, is in the
[permissive model](../permissive-model/README.md#field-by-field) record.

## What this does not show

- **Whether matra's rules are right.** The treebank marks parses, not matra's
  fields. The human side of each derived field is matra's own rule applied to
  a human parse, so a wrong rule is wrong on both sides and scores as
  agreement, as `neither` did. Whether what matra calls a clausal complement
  is what a linguist would mark needs people to mark the fields themselves.
- **Other text.** The model was trained on the training part of this same
  treebank: English web text of a few kinds, in short documents. Text unlike
  it will likely score lower, by an amount not measured.
- **Anything about the `few` rows**, `hearst_pairs` first among them.
- **That two parsers differ**, by laying two result tables side by side. The
  intervals there are for one parser each. Use the comparison above.
- **The outcome functions.** Summaries, keyphrases and clusters are not
  scored.
- **Why** a field is wrong, or which errors a caller would mind most.
