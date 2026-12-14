# EPR-0009: How a proposal converges

- Feature Name: `proposal_convergence`
- Start Date: 2026-12-14
- Pinned at: `5682304026bb7e4b6325401cd74f5b876b9592cd`
- Proposal PR: [#219](https://github.com/mox-labs/matra/pull/219)
- Tracking issue: [#220](https://github.com/mox-labs/matra/issues/220)
- Status: accepted

## Summary

Today one person rules on every decision in a proposal. This proposal keeps with the maintainer the decisions that cannot be cheaply undone or face outward, and lets the rest settle when independent reviews agree. It also bounds review, the size of what the maintainer reads, and what acceptance covers.

<pragmatics>

<ask>

Rule on the three decisions under [Unresolved questions](#unresolved-questions), then accept by merging the status change.

</ask>

<will>

On acceptance, change the sentences listed under [Reference-level explanation](#reference-level-explanation) in one pull request: the first milestone.

</will>

<needs>

Your ruling on decision 1 first.

</needs>

<wont>

Edit the process files, build tooling, or treat any decision as delegated while this is `proposed`.

</wont>

<silence>

Nothing changes: every decision stays yours, and EPR-0007 and EPR-0008 wait.

</silence>

</pragmatics>

## Motivation

EPR-0007 and EPR-0008 stand at 100 KB and 68 KB on [#216](https://github.com/mox-labs/matra/pull/216), with fifteen decisions. Three rounds of independent design review each found more than the last: eleven decisions came out the same every round, two flipped, and the findings never stopped. The sessions that ran the reviews report those tallies; no proposal records them. The maintainer has said the volume exceeds what they can review.

## Guide-level explanation

1. **Two kinds of decision.** A decision is the maintainer's when it cannot be cheaply undone or faces outward: a published name, a change to the repository's structure, a licence, what a release contains, and the order of work between proposals. Every other decision is delegated: before 1.0 it can be changed when building proves it wrong.
2. **How a delegated decision settles.** Two independent design reviews pick the same choice, at least one by a model from another vendor than the author's, and every fact about the code it rests on has been checked against `main`. The proposal records each review's date and choice. A decision the reviews split on is a close call: it goes to the maintainer as one paragraph, or, unanswered, takes the choice cheaper to undo and is marked so. Anyone may reopen a delegated decision with new evidence, such as a measurement.
3. **When review stops.** At most two review rounds per revision. Findings about wording or missed sites that survive the second go to the tracking issue, for the milestone that touches them.
4. **A size rule.** A proposal opens with a decision sheet the maintainer can read in one sitting: the summary, the maintainer's decisions, each with a recommendation and the best case against it, and the first milestone. It fits one page; the rest is reference that agents maintain and checks enforce.
5. **Acceptance in steps.** Acceptance may name milestones. Those resting on no open decision can be accepted alone; later ones when their decisions are made, with measurements where a decision waited on one.
6. **What stays with the maintainer.** Accepting scope, the maintainer's decisions, and approving a release. Trust in the rest comes from the gates (the conformance and parity suite, the boundary checks, the docsite floor) and from review, not from one person reading every line.

## Reference-level explanation

The existing `reversible` attribute carries the kind; no new attribute is needed. [site/README.md:801](../../site/README.md#L801 "(required: `yes`, `costly` or `no`") defines it as how readily the recommended choice can be undone: `yes` is delegated, `costly` and `no` are the maintainer's. Review, not the build, holds one condition: a decision of rule 1's five kinds is never marked `yes`.

A `<ruling>` is the maintainer's answer, so a settled delegated decision keeps its reviews as prose and still shows as open in the queue.

The sheet is the Summary, the pragmatics block, which names the first milestone, and the maintainer's decisions where they sit now.

On acceptance these change, and the template with them. The quotes are exact; their word for the maintainer's role is being replaced separately.

- "Only the owner accepts a decision." ([CONTRIBUTING.md:125](../../CONTRIBUTING.md#L125 "Only the owner accepts a decision."), [CLAUDE.md:83](../../CLAUDE.md#L83 "Only the owner accepts a decision.")) narrows to the maintainer's decisions, as does [CONTRIBUTING.md:64](../../CONTRIBUTING.md#L64 "The owner makes").
- `blueprints/README.md:65`, "A ruling is recorded, never inferred.", gains rule 2's record; lines 79 and 137 gain acceptance by milestone; line 233 and [site/README.md:800](../../site/README.md#L800 "Decisions say what they rest on.") gain the two kinds.

## Drawbacks

Two reviews of the same text share its framing, so agreement is weaker evidence than it looks. The author sets `reversible`, and that mark now decides who decides.

## Rationale and alternatives

A size rule alone makes fifteen rulings shorter, not fewer. A second attribute could disagree with `reversible`.

## Prior art

The Rust RFC process, which this one follows: a final comment period ends discussion, and unresolved questions go to the tracking issue.

## Unresolved questions

Until acceptance all three are the maintainer's, whatever their mark.

<decision id="delegation" title="1. Are some decisions delegated?" reversible="costly">

<choice key="a" title="Yes: rules 1 and 2">

Decisions marked `yes` settle by review.

</choice>

<choice key="b" title="No: rules 3 to 5 only">

Every decision stays the maintainer's.

</choice>

<recommendation choice="a">

Eleven of fifteen decisions came out the same in every round. A ruling on those adds a wait and no information.

</recommendation>

<against>

A delegated decision that is wrong ships into a public API where names are costly, and "reversible before 1.0" stops being true the day 1.0 ships. The answer is what is excluded: names, structure, licences and release contents are never delegated, and 1.0 is a release, so the maintainer chooses that day. A wrong mark remains the risk.

</against>

<ruling response="accept" date="2026-12-14">

(a), the recommended choice: decisions marked `yes` settle by review, under rules 1 and 2. In a working session the principal was asked whether "recs sound good" also covered delegation and answered "okay yeah please.. lets go". Those words do not name this decision, so the ruling stands on the principal's merge of the pull request that records it, and on nothing earlier.

</ruling>

</decision>

<decision id="sheet-limit" title="2. How long is a decision sheet?" reversible="yes">

<choice key="a" title="500 words">

About a page.

</choice>

<choice key="b" title="No number">

"One page", judged in review.

</choice>

<recommendation choice="a">

A first guess, and a number can be checked.

</recommendation>

<against>

A number invites writing to it, and six such decisions cannot fit.

</against>

<ruling response="accept" date="2026-12-14">

(a), the recommended choice: 500 words. Recorded with decision 1, on the same words and the same footing: the principal's merge of the pull request that records it.

</ruling>

</decision>

<decision id="open-proposals" title="3. Do the rules apply to EPR-0007 and EPR-0008 as they stand?" reversible="costly" depends="delegation">

<choice key="a" title="Yes">

One pull request re-reads each decision's mark against rule 1 and writes each proposal a sheet. Their current revisions get no further round.

</choice>

<choice key="b" title="New proposals only">

Both are ruled on in full.

</choice>

<recommendation choice="a">

They are the reason for this proposal.

</recommendation>

<against>

Eleven of their fifteen decisions are marked `costly`, so as marked the rule delegates four. Re-marking by the author is decision 1's risk at its worst, and their reviews were not recorded as rule 2 asks.

</against>

<ruling response="redirect" date="2026-12-14">

(b), new proposals only. This differs from the recommendation, which was (a). In the pull requests that accept them, the principal rules on every decision in EPR-0007 and on the first in EPR-0008, whose other six are deferred until the value is published, so nothing in either is left to settle by review, and (a) would record a re-reading of their marks that will not happen. The principal did not choose (b) in words: Claude records it because it is what the other two rulings make true, and the principal's merge of the pull request that records it is what makes it the ruling.

</ruling>

</decision>

## Future possibilities

A gate that counts the sheet's words, and a docsite mark for a settled delegated decision.
