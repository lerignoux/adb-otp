# The tool stops at the clipboard: no typing, no submitting

The SMS one-time code is the multi-factor control, and a script that completes the sign-in itself would remove the human from the step that control exists to protect. So `arm` performs exactly one effect - one write of the code to the shared clipboard - and a person focuses the sign-in surface, pastes and validates.

## Consequences

Nothing here needs window inspection, UI automation or per-site selectors, so nothing breaks when a login page changes; and there is no path by which a stale or ambiguous code is pressed into a form. Auto-submit stays out of scope by decision, not by omission (see `GLOSSARY.md`). The code is printed to stdout by design, so a session's history is exactly the terminal scrollback and nothing more.
