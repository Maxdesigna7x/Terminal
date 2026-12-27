#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --release
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/term"
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/term" "$bin"

theme="$data/icons/hicolor"
mkdir -p "$theme/scalable/apps"
cat > "$theme/scalable/apps/term.svg" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <rect x="32" y="32" width="448" height="448" rx="96" fill="#181818" stroke="#363638" stroke-width="14"/>
  <path d="M132 184 L224 256 L132 328" fill="none" stroke="#e6e6e6" stroke-width="34" stroke-linecap="round" stroke-linejoin="round"/>
  <line x1="252" y1="328" x2="372" y2="328" stroke="#e6e6e6" stroke-width="34" stroke-linecap="round"/>
</svg>
SVG
touch "$theme"
if command -v gtk4-update-icon-cache >/dev/null; then gtk4-update-icon-cache -qtf "$theme"; fi

mkdir -p "$data/applications"
cat > "$data/applications/term.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Terminal
GenericName=Terminal minimalista
Comment=Terminal ultrarrápida con pestañas de estado y atajos Ctrl+C / Ctrl+V / Ctrl+Q
Exec="$bin"
Icon=term
Terminal=false
X-TerminalArgExec=-e
X-TerminalArgDir=--working-directory=
Categories=System;TerminalEmulator;
Keywords=terminal;consola;shell;term;
StartupWMClass=term
DESKTOP

if command -v update-desktop-database >/dev/null; then
    update-desktop-database "$data/applications"
fi
