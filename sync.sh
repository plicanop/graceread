#!/usr/bin/env bash
set -Eeuo pipefail

# GraceRead contributor setup for Linux (Arch, Debian/Ubuntu, Fedora).
ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

if [[ ! -f package.json || ! -f src-tauri/Cargo.toml ]]; then
  echo "Run ./sync.sh from the GraceRead repository root (package.json and src-tauri/Cargo.toml must exist)." >&2
  exit 1
fi

need_sudo() {
  if [[ "${EUID}" -eq 0 ]]; then SUDO=""; else SUDO="sudo"; fi
}
need_sudo

. /etc/os-release
case "${ID:-unknown}" in
  arch|endeavouros|manjaro)
    echo 'Installing Tauri system dependencies (Arch family)...'
    $SUDO pacman -S --needed --noconfirm webkit2gtk-4.1 base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool pkgconf unzip
    ;;
  ubuntu|debian|linuxmint|pop)
    echo 'Installing Tauri system dependencies (Debian/Ubuntu family)...'
    $SUDO apt-get update
    $SUDO apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf pkg-config unzip
    ;;
  fedora)
    echo 'Installing Tauri system dependencies (Fedora)...'
    $SUDO dnf install -y webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel gcc gcc-c++ make pkgconf-pkg-config unzip
    ;;
  *)
    echo "Unsupported Linux distribution: ${ID:-unknown}. See https://v2.tauri.app/start/prerequisites/ for your distribution's packages." >&2
    exit 1
    ;;
esac

if ! command -v rustup >/dev/null 2>&1; then
  echo 'Installing Rust via rustup...'
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
fi
export PATH="$HOME/.cargo/bin:$PATH"
rustup default stable

# Install a current Node.js LTS in the user's home directory when Node 20+ is not available.
NODE_MAJOR=0
if command -v node >/dev/null 2>&1; then
  NODE_MAJOR="$(node -p 'Number(process.versions.node.split(".")[0])')"
fi
if [[ "$NODE_MAJOR" -lt 20 ]]; then
  echo 'Installing fnm and the latest Node.js LTS...'
  if ! command -v fnm >/dev/null 2>&1; then
    curl -fsSL https://fnm.vercel.app/install | bash -s -- --skip-shell
  fi
  export PATH="$HOME/.local/share/fnm:$PATH"
  if ! command -v fnm >/dev/null 2>&1; then
    echo 'fnm was installed but could not be found. Open a new terminal and rerun ./sync.sh.' >&2
    exit 1
  fi
  eval "$(fnm env --shell bash)"
  fnm install --lts
  fnm use --lts
fi

if ! command -v npm >/dev/null 2>&1; then
  echo 'npm is still missing. Install Node.js LTS and rerun ./sync.sh.' >&2
  exit 1
fi

if [[ -f package-lock.json ]]; then
  npm ci
else
  echo 'No package-lock.json found; using npm install.'
  npm install
fi
cargo fetch --manifest-path src-tauri/Cargo.toml

echo
echo 'GraceRead development environment is ready.'
echo 'Start the app with: npm run tauri dev'
