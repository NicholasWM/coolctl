# coolctl

Linux control for the **DeepCool AK620 DIGITAL** CPU cooler display (USB `3633:0002`), with a **GUI** to build what the display shows and a **daemon** that drives it.

The vendor app (DeepCool DIGITAL) only exists for Windows. The display protocol follows the open source [deepcool-digital-linux](https://github.com/Nortank12/deepcool-digital-linux) project (`src/devices/ak_series.rs`).

> Not affiliated with or endorsed by DeepCool. The UI, messages and code identifiers are in Brazilian Portuguese for now; issues and PRs in English are welcome.

**Project page:** https://nicholaswm.github.io/coolctl/

![coolctl GUI](docs/gui.png)

## Supported hardware

Only the **AK620 DIGITAL** (USB `3633:0002`) is supported and tested. Other AK DIGITAL coolers use the same protocol with other USB ids; adding one is a small PR. CPU sensors come from `coretemp` (Intel) and GPU sensors from `nvidia-smi` (NVIDIA only).

## What it does

- **Rotation of screens**, each with its own source, time on air and bar:
  - CPU temperature or usage (`coretemp` + `/proc/stat`);
  - NVIDIA GPU temperature, usage or VRAM, per GPU (`nvidia-smi`);
  - a fixed number with the unit of your choice.
- **Bar** (10 segments): load of the device on screen, or a fixed number of segments.
- **Alarm**: the display blinks when the CPU or any GPU passes a limit, whatever screen is on air.
- **°C or °F**.
- **Live preview** in the GUI, drawn like the real display.

The display has 3 digits (0 to 999) and the °C / °F / % indicators: no text, no clock.

## Layout

| Crate | Binary | What |
|---|---|---|
| `coolctl-core` | | sensors, config (TOML), rotation, AK620 protocol |
| `coolctl-daemon` | `coolctld` | the only writer to the display; reloads the config when it changes |
| `coolctl-gui` | `coolctl-gui` | edits `~/.config/coolctl/config.toml` and shows what is on air |

The daemon publishes its state in `$XDG_RUNTIME_DIR/coolctl/status.json`; the GUI only reads it.

## Install

Prebuilt Linux x86_64 binaries are attached to each [release](https://github.com/NicholasWM/coolctl/releases). From source:

```sh
cargo install --path crates/coolctl-daemon
cargo install --path crates/coolctl-gui

# display access for your user (group plugdev)
sudo cp udev/70-coolctl.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --action=add --subsystem-match=hidraw

# daemon as a user service
cp packaging/systemd/coolctld.service ~/.config/systemd/user/
systemctl --user daemon-reload && systemctl --user enable --now coolctld

# launcher
cp coolctl.desktop ~/.local/share/applications/
```

The udev rule must sort before `73-seat-late.rules`, hence the `70-` prefix.

## Protocol

Output report `0x10`, 64 bytes, written raw to the hidraw node:

| Byte | Meaning |
|---|---|
| 0 | report id `0x10` |
| 1 | mode: `170` init, `19` °C, `35` °F, `76` % |
| 2 | bar, 1 to 10 segments |
| 3–5 | hundreds, tens, units |
| 6 | alarm (blink) |

## License

MIT or Apache-2.0.
