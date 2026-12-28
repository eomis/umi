# Desktop releases

[简体中文](releasing.zh-CN.md)

## One-time setup

Use a trusted Mac with Node 24, Rust stable, Xcode with command line tools, Python 3, Git and a current GitHub CLI. Authenticate Git and `gh` for `github.com/eomis/umi` with permission to push release tags, manage releases, read repository variables and dispatch Actions. Protect `main`, workflow changes and `v*` tags, and enable immutable releases where available.

Keep the Developer ID Application private key in the Mac’s Keychain. Store the [Apple notarization profile](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) interactively once.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
xcrun notarytool store-credentials UMI-notary
```

Use `UMI_NOTARY_PROFILE` for another local profile and `UMI_SIGN_IDENTITY` for the public certificate SHA-1 fingerprint when multiple identities exist. Set the **repository Actions variable** `UMI_APPLE_TEAM_ID` to the public ten-character Team ID. CI rejects missing or different IDs. No signing secrets or self-hosted runners are needed on GitHub.

## Release a merged version

1. Merge the version change in `package.json`, both lockfiles, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`. Use a new stable `x.y.z` with each component in 0–65535. Start from a clean `main` checkout at GitHub’s main tip. Both origin URLs must point directly to the official repository.
2. Wait for the [Desktop](../.github/workflows/desktop.yml) **push** run at that exact SHA to pass. Test artifacts expire after 14 days. Manual or pull request runs do not qualify.
3. Optionally preview with `npm run release -- --dry-run`. This checks local version files and reports checkout blockers offline. It never contacts GitHub or Keychain. Run `npm run test:release` for simulations.
4. Run the following **only when ready to publish publicly**. There is no additional confirmation.

```sh
npm run release
```

The command compares Windows with Desktop, builds both Mac architectures from an isolated Git archive, signs locally, waits for Apple acceptance, staples the tickets and verifies the final ZIPs. It checks main and Desktop again, pushes a single annotated tag containing the hashes and signing states, creates a draft and uploads the three packages and `SHA256SUMS.txt`. It [dispatches](https://docs.github.com/en/rest/actions/workflows#create-a-workflow-dispatch-event) [Release](../.github/workflows/release.yml) on main, waits up to 30 minutes for that run and checks publication.

Tag pushes alone never publish. The read-only gate treats the tag as data, checks ancestry, versions, Desktop and the manifest. [Draft access requires write privileges](https://docs.github.com/en/rest/releases/releases#list-releases). The two writer jobs have no checkout and never extract or execute packages. The first downloads and hashes the four assets. A one-day Actions artifact transfers them to read-only platform jobs, so assume repository readers can see the candidates before publication. macOS checks both architectures, identifier, version, Developer ID team, timestamp, hardened runtime, stapled ticket and Gatekeeper. Windows checks version, signing status and the same-commit NSIS payload. The final writer rechecks asset IDs and digests, tag object and version order before publishing.

## Optional Windows signing

With no Windows certificate configured, distribute the **unsigned** Desktop installer unchanged. Users may see a SmartScreen warning. The NSIS configuration disables downgrades.

To require signing, configure the public repository variable `UMI_WINDOWS_CERT_SHA256` with the trusted signing certificate’s 64 hexadecimal SHA-256 digits. On a trusted Windows workstation, download `umi-setup.exe` from the exact Desktop run. Use the Windows SDK and an installed code signing certificate with a trusted timestamp service. Keep the private key on the workstation or hardware token.

```powershell
signtool sign /sha1 $env:CERT_THUMBPRINT /fd SHA256 /tr $env:TIMESTAMP_URL /td SHA256 umi-setup.exe
signtool verify /pa /v umi-setup.exe
```

Transfer only the signed installer to the Mac and run `npm run release -- --windows-signed /path/to/umi-setup.exe`. The [PE comparison](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format) permits only signing-related changes. CI requires [valid Authenticode](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.security/get-authenticodesignature), the pinned certificate and a timestamp. A configured pin forbids unsigned fallback.

## Recovery and updates

- Before tag creation, inspect any failure and set aside leftover `release/<version>/` files before a fresh build. Failed notarization or missing tickets always stop publication.
- After tag creation, keep the original files, annotated tag and checkout. Check Actions first if the connection or wait timed out. Run `npm run release -- --resume` once the previous attempt stops. It validates hashes, skips matching uploads, retries missing files, and recognizes an already published release. It can resume at the original SHA after main advances if that commit remains on main.
- For missing local files restore byte-identical originals. Investigate unexpected or incomplete draft assets before removing any failed upload manually. If the original hashes or Desktop artifact cannot be recovered, prepare a new version. Never move a tag or bypass a failed check.
- [In-app updates](guide.md#update-umi) use the exact annotated manifest and [GitHub asset digests](https://docs.github.com/en/rest/releases/assets). The trust boundary is GitHub and the repository maintainers. Automatic installation is disabled. It would need a dedicated update-signing key pair, a pinned public key in the app, signed platform updater packages, a rotation plan and tested installation and recovery on both platforms.
