#!/usr/bin/env python3
"""Qt 6 window that opens QFileDialog (through the portal with QT_QPA_PLATFORMTHEME=xdgdesktopportal).
  qt-test.py open|save|folder DIR"""
import sys
from PyQt6.QtCore import QTimer
from PyQt6.QtWidgets import QApplication, QFileDialog, QMainWindow

what, start = sys.argv[1], sys.argv[2]
app = QApplication(sys.argv[:1])
win = QMainWindow()
win.setWindowTitle("Qt parent")
win.resize(700, 500)
win.show()

def ask():
    if what == "open":
        r = QFileDialog.getOpenFileNames(win, "Qt open", start, "Text (*.txt *.md);;All files (*)")[0]
    elif what == "save":
        r = QFileDialog.getSaveFileName(win, "Qt save", start + "/from-qt.txt", "Text (*.txt)")[0]
    else:
        r = QFileDialog.getExistingDirectory(win, "Qt folder", start)
    print("QT got:", r, flush=True)
    app.quit()

QTimer.singleShot(800, ask)
app.exec()
