# wfiledialog

Windows 11 style file chooser for Linux (KDE Plasma 6 on Wayland first), built on
[`w11ui`](https://github.com/xhkzeroone/w11ui) + egui. It is an
[xdg-desktop-portal](https://flatpak.github.io/xdg-desktop-portal/) **FileChooser backend**: apps
that ask the portal for a file dialog (Firefox, Chromium/Edge/Brave, Electron apps, GTK 4 apps,
Qt apps with the portal platform theme, Flatpaks) get this dialog instead of the KDE one. Every
other portal (screenshots, settings, notifications…) stays KDE.

The dialog itself is `w11ui::filedialog`, so egui apps built on w11ui can also show it directly.

![Save As in the light theme, with a filter and two app options](docs/screenshots/save.png)

| Open, Vietnamese interface | Large icons with thumbnails |
| --- | --- |
| ![Open dialog in Vietnamese](docs/screenshots/open-vi.png) | ![Large icons](docs/screenshots/large-icons.png) |
| **Replacing a file asks first (a real window)** | |
| ![notes.txt already exists](docs/screenshots/replace.png) | |

- Breadcrumb address bar (click the empty part or Ctrl+L to type a path), Back / Forward / Up,
  search in the current folder (`*.txt` style patterns work too).
- Left pane: Home, Desktop, Documents, Downloads, Pictures, Music, Videos, folders pinned in
  fexplorer and GTK bookmarks, This PC and the mounted drives.
- Details (Name, Date modified, Type, Size, click a header to sort), Medium icons, Large icons
  with thumbnails; show hidden items (Ctrl+H); New folder (Ctrl+Shift+N).
- File name box, file type filter (the extension is added on save and follows the filter),
  the app's extra options (portal `choices`), Open / Save / Select Folder and Cancel.
- Open several files (Ctrl/Shift+click, Ctrl+A, or `"a.txt" "b.txt"` in the name box).
- Replacing an existing file asks for confirmation (also for SaveFiles).
- The dialog is a real window with the system frame. With `parent_window = wayland:HANDLE` it
  becomes the child of the app's window (xdg-foreign v2): KWin keeps it above and centred on it.
- Remembers the view, sort order, hidden items, window size, and the last folder per app.
- Follows the KDE colour scheme, accent colour and icon theme; English and Vietnamese.

## Install

```sh
git clone --recursive https://github.com/xhkzeroone/wfiledialog.git   # w11ui is a submodule
cd wfiledialog
./install.sh
```

`install.sh` builds the release binary and installs, for the current user only (nothing outside
`$HOME`):

| File | What |
| --- | --- |
| `~/.local/bin/wfiledialog` | the backend and the dialog |
| `~/.local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.wfiledialog.service` | D-Bus activation |
| `~/.local/share/xdg-desktop-portal/portals/wfiledialog.portal` | tells the portal it implements FileChooser |
| `~/.config/xdg-desktop-portal/kde-portals.conf` | `org.freedesktop.impl.portal.FileChooser=wfiledialog` |

The user `kde-portals.conf` replaces the system one, so the script copies the system entries
(`default=kde`, Settings, Secret, Notification) and only adds the FileChooser line. An existing
file is backed up to `kde-portals.conf.wfiledialog-backup`. Then it restarts
`xdg-desktop-portal` (and any running `wfiledialog`) so the next dialog is the new one.

```sh
./install.sh --uninstall    # back to the KDE dialog (restores the backup / removes the line)
```

Needs xdg-desktop-portal 1.18 or newer (it reads portals from `~/.local/share`).

### Which apps use the portal

- **Firefox**: if it still shows another dialog, set `widget.use-xdg-desktop-portal.file-picker`
  to `1` in `about:config`.
- **Chromium, Edge, Brave, Electron apps**: use the portal when it offers FileChooser (tested with Edge).
- **GTK 4** apps use it in Flatpak, or with `GDK_DEBUG=portals`; GTK 3 with `GTK_USE_PORTAL=1`.
- **Qt** apps: `QT_QPA_PLATFORMTHEME=xdgdesktopportal` (Qt apps under the KDE platform theme,
  and KDE apps, keep the KDE dialog).

## In an egui app

```rust
use w11ui::filedialog::{FileDialog, Filter, Mode, Outcome};

// to open it:
self.dialog = Some(FileDialog::new(Mode::Save)
    .file_name("untitled.txt")
    .filters(vec![Filter::globs("Text documents", &["*.txt"])])
    .remember("myapp"));

// every frame:
if let Some(d) = &mut self.dialog {
    if let Some(out) = d.show(ctx) {          // a real window (chrome::dialog_window)
        if let Outcome::Accepted(sel) = out {
            save_to(&sel.paths[0]);
        }
        self.dialog = None;
    }
}
```

`cargo run --example filedialog` in `w11ui/` shows it.

## How it works

`wfiledialog --service` (started by D-Bus) owns `org.freedesktop.impl.portal.desktop.wfiledialog`
and implements `OpenFile`, `SaveFile` and `SaveFiles` (`multiple`, `directory`, `filters`,
`current_filter`, `current_name`, `current_folder`, `current_file`, `files`, `choices`,
`accept_label`; results `uris`, `current_filter`, `choices`). Each request runs
`wfiledialog --dialog`, which reads the request as JSON on stdin, shows the window and prints the
result on stdout. `Request.Close` from the app closes the dialog. The service exits after five
idle minutes.

Command line, for scripts: `wfiledialog --open [--multiple] [--dir DIR] [--filter 'Text:*.txt,*.md']`,
`wfiledialog --save [NAME]`, `wfiledialog --folder` print the chosen paths.

## Testing in a nested KWin

```sh
cargo build --release
WFILEDIALOG_TEST=@"$PWD/target/test-home/steps" tools/nested-test.sh tools/nested-cases.sh
```

`tools/nested-test.sh` installs into a fake HOME (`target/test-home`), starts a private session
bus, `kwin_wayland --virtual` and `xdg-desktop-portal`, then runs the given commands there; the
real session and its portal config are not touched. `WFILEDIALOG_TEST` drives the dialog
(`wait=MS`, `cd=DIR`, `name=TEXT`, `select=NAME`, `filter=N`, `accept`, `cancel`, `yes`, `no`,
`shot=FILE.png`, `print`); `tools/portal-call.py`, `tools/gtk-test.py`, `tools/qt-test.py`,
`tools/firefox-test.py` and `tools/chromium-test.mjs` are clients for the portal.

## License

Copyright (C) 2026 hong.kim

This program is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. See [LICENSE](LICENSE).
