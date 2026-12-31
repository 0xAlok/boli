# Linux setup

Boli uses `XDG_RUNTIME_DIR` for files and sockets. FFmpeg records 16 kHz
mono PCM16 from PulseAudio or PipeWire-Pulse. Recordings are capped at 60
seconds and removed after transcription or cancellation.

## Backends

The `voxtype` backend needs a local GGUF engine and model in Voxtype. Use
`voxtype doctor` and `voxtype info models` to check them. Boli passes
`--source local --engine gguf`; it doesn't download models.

To set up the native TinyASR backend, follow the [quick start](../README.md#try-tinyasr).
It takes an explicit `--language` available in the pack. The default is one
inference thread. `BOLI_TINYASR_THREADS` changes that budget, and
`BOLI_TINYASR_BEAM=1` switches from beam width 4 to greedy decoding. The
[tuning report](resource-tuning-v1.md) describes the measured trade-offs.

TinyASR's worker is scoped to one recording. It exits after decoding, on
cancel, or when its request deadline expires. If it can't start, Boli loads on
release instead. `--cold` on `start` (or the starting `toggle`) skips preloading.

## Hotkeys

Hyprland `.conf` example:

```ini
bind  = , F9, exec, boli start --overlay
bindr = , F9, exec, boli stop --if-recording
bindn = , Escape, exec, boli cancel --if-recording
```

On Omarchy with Lua bindings:

```lua
o.bind_hold("F9", "Start Boli dictation", "boli start --overlay",
  "Stop Boli dictation", "boli stop --if-recording")
o.bind("Escape", "Cancel Boli dictation", "boli cancel --if-recording",
  { non_consuming = true, transparent = true })
```

For TinyASR, set the model variables in the desktop session and replace
the start command with `boli start --overlay --backend tinyasr --language en`.
Keep the same environment available to `stop` so it can still load the
model if the recording worker didn't start.

For a dedicated Right Alt on Omarchy, use `"ALT + Alt_R"` as the key and
pass `{ ignore_mods = true }` as the last argument to `o.bind_hold`. If
your layout uses Right Alt as AltGr or another tool owns the shortcut,
pick a different key. `boli toggle --overlay` is an alternative to paired
press and release bindings.

## Output

`boli transcribe FILE` prints the result; add `--paste` to send it to the
focused app. `boli stop` attempts `wtype` and falls back to `wl-copy`.
With `--overlay`, Boli checks it still has the original Hyprland window
before typing. The clipboard can retain dictated text until you replace
it, and clipboard managers may keep their own history.

For native TinyASR file input, use 16 kHz mono PCM16 WAV:

```sh
ffmpeg -i input.wav -ac 1 -ar 16000 -c:a pcm_s16le sample.wav
```

`--script latin` requires `uconv` (ICU, called `icu-devtools` on Debian and
Ubuntu). `--script hinglish` requires Python 3 and uses Boli's bundled Hindi
transliterator. Both operate on the recognized text.

## Development

```sh
bin/test
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
```

Use `bin/install` for a local build of the default backend; add
`--features tinyasr` to `cargo install` as shown in the README for both.
