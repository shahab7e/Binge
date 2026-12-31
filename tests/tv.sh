#!/usr/bin/env bash
# Uses the TV version on an emulator like a person with a remote control would.
#   tests/tv.sh <apk> <folder with the clips> <folder for the results>
# The clips are served by Samba on this machine, which the emulator reaches as 10.0.2.2.
set -uo pipefail
apk=$1 clips=$(realpath "$2"); mkdir -p "$3"; out=$(realpath "$3"); app=io.github.shahab7e.binge
failed=0
ok() { echo "ok    $1"; }
bad() { echo "FAIL  $1"; failed=1; shot "failed-$failed-$RANDOM"; screen | head -c 1500; echo; }
shot() { adb exec-out screencap -p > "$out/$1.png"; }
screen() { adb shell uiautomator dump /sdcard/w.xml > /dev/null 2>&1; adb exec-out cat /sdcard/w.xml; }
until_seen() { for _ in $(seq "${2:-20}"); do screen > "$out/w.xml"; grep -qF "$1" "$out/w.xml" && return 0; sleep 1; done; return 1; }
key() { for k in "$@"; do adb shell input keyevent "$k"; sleep 0.4; done; }
colour() { convert "$out/$1.png" -format "%[fx:int(255*p{$2,$3}.r)] %[fx:int(255*p{$2,$3}.g)] %[fx:int(255*p{$2,$3}.b)]" info:; }
near() { local a=($1) b=($2) i d; for i in 0 1 2; do d=$((a[i] - b[i])); [ ${d#-} -le "$3" ] || return 1; done; }

# The clip is 25 166 55. The decoder of the emulator shows HD colours like those of SD and a little brighter, which gives this.
GREEN="54 197 75"
lib=/tmp/films; rm -rf $lib; mkdir -p "$lib/Tide House/Season 1"
ffmpeg -loglevel error -y -stream_loop 11 -i "$clips/bars.mkv" -map 0:v -map 0:a -c copy "$lib/Lantern Road (2015) 1080p.mkv"
cp "$clips/hdr.mkv" "$lib/Harbour (2017) 2160p HDR.mkv"
# A film with a damaged place in its middle, and one that goes on for a while after it.
ffmpeg -loglevel error -y -stream_loop 5 -i "$clips/bars.mkv" -map 0:v -map 0:a -c copy "$lib/Torn Map (2011).mkv"
python3 -c "
import os,random
p='$lib/Torn Map (2011).mkv'; n=os.path.getsize(p); random.seed(3)
f=open(p,'r+b'); f.seek(n//14); f.write(random.randbytes(3000)); print('      damaged at',n//14,'of',n)"
for e in 1 2 3; do cp "$clips/bars.mkv" "$lib/Tide House/Season 1/Tide.House.S01E0$e.mkv"; done
python3 -c "open('$lib/Lantern Road (2015) 1080p.fa.srt','wb').write('1\n00:00:00,500 --> 00:00:40,000\nسلام دنيا\n'.encode('cp1256'))"
printf '[global]\nmap to guest = never\nserver min protocol = SMB2\n[films]\npath = %s\nread only = yes\nvalid users = binge\n' $lib | sudo tee /etc/samba/smb.conf > /dev/null
sudo useradd -M binge 2>/dev/null; printf 'pa ss&1\npa ss&1\n' | sudo smbpasswd -s -a binge > /dev/null; sudo systemctl restart smbd; chmod -R a+rX $lib

adb install -r "$apk" > /dev/null && ok "installs, $(du -k "$apk" | cut -f1) KB" || bad "installs"
# A TV in Persian writes numbers with other digits, which neither the code nor the square may do.
adb shell cmd locale set-app-locales $app --user 0 --locales fa
adb shell cmd locale get-app-locales $app --user 0
adb logcat -c
adb shell am start -W -n $app/.MainActivity | grep -E "TotalTime" | sed 's/^/      cold start /'
until_seen "Where are your films?" && ok "asks for a folder at the first start" || bad "asks for a folder"
shot first
key DPAD_CENTER
until_seen "Easier with your phone" && ok "Settings opens" || bad "Settings opens"
shot settings
convert "$out/settings.png" -crop 900x500+60+150 +repage "$out/square.png"; found=$(zbarimg -q --raw "$out/square.png" 2>/dev/null); [[ $found == http://*/#[0-9]* ]] && ok "a phone can read the square: ${found%#*}" || bad "a phone can read the square: $found"
code=$(grep -oE 'code [0-9]{6} port [0-9]+' "$out/w.xml" | head -1); port=${code##* }; code=$(echo "$code" | cut -d' ' -f2)
adb forward tcp:9111 tcp:"$port" > /dev/null
send() { curl -s -m 60 --data-urlencode "code=$1" --data-urlencode "folder=$2" --data-urlencode "user=$3" --data-urlencode "password=$4" http://127.0.0.1:9111/ | grep -oE 'class=said>[^<]*' | cut -d'>' -f2; }
r=$(send 000000x '\\10.0.2.2\films' binge 'pa ss&1'); [[ $r == *"not the code"* ]] && ok "a wrong code is refused" || bad "a wrong code is refused: $r"
r=$(send "$code" '\\10.0.2.2\films' binge 'wrong'); [[ $r == *"refused this user name or password"* ]] && ok "a wrong password is named" || bad "a wrong password is named: $r"
r=$(send "$code" '\\10.0.2.2\nothing' binge 'pa ss&1'); [[ $r == *"no shared folder"* ]] && ok "a wrong folder is named" || bad "a wrong folder is named: $r"
r=$(send "$code" '\\10.0.2.2\films' binge 'pa ss&1'); [[ $r == Saved* ]] && ok "the phone adds a folder on a server" || bad "the phone adds a folder: $r"
# A made-up key. Where TMDB is blocked nobody can tell whether a key is right, so it is kept; where TMDB answers, a wrong one is refused.
send_key() { curl -s -m 110 --data-urlencode "code=$code" --data-urlencode "tmdb=00000000000000000000000000000000" http://127.0.0.1:9111/ | grep -oE 'class=said>[^<]*' | cut -d'>' -f2; }
r=$(send_key); [[ $r == *"did not accept"* ]] && ok "a wrong TMDB key is refused" || bad "a wrong TMDB key is refused: $r"
adb shell settings put global private_dns_specifier nowhere.invalid; adb shell settings put global private_dns_mode hostname; sleep 5
r=$(send_key); [[ $r == "Saved, but TMDB"* ]] && ok "without TMDB the key is saved all the same" || bad "without TMDB the key is saved all the same: $r"
adb shell settings put global private_dns_mode opportunistic
sleep 5; key BACK; sleep 2
until_seen "Lantern Road" && grep -qF "Harbour" "$out/w.xml" && grep -qF "Tide House" "$out/w.xml" && ok "films and series are on Home" || bad "films and series are on Home"
sleep 1; shot home
key DPAD_DOWN DPAD_UP; shot home2

# From the server to the screen
adb logcat -c
adb shell am start -W -n $app/.MainActivity > /dev/null; sleep 1
for _ in 1 2 3 4; do screen > "$out/w.xml"; python3 - "$out/w.xml" <<'PY' && break
import re,sys
t=open(sys.argv[1],encoding='utf-8').read()
sys.exit(0 if re.search(r'content-desc="Lantern Road"[^>]*focused="true"',t) or re.search(r'focused="true"[^>]*content-desc="Lantern Road"',t) else 1)
PY
key DPAD_RIGHT; done
key DPAD_CENTER; until_seen "Play" 10 && ok "the page of a film opens" || bad "the page of a film opens"
shot title
key DPAD_CENTER
for _ in $(seq 25); do adb logcat -d -s BingePlayer | grep -q "first picture" && break; sleep 1; done
line=$(adb logcat -d -s BingePlayer | grep "first picture" | tail -1 | sed 's/.*first/first/'); [ -n "$line" ] && ok "a film plays from the server: $line" || bad "a film plays from the server"
sleep 6; key DPAD_CENTER; sleep 1; shot player
size=$(identify -format '%w %h' "$out/player.png"); w=${size% *} h=${size#* }
got=$(colour player $((w / 2)) $((h / 4))); near "$got" "$GREEN" 6 && ok "its colours are right: $got" || bad "its colours are right: $got"
until_seen "Lantern Road" 5; 
key DPAD_CENTER; sleep 5; shot subtitle
white=$(convert "$out/subtitle.png" -crop "$((w / 2))x$((h / 4))+$((w / 4))+$((h * 7 / 10))" +repage -fx '(min(r,min(g,b))>0.85)?1:0' -format '%[fx:mean*10000]' info: | cut -d. -f1)
[ "${white:-0}" -gt 15 ] && ok "the Persian subtitle beside it shows ($white)" || bad "the Persian subtitle beside it shows ($white)"
adb shell input keyevent --longpress DPAD_RIGHT; key DPAD_RIGHT; sleep 3
key DPAD_UP; until_seen "Subtitles" 6 && ok "the panel for sound and subtitles opens" || bad "the panel opens"
shot panel; key BACK
sleep 11; adb logcat -d -s BingePlayer | grep -oE "film [0-9.]+, screen.*" | tail -1 | sed "s/^/      /"; adb logcat -d -s BingePlayer | grep -q "rate 24.0" && ok "the rate of the film is known" || bad "the rate of the film is known"; adb logcat -d -s BingePlayer | grep " dropped " | tail -2 | sed 's/.*: at/      at/'
sleep 4; key BACK; sleep 2
{ until_seen "Mark as watched" 10; } && ok "Back leads to the page of the film" || bad "Back leads to the page of the film"
grep -qF "Resume" "$out/w.xml" && ok "and the place is remembered" || bad "and the place is remembered"
shot title2
key DPAD_RIGHT DPAD_RIGHT DPAD_CENTER; until_seen "Binge needs a key" 8 && ok "the page to find subtitles opens" || bad "the page to find subtitles opens"
shot find; key BACK; until_seen "Mark as watched" 8 && ok "and leads back" || bad "and leads back"
key BACK; sleep 2; until_seen "New films" 8 && ok "and to Home" || bad "and to Home"
grep -qF "Continue watching" "$out/w.xml" && ok "with Continue watching" || bad "with Continue watching"
shot home3
key DPAD_DOWN DPAD_DOWN DPAD_CENTER; until_seen "Episode 2" 8 && ok "a series shows its episodes" || bad "a series shows its episodes"
shot series; key BACK; sleep 1
# The damaged film
adb logcat -c; found=
for _ in 1 2 3 4 5 6 7 8; do screen > "$out/w.xml"; grep -oE '<node [^>]*focused="true"[^>]*>' "$out/w.xml" | grep -qF "Torn Map" && { found=1; break; }; key DPAD_UP; for _ in 1 2 3 4; do screen > "$out/w.xml"; grep -oE '<node [^>]*focused="true"[^>]*>' "$out/w.xml" | grep -qF "Torn Map" && { found=1; break 2; }; key DPAD_RIGHT; done; key DPAD_DOWN; done
[ -n "$found" ] || bad "the damaged film is found"
key DPAD_CENTER; until_seen "Play" 8; key DPAD_CENTER; sleep 34
adb logcat -d -s BingePlayer | grep -E "damaged|goes on|error|at [0-9]+ dropped" | sed 's/.*BingePlayer: /      /' | tail -6
adb logcat -d -s BingePlayer | grep -q "goes on" && adb logcat -d -s BingePlayer | grep -qE "at (2[2-9]|3)[0-9]{3} dropped" && ! adb logcat -d -s BingePlayer | grep -q ": error" && ok "a film with a damaged place goes on" || bad "a film with a damaged place goes on"
key BACK; sleep 1; key BACK; sleep 1
adb shell dumpsys meminfo $app | grep -E "TOTAL PSS|TOTAL:" | head -1 | sed 's/^ */      memory /'
adb shell dumpsys gfxinfo $app | grep -E "Total frames|Janky frames:|90th|99th" | sed 's/^/      /'
adb logcat -d -s AndroidRuntime:E | grep -A12 "FATAL" | head -40
adb logcat -d -s AndroidRuntime:E | grep -q "Process: $app" && bad "no crash" || ok "no crash"
[ $failed = 0 ] && echo "all passed" || echo "some failed"
exit $failed
