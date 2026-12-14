#!/bin/sh
# tests/fake-adb.sh - a stand-in for adb, used only by tests that need a phone link they can
# control: reconnection, giving up on a wait, and the freshness window on the phone path.
#
# It counts invocations so a test can script the link:
#
#   FAKE_ADB_DOWN    the first N calls of any kind fail with "no devices" (phone unplugged)
#   FAKE_ADB_EMPTY   the first N usable `exec-out` reads return an empty inbox, which lets a
#                    test watch the baseline being taken before a code shows up
#   FAKE_ADB_AGE_MS  how old the printed message looks to the phone's own clock
#
# The row printed is `content query` output with a fresh date, which is what a real device
# prints - so the code under test cannot tell the difference.

state=${FAKE_ADB_STATE:?set by the test}
n=$(cat "$state" 2>/dev/null || echo 0)
n=$((n + 1))
echo "$n" >"$state"

if [ "$n" -le "${FAKE_ADB_DOWN:-0}" ]; then
    echo "error: no devices/emulators found" >&2
    exit 1
fi

case "$1" in
devices)
    echo "List of devices attached"
    echo "FAKE0001 device product:fake model:fake device:fake"
    ;;
exec-out)
    m=$(cat "$state.sms" 2>/dev/null || echo 0)
    m=$((m + 1))
    echo "$m" >"$state.sms"
    if [ "$m" -le "${FAKE_ADB_EMPTY:-1}" ]; then
        exit 0 # empty inbox: this is the read that establishes the baseline
    fi
    now=$(date +%s)
    # One stable id once rows start appearing, so repeated polls deduplicate exactly as
    # they do against a real phone.
    printf 'Row: 0 _id=9001, address=Microsoft, body=Microsoft *418932 is your security code, date=%s\n' \
        "$((now * 1000 - ${FAKE_ADB_AGE_MS:-0}))"
    ;;
*)
    exit 0
    ;;
esac
