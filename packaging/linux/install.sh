#!/bin/sh
# Puts Samrr in a folder of its own in the home of the user who runs this, and in their menu.
# It is not needed: Samrr runs from wherever it is unpacked. Nothing is asked of anyone else,
# and `./install.sh remove` takes it all away again.
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
home="$data/samrr"
commands="$HOME/.local/bin"
launcher="$data/applications/es.ouss.samrr.desktop"
icon="$data/icons/hicolor/256x256/apps/es.ouss.samrr.png"

if [ "${1:-}" = remove ]; then
    rm -f "$home/samrr" "$home/samrr-cli" "$commands/samrr" "$commands/samrr-cli" "$launcher" "$icon"

    if rmdir "$home" 2>/dev/null; then
        echo "Samrr is removed."
    else
        echo "Samrr is removed. What it saved is still in $home."
    fi
    exit 0
fi

mkdir -p "$home" "$commands" "$(dirname -- "$launcher")" "$(dirname -- "$icon")"
install -m 755 "$here/samrr" "$here/samrr-cli" "$home"
install -m 644 "$here/es.ouss.samrr.png" "$icon"

# Only links go among the commands, as Samrr keeps what it saves beside itself.
ln -sf "$home/samrr" "$home/samrr-cli" "$commands"

# The menu may not look where the program is, so the launcher says it in full.
sed "s|^Exec=.*|Exec=\"$home/samrr\"|" "$here/es.ouss.samrr.desktop" > "$launcher"

echo "Samrr is installed in $home. Find it in your menu, or run samrr."
