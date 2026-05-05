# cosmic-calc

A keyboard-driven expression calculator for the [COSMIC](https://system76.com/cosmic/) desktop.

No buttons. No grid. Just a single big input line, with previous calculations stacked above as a scrollable history.

## Features

- Type expressions, press <kbd>Enter</kbd> to evaluate
- Previous calculations stack above the current line
- <kbd>↑</kbd> / <kbd>↓</kbd> arrows browse history (numpad arrows are ignored when NumLock is on)
- Click any result to copy it to the clipboard
- Lenient eval: leading `+`, `*`, `/`, `^`, `%` get a `0` prepended (so `+5+5` = `10`)
- Czech-style comma is accepted as a decimal separator
- Letters and other non-math characters are filtered from input
- Borderless inline input, dark-aware via the COSMIC theme
- Header bar shows the app icon and title

## Expression syntax

Powered by [`meval`](https://crates.io/crates/meval). Supports:

- Operators: `+ - * / ^ %`
- Parentheses
- Functions: `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `sqrt`, `abs`, `ln`, `log`, `log10`, `exp`, `floor`, `ceil`, `round`, `signum`
- Constants: `pi`, `e`

Letters can't be typed directly into the input (the filter is digits + operators only), so function names need to be pasted in if you want them.

## Build

Requires a stable Rust toolchain and the libcosmic build dependencies:

```bash
sudo apt install -y libxkbcommon-dev libwayland-dev libinput-dev pkg-config just libssl-dev libfontconfig-dev
cargo build --release
```

Or with `just`:

```bash
just build-release
```

## Install

User-local (no sudo, picked up by the COSMIC launcher):

```bash
just prefix=$HOME/.local install
```

System-wide:

```bash
sudo just install
```

This installs:

- `bin/cosmic-calc`
- `share/applications/com.lukastrumm.CosmicCalc.desktop`
- `share/appdata/com.lukastrumm.CosmicCalc.metainfo.xml`
- `share/icons/hicolor/scalable/apps/com.lukastrumm.CosmicCalc.svg`

If the icon doesn't appear right away after a system-wide install, refresh the icon cache:

```bash
sudo gtk-update-icon-cache /usr/share/icons/hicolor
```

## Bind to a global shortcut

Add an entry to `~/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom`. For example, <kbd>Super</kbd>+<kbd>V</kbd>:

```ron
(
    modifiers: [Super],
    key: "v",
    description: Some("Cosmic Calc"),
): Spawn("cosmic-calc"),
```

## License

MPL-2.0
