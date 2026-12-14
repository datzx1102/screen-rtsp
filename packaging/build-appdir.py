"""Assemble the Ubuntu desktop payload used by release-appimage.sh."""

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys


ASSETS = Path(__file__).resolve().parent
APP_ID = "io.github.screenrtsp.ScreenRTSP"
# Include elements that gst-rtsp-server constructs internally for RTP and RTCP.
ELEMENTS = (
    "queue", "videorate", "videoconvert", "videoscale", "x264enc", "x265enc",
    "h264parse", "h265parse", "rtph264pay", "rtph265pay", "videotestsrc",
    "ximagesrc", "pipewiresrc", "rtpbin", "rtpsession", "multiudpsink", "udpsrc",
    "appsink", "appsrc",
)


# Use the system glibc and, for GPU encoding, the installed graphics driver.
HOST_SONAMES = {
    "ld-linux-x86-64.so.2", "libc.so.6", "libm.so.6", "libpthread.so.0",
    "libdl.so.2", "librt.so.1", "libresolv.so.2", "libutil.so.1", "libanl.so.1",
    "libcuda.so.1", "libnvcuvid.so.1",
}
MEDIA_PREFIXES = ("libgst", "libx264.", "libx265.", "libnuma.", "liborc-",
                  "libunwind.", "libdw.", "libelf.")


def output(*args):
    return subprocess.check_output(args, text=True, env={**os.environ, "LC_ALL": "C"})


def stage(source, destination, mode=0o644):
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    destination.chmod(mode)
    return Path(source).resolve()


def collect_native_files(executable, tree, local_nvcodec):
    staged = {stage(executable, tree / "usr/bin/screen-rtsp", 0o755)}
    xrandr = shutil.which("xrandr")
    if not xrandr:
        sys.exit("Install xrandr from the x11-xserver-utils package.")
    staged.add(stage(xrandr, tree / "usr/bin/xrandr", 0o755))

    # A machine without an NVIDIA GPU can inspect the plugin by name. Its
    # nvh264enc and nvh265enc factories appear only on a capable desktop.
    components = ELEMENTS if local_nvcodec else (*ELEMENTS, "nvcodec")
    for name in components:
        report = output("gst-inspect-1.0", name)
        match = re.search(r"^\s*Filename\s+(.+)$", report, re.MULTILINE)
        if not match:
            sys.exit(f"Could not find the GStreamer plugin for {name}")
        plugin = Path(match[1].strip())
        if plugin.resolve() not in staged:
            staged.add(stage(plugin, tree / "usr/lib/gstreamer-1.0" / plugin.name))
    if local_nvcodec:
        staged.add(stage(local_nvcodec, tree / "usr/lib/gstreamer-1.0" / local_nvcodec.name))

    scanner = next(p for p in output("dpkg-query", "-L", "libgstreamer1.0-0").splitlines()
                   if p.endswith("/gst-plugin-scanner"))
    staged.add(stage(scanner, tree / "usr/libexec/gst-plugin-scanner", 0o755))

    # Collect transitive dependencies of the executable, helper and plugins.
    libraries = {}
    for path in sorted(staged):
        deps = output("ldd", path)
        if "=> not found" in deps:
            sys.exit(f"Missing library while packaging {path}:\n{deps}")
        for soname, origin in re.findall(r"^\s*(\S+) => (/.+?) \(0x", deps, re.MULTILINE):
            if soname in HOST_SONAMES or soname.startswith("libnvidia-"):
                continue
            previous = libraries.setdefault(soname, Path(origin).resolve())
            if not previous.samefile(origin):
                sys.exit(f"Two different libraries share SONAME {soname}")
    for soname, path in libraries.items():
        directory = tree / "usr/lib"
        if not soname.startswith(MEDIA_PREFIXES):
            directory /= "fallback"
        staged.add(stage(path, directory / soname))
    staged.discard(executable.resolve())
    if local_nvcodec:
        staged.remove(local_nvcodec.resolve())
    return staged


def native_licenses(files, destination):
    # Use the Debian package database for installed files. Also accept an
    # extracted Ubuntu sysroot for gst-rtsp-server on build machines.
    system_paths = {str(path) for path in files}
    # Jammy packages can still register /lib paths on a merged-/usr system.
    system_paths.update(str(path).removeprefix("/usr") for path in files
                        if path.is_relative_to("/usr/lib"))
    query = subprocess.run(["dpkg-query", "-S", *sorted(system_paths)],
                           stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    owners = {}
    for line in query.stdout.splitlines():
        if ": " in line:
            package, filename = line.split(": ", 1)
            owners[str(Path(filename).resolve())] = package.split(":")[0]

    for path in files:
        package = owners.get(str(path))
        if package:
            copyright_file = Path("/usr/share/doc") / package / "copyright"
        elif "usr" in path.parts and (path.name.startswith("libgstrtspserver-1.0.so")
                                      or path.name in {"libgstx265.so", "libgstvideoparsersbad.so"}):
            package = ("gstreamer1.0-plugins-bad" if path.name in {"libgstx265.so", "libgstvideoparsersbad.so"}
                       else "libgstrtspserver-1.0-0")
            usr = next(parent for parent in path.parents if parent.name == "usr")
            copyright_file = usr / "share/doc" / package / "copyright"
        else:
            sys.exit(f"Could not identify the Ubuntu package owning {path} to include its copyright information.")
        stage(copyright_file, destination / "ubuntu" / package / "copyright")
    shutil.copytree("/usr/share/common-licenses", destination / "common-licenses",
                    symlinks=True)


def rust_licenses(destination):
    metadata = json.loads(output("cargo", "metadata", "--locked", "--format-version", "1",
                                 "--filter-platform", "x86_64-unknown-linux-gnu"))
    packages = [p for p in metadata["packages"] if p["source"]]
    inventory = []
    for package in packages:
        name = f'{package["name"]}-{package["version"]}'
        inventory.append(f'{name}\t{package["license"] or ""}')
        directory = Path(package["manifest_path"]).parent
        notices = [p for p in directory.iterdir()
                   if p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "COPYRIGHT"))]
        if package["license_file"]:
            notices.append(directory / package["license_file"])
        for notice in notices:
            if notice.is_file():
                stage(notice, destination / "rust" / name / notice.name)
            elif notice.is_dir():
                shutil.copytree(notice, destination / "rust" / name / notice.name, dirs_exist_ok=True)
    (destination / "rust-crates.tsv").write_text("\n".join(sorted(inventory)) + "\n")


def build(executable, tree, nvcodec_dir):
    docs = tree / "usr/share/doc/screen-rtsp"
    stage(ASSETS / "AppRun", tree / "AppRun", 0o755)
    stage(ASSETS / f"{APP_ID}.desktop", tree / f"usr/share/applications/{APP_ID}.desktop")
    icon = Path(f"usr/share/icons/hicolor/scalable/apps/{APP_ID}.svg")
    stage(ASSETS / f"{APP_ID}.svg", tree / icon)
    (tree / f"{APP_ID}.desktop").symlink_to(f"usr/share/applications/{APP_ID}.desktop")
    (tree / f"{APP_ID}.svg").symlink_to(icon)
    (tree / ".DirIcon").symlink_to(icon)
    stage(ASSETS / "appimage-runtime.LICENSE", docs / "appimage-runtime.LICENSE")
    local_nvcodec = None
    if nvcodec_dir is not None:
        local_nvcodec = nvcodec_dir / "libgstnvcodec.so"
        shutil.copytree(nvcodec_dir / "source", docs / "nvcodec-source")
    native_licenses(collect_native_files(executable, tree, local_nvcodec), docs)
    rust_licenses(docs)


if __name__ == "__main__":
    build(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]) if len(sys.argv) > 3 else None)
