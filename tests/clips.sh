#!/usr/bin/env bash
# Makes the short clips the Linux test plays. Everything is generated; no real film is used.
set -euo pipefail
mkdir -p "$1" && cd "$1"
printf '1\n00:00:00,500 --> 00:00:40,000\nسلام! A line of text\n' > line.srt
bars="color=0xB41E28:s=640x1080:r=24:d=45[a];color=0x1EAA3C:s=640x1080:r=24:d=45[b];color=0x283CBE:s=640x1080:r=24:d=45[c];[a][b][c]hstack=3,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[v]"
ffmpeg -loglevel error -y -f lavfi -i "sine=f=330:d=45" -i line.srt -filter_complex "$bars" -map "[v]" -map 0:a -map 1:s \
  -c:v libx264 -preset veryfast -crf 12 -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -c:a aac -c:s srt -metadata:s:s:0 language=per bars.mkv
ffmpeg -loglevel error -y -f lavfi -i "testsrc2=s=1920x1080:r=24:d=20" -vf format=yuv420p10le -c:v libx265 -preset ultrafast \
  -x265-params "log-level=error:hdr10=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:max-cll=1000,400" \
  -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc hdr.mkv
ffmpeg -loglevel error -y -f lavfi -i "color=0x2060A0:s=400x600" -frames:v 1 poster.jpg
ls -la
