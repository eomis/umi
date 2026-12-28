#!/usr/bin/env bash
set -euo pipefail
tag=${GITHUB_REF_NAME:?}
version=$(node scripts/release-version.mjs "$tag")
cd "${RUNNER_TEMP:?}"
mkdir packages
cd packages
mac=(UMI-"$version"-macos-{arm64,x86_64}.zip)
windows="UMI-$version-windows-x86_64-setup.exe"
test -s "../windows/UMI-setup.exe"
test "$(head -c2 ../windows/UMI-setup.exe)" = MZ
cp ../windows/UMI-setup.exe "$windows"

# Accept only the two archives pinned by the annotated tag.
export GH_REPO="${GITHUB_REPOSITORY:?}"
test "$(gh release view "$tag" --json isDraft --jq .isDraft)" = true
for attempt in {1..60}; do
  count=$(gh release view "$tag" --json assets --jq '[.assets[] | select(.name | endswith(".zip"))] | length')
  if [[ "$count" == 2 ]]; then break; fi
  sleep 10
done
gh release download "$tag" -p "${mac[0]}" -p "${mac[1]}"
for file in "${mac[@]}"; do
  grep -Fxq "$(sha256sum "$file")" ../manifest
  unzip -tq "$file"
done
if grep -Fxq 'macOS: notarized' ../manifest; then
  mac_status="Signed with Developer ID and notarized by Apple. / 已通过 Developer ID 签名和 Apple 公证。"
elif grep -Fxq 'macOS: sign-only' ../manifest; then
  mac_status="Signed with Developer ID, without Apple notarization. Gatekeeper may block launch. / 已使用 Developer ID 签名，尚未公证，macOS 可能阻止打开。"
else
  echo 'Unknown notarization status' >&2
  exit 1
fi

sha256sum "${mac[@]}" "$windows" > SHA256SUMS.txt
gh release upload "$tag" "$windows" SHA256SUMS.txt --clobber
expected=$(printf '%s\n' "${mac[@]}" "$windows" SHA256SUMS.txt | sort)
actual=$(gh release view "$tag" --json assets --jq '.assets[].name' | sort)
test "$expected" = "$actual"
mkdir verify
gh release download "$tag" -D verify
cmp SHA256SUMS.txt verify/SHA256SUMS.txt
(cd verify && sha256sum -c SHA256SUMS.txt)
cat > ../notes.md <<EOF
**macOS** · Apple Silicon → \`arm64.zip\` · Intel → \`x86_64.zip\`

$mac_status

**Windows x64** · \`setup.exe\`

Unsigned installer. SmartScreen may show a warning. / 安装程序未签名，SmartScreen 可能提示风险。

[User guide](https://github.com/$GH_REPO/blob/$tag/docs/guide.md) · [使用指南](https://github.com/$GH_REPO/blob/$tag/docs/guide.zh-CN.md)
EOF
gh release edit "$tag" --notes-file ../notes.md --draft=false --latest
