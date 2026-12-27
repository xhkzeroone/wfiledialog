#!/bin/sh
# Automatic cases for tools/nested-test.sh: each writes the dialog's test script, then calls the portal.
# Run: WFILEDIALOG_TEST=@"$PWD/target/test-home/steps" tools/nested-test.sh tools/nested-cases.sh
set -u
D="$HOME/Documents"
P="$HOME/Pictures"
S="${WFD_SHOTS:-$PWD/target/shots}"
mkdir -p "$S"
steps() { printf '%s\n' "$@" > "$HOME/steps"; }
call() { python3 tools/portal-call.py "$@" 2>&1; }

echo "--- save: overwrite asked, No, then a new name gets the filter's extension"
steps wait=1200 "shot=$S/save.png" accept wait=800 "shotq=$S/overwrite.png" print no wait=300 name=draft accept
call save --name notes.txt --folder "$D" --filters

echo "--- save: overwrite, Yes"
steps wait=800 accept wait=500 yes
call save --name notes.txt --folder "$D"

echo "--- open several files (typed names)"
steps wait=800 filter=2 'name="notes.txt" "report.md"' accept
call open --multiple --filters --folder "$D"

echo "--- select folder"
steps wait=800 select=Projects wait=300 "shot=$S/folder.png" accept
call open --directory --folder "$D"

echo "--- SaveFiles: one exists, Yes"
steps wait=800 accept wait=500 print yes
call savefiles --folder "$D" notes.txt new.txt

echo "--- open: missing file shows an error, then Cancel"
steps wait=800 name=nothere.txt accept wait=600 "shotq=$S/notfound.png" print yes wait=200 cancel
call open --folder "$D"

echo "--- large icons with thumbnails"
printf 'view=large\n' >> "$HOME/.config/w11ui/filedialog"
steps wait=2500 "shot=$S/icons.png" cancel
call open --folder "$P"
sed -i 's/^view=.*/view=details/' "$HOME/.config/w11ui/filedialog"

echo "--- closed by the app (Request.Close)"
steps
call open --folder "$D" --close-after 2
