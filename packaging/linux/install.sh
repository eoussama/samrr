#!/bin/sh
# Puts Samrr among the programs of the user who runs this, and in their menu. Nothing is
# asked of anyone else, and `./install.sh remove` takes it all away again.
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
programs="$HOME/.local/bin"
launcher="$data/applications/es.ouss.samrr.desktop"
icon="$data/icons/hicolor/256x256/apps/es.ouss.samrr.png"

if [ "${1:-}" = remove ]; then
    rm -f "$programs/samrr" "$programs/samrr-cli" "$launcher" "$icon"
    echo "Samrr is removed. Its settings are still in ${XDG_CONFIG_HOME:-"$HOME/.config"}/samrr."
    exit 0
fi

mkdir -p "$programs" "$(dirname -- "$launcher")" "$(dirname -- "$icon")"
install -m 755 "$here/samrr" "$here/samrr-cli" "$programs"
install -m 644 "$here/es.ouss.samrr.png" "$icon"

# The menu may not look where the program is, so the launcher says it in full.
sed "s|^Exec=.*|Exec=\"$programs/samrr\"|" "$here/es.ouss.samrr.desktop" > "$launcher"

echo "Samrr is installed. Find it in your menu, or run $programs/samrr."
