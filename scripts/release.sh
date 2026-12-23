#!/bin/sh
# Builds Jexo.app in Jexo.dmg. With JEXO_SIGN=1 it signs and notarizes; without it, it builds unsigned.
# Signed builds need ASC_KEY_ID, ASC_ISSUER_ID and ASC_KEY_PATH. See docs/operations/release.md.
set -eu
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
IDENTITY=${JEXO_IDENTITY:-"Developer ID Application: Timofei Maksimov (Q9SDRFKBC6)"}
APP=dist/Jexo.app
ZIP=dist/Jexo.zip
DMG=dist/Jexo.dmg
SIGN=${JEXO_SIGN:-0}
# dmgbuild lays out the DMG window without scripting Finder.
DMGBUILD=$HOME/.cache/jexo-dmg/venv/bin/dmgbuild

if [ "$SIGN" = 1 ]; then
    : "${ASC_KEY_ID:?}" "${ASC_ISSUER_ID:?}" "${ASC_KEY_PATH:?}"
fi

if [ "${1:-}" = "--publish" ]; then
    git diff --quiet HEAD || { echo "Commit first: the release is tagged at HEAD." >&2; exit 1; }
    NOTES=$(awk -v v="$VERSION" '$0 ~ "^## \\[?" v "[] ]" {on=1; next} /^## / {on=0} on' CHANGELOG.md)
    [ -n "$NOTES" ] || { echo "CHANGELOG.md has no section for $VERSION." >&2; exit 1; }
fi

cargo build --release
rm -rf "$APP" "$ZIP" "$DMG"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/jexo "$APP/Contents/MacOS/jexo"
cp macos/Jexo.icns "$APP/Contents/Resources/Jexo.icns"
sed -e "s/@VERSION@/$VERSION/" -e "s/@BUILD@/${VERSION%%-*}/" macos/Info.plist > "$APP/Contents/Info.plist"

if [ "$SIGN" = 1 ]; then
    codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP"
    # notarytool takes an archive, not a bundle; the zip only carries the app there.
    ditto -c -k --keepParent "$APP" "$ZIP"
    xcrun notarytool submit "$ZIP" --key "$ASC_KEY_PATH" --key-id "$ASC_KEY_ID" --issuer "$ASC_ISSUER_ID" --wait
    # The stapled ticket lets Gatekeeper pass offline, so the app is stapled before it goes in the DMG.
    xcrun stapler staple "$APP"
    rm "$ZIP"
    spctl --assess --type execute "$APP"
else
    echo "Building unsigned macOS app and DMG (no signing identity configured)" >&2
fi

if [ ! -x "$DMGBUILD" ]; then
    python3 -m venv "$HOME/.cache/jexo-dmg/venv"
    "$HOME/.cache/jexo-dmg/venv/bin/pip" install -q dmgbuild==1.6.7
fi
"$DMGBUILD" -s macos/dmg.py -D app="$APP" Jexo "$DMG"
if [ "$SIGN" = 1 ]; then
    codesign --force --timestamp --sign "$IDENTITY" "$DMG"
    xcrun notarytool submit "$DMG" --key "$ASC_KEY_PATH" --key-id "$ASC_KEY_ID" --issuer "$ASC_ISSUER_ID" --wait
    xcrun stapler staple "$DMG"
    spctl --assess --type open --context context:primary-signature "$DMG"
fi
echo "Built $DMG ($VERSION)"

[ "${1:-}" = "--publish" ] || exit 0
printf '%s\n' "$NOTES" | gh release create "v$VERSION" "$DMG" --target "$(git rev-parse HEAD)" --title "Jexo $VERSION" --notes-file - --latest
