#!/bin/bash
set -euo pipefail

APP_PATH="${1:-target/release/bundle/macos/Cross Remote.app}"
INSTALL_TO_APPS="${INSTALL_TO_APPS:-0}"
BUNDLE_ID="io.crossremote.desktop"

if [ ! -d "$APP_PATH" ]; then
  echo "App bundle not found at: $APP_PATH" >&2
  exit 1
fi

IDENTITY="${SIGN_IDENTITY:-}"
if [ -z "$IDENTITY" ]; then
  IDENTITIES=$(security find-identity -v -p codesigning 2>/dev/null || true)
  IDENTITY=$(echo "$IDENTITIES" | grep -m1 '"Developer ID Application:' | sed -E 's/.*"([^"]+)".*/\1/' || true)
  if [ -z "$IDENTITY" ]; then
    IDENTITY=$(echo "$IDENTITIES" | grep -m1 '"Apple Development:' | sed -E 's/.*"([^"]+)".*/\1/' || true)
  fi
  if [ -z "$IDENTITY" ]; then
    IDENTITY=$(echo "$IDENTITIES" | grep -m1 '"' | sed -E 's/.*"([^"]+)".*/\1/' || true)
  fi
fi

if [ -z "$IDENTITY" ]; then
  echo "No valid code-signing identity found in Keychain; leaving app ad-hoc signed." >&2
  exit 0
fi

echo "Signing '$APP_PATH' with '$IDENTITY' (id: $BUNDLE_ID)..."
xattr -cr "$APP_PATH" 2>/dev/null || true
codesign --force --deep --sign "$IDENTITY" --identifier "$BUNDLE_ID" "$APP_PATH"
codesign --verify --deep --strict "$APP_PATH"
echo "Signed & verified successfully."

if [ "$INSTALL_TO_APPS" = "1" ]; then
  TARGET="/Applications/Cross Remote.app"
  echo "Installing signed app to '$TARGET'..."
  rm -rf "${TARGET}.bak"
  if [ -d "$TARGET" ]; then
    mv "$TARGET" "${TARGET}.bak"
  fi
  if ditto "$APP_PATH" "$TARGET"; then
    rm -rf "${TARGET}.bak"
    echo "Installed to '$TARGET'."
  else
    if [ -d "${TARGET}.bak" ]; then
      mv "${TARGET}.bak" "$TARGET"
    fi
    exit 1
  fi
fi
