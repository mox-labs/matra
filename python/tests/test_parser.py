"""``matra.Engine(parser=p)``: a Python object in place of the shipped parser.

No model is needed: every engine here is built around a parser in this file.
The sentence fields asserted are computed by matra from its tokens.

    uv run pytest python/tests/test_parser.py
"""

from __future__ import annotations

import re
from collections import UserDict, UserList
from collections.abc import Callable
from pathlib import Path
from types import MappingProxyType
from typing import Any

import pytest

matra = pytest.importorskip("matra", reason="matra wheel not built")

import typed_parsers  # noqa: E402

# lemma, pos, dep, for the words the texts below use; anything else is a noun.
LEXICON = {
    "was": ("be", "AUX", "aux:pass"),
    "not": ("not", "PART", "advmod"),
    "must": ("must", "AUX", "aux"),
    "signed": ("sign", "VERB", "root"),
    "close": ("close", "VERB", "root"),
    ",": (",", "PUNCT", "punct"),
    ".": (".", "PUNCT", "punct"),
}


class Lexical:
    """Sentences end at a full stop; every token hangs off the verb."""

    def parse(self, text: str) -> Any:
        return [self.sentence(s) for s in re.findall(r"[^.]+\.", text)]

    def sentence(self, text: str) -> list[dict[str, Any]]:
        words = re.findall(r"\w+|[^\w\s]", text)
        rows = [LEXICON.get(w, (w.lower(), "NOUN", "nsubj")) for w in words]
        root = [dep for _, _, dep in rows].index("root") + 1
        if "was" in words:
            rows = [(le, p, "nsubj:pass" if d == "nsubj" else d) for le, p, d in rows]
        return [
            {"id": i, "text": w, "lemma": le, "pos": p, "head": 0 if i == root else root, "dep": d}
            for i, (w, (le, p, d)) in enumerate(zip(words, rows, strict=True), start=1)
        ]

    def identity(self) -> Any:
        return {"name": "lexical", "model": "v1", "license": "MIT"}


class Returns(Lexical):
    """Returns what it is given, or calls it with the text."""

    def __init__(self, result: Any) -> None:
        self.result = result

    def parse(self, text: str) -> Any:
        return self.result(text) if callable(self.result) else self.result


def analyze(result: Any, text: str = "Nobody agreed") -> Any:
    return matra.Engine(parser=Returns(result)).analyze(text)


def tokens_of(doc: Any) -> list[Any]:
    return [
        token
        for section in doc["sections"]
        for paragraph in section["paragraphs"]
        for sentence in paragraph["sentences"]
        for token in sentence["tokens"]
    ]


def nobody_agreed() -> list[list[dict[str, Any]]]:
    return [
        [
            {
                "id": 1,
                "text": "Nobody",
                "lemma": "nobody",
                "pos": "PRON",
                "head": 2,
                "dep": "nsubj",
            },
            {"id": 2, "text": "agreed", "lemma": "agree", "pos": "VERB", "head": 0, "dep": "root"},
        ]
    ]


TEXT = (
    "# Café\n\n"
    "Traité was not signed. Traité was signed.\n\n"
    "Le café, café must close.\n\n"
    "Traité was not signed.\n"
)


def test_a_python_parser_gives_a_whole_document() -> None:
    """Several paragraphs, words that repeat within and across sentences
    and paragraphs, and text whose bytes and characters differ: each span
    is that occurrence's own bytes in the analysed text, and the sentence
    fields come from the parser's tokens."""
    doc = matra.Engine(parser=Lexical()).analyze(TEXT, format="markdown")

    tokens = tokens_of(doc)
    data = TEXT.encode()
    for token in tokens:
        span = token["span"]
        assert data[span["byte_start"] : span["byte_end"]].decode() == token["text"]
    starts = [token["span"]["byte_start"] for token in tokens]
    assert starts == sorted(set(starts))

    sentences = [s for p in doc["sections"][0]["paragraphs"] for s in p["sentences"]]
    assert [s["text"] for s in sentences] == [
        "Traité was not signed.",
        "Traité was signed.",
        "Le café, café must close.",
        "Traité was not signed.",
    ]
    assert [[n["cue_lemma"] for n in s["negations"]] for s in sentences] == [
        ["not"],
        [],
        [],
        ["not"],
    ]
    assert [[m["aux_lemma"] for m in s["modals"]] for s in sentences] == [[], [], ["must"], []]
    assert [s["passive"] for s in sentences] == [True, True, False, True]

    assert doc["provenance"]["parser"] == {
        "name": "lexical",
        "model": "v1",
        "sha256": None,
        "license": "MIT",
    }


def test_the_outcomes_read_a_python_parse() -> None:
    doc = matra.Engine(parser=Lexical()).analyze(TEXT, format="markdown")
    assert len(matra.summarize(doc, n=1)["sentences"]) == 1
    assert matra.keyphrases(doc)["provenance"]["parser"]["name"] == "lexical"


def test_no_model_and_no_configuration_are_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capfd: pytest.CaptureFixture[str]
) -> None:
    """With no home directory `Engine()` cannot say where its model is, and
    with a malformed config file `from_config()` refuses. A parser needs
    neither, and nothing is written or downloaded."""
    bad = tmp_path / "config.toml"
    bad.write_text("this is = not [ toml\n")
    models = tmp_path / "models"
    monkeypatch.setenv("MATRA_CONFIG_FILE", str(bad))
    monkeypatch.setenv("MATRA_MODEL_DIR", str(models))
    assert analyze(nobody_agreed())["metrics"]["total_words"] == 2
    assert not models.exists()
    assert capfd.readouterr().err == ""

    for name in ("HOME", "XDG_DATA_HOME", "MATRA_DATA_DIR", "MATRA_MODEL_DIR"):
        monkeypatch.delenv(name, raising=False)
    assert analyze(nobody_agreed())["metrics"]["total_words"] == 2


def test_absent_keys_take_their_defaults() -> None:
    """A word count skips punctuation by `is_punct`, and a sentence's text is
    rebuilt by `SpaceAfter=No`, so both are filled when the key is absent,
    and a value that is given stands."""
    parse = [
        [
            {"id": 1, "text": "Go", "lemma": "go", "pos": "VERB", "head": 0, "dep": "root"},
            {"id": 2, "text": "!", "lemma": "!", "pos": "PUNCT", "head": 1, "dep": "punct"},
        ],
        [{"id": 1, "text": "Go", "lemma": "go", "pos": "VERB", "head": 0, "dep": "root"}],
    ]
    doc = analyze(parse, "Go!Go")
    first, mark, last = tokens_of(doc)
    assert (first["misc"], mark["misc"], last["misc"]) == ("SpaceAfter=No", "SpaceAfter=No", "")
    assert (first["is_punct"], mark["is_punct"]) == (False, True)
    assert (first["xpos"], first["features"], first["deps"]) == ("", {}, "")
    assert doc["metrics"]["total_words"] == 2
    assert doc["sections"][0]["paragraphs"][0]["sentences"][0]["text"] == "Go!"

    parse[0][0]["misc"] = ""
    parse[0][1]["is_punct"] = False
    doc = analyze(parse, "Go!Go")
    assert doc["sections"][0]["paragraphs"][0]["sentences"][0]["text"] == "Go !"
    assert doc["metrics"]["total_words"] == 3


def test_a_given_span_is_used_as_given() -> None:
    """A parser that skips a word says where the next one is, and the words
    after it are found from there. One that is wrong is refused by the check
    every parser's output goes through."""
    parse = nobody_agreed()
    parse[0][0]["span"] = {"byte_start": 9, "byte_end": 15}
    tokens = tokens_of(analyze(parse, "In fact, Nobody agreed"))
    assert [t["span"]["byte_start"] for t in tokens] == [9, 16]

    parse[0][1]["span"] = {"byte_start": 0, "byte_end": 2}
    with pytest.raises(matra.ParseFailedError) as excinfo:
        analyze(parse, "In fact, Nobody agreed")
    assert excinfo.value.details["reason"] == "token_span_order"


def test_tokens_matra_returned_are_accepted() -> None:
    """A token dict from a document has every key, and parses back to itself."""
    tokens = tokens_of(analyze(nobody_agreed()))
    assert tokens_of(analyze([tokens])) == tokens


@pytest.mark.parametrize(
    ("change", "named"),
    [
        (lambda t: t.pop("head"), "`head` is missing"),
        (lambda t: t.update(lema="agree"), "unknown key 'lema'"),
        (lambda t: t.update({7: "agree"}), "unknown key 7"),
        (lambda t: t.update(head="0"), "`head`: TypeError"),
        (lambda t: t.update(head=-1), "`head`: OverflowError"),
        (lambda t: t.update(lemma=None), "`lemma`: TypeError"),
        (lambda t: t.update(is_punct="no"), "`is_punct`: TypeError"),
        (lambda t: t.update(features="Mood=Ind"), "`features`: TypeError"),
        (lambda t: t.update(span={"byte_start": 7}), "`span`: "),
        (lambda t: t.update(text="disagreed"), '"disagreed" is not the next thing'),
    ],
)
def test_a_broken_token_is_named(change: Callable[[dict[str, Any]], Any], named: str) -> None:
    parse = nobody_agreed()
    change(parse[0][1])
    with pytest.raises(matra.ParseFailedError) as excinfo:
        analyze(parse)
    assert "sentence 1, token 2" in str(excinfo.value)
    assert named in str(excinfo.value)


@pytest.mark.parametrize(
    ("result", "named"),
    [
        (None, "must return a sequence of sentences"),
        ("", "must return a sequence of sentences"),
        ((s for s in nobody_agreed()), "must return a sequence of sentences"),
        (["Nobody agreed"], "sentence 1 from the parser must be a sequence"),
        ([["word"]], "sentence 1, token 1 from the parser must be a mapping"),
    ],
)
def test_a_wrong_shape_is_named(result: Any, named: str) -> None:
    with pytest.raises(matra.ParseFailedError, match=named):
        analyze(result)


@pytest.mark.parametrize("parser", typed_parsers.PASS, ids=lambda parser: type(parser).__name__)
def test_every_type_the_protocol_takes_is_parsed(parser: Any) -> None:
    doc = matra.Engine(parser=parser).analyze("Nobody")
    assert [t["text"] for t in tokens_of(doc)] == ["Nobody"]


@pytest.mark.parametrize("sequence", [tuple, UserList])
@pytest.mark.parametrize("mapping", [MappingProxyType, UserDict])
def test_any_sequence_of_any_mapping_is_parsed(sequence: Any, mapping: Any) -> None:
    """What the protocol's type promises. A broken token is named as it is
    in a list of dicts."""
    parse = nobody_agreed()
    expected = tokens_of(analyze(parse))
    assert tokens_of(analyze(sequence(sequence(mapping(t) for t in s) for s in parse))) == expected

    del parse[0][1]["head"]
    with pytest.raises(matra.ParseFailedError, match=r"sentence 1, token 2.*`head` is missing"):
        analyze(sequence(sequence(mapping(t) for t in s) for s in parse))


def test_a_sequence_that_raises_is_a_parse_that_raises() -> None:
    """Reading a sequence of the caller's own runs its code, so what it
    raises, and a loop back into the engine, end as they do in `parse`."""

    class Lazy(UserList[Any]):
        def __init__(self, item: Callable[[], Any]) -> None:
            super().__init__([None])
            self.item = item

        def __iter__(self) -> Any:
            yield self.item()

    boom = KeyError("gone")
    for exc, raised in [(boom, matra.ParseFailedError), (KeyboardInterrupt(), KeyboardInterrupt)]:

        def item(exc: BaseException = exc) -> Any:
            raise exc

        with pytest.raises(raised) as excinfo:
            analyze(Lazy(item))
        assert exc in (excinfo.value, excinfo.value.__cause__)

    endless = matra.Engine(parser=Returns(lambda text: Lazy(lambda: endless.analyze(text))))
    with pytest.raises(matra.ParseFailedError, match="inside itself"):
        endless.analyze("Nobody agreed")


def test_the_engine_checks_the_tree() -> None:
    parse = nobody_agreed()
    parse[0][0]["head"] = 9
    with pytest.raises(matra.ParseFailedError) as excinfo:
        analyze(parse)
    assert excinfo.value.details["reason"] == "head_out_of_range"


def raiser(exc: BaseException) -> Callable[[str], Any]:
    def parse(text: str) -> Any:
        if "bad" in text:
            raise exc
        return nobody_agreed()

    return parse


def test_an_exception_in_parse_is_the_cause() -> None:
    boom = KeyError("no weights")
    engine = matra.Engine(parser=Returns(raiser(boom)))
    with pytest.raises(matra.ParseFailedError, match="no weights") as excinfo:
        engine.analyze("bad")
    assert excinfo.value.__cause__ is boom

    # In a stream it is one item, and it is not the cause of a later failure.
    items = list(engine.analyze_all(texts=["bad", "Nobody agreed"]))
    assert items[0]["kind"] == "parse_failed"
    assert isinstance(items[1], matra.Document)
    with pytest.raises(matra.InputTooLargeError) as later:
        engine.analyze("x" * (matra.limits.MAX_INPUT_BYTES + 1))
    assert later.value.__cause__ is None


@pytest.mark.parametrize("stop", [KeyboardInterrupt(), SystemExit(3)])
def test_a_request_to_stop_is_raised_as_it_is(stop: BaseException) -> None:
    engine = matra.Engine(parser=Returns(raiser(stop)))
    with pytest.raises(type(stop)) as excinfo:
        engine.analyze("bad")
    assert excinfo.value is stop
    with pytest.raises(type(stop)):
        list(engine.analyze_all(texts=["bad", "Nobody agreed"]))

    class Stops(Lexical):
        def identity(self) -> Any:
            raise stop

    with pytest.raises(type(stop)):
        matra.Engine(parser=Stops())


def test_a_bad_identity_fails_at_construction() -> None:
    class Raises(Lexical):
        def identity(self) -> Any:
            raise OSError("no card")

    class Stringly(Lexical):
        def identity(self) -> Any:
            return "lexical"

    for parser, reason in [
        (object(), "parser_identity_failed"),
        (Raises(), "parser_identity_failed"),
        (Stringly(), "parser_identity_shape"),
    ]:
        with pytest.raises(matra.InvalidInputError, match=r"identity\(\)") as excinfo:
            matra.Engine(parser=parser)
        assert excinfo.value.details["reason"] == reason


def test_the_identity_is_read_once() -> None:
    class Counting(Lexical):
        calls = 0

        def identity(self) -> Any:
            self.calls += 1
            return {"name": f"call-{self.calls}"}

    engine = matra.Engine(parser=Counting())
    for _ in range(2):
        doc = engine.analyze("Traité was signed.")
        assert doc["provenance"]["parser"]["name"] == "call-1"


def test_a_parser_may_call_its_own_engine() -> None:
    """The inner analysis is its own. Regression: one that never ends
    overflowed the stack and took the process with it, since Python's
    recursion limit counts only Python's frames."""
    inner: list[Any] = []

    def once(text: str) -> Any:
        if text == "Nobody agreed":
            inner.append(engine.analyze("inner"))
            return nobody_agreed()
        return [[{"id": 1, "text": text, "lemma": text, "pos": "X", "head": 0, "dep": "root"}]]

    engine = matra.Engine(parser=Returns(once))
    assert engine.analyze("Nobody agreed")["metrics"]["total_words"] == 2
    assert inner[0]["metrics"]["total_words"] == 1

    endless = matra.Engine(parser=Returns(lambda text: endless.analyze(text)))
    for _ in range(2):  # the count is back to none after a refusal
        with pytest.raises(matra.ParseFailedError, match="inside itself"):
            endless.analyze("Nobody agreed")
    assert engine.analyze("Nobody agreed")["metrics"]["total_words"] == 2
