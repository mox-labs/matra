#!/bin/sh
# Measure the shipped parsing model on the UD English EWT 2.5 test set, as
# matra runs it, and write lab/parser-accuracy/results.txt. See README.md
# beside this file for the prediction and the method.
#
#   lab/parser-accuracy/run.sh
#
# Needs curl, perl, python3 and cargo. fetch.sh beside this file downloads
# the inputs and checks them. The parsing model is not handled here:
# Engine::new() finds or downloads it as it does for every caller, and
# verifies it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
results=$here/results.txt

modes="plain whole lines"
metrics="Tokens Sentences Words UPOS XPOS UFeats AllTags Lemmas UAS LAS MLAS BLEX"

. "$here/fetch.sh"
mkdir -p "$cache/out"

cd "$root"
cargo build -q --release --example parse_to_conllu

# Each mode twice: the two runs' CoNLL-U are compared byte for byte.
for mode in $modes; do
	for run in 1 2; do
		cargo run -q --release --example parse_to_conllu -- \
			"$mode" "$text" "$cache/out/$mode.run$run.conllu" >"$cache/out/$mode.run$run.info"
	done
	python3 -I "$scorer" -v "$gold" "$cache/out/$mode.run1.conllu" \
		>"$cache/out/$mode.score"
done

# info KEY MODE: a value the example printed for MODE's first run.
info() { sed -n "s/^$1: //p" "$cache/out/$2.run1.info"; }
# f1 METRIC MODE: the scorer's F1 for METRIC.
f1() { awk -F'|' -v m="$1" '{ k = $1; gsub(/ /, "", k) } k == m { v = $4; gsub(/ /, "", v); print v }' "$cache/out/$2.score"; }
published() {
	case $1 in
	Sentences) echo 77.4 ;; Words) echo 98.9 ;; UPOS) echo 93.3 ;; XPOS) echo 92.8 ;;
	UFeats) echo 94.2 ;; AllTags) echo 91.3 ;; Lemmas) echo 95.5 ;; UAS) echo 80.2 ;;
	LAS) echo 77.0 ;; MLAS) echo 67.7 ;; BLEX) echo 69.5 ;; *) echo - ;;
	esac
}

commit=$(git -C "$root" rev-parse HEAD)
dirty=$(git -C "$root" status --porcelain -- . ':!lab/parser-accuracy/results.txt' | wc -l | tr -d ' ')

{
	echo "# Parser accuracy: the shipped model on UD English EWT 2.5 test"
	echo "# Written by lab/parser-accuracy/run.sh; do not edit by hand."
	echo
	echo "matra_commit: $commit"
	echo "uncommitted_changes: $dirty"
	echo "matra_version: $(info matra plain)"
	echo "parser: $(info parser plain)"
	echo "model: $(info model plain)"
	echo "model_sha256: $(info model_sha256 plain)"
	echo "gold: UD_English-EWT $ewt_commit en_ewt-ud-test.conllu sha256 $gold_sha"
	echo "text: conllu_to_text.pl (UD tools $tools_commit) sha256 $text_sha"
	echo "scorer: conll18_ud_eval.py (ufal/conll2018 $scorer_commit) sha256 $scorer_sha"
	echo "python: $(python3 -I -c 'import platform; print(platform.python_version())')"
	echo "rustc: $(rustc --version)"
	echo "platform: $(uname -sm)"
	echo
	echo "F1, percent. published: UFAL's raw text row for this model."
	echo
	printf '%-10s %9s' metric published
	for mode in $modes; do printf ' %8s' "$mode"; done
	echo
	for metric in $metrics; do
		printf '%-10s %9s' "$metric" "$(published "$metric")"
		for mode in $modes; do printf ' %8s' "$(f1 "$metric" "$mode")"; done
		echo
	done
	echo
	printf '%-20s' ''
	for mode in $modes; do printf ' %8s' "$mode"; done
	echo
	for key in paragraphs sentences tokens whitespace_rewrites; do
		printf '%-20s' "$key"
		for mode in $modes; do printf ' %8s' "$(info "$key" "$mode")"; done
		echo
	done
	printf '%-20s' 'run2_identical'
	for mode in $modes; do
		if cmp -s "$cache/out/$mode.run1.conllu" "$cache/out/$mode.run2.conllu" &&
			cmp -s "$cache/out/$mode.run1.info" "$cache/out/$mode.run2.info"; then
			printf ' %8s' yes
		else
			printf ' %8s' no
		fi
	done
	echo
	printf '%-20s' 'conllu_sha256'
	echo
	for mode in $modes; do
		echo "  $mode $(sha256 "$cache/out/$mode.run1.conllu")"
	done
	for mode in $modes; do
		echo
		echo "## Scorer output, $mode"
		echo
		cat "$cache/out/$mode.score"
	done
} >"$results"

echo "run.sh: wrote $results"
