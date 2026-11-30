# A permissively licensed parsing model: what is established before training

The parsing model matra ships, `english-ewt-ud-2.5-191206`, is licensed CC
BY-NC-SA 4.0, so a parse made with it cannot go into commercial work. The
roadmap plans a model trained on the same treebank under terms that allow
that. Nothing has been trained yet. This page holds what is established
before the first run, each fact beside the page it was read on, so the run
starts from sources and the proposal that adds the model can cite them.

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

## Not established

- Whether the current UDPipe release, 1.4.0, accepts every parameter above.
  Not run.
- Whether a model it trains loads in matra. matra's binding compiles UDPipe
  1.4.1-dev, so it is expected to. Not run.
- How long training takes. The publisher gives no figure.

## What a trained model is judged against

The `plain` column of [`results.txt`](../parser-accuracy/results.txt), by
the same command. matra loads only the model whose digest it pins, so
scoring a candidate through matra needs a second pin, and that is a proposal
of its own under [Blueprints](../../blueprints/README.md).

The first run is the publisher's recipe on the release the shipped model was
trained on, UD 2.5, so that a difference from the baseline is the training
run and nothing else. A newer release of the treebank is a second question,
asked after the first is answered.

The published row is not the reference. The publisher's scores for the shipped model come
from the UDPipe of December 2019, whose sentence splitter differs from the
one matra runs (see [parser accuracy](../parser-accuracy/README.md#result)).
A trained model and the baseline are scored by the same UDPipe, so the
scoring version does not enter the comparison. The training version does:
the first run trains with UDPipe 1.4.0, the publisher trained with 1.2.1 or
later.
