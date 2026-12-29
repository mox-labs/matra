#!/bin/sh
# Score every field matra returns against the human annotation of the UD
# English EWT 2.5 test set. See README.md beside this file.
#
#   lab/field-accuracy/run.sh
#       the shipped parser; writes results.txt
#   lab/field-accuracy/run.sh PARSE.conllu [BASELINE.conllu]
#       another parse of the same text; prints how it differs from the
#       baseline (the shipped parser unless named), then its own scores
#
# Needs what lab/parser-accuracy/run.sh needs, and uses its downloads. Stops
# if the counts differ from the CoNLL 2018 scorer's.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
. "$root/lab/parser-accuracy/fetch.sh"
out=${cache%/*}/field-accuracy
mkdir -p "$out"
absolute() { case $1 in /*) echo "$1" ;; *) echo "$PWD/$1" ;; esac; }
parse=$(absolute "${1:-$out/shipped.conllu}")
baseline=$(absolute "${2:-$out/shipped.conllu}")

cd "$root"
cargo build -q --release --example field_accuracy --example parse_to_conllu
bin=${CARGO_TARGET_DIR:-target}/release/examples

if [ $# -lt 2 ]; then
	"$bin/parse_to_conllu" plain "$text" "$out/shipped.conllu" >"$out/shipped.info"
fi
if [ $# -eq 0 ]; then
	"$bin/field_accuracy" "$text" "$gold" shipped >"$out/direct.txt"
fi
"$bin/field_accuracy" "$text" "$gold" "$parse" >"$out/report.txt"

# The shipped parser's own run and the replay of its CoNLL-U are one parse,
# so the replay is checked by the two reports being the same.
if [ $# -eq 0 ] && ! cmp "$out/direct.txt" "$out/report.txt"; then
	echo "run.sh: replaying the shipped parse does not give the shipped parser's report" >&2
	exit 1
fi

# "metric gold predicted matched", from the official scorer and from ours.
python3 -I "$scorer" -c "$gold" "$parse" | tr -d ' ' |
	awk -F'|' '$1 ~ /^(Tokens|Sentences|UPOS|XPOS|UFeats|Lemmas|UAS|LAS)$/ { print $1, $3, $4, $2 }' |
	LC_ALL=C sort >"$out/official.txt"
sed -n '/^## By the CoNLL 2018/,/^## Doc/p' "$out/report.txt" |
	awk '$2 ~ /^[0-9]+$/ { print $1, $2, $3, $4 }' | LC_ALL=C sort >"$out/ours.txt"
if [ "$(wc -l <"$out/ours.txt")" -ne 8 ] || ! diff "$out/official.txt" "$out/ours.txt" >&2; then
	echo "run.sh: the counts above differ from the CoNLL 2018 scorer's" >&2
	exit 1
fi

report() {
	echo "# Field accuracy on UD English EWT 2.5 test"
	echo "# Written by lab/field-accuracy/run.sh; do not edit by hand."
	echo
	echo "matra_commit: $(git rev-parse HEAD)"
	echo "uncommitted_changes: $(git status --porcelain -- . ':!lab/field-accuracy/results.txt' | wc -l | tr -d ' ')"
	[ $# -eq 0 ] && grep -E '^(matra|parser|model|model_sha256): ' "$out/shipped.info"
	echo "parse_sha256: $(sha256 "$parse")"
	echo "gold_sha256: $gold_sha"
	echo "text_sha256: $text_sha"
	echo "same counts as the CoNLL 2018 scorer: $(cut -d' ' -f1 "$out/ours.txt" | tr '\n' ' ')"
	cat "$out/report.txt"
}
if [ $# -eq 0 ]; then
	report >"$here/results.txt"
	echo "run.sh: wrote $here/results.txt"
else
	echo "# The candidate less the baseline, $(sha256 "$baseline")"
	"$bin/field_accuracy" "$text" "$gold" "$parse" "$baseline"
	echo
	report "$parse"
fi
