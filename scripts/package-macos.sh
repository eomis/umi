#!/bin/bash
# Package locally. The private key stays in the signing Mac's Keychain.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(node scripts/release-version.mjs)
profile=${UMI_NOTARY_PROFILE:-UMI-notary}
mode=${1:-notarize}
case "$mode" in
  notarize|sign-only) ;;
  *) echo "Usage: bash scripts/package-macos.sh [notarize|sign-only]" >&2; exit 2 ;;
esac
identity=${UMI_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | awk '/"Developer ID Application: /{print $2}')}
if ! [[ $identity =~ ^[[:xdigit:]]{40}$ ]]; then
  echo 'Choose exactly one Developer ID Application identity using UMI_SIGN_IDENTITY (certificate SHA-1).' >&2
  exit 1
fi

out="$PWD/release/$version"
mkdir -p "$out"
tmp=$(mktemp -d "$out/.staging.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
for arch in arm64 x86_64; do
  cpu=$arch
  if [[ $arch == arm64 ]]; then cpu=aarch64; fi
  target="$cpu-apple-darwin"
  npm run bundle -- --ci --target "$target" --bundles app
  app="$tmp/$arch/UMI.app"
  mkdir -p "$tmp/$arch"
  ditto "src-tauri/target/$target/release/bundle/macos/UMI.app" "$app"
  test "$(lipo -archs "$app/Contents/MacOS/umi")" = "$arch"
  test "$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$app/Contents/Info.plist")" = app.umi.desktop
  test "$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$app/Contents/Info.plist")" = "$version"
  codesign --force --options runtime --timestamp --sign "$identity" "$app"
  codesign --verify --deep --strict "$app"
  info=$(codesign -dvvv "$app" 2>&1)
  grep -q '^Authority=Developer ID Application:' <<<"$info"
  grep -q '^Timestamp=' <<<"$info"
  grep -q 'flags=.*runtime' <<<"$info"
  if [[ $mode == notarize ]]; then
    ditto -c -k --keepParent "$app" "$tmp/$arch-submit.zip"
    xcrun notarytool submit "$tmp/$arch-submit.zip" --keychain-profile "$profile" --wait --output-format json > "$tmp/$arch.json"
    node -e 'if (require(process.argv[1]).status !== "Accepted") throw Error("Notarization did not succeed")' "$tmp/$arch.json"
    xcrun stapler staple "$app"
    xcrun stapler validate "$app"
    spctl --assess --type execute "$app"
  fi
  file="UMI-$version-macos-$arch.zip"
  ditto -c -k --keepParent "$app" "$tmp/$file"
  ditto -x -k "$tmp/$file" "$tmp/verify-$arch"
  codesign --verify --strict --deep "$tmp/verify-$arch/UMI.app"
  if [[ $mode == notarize ]]; then xcrun stapler validate "$tmp/verify-$arch/UMI.app"; fi
done
for zip in "$tmp"/UMI-*.zip; do mv "$zip" "$out/"; done
echo "Verified $mode archives in $out"
(cd "$out" && shasum -a 256 UMI-*.zip)
