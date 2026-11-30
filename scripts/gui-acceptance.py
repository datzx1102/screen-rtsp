#!/usr/bin/python3
"""Kiểm thử GUI qua AT-SPI và RTSP trên hai màn hình X11 ảo."""

import argparse
import json
import os
from pathlib import Path
import signal
import socket
import subprocess as sp
import sys
import tempfile
import time

import gi

if "--inside" in sys.argv:
    gi.require_version("Atspi", "2.0")
    gi.require_version("Gdk", "3.0")
    gi.require_version("Gtk", "3.0")  # Đọc clipboard X11 để kiểm tra URL đã sao chép.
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
    raise RuntimeError(f"Quá hạn khi chờ {description}. Trạng thái GUI: {observed}")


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
    raise RuntimeError(f"{node.get_name()} thiếu thao tác {name}")


def exercise(app, screenshot):
    role = Atspi.Role
    window = control(Atspi.get_desktop(0), role.FRAME, "Screen RTSP")

    def button(name):
        return control(window, role.PUSH_BUTTON, name)

    def spin(name, value):
        widget = control(window, role.SPIN_BUTTON, name)
        assert widget.set_current_value(value) and widget.get_current_value() == value

    picker = wait_for("bộ chọn màn hình", lambda: next(
        (node for node in tree(window) if node.get_role() == role.COMBO_BOX), None))
    wait_for("nạp danh sách màn hình", lambda: any(
        node.get_name().startswith("LEFT") for node in tree(picker)))
    toggle = next(node for node in tree(picker)
                  if node.get_role() in (role.PUSH_BUTTON, role.TOGGLE_BUTTON))
    action(toggle)
    wait_for("mở danh sách màn hình", lambda: any(
        node.get_name().startswith("RIGHT") for node in tree(picker)))
    for key in (Gdk.KEY_End, Gdk.KEY_Return):
        assert Atspi.generate_keyboard_event(key, None, Atspi.KeySynthType.SYM)
    wait_for("chọn màn hình RIGHT", lambda: any(
        node.get_name().startswith("RIGHT") for node in tree(toggle)))

    ip = control(window, role.TEXT, "Địa chỉ IP")
    assert ip.set_text_contents("127.0.0.1")
    with socket.socket() as reserved:
        reserved.bind(("127.0.0.1", 0))
        reserved.listen()
        port = reserved.getsockname()[1]
        spin("Cổng", port)
        spin("FPS", 15)
        spin("Bitrate (kbit/s)", 2400)
        action(button("Bắt đầu phát"))
        wait_for("GUI báo lỗi cổng bận", lambda: any(
            node.get_role() == role.LABEL and str(port) in node.get_name()
            and "rtsp://" not in node.get_name() for node in tree(window)))

    url = f"rtsp://127.0.0.1:{port}/screen"
    action(button("Bắt đầu phát"))
    control(window, role.LABEL, url)
    action(button("Sao chép URL"))
    clipboard = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    wait_for("URL trên clipboard", lambda: clipboard.wait_for_text() == url)
    if screenshot:
        frame = window.get_extents(Atspi.CoordType.SCREEN)
        pixbuf = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),
                                            frame.x, frame.y, frame.width, frame.height)
        pixbuf.savev(screenshot, "png", [], [])

    probe = sp.check_output(["ffprobe", "-v", "error", "-rtsp_transport", "tcp", "-count_frames",
                             "-read_intervals", "%+#3", "-select_streams", "v:0", "-show_entries",
                             "stream=codec_name,width,height,r_frame_rate,nb_read_frames", "-of",
                             "json", url], timeout=20)
    stream, = json.loads(probe)["streams"]
    assert (stream["codec_name"], stream["width"], stream["height"],
            stream["r_frame_rate"]) == ("h264", 320, 240, "15/1"), stream
    assert int(stream["nb_read_frames"]) >= 1, stream

    def port_closed():
        with socket.socket() as sock:
            return sock.connect_ex(("127.0.0.1", port)) != 0

    action(button("Dừng phát"))
    wait_for("đóng cổng khi dừng", port_closed)
    action(button("Bắt đầu phát"))
    control(window, role.LABEL, url)
    action(window, "window.close")
    assert app.wait(timeout=8) == 0
    wait_for("đóng cổng khi thoát GUI", port_closed)
    print("ĐẠT: chọn RIGHT, cấu hình cổng/FPS/bitrate, báo cổng bận, sao chép URL, "
          "giải mã H.264 320×240 ở 15 fps, dừng, phát lại và đóng GUI.")


def inside(args):
    for name, geometry, output in [("LEFT", "960/260x720/190+0+0", "screen"),
                                   ("RIGHT", "320/86x240/65+960+0", "none")]:
        sp.run(["xrandr", "--setmonitor", name, geometry, output], check=True)
    app = sp.Popen([args.binary], start_new_session=True)
    try:
        exercise(app, args.screenshot)
    finally:
        # Dọn cả tiến trình phát nếu một điều kiện nghiệm thu thất bại.
        try:
            os.killpg(app.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        app.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="Đường dẫn binary hoặc AppImage")
    parser.add_argument("--screenshot", help="Ghi PNG của cửa sổ GUI trên Xvfb khi đang phát")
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
        sp.run(command, check=True, env=env, timeout=90)


if __name__ == "__main__":
    main()
