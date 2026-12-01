#!/usr/bin/env bash
# Build the Jammy plugin against SDK 11.1 for the P1–P7 NVENC preset API.
set -euo pipefail
root=$(cd -- "$(dirname -- "$0")/.." && pwd)
out=${1:-"$root/target/nvcodec"}
archive=gst-plugins-bad-1.20.3.tar.xz
sha256=7a11c13b55dd1d2386dd902219e41cbfcdda8e1e0aa3e738186c95074b35da4f

if ! pkg-config --exists 'gstreamer-1.0 >= 1.20' 'gstreamer-1.0 < 1.21' \
        'ffnvcodec >= 11.1' 'ffnvcodec < 11.2'; then
    echo "Build requires GStreamer 1.20 and libffmpeg-nvenc-dev 11.1 on Ubuntu 22.04." >&2
    exit 1
fi
headers=$(pkg-config --variable=includedir ffnvcodec)/ffnvcodec
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
if [[ -n ${GST_BAD_SOURCE_ARCHIVE:-} ]]; then
    cp -- "$GST_BAD_SOURCE_ARCHIVE" "$work/$archive"
else
    curl -fsSL --retry 3 "https://gstreamer.freedesktop.org/src/gst-plugins-bad/$archive" -o "$work/$archive"
fi
(cd "$work" && printf '%s  %s\n' "$sha256" "$archive" | sha256sum -c - && tar -xf "$archive")
source_dir="$work/gst-plugins-bad-1.20.3"
install -m 644 "$headers/nvEncodeAPI.h" "$source_dir/sys/nvcodec/nvEncodeAPI.h"
patch --batch --fuzz=0 -d "$source_dir" -p1 -i "$root/packaging/nvcodec-p4.patch"
meson setup --buildtype=release --wrap-mode=nofallback -Dauto_features=disabled \
    -Dnvcodec=enabled "$work/build" "$source_dir"
ninja -C "$work/build" sys/nvcodec/libgstnvcodec.so

mkdir -p "$out/source/scripts" "$out/source/packaging"
install -s -m 755 "$work/build/sys/nvcodec/libgstnvcodec.so" "$out/libgstnvcodec.so"
install -m 644 "$work/$archive" "$headers/nvEncodeAPI.h" "$source_dir/COPYING" "$out/source/"
install -m 644 "$root/packaging/nvcodec-p4.patch" "$out/source/packaging/"
install -m 755 "$root/scripts/build-nvcodec.sh" "$out/source/scripts/"
