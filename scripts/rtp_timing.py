"""Read the RTSP server's RTP clock independently of FFmpeg's stream probing."""
import socket
import struct
from urllib.parse import urljoin, urlsplit


def check_rtp_clock(url):
    address = urlsplit(url)
    with socket.create_connection((address.hostname, address.port), timeout=10) as sock, \
            sock.makefile("rb") as stream:
        cseq = 0

        def read(size):
            data = stream.read(size)
            if len(data) != size:
                raise EOFError(f"RTP ended early after {len(data)}/{size} bytes")
            return data

        def request(method, target, headers):
            nonlocal cseq
            cseq += 1
            lines = [f"{method} {target} RTSP/1.0", f"CSeq: {cseq}", *headers, "", ""]
            sock.sendall("\r\n".join(lines).encode())
            status = stream.readline().decode().strip()
            assert status.startswith("RTSP/1.0 200 "), status
            reply = {}
            while (line := stream.readline()) != b"\r\n":
                if not line:
                    raise EOFError("RTSP connection closed while reading headers")
                key, value = line.decode().split(":", 1)
                reply[key.lower()] = value.strip()
            return reply, read(int(reply.get("content-length", "0")))

        headers, sdp = request("DESCRIBE", url, ["Accept: application/sdp"])
        video = sdp.decode().split("m=video ", 1)[1]
        control = next(line.split(":", 1)[1] for line in video.splitlines()
                       if line.startswith("a=control:"))
        track = urljoin(headers.get("content-base", url + "/"), control)
        setup, _ = request("SETUP", track, ["Transport: RTP/AVP/TCP;unicast;interleaved=0-1"])
        play, _ = request("PLAY", url, ["Session: " + setup["session"].split(";")[0]])
        rtp_info = dict(field.split("=", 1) for field in play["rtp-info"].split(";"))
        sequence = int(rtp_info["seq"])
        first_stamp = int(rtp_info["rtptime"])
        markers = []
        while len(markers) < 36:
            magic, channel, length = struct.unpack("!BBH", read(4))
            assert magic == ord("$"), "Missing interleaved RTP header"
            packet = read(length)
            if channel == 1:
                continue
            assert channel == 0 and len(packet) >= 12
            seq, stamp = struct.unpack_from("!HI", packet, 2)
            assert seq == sequence, (sequence, seq)
            sequence = (seq + 1) % 65536
            if not markers:
                assert stamp == first_stamp, (first_stamp, stamp)
            if packet[1] & 0x80:
                markers.append(stamp)
        for before, after in zip(markers, markers[1:]):
            # 90 kHz clock at 30 FPS. Allow skipped frames and 1 tick rounding.
            step = (after - before) % (1 << 32)
            periods = round(step / 3000)
            assert 1 <= periods <= 120 and abs(step - 3000 * periods) <= 2, step
