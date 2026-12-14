#!/bin/sh
# Run inside a clean Ubuntu userspace with the test X11 socket and cookie mounted.
set -eu
app=$1
export APPIMAGE_EXTRACT_AND_RUN=1
"$app" --version
"$app" list | grep -F '640x480+0+0'
if error=$(env -u DISPLAY -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 "$app" list 2>&1); then
    echo "list unexpectedly succeeded without a display" >&2
    exit 1
fi
printf '%s\n' "$error" | grep -F 'DISPLAY is not set'
