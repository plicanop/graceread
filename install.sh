#!/usr/bin/env bash
set -Eeuo pipefail

# GraceRead end-user installer for Linux.
# Set GRACEREAD_REPO=OWNER/REPOSITORY to override this value.
REPO="${GRACEREAD_REPO:-https://github.com/plicanop/graceread}"

if [[ "$REPO" == "https://github.com/plicanop/graceread" ]]; then
  echo "ERROR: Set the GitHub repository in install.sh (https://github.com/plicanop/graceread) first." >&2
  exit 1
fi

command -v curl >/dev/null 2>&1 || { echo "ERROR: curl is required." >&2; exit 1; }
command -v python3 >/dev/null 2>&1 || { echo "ERROR: python3 is required to read GitHub release metadata." >&2; exit 1; }

case "$(uname -m)" in
  x86_64|amd64) ARCH="x64" ;;
  aarch64|arm64) ARCH="arm64" ;;
  *) echo "ERROR: Unsupported CPU architecture: $(uname -m)" >&2; exit 1 ;;
esac

API_URL="https://api.github.com/repos/${REPO}/releases/latest"
echo "Finding the latest GraceRead release from ${REPO}..."
RELEASE_JSON="$(curl -fsSL \
  -H 'Accept: application/vnd.github+json' \
  -H 'X-GitHub-Api-Version: 2022-11-28' \
  -H 'User-Agent: GraceRead-Installer' \
  "$API_URL")"

DOWNLOAD_URL="$(python3 -c '
import json, sys
release = json.loads(sys.argv[1])
arch = sys.argv[2]
assets = release.get("assets", [])
apps = [a for a in assets if a.get("name", "").lower().endswith(".appimage")]
if not apps:
    raise SystemExit("No AppImage asset found in the latest release. Check that the release workflow has completed.")
needles = ("aarch64", "arm64") if arch == "arm64" else ("x86_64", "amd64", "x64")
all_arch_markers = ("aarch64", "arm64", "x86_64", "amd64", "x64")
matching = [a for a in apps if any(n in a.get("name", "").lower() for n in needles)]
if matching:
    asset = matching[0]
elif any(any(n in a.get("name", "").lower() for n in all_arch_markers) for a in apps):
    raise SystemExit("The release does not contain an AppImage for this CPU architecture.")
elif len(apps) == 1:
    asset = apps[0]
else:
    raise SystemExit("Could not determine which AppImage matches this CPU architecture.")
print(asset["browser_download_url"])
' "$RELEASE_JSON" "$ARCH")"

APP_DIR="${HOME}/.local/opt/graceread"
BIN_DIR="${HOME}/.local/bin"
DESKTOP_DIR="${HOME}/.local/share/applications"
APP_PATH="${APP_DIR}/GraceRead.AppImage"

mkdir -p "$APP_DIR" "$BIN_DIR" "$DESKTOP_DIR"
echo "Downloading GraceRead..."
curl -fL --retry 3 "$DOWNLOAD_URL" -o "$APP_PATH"
chmod +x "$APP_PATH"
ln -sfn "$APP_PATH" "${BIN_DIR}/graceread"

cat > "${DESKTOP_DIR}/graceread.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=GraceRead
Comment=GraceRead desktop application
Exec="${APP_PATH}"
Terminal=false
Categories=Utility;Education;
DESKTOP

if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "NOTE: Add ${BIN_DIR} to PATH to launch GraceRead with: graceread"
fi

echo
echo "GraceRead has been installed for this user."
echo "Launch it from your application menu, or run: ${APP_PATH}"
echo "If AppImage reports a FUSE error, install your distribution's AppImage/FUSE compatibility package."
