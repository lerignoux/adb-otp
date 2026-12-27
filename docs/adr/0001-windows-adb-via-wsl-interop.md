# Drive the phone through the Windows adb, from WSL, via interop

The phone must be seen through Windows adb, and WSL interop provides that connection. The
clipboard is a separate local effect: WSL can use `clip.exe` or PowerShell, while native
Linux can use `xclip`/`xsel` on X11 or `wl-copy` on Wayland. So the tool shells out to the
`adb.exe` that Windows already owns (`OTP_ADB`/`adb.exe`/`adb`, in that order), instead of
giving Linux its own ADB stack.

## Considered options

- **`usbipd-win` to hand USB to WSL, plus a Linux `adb`** — rejected: two ADB versions racing over port 5037 is the classic WSL failure, and re-attaching breaks on reboot and sleep.
- **Everything in a Docker container, speaking the ADB protocol to the device** — rejected: this agent container has no USB, no interop and no package installs, and the container→LAN route to the phone is filtered; a `docker exec` loop also cannot reach the Windows clipboard.
- **Container (parse/decide) + thin Windows agent (clipboard)** — rejected as *too much machinery* for the value: two processes, a transport and an auth question, where one WSL binary is enough.
- **On-phone forwarder app (Tasker/Termux/SMS Forwarder) pushing to the PC** — kept as the *last resort* fallback if a future Android denies adb access to `content://sms`; it needs software plus SMS permission on the phone.
- **Wireless debugging instead of USB** — orthogonal, still available: it changes only how `adb` reaches the phone, not this design.

## Consequences

Phone access only works in a WSL distro with interop enabled, and depends on Windows having platform-tools installed. The clipboard can instead use a native Linux desktop session. Reading the inbox still depends on the device letting `adb shell content query` see `content://sms`; `otp-bridge doctor` is the 5-second check for that.
