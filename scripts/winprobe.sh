#!/usr/bin/env bash
set -u
BIN="$1"
TMP=$(mktemp -d)
mkdir -p "$TMP/home" "$TMP/cfg" "$TMP/state" "$TMP/data" "$TMP/bin"
export HOME="$TMP/home" XDG_CONFIG_HOME="$TMP/cfg" XDG_STATE_HOME="$TMP/state" XDG_DATA_HOME="$TMP/data"
export PATH="$TMP/bin:$PATH"
FISH=$(command -v fish || true)
[ -n "$FISH" ] && cp "$FISH" "$TMP/bin/fish"

mkfifo "$TMP/in"
script -qec "$BIN --no-chsh --no-hunter" /dev/null <"$TMP/in" >"$TMP/out" 2>&1 &
SPID=$!
exec 3>"$TMP/in"
# wait for the first caret draw of the prompt
for _ in $(seq 1 60); do
    grep -q 'K:3' "$TMP/out" 2>/dev/null && break
    sleep 0.5
done
printf 'echo hi\r' >&3
for _ in $(seq 1 20); do
    grep -q '^hi' "$TMP/out" 2>/dev/null && break
    sleep 0.3
done
printf 'exit\r' >&3
sleep 1
exec 3>&-
wait "$SPID"
sed -n '1,40p' "$TMP/out" | cat -v
