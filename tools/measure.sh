#!/bin/bash
# Measure the running app on this Mac: cold start, idle RSS, idle CPU.
# Usage: tools/measure.sh [binary] [seconds-idle]
set -euo pipefail
cd "$(dirname "$0")/.."

BIN=${1:-target/debug/swiftstudio}
IDLE=${2:-10}

[ -x "$BIN" ] || { echo "no binary at $BIN"; exit 1; }

LOG=$(mktemp /tmp/ss-measure-XXXX.log)
SWIFTSTUDIO_SMOKE_MS=900000 "$BIN" >"$LOG" 2>&1 &
APP=$!
sleep 5

START_CPU=$(ps -o time= -p "$APP" | tr -d ' ')
START_RSS=$(ps -o rss= -p "$APP" | tr -d ' ')
HOST=$(pgrep -f "PreviewHost --socket" | head -1 || true)
HOST_CPU_START=$(ps -o time= -p "$HOST" | tr -d ' ')
HOST_RSS=$(ps -o rss= -p "$HOST" | tr -d ' ')

sleep "$IDLE"

END_CPU=$(ps -o time= -p "$APP" | tr -d ' ')
END_RSS=$(ps -o rss= -p "$APP" | tr -d ' ')
HOST_CPU_END=$(ps -o time= -p "$HOST" | tr -d ' ')

to_cs() { # 0:01.23 -> centiseconds
  local t=$1
  echo "$t" | awk -F'[:.]' '{ h=$1+0; m=$2+0; s=$3+0; cs=$4+0; printf "%.0f", ((h*3600+m*60+s)*100)+cs }'
}

A_CS=$(( $(to_cs "$END_CPU") - $(to_cs "$START_CPU") ))
H_CS=$(( $(to_cs "$HOST_CPU_END") - $(to_cs "$HOST_CPU_START") ))
APP_CPU=$(awk -v cs="$A_CS" -v s="$IDLE" 'BEGIN { printf "%.1f", (cs/100)/s*100 }')
HOST_CPU=$(awk -v cs="$H_CS" -v s="$IDLE" 'BEGIN { printf "%.1f", (cs/100)/s*100 }')

echo "startup:    $(grep -o 'first preview frame after [0-9.]*[a-z]*' "$LOG" | head -1)"
echo "window:     $(grep -o 'window opened after [0-9.]*[a-zµ]*' "$LOG" | head -1)"
echo "app rss:    $((START_RSS / 1024)) MB -> $((END_RSS / 1024)) MB"
echo "app cpu:    ${APP_CPU}% (idle ${IDLE}s)"
echo "host rss:   $((HOST_RSS / 1024)) MB"
echo "host cpu:   ${HOST_CPU}% (idle ${IDLE}s)"
echo "frame log:  $(tail -1 "$LOG")"

kill "$APP" 2>/dev/null || true
wait "$APP" 2>/dev/null || true
rm -f "$LOG"
