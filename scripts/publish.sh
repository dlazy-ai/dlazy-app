#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Release a committed version and let GitHub Actions build the installers.
if [[ $# -gt 1 ]]; then
  echo 'Usage: pnpm release [vX.Y.Z]' >&2
  exit 2
fi
version=$(node -p 'require("./package.json").version')
tag=${1:-v$version}
node scripts/check-release-version.mjs "$tag"

if [[ $(git branch --show-current) != main || -n $(git status --porcelain) ]]; then
  echo 'Switch to main and commit all changes before releasing.' >&2
  exit 1
fi

gh auth status >/dev/null
git fetch origin main --tags
if ! git merge-base --is-ancestor origin/main HEAD; then
  echo 'Local main must include the latest origin/main before releasing.' >&2
  exit 1
fi
if git show-ref --verify --quiet "refs/tags/$tag"; then
  echo "Tag $tag already exists." >&2
  exit 1
fi

git tag -a "$tag" -m "dlazy $tag"
if ! git push --atomic origin HEAD:refs/heads/main "refs/tags/$tag"; then
  echo "Push failed. The local tag remains at $tag. Check the remote before retrying the same push." >&2
  exit 1
fi

bash scripts/finish-release.sh "$tag"
