#!/usr/bin/env bash
# Build on the oldest Ubuntu Desktop release that will run the image.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
if [[ $(uname -sm) != "Linux x86_64" ]]; then
    echo "Building this AppImage requires an x86_64 Linux host." >&2
    exit 1
fi

# Report the exact Cargo output even with a custom CARGO_TARGET_DIR.
metadata=$(cargo metadata --format-version 1 --locked --no-deps)
target_dir=$(python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])' <<< "$metadata")
version=$(python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "screen-rtsp"))' <<< "$metadata")
cargo build --release --locked --bin screen-rtsp

mkdir -p dist
stage=$(mktemp -d)
publish=$(mktemp -d -- dist/.release.XXXXXXXX)
trap 'rm -rf -- "$stage" "$publish"' EXIT

# Official release https://github.com/AppImage/type2-runtime/releases/tag/20251108
runtime="$stage/runtime"
if [[ -n ${APPIMAGE_RUNTIME:-} ]]; then
    cp -- "$APPIMAGE_RUNTIME" "$runtime"
else
    curl --fail --show-error --silent --location --retry 3 \
        https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
        --output "$runtime"
fi
digest=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
printf '%s  %s\n' "$digest" "$runtime" | sha256sum --check

nvcodec_args=()
if [[ $(pkg-config --modversion gstreamer-1.0) == 1.20.* ]]; then
    # Jammy's stock encoder selects legacy presets removed in recent NVIDIA drivers.
    ./scripts/build-nvcodec.sh "$stage/nvcodec"
    nvcodec_args+=("$stage/nvcodec")
fi
python3 packaging/build-appdir.py "$target_dir/release/screen-rtsp" "$stage/AppDir" "${nvcodec_args[@]}"
mksquashfs "$stage/AppDir" "$stage/payload" -comp zstd -all-root -noappend -no-xattrs -no-progress >/dev/null

name="screen-rtsp-${version}-x86_64.AppImage"
cat "$runtime" "$stage/payload" > "$publish/$name"
chmod 755 "$publish/$name"
# Verify the embedded filesystem and execute the actual entry point without FUSE.
offset=$("$publish/$name" --appimage-offset)
[[ $offset = "$(stat -c %s "$runtime")" ]]
unsquashfs -s -o "$offset" "$publish/$name" >/dev/null
# TMPDIR isolates concurrent extraction from another copy of this same release.
actual=$(TMPDIR="$stage" "$publish/$name" --appimage-extract-and-run --version)
[[ $actual = "screen-rtsp $version" ]] || { echo "Version trong AppImage: $actual" >&2; exit 1; }
(cd "$publish" && sha256sum "$name" > "$name.sha256")
# Keep the image and its checksum from the same build if two releases finish together.
(
    flock -x 9
    mv -f -- "$publish/$name" "$publish/$name.sha256" dist/
) 9<dist
printf 'Created %s\n' "dist/$name" "dist/$name.sha256"
