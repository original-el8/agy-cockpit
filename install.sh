#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
BIN_TARGET="${BIN_DIR}/agy-cockpit"
TMUX_TARGET="${HOME}/.tmux.conf"

INSTALL_STATUSLINE=1
INSTALL_TMUX=1
THEME=""
CAPS=""
BATTERY=""

usage() {
  cat <<'EOF'
Usage: ./install.sh [OPTIONS]

Build and install the agy-cockpit Rust binary and synchronized tmux configuration.
Existing tmux configuration files are backed up with a timestamp before replacement.

Options:
  --statusline-only       Build and install ~/.local/bin/agy-cockpit only
  --tmux-only             Install ~/.tmux.conf only
  --theme <name>          Set initial theme (amber, midnight, obsidian, cyberpunk,
                          tokyo, synthwave, jade, nord, catppuccin)
  --caps <round|block>    Set pill endcap style (default: round)
  --battery <auto|on|off> Set laptop battery display mode (default: auto)
  -h, --help              Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --statusline-only) INSTALL_TMUX=0; shift ;;
    --tmux-only)       INSTALL_STATUSLINE=0; shift ;;
    --theme)           THEME="${2:?--theme requires a value}"; shift 2 ;;
    --caps)            CAPS="${2:?--caps requires a value}"; shift 2 ;;
    --battery)         BATTERY="${2:?--battery requires a value}"; shift 2 ;;
    -h|--help)         usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

backup_if_exists() {
  local dst="$1"
  if [[ -e "$dst" || -L "$dst" ]]; then
    local stamp
    stamp="$(date +%Y%m%d-%H%M%S)"
    cp -a "$dst" "${dst}.bak.${stamp}"
    echo "Backed up ${dst} -> ${dst}.bak.${stamp}"
  fi
}

if [[ "$INSTALL_STATUSLINE" -eq 1 ]]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: cargo is required to build agy-cockpit from source." >&2
    exit 1
  fi
  (cd "${REPO_DIR}" && cargo build --release)
  mkdir -p "${BIN_DIR}"
  install -m 755 "${REPO_DIR}/target/release/agy-cockpit" "${BIN_TARGET}"
  echo "Installed binary -> ${BIN_TARGET}"
fi

if [[ "$INSTALL_TMUX" -eq 1 ]]; then
  backup_if_exists "${TMUX_TARGET}"
  install -m 644 "${REPO_DIR}/tmux.conf" "${TMUX_TARGET}"
  echo "Installed tmux.conf -> ${TMUX_TARGET}"
fi

if [[ -x "${BIN_TARGET}" ]]; then
  [[ -n "${THEME}" ]]   && "${BIN_TARGET}" --set-theme "${THEME}" --quiet
  [[ -n "${CAPS}" ]]    && "${BIN_TARGET}" --set-caps "${CAPS}" --quiet
  [[ -n "${BATTERY}" ]] && "${BIN_TARGET}" --set-battery "${BATTERY}" --quiet
  if [[ -n "${TMUX:-}" ]]; then
    [[ "$INSTALL_TMUX" -eq 1 ]] && tmux source-file "${TMUX_TARGET}" 2>/dev/null || true
    "${BIN_TARGET}" --sync-tmux 2>/dev/null || true
    echo "Reloaded and synced active tmux session."
  fi
fi

echo
echo "Done. Enable inside Antigravity CLI with:"
echo "  /statusline ~/.local/bin/agy-cockpit"
echo "Switch themes anytime with Ctrl-b T inside tmux, or:"
echo "  ~/.local/bin/agy-cockpit --themes"
