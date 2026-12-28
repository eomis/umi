# Desktop releases

[简体中文](releasing.zh-CN.md)

[Desktop](../.github/workflows/desktop.yml) retains each successful platform build for 14 days in Actions. These are test builds. Only a version tag starts [Release](../.github/workflows/release.yml).

## Prepare a release

Use a clean checkout of the main commit being released. Push it to main first. Its Desktop run must pass, and its Windows artifact must still be available. On a Mac with a Developer ID Application identity, run the following from the project root.

```sh
npm ci
rustup target add aarch64-apple-darwin x86_64-apple-darwin
xcrun notarytool store-credentials UMI-notary
bash scripts/package-macos.sh
```

Store credentials once, using Apple's interactive prompt. Keep the private key in Keychain. If necessary, select an existing profile with `UMI_NOTARY_PROFILE` or one public certificate fingerprint with `UMI_SIGN_IDENTITY`. The signing identity is visible on distributed apps. Both apps must pass signature, notarization and ticket checks.

## Publish

```sh
version=$(node scripts/release-version.mjs)
git tag -a "v$version" -m "UMI v$version" -m "macOS: notarized" \
  -m "$(cd "release/$version" && shasum -a 256 UMI-*.zip)"
git push origin "refs/tags/v$version"
```

For an explicitly approved release without notarization, use `bash scripts/package-macos.sh sign-only` and change the tag message to `macOS: sign-only`. Gatekeeper may prevent these apps from opening.

Open the new draft under **GitHub → Releases**, edit it, attach both ZIP files from `release/<version>/` and save it **as a draft**. For a CLI upload use `gh release upload "v$version" release/"$version"/*.zip`. Upload before Desktop finishes if possible. If the job stopped waiting for files, rerun Release after uploading them.

Release checks the ZIP hashes against the tag, adds the unsigned Windows x64 installer from the same commit and generates `SHA256SUMS.txt`. It downloads all four assets again before publishing. On failure, inspect the draft and Actions logs. Never move an existing release tag to different code.
