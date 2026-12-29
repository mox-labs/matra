# The test set, its raw text and the CoNLL 2018 scorer, fetched and checked.
# Sourced, not run, by the measurements that read them: run.sh beside this
# file and lab/field-accuracy/run.sh. Needs curl and perl.
#
# Downloads are cached in $MATRA_LAB_CACHE (default ~/.cache/matra-lab),
# outside the repository, one directory each, and every file is checked
# against the SHA-256 below before it is used. Sets $cache, $gold, $text and
# $scorer, and the function sha256.

cache=${MATRA_LAB_CACHE:-$HOME/.cache/matra-lab}/parser-accuracy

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
		echo "fetch.sh: $3 has SHA-256 $got, expected $4" >&2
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
scorer=$cache/scorer/conll18_ud_eval.py
mkdir -p "$cache/text"
text=$cache/text/en_ewt-ud-test.txt
perl "$cache/tools/conllu_to_text.pl" --language en <"$gold" >"$text"
got=$(sha256 "$text")
if [ "$got" != "$text_sha" ]; then
	echo "fetch.sh: the generated raw text has SHA-256 $got, expected $text_sha" >&2
	exit 1
fi
