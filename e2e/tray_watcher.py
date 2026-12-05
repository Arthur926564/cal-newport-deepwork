"""A minimal StatusNotifierWatcher for the private test bus, like Waybar's tray host.

Usage: tray_watcher.py OUT.json -- keeps OUT.json updated with the label, tooltip and
menu labels of every registered tray item.
"""
import json
import logging
import os
import sys

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

OUT = sys.argv[1]
WATCHER = "org.kde.StatusNotifierWatcher"
ITEM = "org.kde.StatusNotifierItem"

logging.disable(logging.CRITICAL)
DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
items = []


def menu_labels(service, path):
    menu = bus.get_object(service, path)
    _, layout = menu.GetLayout(0, -1, ["label", "enabled"], dbus_interface="com.canonical.dbusmenu")
    out = []
    for child in layout[2]:
        props = child[1]
        if "label" in props:
            out.append(str(props["label"]).replace("_", ""))
    return out


def snapshot():
    state = []
    for service, path in list(items):
        try:
            obj = bus.get_object(service, path)
            props = obj.GetAll(ITEM, dbus_interface="org.freedesktop.DBus.Properties")
            entry = {
                "label": str(props.get("XAyatanaLabel", "")),
                "title": str(props.get("Title", "")),
                "menu": menu_labels(service, props["Menu"]) if "Menu" in props else [],
            }
            state.append(entry)
        except dbus.DBusException:
            items.remove((service, path))  # The app quit.
    with open(OUT + ".tmp", "w") as f:
        json.dump(state, f)
    os.replace(OUT + ".tmp", OUT)
    return True


class Watcher(dbus.service.Object):
    def __init__(self):
        name = dbus.service.BusName(WATCHER, bus)
        super().__init__(name, "/StatusNotifierWatcher")

    @dbus.service.method(WATCHER, in_signature="s", sender_keyword="sender")
    def RegisterStatusNotifierItem(self, service, sender=None):
        path = service if service.startswith("/") else "/StatusNotifierItem"
        owner = sender if service.startswith("/") else service
        items.append((owner, path))
        self.StatusNotifierItemRegistered(f"{owner}{path}")

    @dbus.service.method(WATCHER, in_signature="s")
    def RegisterStatusNotifierHost(self, service):
        pass

    @dbus.service.signal(WATCHER, signature="s")
    def StatusNotifierItemRegistered(self, item):
        pass

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, interface, prop):
        return self.GetAll(interface)[prop]

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return {
            "IsStatusNotifierHostRegistered": True,
            "ProtocolVersion": dbus.Int32(0),
            "RegisteredStatusNotifierItems": dbus.Array(
                [f"{o}{p}" for o, p in items], signature="s"
            ),
        }


Watcher()
GLib.timeout_add(250, snapshot)
GLib.MainLoop().run()
