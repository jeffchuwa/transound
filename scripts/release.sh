#!/usr/bin/env bash
# Builds a signed, notarized Transound release on this Mac and uploads it to a
# DRAFT GitHub release with the updater manifest (latest.json).
# Publishing the draft on GitHub is what rolls the update out to users.
#
# One-time setup (see docs/RELEASING.md):
#   - "Developer ID Application" certificate in the login keychain
#   - xcrun notarytool store-credentials transound-notary   (you type the password)
#   - updater key at ~/.tauri/transound.key (public half is in tauri.conf.json)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
die() { echo "release: $*" >&2; exit 1; }

VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
TAG="v$VERSION"
REPO="jeffchuwa/transound"
NOTARY_PROFILE="${NOTARY_PROFILE:-transound-notary}"
KEY_FILE="${TAURI_KEY_FILE:-$HOME/.tauri/transound.key}"
IDENTITY="${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' | head -1)}"

# ---- preflight -------------------------------------------------------------
[[ -n "$IDENTITY" ]] || die "no 'Developer ID Application' identity in the keychain"
[[ -f "$KEY_FILE" ]] || die "updater private key not found at $KEY_FILE"
xcrun notarytool history --keychain-profile "$NOTARY_PROFILE" >/dev/null 2>&1 \
  || die "notary profile '$NOTARY_PROFILE' missing. Run: xcrun notarytool store-credentials $NOTARY_PROFILE --apple-id <id> --team-id <team>"
CARGO_VER="$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)"
PKG_VER="$(node -p "require('./package.json').version")"
[[ "$CARGO_VER" == "$VERSION" && "$PKG_VER" == "$VERSION" ]] \
  || die "versions differ: tauri.conf.json=$VERSION Cargo.toml=$CARGO_VER package.json=$PKG_VER"
[[ -z "$(git status --porcelain)" ]] || die "working tree not clean; commit first"
if gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1; then die "release $TAG already exists"; fi
echo "Releasing Transound $VERSION, signed by: $IDENTITY"

# ---- build & test ----------------------------------------------------------
bash scripts/build-ffmpeg.sh
npm ci
npm run build
node scripts/check-i18n.mjs
(cd src-tauri && env -u OPENAI_API_KEY -u ANTHROPIC_API_KEY -u GEMINI_API_KEY cargo test --quiet)

export APPLE_SIGNING_IDENTITY="$IDENTITY"
TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY_FILE")"
export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
npx tauri build --target aarch64-apple-darwin --bundles app

APP="src-tauri/target/aarch64-apple-darwin/release/bundle/macos/Transound.app"
codesign --verify --deep --strict --verbose=1 "$APP"
lipo -archs "$APP/Contents/MacOS/Transound" | grep -qx arm64 || die "app binary is not arm64"

# ---- dmg, notarize, staple -------------------------------------------------
OUT="release/$TAG"
rm -rf "$OUT" && mkdir -p "$OUT/dmg"
ditto "$APP" "$OUT/dmg/Transound.app"
ln -s /Applications "$OUT/dmg/Applications"
DMG="$OUT/Transound_${VERSION}_aarch64.dmg"
hdiutil create -volname "Transound" -srcfolder "$OUT/dmg" -ov -format UDZO "$DMG" >/dev/null
codesign --sign "$IDENTITY" --timestamp "$DMG"
echo "Notarizing (usually 1-5 minutes)…"
xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
xcrun stapler staple "$DMG"
xcrun stapler staple "$APP"
spctl --assess --type open --context context:primary-signature -v "$DMG"
spctl --assess --type execute -v "$APP"

# ---- updater package -------------------------------------------------------
TGZ_NAME="Transound_${VERSION}_aarch64.app.tar.gz"
TGZ="$OUT/$TGZ_NAME"
COPYFILE_DISABLE=1 tar -czf "$TGZ" -C "$(dirname "$APP")" Transound.app
rm -f "$TGZ.sig"
# The key is also in TAURI_SIGNING_PRIVATE_KEY for the build; the signer refuses both at once.
env -u TAURI_SIGNING_PRIVATE_KEY npx tauri signer sign --private-key-path "$KEY_FILE" --password "" "$TGZ" >/dev/null
[[ -s "$TGZ.sig" ]] || die "updater signature was not written"

NOTES="${NOTES:-Transound $VERSION}"
node -e '
const fs = require("fs");
const [out, version, notes, sig, url] = process.argv.slice(1);
fs.writeFileSync(out, JSON.stringify({
  version, notes, pub_date: new Date().toISOString(),
  platforms: { "darwin-aarch64": { signature: fs.readFileSync(sig, "utf8").trim(), url } },
}, null, 2) + "\n");
' "$OUT/latest.json" "$VERSION" "$NOTES" "$TGZ.sig" \
  "https://github.com/$REPO/releases/download/$TAG/$TGZ_NAME"

# ---- GitHub draft ----------------------------------------------------------
git tag -a "$TAG" -m "Transound $VERSION" 2>/dev/null || true
git -c credential.helper= -c credential.helper='!gh auth git-credential' push origin "$TAG"
gh release create "$TAG" --repo "$REPO" --draft --verify-tag \
  --title "Transound $VERSION" --notes "$NOTES" \
  "$DMG" "$TGZ" "$TGZ.sig" "$OUT/latest.json"
echo
echo "Draft release $TAG created. Review it, then publish:"
echo "  gh release edit $TAG --repo $REPO --draft=false"
