#!/bin/sh
set -eu

REPO="original-el8/agy-cockpit"
BIN_DIR="${HOME}/.local/bin"
BIN_TARGET="${BIN_DIR}/agy-cockpit"
TMUX_TARGET="${HOME}/.tmux.conf"

INSTALL_STATUSLINE=1
INSTALL_TMUX=1
FROM_SOURCE=0
VERSION="latest"
THEME=""
CAPS=""
BATTERY=""

usage() {
  cat <<'EOF'
Usage: install.sh [OPTIONS]

Install the agy-cockpit binary and synchronized tmux configuration.
Works via `curl -fsSL https://raw.githubusercontent.com/original-el8/agy-cockpit/main/install.sh | sh`
or directly from a repository checkout (`./install.sh`).

Options:
  --statusline-only       Install ~/.local/bin/agy-cockpit only
  --tmux-only             Install ~/.tmux.conf only
  --from-source           Build from source with cargo (inside a git checkout)
  --version <tag>         Install a specific GitHub Release tag (default: latest)
  --theme <name>          Set initial theme (amber, midnight, obsidian, cyberpunk,
                          tokyo, synthwave, jade, nord, catppuccin)
  --caps <round|block>    Set pill endcap style (default: round)
  --battery <auto|on|off> Set laptop battery display mode (default: auto)
  -h, --help              Show this help message
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --statusline-only) INSTALL_TMUX=0; shift ;;
    --tmux-only)       INSTALL_STATUSLINE=0; shift ;;
    --from-source)     FROM_SOURCE=1; shift ;;
    --version)         VERSION="${2:?--version requires a value}"; shift 2 ;;
    --theme)           THEME="${2:?--theme requires a value}"; shift 2 ;;
    --caps)            CAPS="${2:?--caps requires a value}"; shift 2 ;;
    --battery)         BATTERY="${2:?--battery requires a value}"; shift 2 ;;
    -h|--help)         usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

detect_asset() {
  os="$(uname -s | tr '[:upper:]' '[:lower:]')"
  arch="$(uname -m)"
  case "$os" in
    linux)  os="linux" ;;
    darwin) os="macos" ;;
    *) echo "Unsupported OS: $os" >&2; exit 1 ;;
  esac
  case "$arch" in
    x86_64|amd64)  arch="x86_64" ;;
    aarch64|arm64) arch="aarch64" ;;
    *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
  esac
  echo "agy-cockpit-${os}-${arch}"
}

download() {
  url="$1"
  dst="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL "$url" -o "$dst"
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "$dst" "$url"
  else
    echo "Error: curl or wget is required." >&2
    exit 1
  fi
}

verify_sha256() {
  file="$1"
  sums="$2"
  name="$3"
  expected="$(awk -v n="$name" '$2 == n { print $1; exit }' "$sums")"
  if [ -z "$expected" ]; then
    echo "Warning: checksum entry for ${name} not found; skipping verification." >&2
    return 0
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$file" | awk '{ print $1 }')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$file" | awk '{ print $1 }')"
  else
    return 0
  fi
  if [ "$actual" != "$expected" ]; then
    echo "Error: SHA-256 mismatch for ${name} (expected ${expected}, got ${actual})." >&2
    exit 1
  fi
}

backup_if_exists() {
  dst="$1"
  if [ -e "$dst" ] || [ -L "$dst" ]; then
    stamp="$(date +%Y%m%d-%H%M%S)"
    cp -p "$dst" "${dst}.bak.${stamp}"
    echo "Backed up ${dst} -> ${dst}.bak.${stamp}"
  fi
}

# Detect if invoked directly from a local repository checkout
SCRIPT_DIR=""
if [ -n "${0:-}" ] && [ -f "$0" ]; then
  SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
fi
LOCAL_CHECKOUT=0
if [ -n "$SCRIPT_DIR" ] && [ -f "${SCRIPT_DIR}/Cargo.toml" ] && [ -f "${SCRIPT_DIR}/tmux.conf" ]; then
  LOCAL_CHECKOUT=1
fi

if [ "$VERSION" = "latest" ]; then
  RELEASE_BASE="https://github.com/${REPO}/releases/latest/download"
else
  RELEASE_BASE="https://github.com/${REPO}/releases/download/${VERSION}"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

SUMS_FILE=""
fetch_sums() {
  if [ -z "$SUMS_FILE" ]; then
    SUMS_FILE="${TMP_DIR}/SHA256SUMS"
    download "${RELEASE_BASE}/SHA256SUMS" "$SUMS_FILE" || SUMS_FILE=""
  fi
}

if [ "$INSTALL_STATUSLINE" -eq 1 ]; then
  mkdir -p "$BIN_DIR"
  if [ "$LOCAL_CHECKOUT" -eq 1 ] && { [ "$FROM_SOURCE" -eq 1 ] || command -v cargo >/dev/null 2>&1; }; then
    echo "Building agy-cockpit from source in ${SCRIPT_DIR}..."
    (cd "$SCRIPT_DIR" && cargo build --release)
    install -m 755 "${SCRIPT_DIR}/target/release/agy-cockpit" "$BIN_TARGET"
  else
    ASSET="$(detect_asset)"
    echo "Downloading ${ASSET} (${VERSION})..."
    download "${RELEASE_BASE}/${ASSET}" "${TMP_DIR}/${ASSET}"
    fetch_sums
    if [ -n "$SUMS_FILE" ]; then
      verify_sha256 "${TMP_DIR}/${ASSET}" "$SUMS_FILE" "$ASSET"
    fi
    install -m 755 "${TMP_DIR}/${ASSET}" "$BIN_TARGET"
  fi
  echo "Installed binary -> ${BIN_TARGET}"
fi

if [ "$INSTALL_TMUX" -eq 1 ]; then
  backup_if_exists "$TMUX_TARGET"
  if [ "$LOCAL_CHECKOUT" -eq 1 ]; then
    install -m 644 "${SCRIPT_DIR}/tmux.conf" "$TMUX_TARGET"
  else
    echo "Downloading tmux.conf..."
    download "${RELEASE_BASE}/tmux.conf" "${TMP_DIR}/tmux.conf"
    fetch_sums
    if [ -n "$SUMS_FILE" ]; then
      verify_sha256 "${TMP_DIR}/tmux.conf" "$SUMS_FILE" "tmux.conf"
    fi
    install -m 644 "${TMP_DIR}/tmux.conf" "$TMUX_TARGET"
  fi
  echo "Installed tmux.conf -> ${TMUX_TARGET}"
fi

if [ -x "$BIN_TARGET" ]; then
  [ -n "$THEME" ]   && "$BIN_TARGET" --set-theme "$THEME" --quiet
  [ -n "$CAPS" ]    && "$BIN_TARGET" --set-caps "$CAPS" --quiet
  [ -n "$BATTERY" ] && "$BIN_TARGET" --set-battery "$BATTERY" --quiet
  if [ -n "${TMUX:-}" ]; then
    if [ "$INSTALL_TMUX" -eq 1 ]; then
      tmux source-file "$TMUX_TARGET" 2>/dev/null || true
    fi
    "$BIN_TARGET" --sync-tmux 2>/dev/null || true
    echo "Reloaded and synced active tmux session."
  fi
fi

echo
echo "Done. Enable inside Antigravity CLI with:"
echo "  /statusline ~/.local/bin/agy-cockpit"
echo "Switch themes anytime with Ctrl-b T inside tmux, or:"
echo "  ~/.local/bin/agy-cockpit --themes"
