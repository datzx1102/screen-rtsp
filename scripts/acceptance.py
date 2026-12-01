#!/usr/bin/env python3
"""Exercise the CLI and verify RTSP video from two virtual X11 monitors."""

import argparse
import json
import os
import re
from pathlib import Path
import select
import signal
import socket
import subprocess as sp
import sys
import tempfile
import threading
import time
from contextlib import contextmanager

from rtp_timing import check_rtp_clock


def run(*args, check=True):
    return sp.run(args, capture_output=True, text=True, timeout=20, check=check)


@contextmanager
def child(*args):
    proc = sp.Popen(args, stdout=sp.PIPE)
    try:
        yield proc
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except sp.TimeoutExpired:
                proc.kill()
                proc.wait()
        proc.stdout.close()


def expect_color(proc, channel):
    deadline = time.monotonic() + 12
    last = b""
    while (remaining := deadline - time.monotonic()) > 0:
        if not select.select([proc.stdout], [], [], remaining)[0]:
            break
        last = os.read(proc.stdout.fileno(), 3)
        if len(last) != 3:
            break
        if last[channel] > 200 and sum(last) - last[channel] < 65:
            return
    raise RuntimeError(f"Expected RGB color not found. Last pixel: {list(last)}")


def configure_monitors(binary):
    # Xvfb places LEFT and RIGHT next to each other in a single 640x480 root.
    run("xrandr", "--setmonitor", "LEFT", "320/90x480/130+0+0", "screen")
    run("xrandr", "--setmonitor", "RIGHT", "320/90x480/130+320+0", "none")
    listed = run(binary, "list").stdout
    assert "LEFT" in listed and "RIGHT" in listed, listed
    for args in [[], ["--monitor", "MISSING"]]:
        result = run(binary, "serve", *args, check=False)
        assert result.returncode != 0 and result.stderr.strip(), result


def check_stream(binary, directory, codec, encoder):
    # The left half stays red. Change just the right half while playing.
    bitmap = directory / "halves.xbm"
    bits = ", ".join(["0xff"] * 40 + ["0x00"] * 40)
    bitmap.write_text("#define halves_width 640\n#define halves_height 1\n"
                      f"static unsigned char halves_bits[] = {{\n{bits}}};\n")

    def paint(right):
        run("xsetroot", "-bitmap", bitmap, "-fg", "red", "-bg", right)

    paint("blue")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"rtsp://127.0.0.1:{port}/screen"
    serve = [binary, "serve", "--monitor", "RIGHT", "--port", str(port), "--fps", "10"]
    if (codec, encoder) != ("h264", "cpu"):
        serve.extend(["--codec", codec, "--encoder", encoder])
    with child(*serve) as server:
        assert select.select([server.stdout], [], [], 10)[0], "Server startup timed out"
        assert url in server.stdout.readline().decode(), "Server did not report its URL"
        conflict = run(*serve, check=False)
        assert conflict.returncode != 0 and str(port) in conflict.stderr, conflict
        decode = ["ffmpeg", "-nostdin", "-loglevel", "error", "-rtsp_transport", "tcp",
                  "-analyzeduration", "100000", "-probesize", "32768", "-i", url,
                  "-vf", "scale=1:1", "-threads", "1", "-pix_fmt", "rgb24",
                  "-f", "rawvideo", "pipe:1"]
        with child(*decode) as first:
            expect_color(first, 2)
            metadata = run("ffprobe", "-v", "error", "-rtsp_transport", "udp",
                           "-select_streams", "v:0", "-show_entries",
                           "stream=codec_name,width,height", "-of", "json", url)
            streams = json.loads(metadata.stdout)["streams"]
            expected = "hevc" if codec == "h265" else "h264"
            assert streams == [{"codec_name": expected, "width": 320, "height": 480}], streams
            paint("lime")
            expect_color(first, 1)
        with child(*decode) as reconnected:
            expect_color(reconnected, 1)
        server.send_signal(signal.SIGTERM)
        status = server.wait(timeout=5)
        # The extract-and-run supervisor exits on SIGTERM and signals the actual server.
        wrapper_stopped = binary.suffix == ".AppImage" and status == -signal.SIGTERM
        assert status == 0 or wrapper_stopped, f"Server exited with an error after SIGTERM: {status}"
    deadline = time.monotonic() + 5
    while True:
        with socket.socket() as sock:
            if sock.connect_ex(("127.0.0.1", port)) != 0:
                break
        if time.monotonic() >= deadline:
            raise RuntimeError("RTSP port is still listening")
        time.sleep(0.05)
    print(f"PASS {codec}/{encoder}: selected RIGHT, decoded 320×480 frames, changed blue to green, "
          "tested TCP/UDP viewers, reconnection, a busy port and SIGTERM.", flush=True)


def read_pixels(proc, count):
    data = bytearray()
    deadline = time.monotonic() + 20
    while len(data) < count * 3:
        remaining = deadline - time.monotonic()
        if remaining <= 0 or not select.select([proc.stdout], [], [], remaining)[0]:
            break
        chunk = os.read(proc.stdout.fileno(), count * 3 - len(data))
        if not chunk:
            break
        data.extend(chunk)
    return data


def verify_green_frames(rgb, count):
    if len(rgb) != 3 * count:
        raise ValueError(f"Received {len(rgb) // 3}/{count} RGB frames ({len(rgb)} bytes)")
    for i in range(count):
        red, green, blue = rgb[i * 3:i * 3 + 3]
        if green < 200 or max(red, blue) > 45:
            raise ValueError(f"Unexpected color in frame {i + 1}: {(red, green, blue)}")


def check_recording(url):
    # Jammy FFmpeg 4.4 synthesizes a late first DTS during default RTSP probing.
    with tempfile.TemporaryDirectory() as tmp:
        video = Path(tmp) / "screen.mkv"
        run("ffmpeg", "-nostdin", "-v", "error", "-xerror", "-rtsp_transport", "tcp",
            "-analyzeduration", "1", "-probesize", "32", "-i", url,
            "-frames:v", "45", "-c:v", "copy", video)
        result = run("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_packets",
                     "-show_entries", "packet=pts", "-of", "json", video)
        timestamps = [packet["pts"] for packet in json.loads(result.stdout)["packets"]]
        assert len(timestamps) == 45, len(timestamps)
        assert all(after > before for before, after in zip(timestamps, timestamps[1:])), timestamps


def verify_monitor(lines):
    reports = "\n".join(lines)
    cpu = re.findall(r"Process CPU: ([0-9.]+)%", reports)
    samples = re.findall(r"RTSP stats Viewers: 2 · ([0-9.]+) FPS · (\d+) kbit/s · Dropped frames: (\d+)", reports)
    assert cpu and all(0 <= float(value) <= 100 for value in cpu), reports
    assert any(0 < float(fps) < 40 and int(bitrate) > 0 for fps, bitrate, _ in samples), reports
    for label in ("Output size: 1920 × 1080", "Uptime:", "Total send rate:", "NVENC:",
                  "Encoding latency:", "Capture queue:", "127.0.0.1 · TCP", "127.0.0.1 · UDP"):
        assert label in reports, label


def check_keyframes(binary, codec, encoder):
    run("xsetroot", "-solid", "lime")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"rtsp://127.0.0.1:{port}/screen"

    def decoder(transport, frames):
        # Test decoded pixels independently of the output muxer's timestamp policy.
        return ["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-rtsp_transport", transport,
                "-i", url, "-vf", "crop=8:8,scale=1:1,setpts=N/(30*TB)", "-threads", "1",
                "-vsync", "0", "-pix_fmt", "rgb24", "-frames:v", str(frames), "-f", "rawvideo", "-"]

    with child(binary, "serve", "--monitor", "RIGHT", "--port", str(port),
               "--resolution", "1080p", "--codec", codec, "--encoder", encoder, "--stat") as server:
        assert select.select([server.stdout], [], [], 10)[0]
        assert url in server.stdout.readline().decode()
        reports = []
        reader = threading.Thread(target=lambda: reports.extend(line.decode() for line in server.stdout), daemon=True)
        reader.start()
        check_rtp_clock(url)
        check_recording(url)
        with child(*decoder("tcp", 1800)) as first:
            verify_green_frames(read_pixels(first, 1), 1)
            for transport in ("udp", "tcp"):
                decoded = sp.run(decoder(transport, 95), capture_output=True, timeout=30)
                if decoded.returncode or decoded.stderr:
                    raise RuntimeError(f"{codec}/{encoder}/{transport}: {decoded.stderr.decode()}")
                verify_green_frames(decoded.stdout, 95)
                assert first.poll() is None, "First viewer disconnected when the second viewer joined"
            # Read the first client's queued frames too, including the initial IDR.
            verify_green_frames(read_pixels(first, 94), 94)
        verify_monitor(reports.copy())
        server.terminate()
        reader.join(timeout=5)
    print(f"PASS {codec}/{encoder}: correct 1080p color from the first frame, two viewers and reconnection.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    default = Path(__file__).resolve().parents[1] / "target/debug/screen-rtsp"
    parser.add_argument("binary", nargs="?", type=Path, default=default)
    parser.add_argument("--nvidia", action="store_true", help="Also test both codecs on NVIDIA NVENC hardware")
    parser.add_argument("--inside-xvfb", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    if args.inside_xvfb:
        configure_monitors(binary)
        with tempfile.TemporaryDirectory() as tmp:
            for encoder in (["cpu", "nvidia"] if args.nvidia else ["cpu"]):
                for codec in ("h264", "h265"):
                    check_stream(binary, Path(tmp), codec, encoder)
                    check_keyframes(binary, codec, encoder)
        return
    env = dict(os.environ, XDG_SESSION_TYPE="x11")
    env.pop("WAYLAND_DISPLAY", None)
    command = ["xvfb-run", "-a", "-s", "-screen 0 640x480x24 -nolisten tcp -noreset",
               sys.executable, __file__, "--inside-xvfb", binary]
    if args.nvidia:
        command.append("--nvidia")
    result = sp.run(command, env=env)
    sys.exit(result.returncode)


if __name__ == "__main__":
    main()
