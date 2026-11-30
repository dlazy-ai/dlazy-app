#!/usr/bin/env bash
# Collect both repositories' artifacts using the release operator's GitHub login.
set -euo pipefail
cd "$(dirname "$0")/.."
tag=${1:?Usage: finish-release.sh vX.Y.Z [asale-run-id]}
[[ "$tag" =~ ^v[0-9]+[.][0-9]+[.][0-9]+$ ]]
version=${tag#v}
commit=$(git rev-parse --verify "refs/tags/$tag^{commit}")
repo=dlazy-ai/dlazy-app
signer=asale-ai/asale
assets=$(mktemp -d)
trap 'rm -r "$assets"' EXIT

require_draft() {
  local state
  if state=$(gh release view "$tag" -R "$repo" --json isDraft --jq .isDraft); then
    [[ "$state" == true ]] || { echo "Release $tag is already published" >&2; exit 1; }
  fi
}
require_draft
if [[ -n "${2:-}" ]]; then
  sign_run=$2
else
  run_url=$(gh workflow run sign-dlazy.yml -R "$signer" --ref main -f tag="$tag" -f commit="$commit")
  echo "$run_url" >&2
  sign_run=${run_url##*/}
fi
[[ "$sign_run" =~ ^[0-9]+$ ]] || { echo 'Expected a signing run ID (requires a recent gh CLI)' >&2; exit 1; }
# Pin both downloads to the exact tag commit and originating workflow.
signing_run=$(gh api "repos/$signer/actions/runs/$sign_run")
jq -e --arg title "Sign dlazy $tag ($commit)" '.path == ".github/workflows/sign-dlazy.yml" and .event == "workflow_dispatch" and .head_branch == "main" and .display_title == $title' <<<"$signing_run" >/dev/null
for attempt in {1..30}; do
  build_run=$(gh run list -R "$repo" -w release.yml --event push --commit "$commit" --limit 50 --json databaseId,headBranch --jq ".[] | select(.headBranch == \"$tag\") | .databaseId" | head -1)
  [[ -z "$build_run" ]] || break
  sleep 4
done
[[ "$build_run" =~ ^[0-9]+$ ]] || { echo "Could not find Desktop installers run for $tag" >&2; exit 1; }
gh run watch "$sign_run" -R "$signer" --exit-status --interval 20
gh run watch "$build_run" -R "$repo" --exit-status --interval 20
gh run download "$sign_run" -R "$signer" -n "signed-dlazy-$tag-$commit" -D "$assets"
gh run download "$sign_run" -R "$signer" -n "signed-dlazy-windows-$tag-$commit" -D "$assets"
gh run download "$build_run" -R "$repo" -n dlazy-x86_64-unknown-linux-gnu -D "$assets"
files=("$assets/dlazy_${version}_universal.dmg" "$assets/dlazy_${version}_x64-setup.exe" "$assets/dlazy_${version}_x64_en-US.msi" "$assets/dlazy_${version}_amd64.deb" "$assets/dlazy_${version}_amd64.AppImage")
for file in "${files[@]}"; do [[ -s "$file" ]] || { echo "Missing $file" >&2; exit 1; }; done
require_draft
if gh release view "$tag" -R "$repo" >/dev/null 2>&1; then
  gh release upload "$tag" -R "$repo" "${files[@]}" --clobber
else
  gh release create "$tag" -R "$repo" "${files[@]}" --verify-tag --draft --title "dlazy $tag" --generate-notes
fi
