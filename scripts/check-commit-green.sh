#!/usr/bin/env bash
# Fail unless every check `main` requires has passed on COMMIT itself:
# scripts/check-commit-green.sh COMMIT, with gh signed in. A pull request's
# checks ran on another commit, and a run on `main` can fail or be cancelled
# with nobody told, so the release asks about the commit it ships.
set -euo pipefail

repo=${GITHUB_REPOSITORY:-mox-labs/matra}
commit=${1:?usage: check-commit-green.sh COMMIT}

required=$(gh api "repos/$repo/branches/main" --jq '.protection.required_status_checks.contexts[]')
[ -n "$required" ] || { echo "::error::main requires no checks, so nothing vouches for $commit" >&2; exit 1; }
# The newest run of each check, as "name<TAB>result".
ran=$(gh api --paginate "repos/$repo/commits/$commit/check-runs?per_page=100" \
    --jq '.check_runs[] | select(.app.slug == "github-actions") | [.started_at, .name, .conclusion // .status] | @tsv' |
    sort | awk -F'\t' '{ latest[$2] = $3 } END { for (name in latest) print name "\t" latest[name] }')

failed=0
while IFS= read -r name; do
    result=$(awk -F'\t' -v name="$name" '$1 == name { print $2 }' <<<"$ran")
    [ "$result" = success ] && continue
    echo "::error::$name: ${result:-never ran} on $commit" >&2
    failed=1
done <<<"$required"
[ "$failed" = 0 ] || { echo "Re-run those checks on main, then dispatch the release again." >&2; exit 1; }
echo "$(wc -l <<<"$required" | tr -d ' ') required checks passed on $commit"
