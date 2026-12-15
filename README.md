# `yuai-target-gtk4`

Linux GTK4 / Libadwaita desktop target driver and port manifest (`gtk4.port.json`) for [Yuai](https://github.com/yuai-design/yuai), built on [`yuai-source-rust`](https://github.com/yuai-design/yuai-source-rust).

## Features
- Translates Yuai `theme` tokens, `when target` rules, and `when state` (`hover`, `focus`, `active`, `disabled`) rules directly into GTK4 `CssProvider` stylesheets.
- Maps Yuai primitives to native `gtk4::Box`, `Label`, `Button`, `Entry`, `CheckButton`, `Switch`, tooltips, and CSS classes behind `--features gtk4`.
- Ships `gtk4.port.json` for `yuai check --port-manifest`.

## Checking `.yuai` views against GTK4

```bash
yuai check ./src/Main.yuai --port-manifest ../yuai-target-gtk4/gtk4.port.json --targets gtk4
```

## Running on Linux (including UTM Linux VMs)

```bash
sudo apt install libgtk-4-dev pkg-config
cargo build --features gtk4
```
