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
#   FAKE_ADB_PAIR    print a sign-in that arrived as two messages: the code, then a newer
#                    notice from the same sender. The code is then NOT the newest row.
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
    # A real device applies the `limit N` we put in the sort order, so the stand-in does
    # too. A fake that always printed every row could not tell a wide poll window from a
    # narrow one, which is exactly the difference one of the tests below is about.
    lim=$(printf '%s' "$2" | sed -n 's/.*limit \([0-9][0-9]*\).*/\1/p')
    lim=${lim:-5}
    now=$(date +%s)
    # Ids stay stable once rows start appearing, so repeated polls deduplicate exactly as
    # they do against a real phone. Newest first, as `date DESC` prints them.
    row_notice=$(printf 'Row: 0 _id=9002, address=Microsoft, body=New sign-in to your account was blocked, date=%s' "$((now * 1000))")
    row_code=$(printf 'Row: 0 _id=9001, address=Microsoft, body=Microsoft *418932 is your security code, date=%s' "$((now * 1000 - ${FAKE_ADB_AGE_MS:-0}))")
    if [ -n "${FAKE_ADB_PAIR:-}" ]; then
        if [ "$lim" -ge 2 ]; then
            printf '%s\n%s\n' "$row_notice" "$row_code"
        else
            # Only the newest row is in window, and that one is the notice: the code is
            # already out of reach.
            printf '%s\n' "$row_notice"
        fi
    else
        printf '%s\n' "$row_code"
    fi
    ;;
*)
    exit 0
    ;;
esac
