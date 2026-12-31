#!/bin/sh
# Fails if a commit between BASE and HEAD has a subject that does not follow Conventional Commits 1.0.0:
# a type, an optional lower-case scope in brackets, an optional "!" for a breaking change, a colon, a space
# and a description. Merge commits are left out. Prints each offending commit with its subject.
# Usage: check-commits.sh [BASE] [HEAD]   (defaults: origin/main and HEAD). Run it locally before a pull
# request; CI runs it on the commits of every pull request.
set -eu
base=${1:-origin/main}
head=${2:-HEAD}
pattern='^(feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert)(\([a-z0-9-]+\))?!?: .+'
tag=''
if [ "${GITHUB_ACTIONS:-}" = true ]; then tag='::error::'; fi

list=$(git log --reverse --no-merges --format='%h %s' "$base..$head")
bad=0
while IFS= read -r line; do
  [ -n "$line" ] || continue
  sha=${line%% *}
  subject=${line#* }
  if ! printf '%s\n' "$subject" | grep -qE "$pattern"; then
    echo "${tag}Commit $sha \"$subject\" does not follow Conventional Commits 1.0.0."
    bad=1
  fi
done <<EOF
$list
EOF

if [ "$bad" -ne 0 ]; then
  echo "Write the subject as type(scope)!: description, for example \"fix(api): refuse an empty body\"."
  echo "Types: feat fix docs style refactor perf test build ci chore revert. The scope (lower case) and \"!\" are optional."
  echo "Reword the last commit with git commit --amend -s."
  exit 1
fi
echo "Every commit subject follows Conventional Commits."
