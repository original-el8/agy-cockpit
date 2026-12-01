#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
AGY_DIR="${AGY_CONFIG_DIR:-$HOME/.gemini/antigravity-cli}"
INSTALL_SL=1
INSTALL_TMUX=1
USE_SYMLINK=0
THEME=""
CAPS=""
BATTERY=""

usage() {
  cat <<'EOF'
Usage: ./install.sh [OPTIONS]

Install the Antigravity CLI statusline and synchronized tmux configuration.
Existing target files are backed up with a timestamp before replacement.

Options:
  --statusline-only       Install statusline.py only
  --tmux-only             Install ~/.tmux.conf only
  --symlink               Symlink files from this checkout instead of copying
  --theme <name>          Set initial theme (amber, midnight, obsidian, tokyo,
                          synthwave, jade, nord, catppuccin)
  --caps <round|block>    Set pill endcap style (default: round)
  --battery <auto|on|off> Set laptop battery display mode (default: auto)
  -h, --help              Show this help message
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --statusline-only) INSTALL_TMUX=0 ;;
    --tmux-only) INSTALL_SL=0 ;;
    --symlink) USE_SYMLINK=1 ;;
    --theme)
      THEME="${2:?--theme requires a value}"
      shift
      ;;
    --caps)
      CAPS="${2:?--caps requires a value}"
      shift
      ;;
    --battery)
      BATTERY="${2:?--battery requires a value}"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

backup_if_needed() {
  local target="$1"
  if [ -e "$target" ] && [ ! -L "$target" ]; then
    local bak="${target}.bak.$(date +%Y%m%d_%H%M%S)"
    cp -a "$target" "$bak"
    echo "Backed up $target -> $bak"
  fi
}

install_item() {
  local src="$1"
  local dst="$2"
  mkdir -p "$(dirname "$dst")"
  backup_if_needed "$dst"
  if [ "$USE_SYMLINK" -eq 1 ]; then
    ln -sfn "$src" "$dst"
    echo "Linked $dst -> $src"
  else
    cp "$src" "$dst"
    echo "Installed $dst"
  fi
}

if [ "$INSTALL_SL" -eq 1 ]; then
  SL_DST="$AGY_DIR/statusline.py"
  install_item "$REPO_DIR/statusline.py" "$SL_DST"
  chmod +x "$SL_DST"
  if [ -n "$THEME" ]; then
    "$SL_DST" --set-theme "$THEME" --quiet
    echo "Set active theme: $THEME"
  fi
  if [ -n "$CAPS" ]; then
    "$SL_DST" --set-caps "$CAPS" --quiet
    echo "Set pill cap style: $CAPS"
  fi
  if [ -n "$BATTERY" ]; then
    "$SL_DST" --set-battery "$BATTERY" --quiet
    echo "Set battery mode: $BATTERY"
  fi
fi

if [ "$INSTALL_TMUX" -eq 1 ]; then
  TMUX_DST="$HOME/.tmux.conf"
  install_item "$REPO_DIR/tmux.conf" "$TMUX_DST"
  if [ -n "${TMUX:-}" ] && command -v tmux >/dev/null 2>&1; then
    tmux source-file "$TMUX_DST"
    echo "Reloaded live tmux configuration"
  fi
fi

cat <<'EOF'

Next step inside Antigravity CLI (agy):
  /statusline ~/.gemini/antigravity-cli/statusline.py

Preview all themes:
  ~/.gemini/antigravity-cli/statusline.py --themes

Live animation preview:
  ~/.gemini/antigravity-cli/statusline.py --demo
EOF
