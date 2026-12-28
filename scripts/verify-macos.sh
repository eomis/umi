#!/bin/bash
set -euo pipefail
version=${1:?}
dir=${2:?}
team=${3:?}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $team =~ ^[A-Z0-9]{10}$ ]]
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for arch in arm64 x86_64; do
  file="$dir/UMI-$version-macos-$arch.zip"
  # Only a self-contained UMI.app and its ditto metadata are expected.
  python3 -I - "$file" <<'PY'
import stat, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as archive:
    entries = archive.infolist()
    if len(entries) > 4096 or sum(e.file_size for e in entries) > 1024**3:
        sys.exit("Oversized archive")
    seen = set()
    for e in entries:
        path = e.filename.rstrip("/")
        if (path.split("/")[0] not in ("UMI.app", "__MACOSX")
                or "\\" in path or set(path.split("/")) & {"..", ".", ""}
                or path.casefold() in seen or e.flag_bits & 1
                or stat.S_IFMT(e.external_attr >> 16) not in (0, stat.S_IFREG, stat.S_IFDIR)):
            sys.exit("Unsafe archive entry")
        seen.add(path.casefold())
PY
  ditto -x -k "$file" "$tmp/$arch"
  app="$tmp/$arch/UMI.app"
  test -z "$(find "$tmp/$arch" -type l -print -quit)"
  test -x "$app/Contents/MacOS/umi"
  test "$(lipo -archs "$app/Contents/MacOS/umi")" = "$arch"
  plist="$app/Contents/Info.plist"
  test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")" = app.umi.desktop
  test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist")" = umi
  test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist")" = "$version"
  codesign --verify --deep --strict --verbose=2 "$app"
  info=$(codesign -dvvv "$app" 2>&1)
  grep -Fxq "TeamIdentifier=$team" <<<"$info"
  grep -q '^Authority=Developer ID Application:' <<<"$info"
  grep -q '^Timestamp=' <<<"$info"
  grep -q 'flags=.*runtime' <<<"$info"
  xcrun stapler validate "$app"
  spctl --assess --type execute --verbose=2 "$app"
done
