# acompanion

**English** | [Polski](README.pl.md)

An app for a musician (e.g. a vocalist) taking part in a recording session with
[recorder](https://github.com/sybir6502/recorder) on a local network. The musician doesn't
enter any addresses or ports: the app finds the recorder on the network by itself, sends it
the microphone signal and plays back the mix that comes back in the headphones.

The app's interface is in Polish; labels below are given in Polish with an English
translation.

## What's in the window

- **"Twoje imię" (Your name)**: how the recorder will label your tracks (defaults to the
  computer's name).
- **"Znalezione sesje" (Sessions found)**: projects of recorders running on the network.
  "Dołącz" (Join) sends audio to a free recorder input. The app remembers the project and
  joins it automatically on the next start once it finds it. "Rozłącz" (Disconnect) stops
  sending.
- **Indicator light**: red "NAGRYWANIE" (RECORDING) while the engineer is recording, green
  "odtwarzanie" (playing) or "stop", with the song clock.
- **"Wysyłam" (Sending)**: 1 channel (microphone only, one track in the recorder) or
  2 channels (e.g. vocals and guitar).
- **"Mikrofon" (Microphone)**: the level of what you're sending. Red means too loud - turn
  down the gain on your audio interface.
- **"Miks" (Mix)** and **"Ja" (Me)**: headphone volume of what comes back from the recorder and of your own
  voice. You hear your own voice without the network delay. Double-click sets 0 dB.
- At the bottom: connection status (buffer, lost packets, ping).

The app automatically connects the `in_1`/`in_2` inputs to the sound card's first inputs,
and the `out_l`/`out_r` outputs to its outputs. You can set up different connections in
qpwgraph.

## Monitoring latency

Your own voice in the headphones passes through the sound card and the computer. The latency
depends mainly on the PipeWire audio buffer. The default is usually 1024 samples: about
21 ms each way, which is already audible. That's why the app asks PipeWire for a 128-sample
buffer (2.7 ms) while it is running. The setting affects all audio on the computer, but only
as long as acompanion is running; after it closes, PipeWire goes back to its own setting. If
the computer can't keep up (audio dropouts), the app saves a buffer twice as large and asks
you to restart it. The current buffer is shown at the bottom of the window.

## Requirements

Ubuntu with PipeWire, the packages `pipewire-jack`, `libjack-jackd2-dev`, `build-essential`,
`git`, and Rust (stable, via `rustup`). The recorder and this app must speak the same
protocol version (currently 4), so build both from current sources.

## Installation

```bash
git clone https://github.com/sybir6502/acompanion.git
cd acompanion
./install.sh
```

The script builds the app and adds it to the applications menu (with an icon). Without
installing: `cargo build --release` and `pw-jack target/release/acompanion`.

## If the recorder doesn't show up

- Both computers must be on the same local network (the same Wi-Fi network or a cable).
- The recorder announces itself on UDP port 9499. If a firewall (`ufw`) is active, it has to
  be allowed: `sudo ufw allow 9499/udp` (plus the recorder's input ports, 9501-9504 by
  default, on the recorder's computer).
- Both sides must use the same sample rate (usually 48000 Hz); the app tells you if they
  differ.

## For developers

The protocol and the `netaudio` networking library live in the recorder repository (a git
dependency; see the recorder's `docs/PROTOCOL.md`). To build against a local copy of the
recorder next to this one (e.g. before pushing protocol changes), create
`.cargo/config.toml`:

```toml
[patch."https://github.com/sybir6502/recorder"]
netaudio = { path = "../recorder/crates/netaudio" }
```

Layout: `src/audio.rs` (JACK client for the whole run time; it receives the networking parts
through a queue), `src/link.rs` (connection to a recorder input), `src/discovery.rs`
(recorder announcements), `src/gui.rs` (window), `src/config.rs`
(`~/.config/acompanion/config.json`).
