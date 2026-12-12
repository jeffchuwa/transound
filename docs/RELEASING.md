# Releasing Transound

Releases are built, signed and notarized **on the maintainer's Mac** by
`scripts/release.sh`, then uploaded to a **draft** GitHub release. Nothing
secret (signing certificate, notarization password, updater key) is uploaded to GitHub.

## One-time setup

1. **Developer ID certificate**: "Developer ID Application: …" in the login keychain
   (`security find-identity -v -p codesigning` should list it).
2. **Notarization credentials**, stored in the keychain under the profile name `transound-notary`.
   Use an [app-specific password](https://account.apple.com) for your Apple ID:
   ```bash
   xcrun notarytool store-credentials transound-notary --apple-id YOUR_APPLE_ID --team-id VJRWY26AGT
   ```
3. **Updater signing key** at `~/.tauri/transound.key`. Its public half is embedded in
   `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). **Back this key up.** If it is
   lost, existing installs can no longer auto-update; users would have to download a new
   build by hand.
4. Enable the repo's pre-commit hook: `git config core.hooksPath .githooks`.

## Each release

1. Bump the version in **three** places: `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`.
2. Commit.
3. Run:
   ```bash
   NOTES="What changed in this version" npm run release
   ```
   The script tests, builds for `aarch64-apple-darwin`, signs, makes the `.dmg`,
   notarizes and staples it, builds and signs the updater package, writes `latest.json`,
   pushes the `vX.Y.Z` tag and creates a draft release with all four files.
4. Download the `.dmg` from the draft and try it.
5. Publish: `gh release edit vX.Y.Z --repo jeffchuwa/transound --draft=false`

Installed copies check
`https://github.com/jeffchuwa/transound/releases/latest/download/latest.json`
a few seconds after launch and once a day, so they see the update only after the
release is published (drafts are invisible to them).
