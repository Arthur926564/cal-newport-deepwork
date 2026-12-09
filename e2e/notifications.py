"""A fake notification daemon for the private test bus; appends each notification to OUT."""
import json
import logging
import sys

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

OUT = sys.argv[1]
IFACE = "org.freedesktop.Notifications"
logging.disable(logging.CRITICAL)
DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()


class Daemon(dbus.service.Object):
    def __init__(self):
        super().__init__(dbus.service.BusName(IFACE, bus), "/org/freedesktop/Notifications")
        self.next_id = 1

    @dbus.service.method(IFACE, in_signature="susssasa{sv}i", out_signature="u")
    def Notify(self, app, replaces, icon, summary, body, actions, hints, timeout):
        with open(OUT, "a") as f:
            f.write(json.dumps({"summary": str(summary), "body": str(body)}) + "\n")
        self.next_id += 1
        return self.next_id - 1

    @dbus.service.method(IFACE, out_signature="as")
    def GetCapabilities(self):
        return ["body"]

    @dbus.service.method(IFACE, out_signature="ssss")
    def GetServerInformation(self):
        return ("e2e", "cloister", "1", "1.2")

    @dbus.service.method(IFACE, in_signature="u")
    def CloseNotification(self, nid):
        pass


Daemon()
GLib.MainLoop().run()
