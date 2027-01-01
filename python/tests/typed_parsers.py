"""Parsers as a type checker sees them: CI's mypy reads this file, and
``test_parser.py`` runs the ones that pass.

The ignore on the last line is a check too: mypy's strict mode reports it as
unused if ``Engine`` ever accepts that parser.
"""

from __future__ import annotations

import matra


class Named:
    def identity(self) -> matra.types.Identity:
        return {"name": "typed", "model": None, "sha256": None, "license": None}


class ReturnsTokens(Named):
    def parse(self, text: str) -> list[list[matra.Token]]:
        return [
            [
                {
                    "id": 1,
                    "span": {"byte_start": 0, "byte_end": len(text.encode())},
                    "text": text,
                    "lemma": text,
                    "pos": "X",
                    "xpos": "",
                    "features": {},
                    "head": 0,
                    "dep": "root",
                    "deps": "",
                    "misc": "",
                    "is_punct": False,
                }
            ]
        ]


class ReturnsDicts(Named):
    def parse(self, text: str) -> list[list[dict[str, object]]]:
        token: dict[str, object] = {"id": 1, "text": text, "lemma": text}
        token.update(pos="X", head=0, dep="root")
        return [[token]]


class ReturnsLiterals(Named):
    def parse(self, text: str) -> list[list[dict[str, int | str]]]:
        return [[{"id": 1, "text": text, "lemma": text, "pos": "X", "head": 0, "dep": "root"}]]


class ReturnsWords(Named):
    def parse(self, text: str) -> list[str]:
        return text.split()


PASS: list[matra.Parser] = [ReturnsTokens(), ReturnsDicts(), ReturnsLiterals()]


def refused() -> matra.Engine:
    return matra.Engine(parser=ReturnsWords())  # type: ignore[arg-type]
