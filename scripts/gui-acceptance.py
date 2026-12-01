#!/usr/bin/python3
"""Test the GUI via AT-SPI and RTSP on two virtual X11 monitors."""

import argparse
import json
import os
from pathlib import Path
import re
import signal
import socket
import subprocess as sp
import sys
import tempfile
import time
from contextlib import ExitStack

import gi

if "--inside" in sys.argv:
    gi.require_version("Atspi", "2.0")
    gi.require_version("Gdk", "3.0")
    gi.require_version("Gtk", "3.0")  # Read the X11 clipboard to verify the copied URL.
    from gi.repository import Atspi, Gdk, GLib, Gtk


def wait_for(description, check):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        while GLib.MainContext.default().iteration(False):
            pass
        result = check()
        if result:
            return result
        time.sleep(0.08)
    observed = [(node.get_role_name(), node.get_name()) for node in tree(Atspi.get_desktop(0))
                if node.get_role() in (Atspi.Role.FRAME, Atspi.Role.LABEL, Atspi.Role.TEXT,
                                       Atspi.Role.SPIN_BUTTON, Atspi.Role.PUSH_BUTTON)]
    raise RuntimeError(f"Timed out waiting for {description}. GUI state: {observed}")


def tree(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from tree(child)


def control(root, role, name):
    return wait_for(name, lambda: next((node for node in tree(root)
                                        if node.get_role() == role and node.get_name() == name), None))


def action(node, name="click"):
    for index in range(node.get_n_actions()):
        if node.get_action_name(index) == name:
            assert node.do_action(index), name
            return
    raise RuntimeError(f"{node.get_name()} has no action named {name}")


def picker_showing(window, current):
    def matches(node):
        return node.get_role() == Atspi.Role.COMBO_BOX and any(
            child.get_name().startswith(current) for child in tree(node))
    return wait_for(f"picker showing {current}", lambda: next(
        (node for node in tree(window) if matches(node)), None))


def choose(picker, target, key):
    toggle = next(node for node in tree(picker) if node.get_role() in (
        Atspi.Role.PUSH_BUTTON, Atspi.Role.TOGGLE_BUTTON))
    action(toggle)
    wait_for(f"option {target} to appear", lambda: any(
        node.get_name().startswith(target) for node in tree(picker)))
    for press in (*(key if isinstance(key, tuple) else (key,)), Gdk.KEY_Return):
        assert Atspi.generate_keyboard_event(press, None, Atspi.KeySynthType.SYM)
    wait_for(f"selection of {target}", lambda: any(
        node.get_name().startswith(target) for node in tree(toggle)))


def verify_video(url, expected_codec, dimensions):
    probe = sp.check_output(["ffprobe", "-v", "error", "-rtsp_transport", "tcp", "-count_frames",
                             "-read_intervals", "%+#3", "-select_streams", "v:0", "-show_entries",
                             "stream=codec_name,width,height,r_frame_rate,nb_read_frames", "-of",
                             "json", url], timeout=20)
    stream, = json.loads(probe)["streams"]
    assert (stream["codec_name"], stream["width"], stream["height"],
            stream["r_frame_rate"]) == (expected_codec, *dimensions, "15/1"), stream
    assert int(stream["nb_read_frames"]) >= 1, stream


def exercise(app, screenshot, nvidia):
    role = Atspi.Role
    window = control(Atspi.get_desktop(0), role.FRAME, "Screen RTSP")

    def button(name):
        return control(window, role.PUSH_BUTTON, name)

    def spin(name, value):
        widget = control(window, role.SPIN_BUTTON, name)
        assert widget.set_current_value(value) and widget.get_current_value() == value

    choose(picker_showing(window, "LEFT"), "RIGHT", Gdk.KEY_End)
    codec = picker_showing(window, "H.264")
    encoder = picker_showing(window, "CPU")
    resolution = picker_showing(window, "Original")

    ip = control(window, role.TEXT, "IP address")
    assert ip.set_text_contents("127.0.0.1")
    with socket.socket() as reserved:
        reserved.bind(("127.0.0.1", 0))
        reserved.listen()
        port = reserved.getsockname()[1]
        spin("Port", port)
        spin("FPS", 15)
        spin("Bitrate (kbit/s)", 2400)
        action(button("Start streaming"))
        wait_for("the busy-port error", lambda: any(
            node.get_role() == role.LABEL and str(port) in node.get_name()
            and "rtsp://" not in node.get_name() for node in tree(window)))

    url = f"rtsp://127.0.0.1:{port}/screen"
    def port_closed():
        with socket.socket() as sock:
            return sock.connect_ex(("127.0.0.1", port)) != 0

    def start_and_verify(expected_codec, dimensions=(320, 240)):
        action(button("Start streaming"))
        control(window, role.LABEL, url)
        for widget in (codec, encoder, resolution):
            assert not widget.get_state_set().contains(Atspi.StateType.SENSITIVE)
        verify_video(url, expected_codec, dimensions)

    def stop():
        action(button("Stop streaming"))
        wait_for("the port to close after stopping", port_closed)
        button("Start streaming")

    def tab(name):
        label = control(window, role.LABEL, name)
        # Xvfb runs without a window manager. The test window starts at (0, 0).
        # GTK 4.14 supports window-relative coordinates through AT-SPI.
        rect = label.get_extents(Atspi.CoordType.WINDOW)
        assert Atspi.generate_mouse_event(rect.x + rect.width // 2, rect.y + rect.height // 2, "b1c")


    start_and_verify("h264")
    tab("Monitoring")
    def stats_match(clients):
        for node in tree(window):
            if node.get_role() != role.LABEL:
                continue
            match = re.fullmatch(r"Viewers: (\d+) · ([0-9.]+) FPS · (\d+) kbit/s · Dropped frames: (\d+)", node.get_name())
            if match and int(match[1]) == clients:
                return (float(match[2]) > 0 and int(match[3]) > 0) if clients else float(match[2]) == 0
        return False

    wait_for("0 client", lambda: stats_match(0))
    with ExitStack() as viewers:
        for count in (1, 2):
            transport = "udp" if count == 1 else "tcp"
            viewer = sp.Popen(["gst-launch-1.0", "-q", "rtspsrc", f"location={url}",
                               f"protocols={transport}", "latency=100", "!", "rtph264depay",
                               "!", "fakesink"], stdout=sp.DEVNULL)
            viewers.callback(viewer.wait, 5)
            viewers.callback(viewer.terminate)
            wait_for(f"{count} active viewers with measured FPS and bitrate", lambda: stats_match(count))
        def monitor_values():
            labels = " ".join(node.get_name() for node in tree(window)
                               if node.get_role() == role.LABEL)
            return (all(value in labels for value in ("320 × 240", "Process CPU", "NVENC",
                      "Capture queue", "127.0.0.1 · TCP", "127.0.0.1 · UDP"))
                    and re.search(r"Total send rate [1-9][0-9.]* kbit/s", labels)
                    and re.search(r"Encoding latency [0-9.]+ ms", labels)
                    and len(re.findall(r"loss [0-9.]+% · jitter [0-9.]+ ms", labels)) == 2)
        wait_for("metrics for both transports", monitor_values)
        if screenshot:
            frame = window.get_extents(Atspi.CoordType.SCREEN)
            pixbuf = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),
                                                frame.x, frame.y, frame.width, frame.height)
            pixbuf.savev(screenshot, "png", [], [])
    wait_for("zero viewers after disconnect", lambda: stats_match(0))
    action(button("Copy URL"))
    clipboard = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    wait_for("the URL on the clipboard", lambda: clipboard.wait_for_text() == url)

    stop()
    tab("Settings")
    choose(resolution, "Custom", Gdk.KEY_End)
    size = control(window, role.TEXT, "Width × height (px)")
    assert size.set_text_contents("881x312")
    action(button("Start streaming"))
    wait_for("the odd-dimension warning", lambda: any("even numbers" in n.get_name() for n in tree(window)))
    assert size.set_text_contents("880x312")
    start_and_verify("h264", (880, 312))
    stop()
    choose(resolution, "720p", (Gdk.KEY_Home, Gdk.KEY_Down, Gdk.KEY_Down))
    choose(codec, "H.265", Gdk.KEY_End)
    start_and_verify("hevc", (1280, 720))
    stop()
    choose(resolution, "1080p", (Gdk.KEY_Home, Gdk.KEY_Down))
    start_and_verify("hevc", (1920, 1080))
    if nvidia:
        stop()
        choose(encoder, "NVIDIA NVENC", Gdk.KEY_End)
        start_and_verify("hevc", (1920, 1080))


    if nvidia:
        stop()
        choose(codec, "H.264", Gdk.KEY_Home)
        start_and_verify("h264", (1920, 1080))
    action(window, "window.close")
    assert app.wait(timeout=8) == 0
    wait_for("the port to close after GUI exit", port_closed)
    encoders = "CPU and NVIDIA NVENC" if nvidia else "CPU"
    print(f"PASS: H.264/CPU defaults, monitor selection, busy-port recovery, URL copy, "
          f"H.264/H.265 decoding ({encoders}) at 15 fps, custom size, both tabs, viewer counts, RTCP, encoder statistics, stop and exit.")


def inside(args):
    for name, geometry, output in [("LEFT", "960/260x720/190+0+0", "screen"),
                                   ("RIGHT", "320/86x240/65+960+0", "none")]:
        sp.run(["xrandr", "--setmonitor", name, geometry, output], check=True)
    app = sp.Popen([args.binary], start_new_session=True, env={**os.environ, "LANGUAGE": "vi"})
    try:
        exercise(app, args.screenshot, args.nvidia)
    finally:
        # Also stop the streaming process if an acceptance check fails.
        try:
            os.killpg(app.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        app.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="Path to the executable or AppImage")
    parser.add_argument("--screenshot", help="Save a PNG of the streaming GUI on Xvfb")
    parser.add_argument("--nvidia", action="store_true", help="Also test H.264 and H.265 on an NVIDIA GPU with NVENC")
    parser.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.inside:
        inside(args)
        return

    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, XDG_SESSION_TYPE="x11", GDK_BACKEND="x11", GTK_A11Y="atspi",
                   GSK_RENDERER="cairo", GSETTINGS_BACKEND="memory", GIO_USE_VFS="local")
        for key in ("WAYLAND_DISPLAY", "AT_SPI_BUS_ADDRESS"):
            env.pop(key, None)
        for key in ("RUNTIME_DIR", "CACHE_HOME", "CONFIG_HOME", "DATA_HOME", "STATE_HOME"):
            path = Path(tmp, key)
            path.mkdir(mode=0o700)
            env[f"XDG_{key}"] = str(path)
        command = ["xvfb-run", "-a", "-s", "-screen 0 1280x720x24 -nolisten tcp -noreset",
                   "dbus-run-session", "--", sys.executable, __file__, "--inside",
                   str(args.binary.resolve(strict=True))]
        if args.screenshot:
            command.extend(["--screenshot", args.screenshot])
        if args.nvidia:
            command.append("--nvidia")
        sp.run(command, check=True, env=env, timeout=120)


if __name__ == "__main__":
    main()
