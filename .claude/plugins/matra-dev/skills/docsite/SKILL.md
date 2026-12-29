---
name: docsite
description: >-
  Where the rules for matra's documentation site are: which part a page belongs to, figures and
  explorables, wording, the site's identity and mark, and the gates. Use when adding, moving,
  splitting or restyling a page in site/content/, or adding a figure, a diagram or a worked example.
  Not for: the CHANGELOG, proposals and which documents follow a code change (docs-lockstep).
---

# docsite

`site/README.md` is the record of how the site works. This skill names the rules most often got wrong and the section that holds each. Read the section before you change what it covers.

## Rules

| Rule | Section of `site/README.md` |
|---|---|
| A page serves one need: learning (tutorial), a goal (how-to), understanding (explanation) or looking up (reference). Split a page that serves two. Its URL stays when it moves in the navigation. | How the site is organized |
| A figure with a control that asks "what if" goes on an explanation page. A how-to or a reference page links to it. | How the site is organized |
| A figure shows matra's real output, from generated data, and carries the same data as text in the page. | Figures |
| A diagram is inline SVG drawn by hand, because its positions carry meaning. | Diagrams |
| What a worked example shows is what its calls print, never typed by hand. | Examples |
| Nothing moves unless the reader moved it, and no page scrolls sideways. | Design rules, in brief |
| Colour is by role and never the only signal. The token file is a copy: replace it whole, never edit it. | Tokens, type and colour |
| The mark is generated from matra's parse of one sentence. Never redraw it. | The mark |
| A new page needs its line in `SUMMARY.md` and its two paths in `urls.txt`. A published heading keeps its anchor. | Design rules, in brief |

Two rules on wording are not in that file:

- Write plain words a newcomer knows, and say what a thing does before naming it. No check catches this one.
- No em dashes (`CONTRIBUTING.md`, Code style). Gate 5 fails on one.

A page describes what ships. What does not ship goes in `ROADMAP.md` only.

## Before you hand it over

1. `just docs-figures`, after any edit to a page: every page carries its own measures (The self-measuring margin).
2. `just docs-examples`, after a change to a worked example or to what matra prints.
3. `bash scripts/gen-llms-txt.sh`, after a change to `SUMMARY.md` or to a page's opening.
4. `just docs-floor`, every gate (Gates).
5. `cargo test --test cited_figures`. If it fails, measure the figures it names again before you change a digest.

Then look at the page with `just docs-serve`, in both themes and at a narrow width.

## Why it is this way

- `blueprints/legacy/eps/0012-docsite.md`: the site, its figures and its gates.
- `blueprints/legacy/eps/0013-docsite-identity.md`: the identity and the mark.

Both are records and are not edited. Where one differs from `site/README.md`, the README is current.
