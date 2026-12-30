# Lab

The Lab is where matra's evals and experiments live: measurements of how
well matra does what it claims, and trials of what it might do next, each
with the data and the method that produced it.

The first measurement is
[parser accuracy](https://github.com/mox-labs/matra/tree/main/lab/parser-accuracy),
how the parsing model matra ships scores on the UD English EWT test set when
matra runs it: a prediction, a method, the result and one command that
reruns it. Beside it,
[a permissively licensed parsing model](https://github.com/mox-labs/matra/tree/main/lab/permissive-model)
holds what was established before one was trained (the licences and the
publisher's training recipe) and five training runs, whose models parse about
as well as the shipped one and are not shipped. All are kept as plain files and are not yet set as cards on this page.

[Field accuracy](https://github.com/mox-labs/matra/tree/main/lab/field-accuracy)
asks the question a caller has: how often is each fact matra returns right.
It runs matra on its own parse and on the human one and compares every
field, from a token's lemma to a sentence's negations. The strongest are
a token's place in the text and punctuation, at 98 F1 or more; the weakest are tree depth and clausal complements,
both under 60.

The Lab sits apart from the documentation on purpose. The pages under Docs
describe what ships, and the records under Blueprints say what was decided
and why. An experiment is neither: it can fail, and a result it reports is
evidence for a decision rather than the decision itself. When an
experiment's result changes what matra does, the change goes through the
process in [Blueprints](../blueprints/README.md), and the experiment is
cited there.

Each experiment will be set as a card: the hypothesis and its prediction,
recorded with the day and the commit before the run; the result in words,
with its interval stated as a sentence; every run as a dot, never a bare
mean; the method; what the result does not show; and the inputs, licences,
matra version and model digests that produced it. The card's syntax and the
research behind it are in the docsite's
[README](../site/README.md#the-blueprints-components).
