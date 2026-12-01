#!/usr/bin/python3
"""Exercise the CLI with a mock ScreenCast portal on a private D-Bus session."""

import os
from pathlib import Path
import socket
import subprocess
import sys
import time

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib


DESKTOP = "/org/freedesktop/portal/desktop"
SCREENCAST = "org.freedesktop.portal.ScreenCast"
SESSION = "org.freedesktop.portal.Session"
PROPERTIES = "org.freedesktop.DBus.Properties"


class Portal(dbus.service.Object):
    def __init__(self, bus):
        super().__init__(bus, DESKTOP)
        self.bus = bus
        self.name = dbus.service.BusName("org.freedesktop.portal.Desktop", bus)
        self.cancel = False
        self.selections = []

    @dbus.service.method(PROPERTIES, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return {"version": dbus.UInt32(4), "AvailableCursorModes": dbus.UInt32(3)}

    @dbus.service.method(PROPERTIES, in_signature="ss", out_signature="v")
    def Get(self, interface, key):
        return self.GetAll(interface)[key]

    def respond(self, sender, options, code, result):
        path = f"{DESKTOP}/request/{sender[1:].replace('.', '_')}/{options['handle_token']}"
        signal = dbus.lowlevel.SignalMessage(path, "org.freedesktop.portal.Request", "Response")
        signal.set_destination(sender)
        signal.append(code, result, signature="ua{sv}")
        self.bus.send_message(signal)
        return dbus.ObjectPath(path)

    @dbus.service.method(SCREENCAST, in_signature="a{sv}", out_signature="o", sender_keyword="sender")
    def CreateSession(self, options, sender):
        self.handle = f"{DESKTOP}/session/{sender[1:].replace('.', '_')}/{options['session_handle_token']}"
        self.client = sender
        return self.respond(sender, options, 0, {"session_handle": self.handle})

    @dbus.service.method(SCREENCAST, in_signature="oa{sv}", out_signature="o", sender_keyword="sender")
    def SelectSources(self, session, options, sender):
        self.selections.append((int(options["types"]), bool(options["multiple"])))
        return self.respond(sender, options, 0, {})

    @dbus.service.method(SCREENCAST, in_signature="osa{sv}", out_signature="o", sender_keyword="sender")
    def Start(self, session, parent, options, sender):
        if self.cancel:
            return self.respond(sender, options, 1, {})
        streams = dbus.Array([(123, {"source_type": dbus.UInt32(1)})], signature="(ua{sv})")
        return self.respond(sender, options, 0, {"streams": streams})

    def revoke(self):
        signal = dbus.lowlevel.SignalMessage(self.handle, SESSION, "Closed")
        signal.set_destination(self.client)
        signal.append({}, signature="a{sv}")
        self.bus.send_message(signal)


def exercise(binary, portal, cancel):
    portal.cancel = cancel
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = {**os.environ, "XDG_SESSION_TYPE": "wayland"}
    with subprocess.Popen(
        [binary, "serve", "--port", str(port)], env=env,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
    ) as app:
        deadline = time.monotonic() + 10
        revoked = False
        try:
            while app.poll() is None and time.monotonic() < deadline:
                while GLib.MainContext.default().iteration(False):
                    pass
                if not cancel and not revoked:
                    with socket.socket() as probe:
                        if probe.connect_ex(("127.0.0.1", port)) == 0:
                            portal.revoke()
                            revoked = True
                time.sleep(0.01)
            if app.poll() is None:
                raise TimeoutError("CLI did not exit after the portal response")
            out, err = app.communicate()
            assert app.returncode != 0, (out, err)
            if cancel:
                assert "cancelled" in err and "rtsp://" not in out, (out, err)
            else:
                assert revoked and "closed" in err, (out, err)
        finally:
            if app.poll() is None:
                app.kill()
                app.wait()


if __name__ == "__main__":
    if sys.argv[1:2] != ["--private-bus"]:
        binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/screen-rtsp").resolve()
        os.execvp("dbus-run-session", ["dbus-run-session", "--", sys.executable, __file__,
                                       "--private-bus", str(binary)])
    DBusGMainLoop(set_as_default=True)
    portal = Portal(dbus.SessionBus())
    exercise(sys.argv[2], portal, cancel=True)
    exercise(sys.argv[2], portal, cancel=False)
    assert portal.selections == [(1, False), (1, False)], portal.selections
    print("PASS: single-monitor portal request, cancellation and shutdown on permission revocation.")
