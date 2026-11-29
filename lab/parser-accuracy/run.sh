#!/bin/sh
# Measure the shipped parsing model on the UD English EWT 2.5 test set, as
# matra runs it, and write lab/parser-accuracy/results.txt. See README.md
# beside this file for the prediction and the method.
#
#   lab/parser-accuracy/run.sh
#
# Needs curl, perl, python3 (3.11 or later, for -I to keep the scorer's own
# directory off its import path) and cargo. Downloads are cached in
# $MATRA_LAB_CACHE (default ~/.cache/matra-lab), outside the repository, one
# directory each, and every file is checked against the SHA-256 below before
# it is used. The parsing model is not handled here: Engine::new() finds or
# downloads it as it does for every caller, and verifies it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
cache=${MATRA_LAB_CACHE:-$HOME/.cache/matra-lab}/parser-accuracy
results=$here/results.txt

raw=https://raw.githubusercontent.com

# UD_English-EWT at tag r2.5. CC BY-SA 4.0.
ewt_commit=d66085c1146283328dd503e6cc8da64d72149131
gold_sha=7ab1db2c67549a3b0e695e38a8fb48efd13c02f5a811f7694c634ec7a4dd19ff

# UD tools at tag r2.5: conllu_to_text.pl, which the release uses to build
# the raw text. GPL; run, not vendored.
tools_commit=cb47733ddc2aece67c0c958a67def635193ef9b6
tool_sha=fc0298aa77ef46977c66d0cedd1068efc27f0ab3fb05abe0e504bfc886eccb60

# The raw text it builds from the gold file. This is also the SHA-256 of
# ud-treebanks-v2.5/UD_English-EWT/en_ewt-ud-test.txt inside the official
# release archive ud-treebanks-v2.5.tgz (http://hdl.handle.net/11234/1-3105,
# SHA-256 5ff973e44345a5f69b94cc1427158e14e851c967d58773cc2ac5a1d3adaca409),
# whose en_ewt-ud-test.conllu is byte-identical to the gold file above;
# both were checked once against the 355 MB archive, which is not fetched
# here.
text_sha=4418af65bd91458f814eb729a962d6279ed52664a2a19c353b3eea3c765a22cc

# The CoNLL 2018 shared task evaluation script, version 1.2.
scorer_commit=37bc4d70bf415f188dc82a2e2600a38971d1137c
scorer_sha=1072e02af00b1a56205b5e8216d51dee9b8944a104d80744afaccc78859fcb16

modes="plain whole lines"
metrics="Tokens Sentences Words UPOS XPOS UFeats Lemmas UAS LAS"

sha256() {
	if command -v sha256sum >/dev/null 2>&1; then
		sha256sum "$1" | cut -d' ' -f1
	else
		shasum -a 256 "$1" | cut -d' ' -f1
	fi
}

# fetch DIR NAME URL SHA256: the file at $cache/DIR/NAME, downloaded if it is
# missing or does not match, and refused if what arrives does not match.
fetch() {
	mkdir -p "$cache/$1"
	file=$cache/$1/$2
	if [ -f "$file" ] && [ "$(sha256 "$file")" = "$4" ]; then
		return
	fi
	curl -sSfL --proto '=https' --max-time 300 -o "$file.part" "$3"
	got=$(sha256 "$file.part")
	if [ "$got" != "$4" ]; then
		echo "run.sh: $3 has SHA-256 $got, expected $4" >&2
		exit 1
	fi
	mv "$file.part" "$file"
}

fetch ewt en_ewt-ud-test.conllu \
	"$raw/UniversalDependencies/UD_English-EWT/$ewt_commit/en_ewt-ud-test.conllu" "$gold_sha"
fetch tools conllu_to_text.pl \
	"$raw/UniversalDependencies/tools/$tools_commit/conllu_to_text.pl" "$tool_sha"
fetch scorer conll18_ud_eval.py \
	"$raw/ufal/conll2018/$scorer_commit/evaluation_script/conll18_ud_eval.py" "$scorer_sha"

gold=$cache/ewt/en_ewt-ud-test.conllu
mkdir -p "$cache/text" "$cache/out"
text=$cache/text/en_ewt-ud-test.txt
perl "$cache/tools/conllu_to_text.pl" --language en <"$gold" >"$text"
got=$(sha256 "$text")
if [ "$got" != "$text_sha" ]; then
	echo "run.sh: the generated raw text has SHA-256 $got, expected $text_sha" >&2
	exit 1
fi

cd "$root"
cargo build -q --release --example parse_to_conllu

# Each mode twice: the two runs' CoNLL-U are compared byte for byte.
for mode in $modes; do
	for run in 1 2; do
		cargo run -q --release --example parse_to_conllu -- \
			"$mode" "$text" "$cache/out/$mode.run$run.conllu" >"$cache/out/$mode.run$run.info"
	done
	python3 -I "$cache/scorer/conll18_ud_eval.py" -v "$gold" "$cache/out/$mode.run1.conllu" \
		>"$cache/out/$mode.score"
done

# info KEY MODE: a value the example printed for MODE's first run.
info() { sed -n "s/^$1: //p" "$cache/out/$2.run1.info"; }
# f1 METRIC MODE: the scorer's F1 for METRIC.
f1() { awk -F'|' -v m="$1" '{ k = $1; gsub(/ /, "", k) } k == m { v = $4; gsub(/ /, "", v); print v }' "$cache/out/$2.score"; }
published() {
	case $1 in
	Sentences) echo 77.4 ;; Words) echo 98.9 ;; UPOS) echo 93.3 ;; XPOS) echo 92.8 ;;
	UFeats) echo 94.2 ;; Lemmas) echo 95.5 ;; UAS) echo 80.2 ;; LAS) echo 77.0 ;; *) echo - ;;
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
