#!/usr/bin/env python3
"""Start Firefox (fresh profile, portal file picker on) and open its file picker via Marionette.
  firefox-test.py PROFILE_DIR open|save|folder"""
import json, os, socket, subprocess, sys, time

prof, mode = sys.argv[1], sys.argv[2]
os.makedirs(prof, exist_ok=True)
port = 28283
with open(os.path.join(prof, "user.js"), "w") as f:
    for k, v in {
        "widget.use-xdg-desktop-portal.file-picker": 1,
        "marionette.port": port,
        "browser.shell.checkDefaultBrowser": False,
        "browser.startup.homepage_override.mstone": "ignore",
        "datareporting.policy.dataSubmissionEnabled": False,
        "toolkit.telemetry.reportingpolicy.firstRun": False,
        "browser.aboutwelcome.enabled": False,
        "app.update.disabledForTesting": True,
    }.items():
        f.write("user_pref(%s, %s);\n" % (json.dumps(k), json.dumps(v)))
ff = subprocess.Popen(["firefox", "--no-remote", "--profile", prof, "--marionette", "about:blank"], env=dict(os.environ, MOZ_REMOTE_ALLOW_SYSTEM_ACCESS="1"),
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
s = None
for _ in range(100):
    try:
        s = socket.create_connection(("127.0.0.1", port))
        break
    except OSError:
        time.sleep(0.3)
if s is None:
    sys.exit("marionette did not start")
buf = b""
def recv():
    global buf
    while b":" not in buf:
        buf += s.recv(65536)
    n, rest = buf.split(b":", 1)
    n = int(n)
    while len(rest) < n:
        rest += s.recv(65536)
    msg, buf = rest[:n], rest[n:]
    return json.loads(msg)
mid = 0
def cmd(name, params):
    global mid
    mid += 1
    data = json.dumps([0, mid, name, params]).encode()
    s.sendall(str(len(data)).encode() + b":" + data)
    while True:
        r = recv()
        if isinstance(r, list) and r[1] == mid:
            if r[2]:
                raise RuntimeError(r[2])
            return r[3]
recv()  # hello
cmd("WebDriver:NewSession", {"capabilities": {}})
cmd("Marionette:SetContext", {"value": "chrome"})
time.sleep(1.5)
m = {"open": "modeOpen", "save": "modeSave", "folder": "modeGetFolder", "multi": "modeOpenMultiple"}[mode]
cmd("WebDriver:ExecuteScript", {"args": [], "script": """
  const fp = Cc["@mozilla.org/filepicker;1"].createInstance(Ci.nsIFilePicker);
  fp.init(window.browsingContext, "Firefox %s", Ci.nsIFilePicker.%s);
  fp.defaultString = "from-firefox.html";
  fp.appendFilters(Ci.nsIFilePicker.filterHTML | Ci.nsIFilePicker.filterText | Ci.nsIFilePicker.filterAll);
  window.__wfd = null;
  fp.open(rv => {
    let files = [];
    if (fp.mode == Ci.nsIFilePicker.modeOpenMultiple) { for (const f of fp.files) files.push(f.path); }
    else if (fp.file) files.push(fp.file.path);
    window.__wfd = JSON.stringify({rv, files});
  });
  return "ok";
""" % (mode, m)})
res = None
for _ in range(120):
    time.sleep(0.5)
    res = cmd("WebDriver:ExecuteScript", {"args": [], "script": "return window.__wfd;"}).get("value")
    if res:
        break
print("FIREFOX result:", res, flush=True)
try:
    cmd("Marionette:Quit", {})
except Exception:
    pass
ff.wait(timeout=20)
