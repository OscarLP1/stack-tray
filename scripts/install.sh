#!/usr/bin/env sh
# StackTray macOS & Linux 1-line Installer
# Usage: curl -fsSL https://raw.githubusercontent.com/OscarLP1/stack-tray/main/scripts/install.sh | sh

set -eu

REPO="OscarLP1/stack-tray"
OS="$(uname -s)"
ARCH="$(uname -m)"

echo ""
echo "  Installing StackTray for ${OS} (${ARCH})..."

API_URL="https://api.github.com/repos/${REPO}/releases/latest"
RELEASE_JSON="$(curl -fsSL "$API_URL" 2>/dev/null || true)"

if [ -z "$RELEASE_JSON" ]; then
  echo "  No published GitHub Release found for ${OS} yet."
  echo "  Build directly from source instead:"
  echo "    git clone https://github.com/${REPO}.git && cd stack-tray && npm install && npm run tauri build"
  exit 1
fi

if [ "$OS" = "Darwin" ]; then
  if [ "$ARCH" = "arm64" ]; then
    PATTERN="aarch64\.dmg"
  else
    PATTERN="x64\.dmg"
  fi
  URL="$(printf '%s' "$RELEASE_JSON" | grep -oE "https://[^\"]+${PATTERN}" | head -n 1 || true)"
  if [ -z "$URL" ]; then
    echo "  Could not find macOS .dmg asset in latest release."
    exit 1
  fi
  OUT="/tmp/StackTray.dmg"
  echo "  Downloading ${URL}..."
  curl -fL "$URL" -o "$OUT"
  echo "  Opening ${OUT} — drag StackTray to Applications."
  open "$OUT"
elif [ "$OS" = "Linux" ]; then
  URL="$(printf '%s' "$RELEASE_JSON" | grep -oE 'https://[^"]+\.AppImage' | head -n 1 || true)"
  if [ -z "$URL" ]; then
    echo "  Could not find Linux .AppImage asset in latest release."
    exit 1
  fi
  INSTALL_DIR="${HOME}/.local/bin"
  mkdir -p "$INSTALL_DIR"
  OUT="${INSTALL_DIR}/stack-tray"
  echo "  Downloading ${URL}..."
  curl -fL "$URL" -o "$OUT"
  chmod +x "$OUT"
  echo ""
  echo "  Installed to ${OUT}"
  echo "  Run: stack-tray (make sure ~/.local/bin is in your PATH)"
else
  echo "  Unsupported OS: ${OS}. On Windows, use scripts/install.ps1."
  exit 1
fi
