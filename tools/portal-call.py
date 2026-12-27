#!/usr/bin/env python3
"""Call org.freedesktop.portal.FileChooser through xdg-desktop-portal and print the response.

  portal-call.py open [--multiple] [--directory] [--filters] [--folder DIR]
  portal-call.py save [--name NAME] [--folder DIR] [--filters]
  portal-call.py savefiles --folder DIR FILE...
"""
import argparse, sys
import dbus
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

ap = argparse.ArgumentParser()
ap.add_argument("method", choices=["open", "save", "savefiles"])
ap.add_argument("--multiple", action="store_true")
ap.add_argument("--directory", action="store_true")
ap.add_argument("--filters", action="store_true")
ap.add_argument("--choices", action="store_true")
ap.add_argument("--name")
ap.add_argument("--folder")
ap.add_argument("--file", help="current_file (Save: the file being saved again)")
ap.add_argument("--parent", default="")
ap.add_argument("--close-after", type=float)
ap.add_argument("files", nargs="*")
a = ap.parse_args()

DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
portal = bus.get_object("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop")
fc = dbus.Interface(portal, "org.freedesktop.portal.FileChooser")
token = "wfdtest%d" % GLib.random_int_range(0, 1 << 30)
sender = bus.get_unique_name()[1:].replace(".", "_")
path = "/org/freedesktop/portal/desktop/request/%s/%s" % (sender, token)
loop = GLib.MainLoop()
result = {}

def on_response(code, results):
    result["code"] = int(code)
    result["results"] = results
    loop.quit()

bus.add_signal_receiver(on_response, "Response", "org.freedesktop.portal.Request", path=path)

def ay(s):
    return dbus.ByteArray(s.encode() + b"\0")

opts = {"handle_token": token}
if a.multiple:
    opts["multiple"] = True
if a.directory:
    opts["directory"] = True
if a.file:
    opts["current_file"] = ay(a.file)
if a.filters:
    txt = dbus.Struct(("Text files", [dbus.Struct((dbus.UInt32(0), "*.txt"), signature="us")]), signature="sa(us)")
    img = dbus.Struct(("Images", [dbus.Struct((dbus.UInt32(1), "image/*"), signature="us")]), signature="sa(us)")
    allf = dbus.Struct(("All files", [dbus.Struct((dbus.UInt32(0), "*"), signature="us")]), signature="sa(us)")
    opts["filters"] = dbus.Array([txt, img, allf], signature="(sa(us))")
    opts["current_filter"] = txt
if a.choices:
    opts["choices"] = dbus.Array([
        dbus.Struct(("encoding", "Encoding", dbus.Array([dbus.Struct(("utf8", "UTF-8"), signature="ss"), dbus.Struct(("latin1", "Latin-1"), signature="ss")], signature="(ss)"), "utf8"), signature="ssa(ss)s"),
        dbus.Struct(("reencode", "Re-encode", dbus.Array([], signature="(ss)"), "false"), signature="ssa(ss)s"),
    ], signature="(ssa(ss)s)")
if a.name:
    opts["current_name"] = a.name
if a.folder:
    opts["current_folder"] = ay(a.folder)
if a.method == "open":
    fc.OpenFile(a.parent, "Open (portal test)", opts)
elif a.method == "save":
    fc.SaveFile(a.parent, "Save (portal test)", opts)
else:
    opts["files"] = dbus.Array([ay(f) for f in a.files], signature="ay")
    fc.SaveFiles(a.parent, "Save files (portal test)", opts)
if a.close_after:
    def close():
        req = dbus.Interface(bus.get_object("org.freedesktop.portal.Desktop", path), "org.freedesktop.portal.Request")
        req.Close()
        result["code"] = "closed"
        GLib.timeout_add(1500, loop.quit)
        return False
    GLib.timeout_add(int(a.close_after * 1000), close)
GLib.timeout_add_seconds(120, loop.quit)
loop.run()
print("response:", result.get("code"))
for k, v in result.get("results", {}).items():
    print("%s: %s" % (k, v))
