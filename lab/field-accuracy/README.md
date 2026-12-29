# Field accuracy: how often each fact matra returns is right

The [parser accuracy](../parser-accuracy/README.md) record scores the parse.
A caller of matra reads fields built from the parse: whether a sentence is
passive, what its negations are, which verb governs a clause. This record
scores those fields, one by one, against text annotated by people.

matra runs twice over the same text through its public surface: once on the
annotation of the parser being judged, once on the human annotation, handed
in by a replay parser (`Engine::with_parser`). Both documents come out of
the same matra code, so a field that differs differs because the parse does.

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
