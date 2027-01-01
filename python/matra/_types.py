"""The part of ``matra.types`` the JSON Schema does not describe.

``matra/types.py`` is generated from ``spec/schema/v2/`` and exports what is
here; import these names from ``matra`` or ``matra.types``.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Final, Literal, Protocol

import matra.types

ERROR_KINDS: Final[tuple[str, ...]] = (
    "model_not_found",
    "model_invalid",
    "parse_failed",
    "input_too_large",
    "unsupported_format",
    "invalid_input",
    "io",
)
"""Every value ``ErrorInfo["kind"]`` and ``MatraError.kind`` can take, in
the order the Rust enum declares them.

Mirrors ``matra::domain::Error::kind``, the one place the vocabulary is
written on the Rust side. ``spec/tests/corpus/items.json`` pins the list
and both crusts assert against it, so a kind added on one side and not
the other fails the corpus conformance lane.
"""

type FormatName = Literal["markdown", "plain_text", "blocks", "pdf", "docx"]
"""A format matra has a name for, in the vocabulary every surface shares.
``markdown``, ``plain_text`` and ``blocks`` have a reader; ``pdf`` and
``docx`` are recognised, and analyzing one raises
``UnsupportedFormatError``."""

type SummaryMethodName = Literal["tfidf", "textrank"]
"""A summary method, as ``summarize(method=...)`` names it and
``provenance["method"]`` records it."""

type KeyphraseMethodName = Literal["rake", "yake"]
"""A keyphrase method, as ``keyphrases(method=...)`` names it and
``provenance["method"]`` records it."""


class Embedder(Protocol):
    """Any object matra will accept where an embedding model is asked for.

    Mirrors the Rust ``matra::embed::Embedder`` port, and carries the
    same contract: ``embed`` returns exactly one vector per input text,
    in input order, every vector the same length. Violating it raises
    ``InvalidInputError`` (a ``ValueError``) from ``clusters``, with the
    same message a Rust implementor would get.

    ``identity`` says who produces the vectors, in the shape the parser
    reports itself (``Identity``): a ``name``, and the ``model``, its
    ``sha256`` and its ``license``, each ``None`` when not known. It
    travels into every result derived from the vectors as
    ``provenance["parameters"]["embedder"]``, so scores stay
    attributable and the model's licence travels with them. It is read
    once, when the object is handed over. Two embedders that can disagree
    must not report the same identity.

    ``Model2Vec`` satisfies this protocol; so does any class you write.
    """

    def embed(self, texts: list[str]) -> list[list[float]]:
        """Embed each text into a vector: one per text, in order."""
        ...

    def identity(self) -> matra.types.Identity:
        """Who produces these vectors: the component and its model."""
        ...


class Parser(Protocol):
    """Any object ``Engine(parser=...)`` will parse with.

    Mirrors the Rust ``matra::nlp::NlpProvider`` port. The engine calls
    ``parse`` once per paragraph, checks what it returns, and computes every
    sentence field (``negations``, ``modals``, ``passive`` and the rest)
    from the tokens, as it does for the parser matra ships.

    ``identity`` says who parsed, in the shape of ``Identity``: a ``name``,
    and the ``model``, its ``sha256`` and its ``license``, each ``None`` when
    not known. It is read once, when the engine is built, and is every
    document's ``provenance["parser"]``. Two parsers that can parse
    the same text differently must not report the same identity.
    """

    def parse(self, text: str) -> Sequence[Sequence[Mapping[str, object]]]:
        """The sentences of one paragraph, each its tokens: dicts with the
        keys of ``Token``.

        ``id``, ``text``, ``lemma``, ``pos``, ``head`` and ``dep`` are
        required. In each sentence ids run from 1 in order, and every head is
        the id of a token in it, except one, the root's, which is 0; the heads
        form no cycle. Left out:

        - ``span`` is found: where ``text`` lies in the paragraph, after the
          token before it and any whitespace. One you give counts UTF-8 bytes
          of the paragraph.
        - ``is_punct`` is whether ``pos`` is ``PUNCT``.
        - ``misc`` is ``SpaceAfter=No`` where the next token starts at the
          byte this one ends, else empty.
        - ``xpos``, ``features`` and ``deps`` are empty.

        Anything else raises ``ParseFailedError`` from ``analyze``, and so
        does an exception raised in here, which is its ``__cause__``.
        """
        ...

    def identity(self) -> matra.types.Identity:
        """Who this parser is: the component and its model."""
        ...
