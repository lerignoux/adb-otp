# Glossary

Domain vocabulary for the sign-in code helper. Glossary only — no implementation details.

| Term | Definition |
|---|---|
| **Sign-in code** | The short secret (here: six digits) delivered to the phone by SMS to prove possession during a sign-in. It is a credential, never a display value — except that the operator chose to see it, so it is printed to the console (see *Detail level*). |
| **Sign-in surface** | The window or page that asks for the sign-in code. Always a human-owned, human-focused window; the tool never touches it. |
| **Armed session** | The period that begins when the operator starts watching and ends when they stop it, or when their own patience runs out. It survives the phone going away (see *Phone loss*). Only messages that arrived *during* an armed session belong to it. |
| **Baseline** | The inbox as it stands at the moment arming begins. A baseline message can never produce a copy, however code-shaped it is. |
| **Message source** | The supply of newly arrived phone messages that the tool inspects. Swappable: real phone, or recorded samples. |
| **Poll window** | How many of the newest messages one read looks at: a fixed five, not a setting. It is wider than one because a sign-in often arrives as a pair — the code, then a newer notice from the same sender — and a read of one would see only the notice. Widening it never means more copies: the baseline, claiming and the freshness window decide what reaches the clipboard. |
| **Candidate** | A token inside a message that is shaped like a sign-in code but has not been accepted yet: a run of exactly six digits. Candidates are never copied; two *different* candidates in one message means no copy at all. |
| **Bail** | Refusing to act when no single unambiguous candidate exists. Silence + explanation beats a guess. |
| **Copy** | The tool's only external effect: placing one accepted sign-in code on the shared clipboard for a human to paste. One message = one copy, ever. |
| **Claimed message** | A message the tool has already produced an accepted code from. It can never produce another copy, even if re-seen. |
| **Code life** | A sign-in code is kept only for the moment of the copy: nothing is stored to be re-copied later. |
| **Detail level** | How much the tool says: one line per copy by default (sender, code, "code copied"); timestamps and skipped/ignored messages from `-v`; raw tool output and message bodies from `-vv`. Output is console-only — no files, no archive, and the history ends with the terminal. |
| **Alert** | The signal that a copy has happened, so the operator can look up: a desktop notification reading `OTP received: <code>` (WSLg toast, Windows balloon, or a terminal bell). An alert never carries the message body, and no alert can replace the copy. |
| **Phone loss** | The link to the phone is gone (unplugged, unapproved, offline). A *state* of an armed session, not its end: the session says so, waits, and resumes by itself when the link returns — it does not repair the link, which stays a human action. |
| **Link probe** | The question asked while waiting: is a usable phone on the link right now? Answered in words the operator can act on. It is asked, never "fixed". |
| **Freshness window** | How old a message may be and still be copied at all. It is what makes a resumed session safe: a phone that comes back an hour late cannot put an hour-old code on the clipboard. Refusing to copy is always announced. |

## Deliberately *not* part of the domain

- **Auto-submit / validation** — the tool never clicks, types, or confirms a sign-in. A human pastes and validates. (Revisit only if a sign-in surface is proven stable enough to trust; see `docs/adr/0003-stops-at-the-clipboard.md`.)
- **Number matching / Authenticator push** — a different sign-in conversation than "type the code"; out of scope.
- **Non-sign-in codes** (banking, game stores, etc.) — never copied outside an armed session, and ambiguous ones are never copied at all.
- **Choosing how many messages to read** — the poll window is not a setting. No value the operator can type makes a missed code arrive, and a window of one breaks the common two-message sign-in.
- **A time cursor ("messages since the last poll")** — reading stays "the newest `POLL_WINDOW` rows, then claim by id". A `--where date>…` cursor was considered and rejected: it would compare the PC's clock to the phone's (WSL drifts), it has no anchor to start from when the inbox is empty, and the case it is meant to cover — a code that landed while the phone was unplugged — is already decided by the freshness window.
- **Re-copying an old code** — the tool holds no history, so a rejected code means waiting for a fresh message.
