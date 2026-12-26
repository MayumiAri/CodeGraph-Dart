#!/usr/bin/env bash
set -euo pipefail

run_id=${1:-}
repo=${GITHUB_REPOSITORY:?Use the Draft Windows release workflow.}
if [[ ! $run_id =~ ^[0-9]+$ ]]; then
  echo 'Supply a numeric Windows build run ID.' >&2
  exit 1
fi

api="repos/$repo"
workflow_id=$(gh api "$api/actions/workflows/windows-build.yml" --jq '.id')
run=$(gh api "$api/actions/runs/$run_id")
revision=$(jq -er --arg repo "$repo" --argjson workflow "$workflow_id" '
  select(.conclusion == "success" and .workflow_id == $workflow and .head_repository.full_name == $repo)
  | .head_sha | select(test("^[0-9a-f]{40}$"))
' <<< "$run") || { echo 'Expected a successful Windows builds run from this repository.' >&2; exit 1; }

artifacts=$(gh api "$api/actions/runs/$run_id/artifacts?per_page=100")
version=$(jq -er '
  [.artifacts[] | select(.expired == false)
    | .name | capture("^codegraph-(?<version>[0-9]+\\.[0-9]+\\.[0-9]+-win\\.[0-9]+)-windows-x64$").version]
  | select(length == 1) | .[0]
' <<< "$artifacts") || { echo 'Expected one unexpired x64 artifact for a Windows fork version.' >&2; exit 1; }
tag="v$version"

stage=$(mktemp -d)
for arch in x64 arm64; do
  name="codegraph-$version-windows-$arch"
  artifact=$(jq -cer --arg name "$name" '
    [.artifacts[] | select(.name == $name and .expired == false)] | select(length == 1) | .[0]
  ' <<< "$artifacts") || { echo "Missing or duplicate artifact: $name" >&2; exit 1; }
  id=$(jq -er '.id | select(type == "number")' <<< "$artifact")
  digest=$(jq -er '.digest | select(test("^sha256:[0-9a-f]{64}$"))' <<< "$artifact")
  zip="$stage/$name.zip"
  gh api "$api/actions/artifacts/$id/zip" > "$zip"
  printf '%s  %s\n' "${digest#sha256:}" "$zip" | sha256sum --check --strict

  binary="codegraph-server-win32-$arch.exe"
  unzip -q "$zip" -d "$stage/$arch"
  (
    cd "$stage/$arch"
    for file in "$binary" onnxruntime.dll; do
      # Windows writes CRLF manifests, which leaves a carriage return on $2 on Linux.
      hash=$(awk -v file="$file" '{ sub(/\r$/, "") } $2 == file { print $1 }' "$file.sha256")
      if [[ ! $hash =~ ^[0-9a-f]{64}$ ]]; then
        echo "Invalid checksum for $file in $name" >&2
        exit 1
      fi
      printf '%s  %s\n' "$hash" "$file" | sha256sum --check --strict
    done
  )
done

changelog="$stage/CHANGELOG.md"
gh api "$api/contents/CHANGELOG.md?ref=$revision" --jq '.content' | base64 --decode > "$changelog"
notes="$stage/release-notes.md"
awk -v heading="## [$version]" '
  index($0, heading) == 1 { entry = 1; next }
  entry && /^## / { exit }
  entry { print }
' "$changelog" > "$notes"
if [[ ! -s $notes ]]; then
  echo "Missing changelog entry for $version at $revision." >&2
  exit 1
fi
printf '\n## Windows downloads\n\n' >> "$notes"
printf '%s\n' \
  '- **x64:** keep `codegraph-server-win32-x64.exe` and `onnxruntime.dll` in the same directory.' \
  '- **ARM64:** extract the ARM64 ZIP into a separate directory and use `codegraph-server-win32-arm64.exe`.' \
  "- Source commit: \`$revision\`. [Windows build run](https://github.com/$repo/actions/runs/$run_id)." >> "$notes"

tag_ref=$(gh api "$api/git/matching-refs/tags/$tag" --jq ".[] | select(.ref == \"refs/tags/$tag\") | .ref")
target=(--target "$revision")
if [[ -n $tag_ref ]]; then
  tagged_revision=$(gh api "$api/commits/$tag" --jq '.sha')
  if [[ $tagged_revision != "$revision" ]]; then
    echo "$tag points to $tagged_revision, but the build came from $revision." >&2
    exit 1
  fi
  target=(--verify-tag)
fi

gh release create "$tag" --repo "$repo" --draft --prerelease \
  "${target[@]}" --title "CodeGraph $version for Windows" --notes-file "$notes" \
  "$stage/x64/codegraph-server-win32-x64.exe" \
  "$stage/x64/codegraph-server-win32-x64.exe.sha256" \
  "$stage/x64/onnxruntime.dll" "$stage/x64/onnxruntime.dll.sha256" \
  "$stage/x64/LICENSE-CodeGraph.txt" "$stage/x64/NOTICE-CodeGraph.txt" \
  "$stage/x64/LICENSE-onnxruntime.txt" "$stage/x64/ThirdPartyNotices-onnxruntime.txt" \
  "$stage/codegraph-$version-windows-arm64.zip"
