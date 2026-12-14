# A lost phone is a state of an armed session, not its end

An armed session used to die the moment the phone disappeared: `phone lost`, exit 3, done. That
was wrong in practice, because the phone goes away at exactly the worst moment — mid-sign-in, cable
nudged, screen locked, laptop asleep — and the operator has to remember to start it again. So `arm`
now treats the phone link as a *state*: it watches while the link is up, says so out loud when it
drops, waits, probes the link on a rising backoff (2 s doubling to 30 s), and resumes by itself when
the phone returns. The session ends when the operator ends it, or when their own patience expires
(`--max-wait <sec>`, default: wait indefinitely).

The thing that makes this safe is the **freshness window**: a message older than `--max-age <sec>`
(default `600`) is never copied, and every such refusal is announced. Without it, a phone that came
back an hour late would put an hour-old code on the clipboard the instant it reappeared, which is
the one failure mode a waiting session would otherwise create.

## Consequences

- `GLOSSARY.md` changed with this decision: *Phone loss* is no longer fatal, *Armed session* now
  survives it, and *Freshness window* is new vocabulary. Anyone reading the old definition will
  expect the old exit behaviour.
- Exit code `3` no longer means "the phone went away". It means the operator's `--max-wait`
  expired, or `--once`/`doctor`/`status` found no phone on a single pass. Those one-shot commands
  deliberately keep failing fast: they report the state, they do not wait for a better one.
- A resumed session *may* copy what arrived while the link was dark — the point of arming early is
  not to miss a code — but only inside the freshness window. The window, not the baseline, is what
  bounds a resume; the default 600 s is a guess about how long a sign-in code stays redeemable, and
  it is the operator's to change (`--max-age 0` switches the guard off, which is also what
  `--fixture` uses, because recorded samples are historical by nature).
- The tool only ever *probes* the link (`adb devices`). It never runs `adb kill-server`,
  `adb start-server`, `usbipd attach` or anything else that would try to fix the link, because the
  adb server on this machine belongs to Windows and to whatever else the operator runs (see
  `docs/adr/0001-windows-adb-via-wsl-interop.md`). Repair stays a human action, and the waiting
  message says what to do about it: unlock the screen, accept *Allow USB debugging*, replug.
- Waiting is visible or it is a lie. The drop, the resume, the new baseline and every stale refusal
  are printed at the default detail level; the per-probe chatter is `-v`, plus a heartbeat line at
  most once a minute saying it is still trying.
- The test stand-in for a phone is `tests/fake-adb.sh`, a scriptable adb that is unplugged for N
  calls and then returns a fresh message. Reconnection, the give-up deadline and the staleness
  refusal are all covered without a device — which is the first time this path can be tested at all.
