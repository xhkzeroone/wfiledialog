#!/usr/bin/env python3
"""GTK 4 window that opens Gtk.FileDialog (through the portal when GDK_DEBUG=portals).
  gtk-test.py open|save|folder"""
import sys
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib, Gio

what = sys.argv[1] if len(sys.argv) > 1 else "open"
app = Gtk.Application(application_id="org.example.WfdGtkTest", flags=Gio.ApplicationFlags.NON_UNIQUE)

def done(dlg, res, win):
    try:
        f = {"open": dlg.open_finish, "save": dlg.save_finish, "folder": dlg.select_folder_finish}[what](res)
        print("GTK got:", f.get_path() if f else None, flush=True)
    except GLib.Error as e:
        print("GTK error:", e.message, flush=True)
    win.close()

def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title="GTK parent", default_width=700, default_height=500)
    win.present()
    def ask():
        d = Gtk.FileDialog(title="GTK " + what)
        if what == "save":
            d.set_initial_name("from-gtk.txt")
        {"open": d.open, "save": d.save, "folder": d.select_folder}[what](win, None, done, win)
        return False
    GLib.timeout_add(800, ask)

app.connect("activate", on_activate)
app.run([])
