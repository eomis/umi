#!/bin/bash
# This script runs on the maintainer's Mac, never on a hosted runner.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# = 1 && $1 =~ ^[a-f0-9]{40}$ && $1 = "$(git rev-parse HEAD)" ]] || {
  echo 'Use npm run release from a clean main checkout.' >&2
  exit 2
}
version=$(node scripts/release-version.mjs)
profile=${UMI_NOTARY_PROFILE:-UMI-notary}
identity=${UMI_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | awk '/"Developer ID Application: /{print $2}')}
if ! [[ $identity =~ ^[[:xdigit:]]{40}$ ]]; then
  echo 'Select one Developer ID Application certificate with UMI_SIGN_IDENTITY.' >&2
  exit 1
fi
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  rustup target list --installed | grep -Fx "$target"
done
xcrun notarytool history --keychain-profile "$profile" >/dev/null

# Exclude ignored .env, build outputs and local dependency changes from signing.
out="$PWD/release/$version"
tmp=$(mktemp -d "$out/.staging.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
git archive --format=tar --output="$tmp/source.tar" "$1"
mkdir "$tmp/source"
cd "$tmp/source"
tar -xf "$tmp/source.tar"
npm ci --ignore-scripts
for arch in arm64 x86_64; do
  cpu=$arch
  if [[ $arch == arm64 ]]; then cpu=aarch64; fi
  target="$cpu-apple-darwin"
  npm run bundle -- --ci --target "$target" --bundles app
  app="src-tauri/target/$target/release/bundle/macos/UMI.app"
  codesign --force --options runtime --timestamp --sign "$identity" "$app"
  codesign --verify --deep --strict "$app"
  ditto -c -k --keepParent "$app" "$tmp/$arch-submit.zip"
  xcrun notarytool submit "$tmp/$arch-submit.zip" --keychain-profile "$profile" --wait --output-format json > "$tmp/$arch.json"
  node -e 'if (require(process.argv[1]).status !== "Accepted") throw Error("Notarization did not succeed")' "$tmp/$arch.json"
  xcrun stapler staple "$app"
  ditto -c -k --keepParent "$app" "$tmp/UMI-$version-macos-$arch.zip"
done
for zip in "$tmp"/UMI-*.zip; do ln "$zip" "$out/"; done
