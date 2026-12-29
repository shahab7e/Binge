#!/usr/bin/env bash
# Plays a film with the installed app, looks at the screen, and closes the app again.
#   tests/smoke.sh <program> <folder with the clips> <folder for the results> [x11|wayland]
set -uo pipefail
program=$1 clips=$(realpath "$2") kind=${4:-x11}
mkdir -p "$3"; out=$(realpath "$3")
export BINGE_DATA="$out/data-$kind" LIBGL_ALWAYS_SOFTWARE=1
mkdir -p "$BINGE_DATA"
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)}; chmod 700 "$XDG_RUNTIME_DIR"
if [ "$kind" = wayland ]; then
  export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman
  printf 'output * resolution 1600x900\ndefault_border none\n' > "$out/sway.conf"
  # A copy, because containers refuse programs with special rights.
  cp "$(command -v sway)" "$out/sway"; "$out/sway" -c "$out/sway.conf" > "$out/sway.log" 2>&1 & screen=$!
  sleep 4; unset DISPLAY
  WAYLAND_DISPLAY=$(cd "$XDG_RUNTIME_DIR" && ls -d wayland-? | head -1); export WAYLAND_DISPLAY GDK_BACKEND=wayland
  look() { grim "$1"; }
  shut() { swaymsg -s "$(ls "$XDG_RUNTIME_DIR"/sway-ipc.*.sock)" '[title="Binge"] kill'; }
else
  export DISPLAY=:77 GDK_BACKEND=x11
  Xvfb :77 -screen 0 1600x900x24 > /dev/null 2>&1 & screen=$!
  sleep 2; openbox > /dev/null 2>&1 &
  sleep 1
  look() { import -window root "$1"; }
  shut() { wmctrl -c Binge; }
fi
trap 'kill $screen 2>/dev/null' EXIT
"$program" "$clips/bars.mkv" 2> "$out/$kind.log" & app=$!
colour() { convert "$out/$kind.png" -gravity center -crop "1x1+$1-60" +repage -format '%[fx:int(255*r)] %[fx:int(255*g)] %[fx:int(255*b)]' info:; }
near() { local a=($1) b=($2) i d; for i in 0 1 2; do d=$((a[i] - b[i])); [ ${d#-} -le 4 ] || return 1; done; }
seen=no
for _ in $(seq 40); do
  sleep 1; look "$out/$kind.png"
  left=$(colour -420); middle=$(colour +0)
  if near "$left" "176 27 34" && near "$middle" "25 166 55"; then seen=yes; break; fi
done
sleep 4; look "$out/$kind.png"
echo "$kind: film seen: $seen (left $left, middle $middle)"
shut
code=none
for _ in $(seq 80); do sleep 0.1; if ! kill -0 $app 2>/dev/null; then wait $app; code=$?; break; fi; done
[ $code = none ] && kill -9 $app
echo "$kind: ended with $code"
echo "$kind: the app said:"; cat "$out/$kind.log"
[ $seen = yes ] && [ "$code" = 0 ] && ! grep -qiE "panicked|critical" "$out/$kind.log"
