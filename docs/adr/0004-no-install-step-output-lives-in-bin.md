# No install step: the binary lives in ./bin inside the project

The operator wants the project to touch nothing outside its own folder, so there is no installer and no `PATH` entry: `make build` compiles into `./target` and exposes the statically linked result as `./bin/otp-bridge` (with `./bin/otp` beside it), both git-ignored, and daily use is `./bin/otp arm` from the project directory. Uninstalling is `rm -rf` of the folder.

## Consequences

`otp` is not on `PATH`, so the path must be typed (or aliased by the operator, in their own shell config, if they want the shorter name), and the binary must be rebuilt per machine - which is the intended behaviour anyway, because phone access only works in a WSL distro with interop to Windows `adb.exe`. Native Linux clipboard writes use the operator's `xclip`, `xsel` or `wl-copy`. The only things outside the folder are the toolchain and clipboard utilities the operator installs deliberately (`~/.rustup`, `~/.cargo` and the system clipboard tools); with zero crate dependencies cargo needs no registry cache, and the program itself writes no files at all.
