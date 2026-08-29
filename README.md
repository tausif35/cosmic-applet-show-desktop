# COSMIC Show Desktop Applet

`cosmic-applet-show-desktop` is a small native panel applet for Pop!_OS 24.04
COSMIC. It displays a monitor button with the tooltip **Show Desktop**.

Source and releases: <https://github.com/tausif35/cosmic-applet-show-desktop>

The first click minimizes eligible visible windows on the active workspace or
active workspaces. The next click restores only windows that the applet asked
the compositor to minimize. Windows that were already minimized remain alone.

## Install the prebuilt package

The prebuilt AMD64 package does not require Rust, Cargo, `just`, or development
headers.

```bash
sudo apt install ./cosmic-applet-show-desktop_0.1.0_amd64.deb
```

Then open **COSMIC Settings**, go to **Desktop > Panel**, edit the panel or
dock applets, select **Add applet**, and add **Show Desktop**.

If COSMIC Settings was already open during installation, close and reopen it
so it refreshes the applet list.

## Uninstall

```bash
sudo apt remove cosmic-applet-show-desktop
```

Removing the package removes its executable and desktop metadata. It does not
change keyboard shortcuts or other COSMIC settings.

## How it works

COSMIC does not currently provide a merged, stable one-shot `ShowDesktop`
action. This applet uses the same session-local Wayland building blocks used by
official COSMIC applets:

- `ext-workspace-v1` for active workspaces;
- `ext-foreign-toplevel-list-v1` and `cosmic-toplevel-info-unstable-v1` for
  window state;
- `cosmic-toplevel-management-unstable-v1` for minimize and restore requests.

The applet does not inject input and does not call `wmctrl`, `xdotool`, or
`ydotool`. If the compositor does not advertise minimize support, the click is
ignored and an explanatory warning is written to the applet log.

## Tested source revisions

- libcosmic: `caec74c2559924443f12fc6faf97a5bcefe6271d` (2026-08-25)
- cosmic-protocols through that libcosmic revision: `32283d76`
- COSMIC source inspection date: 2026-08-28

The COSMIC-specific protocols are still named `unstable`, so a future COSMIC
release could require rebuilding this applet against a newer libcosmic.

## Build from source

This section is only for developers. Users of the prebuilt `.deb` do not need
these packages.

On Pop!_OS 24.04, install the build dependencies documented by libcosmic, then
run:

```bash
cargo test --locked
cargo build --locked --release
./packaging/build-deb.sh ../outputs
```

The package builder stages files in a temporary directory and does not install
the applet on the build machine.

## License

Copyright (c) 2026 Tausif Ahmed. Released under the MIT License; see `LICENSE`.
