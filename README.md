<p align="center">
  <img src="docs/media/boli.svg" alt="" width="88">
</p>
<h1 align="center">Boli</h1>
<p align="center">Offline voice typing for Linux.</p>

<p align="center">
  <a href="https://github.com/0xAlok/boli/releases/latest">Download</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#benchmarks">Benchmarks</a> ·
  <a href="android/README.md">Android app</a> ·
  <a href="https://0xalok.github.io/boli/">Web demo</a>
</p>

Hold a key, talk, let go. Boli types the transcript into the app you're in.
If you switch windows while using the Hyprland overlay, the result goes to the
clipboard instead. Recording and transcription happen on your machine.

<p align="center">
  <img src="docs/media/overlay.svg" alt="Boli's Hyprland overlay: the mic meter while listening and the transcribing indicator after release" width="640">
</p>

## Install

Grab `boli-linux-x86_64.tar.gz` from [Releases](https://github.com/0xAlok/boli/releases). It includes the TinyASR backend; model files are separate.

```sh
tar -xzf boli-linux-x86_64.tar.gz
install -Dm755 boli-linux-x86_64/boli ~/.local/bin/boli
```

Or build from source with a current stable Rust toolchain:

```sh
cargo install --path . --locked --features tinyasr
```

Live capture needs FFmpeg with PulseAudio support (PipeWire-Pulse works).
Install `wtype` to type into a compatible Wayland app, `wl-copy` for clipboard
delivery, and `quickshell` if you want the Hyprland overlay.

## Quick start

**Using Voxtype already?** Boli's default backend uses its local GGUF engine.
With a model set up in Voxtype, run `boli start`, speak, and run `boli stop`.

### Try TinyASR

Download a language pack and Silero VAD from
[Telegram's TinyASR model repository](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models).
For English, unpack `en-ru-uk.tzf.gz` and `silero_vad.onnx.gz`, then run:

```sh
export BOLI_TINYASR_MODEL=/path/to/en-ru-uk.tzf
export BOLI_TINYASR_VAD=/path/to/silero_vad.onnx

boli doctor --backend tinyasr --language en
boli start --backend tinyasr --language en
# Speak, then:
boli stop
```

TinyASR loads the model while you speak and releases it after the session.
Use `--cold` on `start` to move loading back to release. The model pack
determines which language codes are available; for Hindi use `hi-mr-ur` and
`--language hi`.

### Bind a key

On Omarchy with Lua bindings, add this to your Hyprland bindings:

```lua
o.bind_hold("F9", "Start Boli dictation", "boli start --overlay",
  "Stop Boli dictation", "boli stop --if-recording")
```

This example uses the default Voxtype backend. See
[Linux setup](docs/linux.md) for TinyASR hotkeys, Hyprland `.conf` bindings,
Right Alt, and Escape to cancel.

### Transcribe a file

```sh
boli transcribe sample.wav --language hi --script hinglish
```

Output stays in its native script unless you choose `--script latin` (ICU
transliteration) or `--script hinglish` (Hindi to casual Roman script).
See [Linux setup](docs/linux.md#output) for dependencies and WAV formats.

## Benchmarks

48 labeled clips, four CPU cores on an i5-8250U. These are Boli's two
backends using fresh processes, not measurements of other dictation apps.

| Backend | Median time to text | Max observed RSS | English WER | Hindi–English WER |
| --- | ---: | ---: | ---: | ---: |
| TinyASR INT4 | 0.60 s | 114 MiB | 18.8% | 39.5% |
| Qwen3-ASR 0.6B Q8 via Voxtype | 3.78 s | 1,424 MiB | 13.0% | 50.9% |

In a separate 12-clip recording simulation, loading TinyASR during capture
cut median **release-to-text** time from **0.605 s to 0.299 s**, with matching
transcripts. On spontaneous Hindi–English speech (16 clips), WER was 39.6%
(TinyASR) vs 42.7% (Qwen) — code-switching is still the hard case for both.
[Data, commands, and caveats](bench/README.md).

If you're comparing tools: [Voxtype](https://github.com/peteonrails/voxtype)
has a broader model catalog and a meeting mode; [BakBak](https://github.com/pshycodr/bakbak)
has a graphical model manager. Boli is a smaller CLI with a native TinyASR path
and a shared Rust decoder used by its [Android app](android/README.md) —
verified on a physical phone (Redmi Note 11, Android 15) for offline English
and Hindi dictation, with the voice detector bundled in the APK.

## Project links

[Linux setup](docs/linux.md) · [Android app](android/README.md) ·
[Architecture](docs/architecture.md) · [Report a bug](https://github.com/0xAlok/boli/issues/new) ·
[MIT license](LICENSE)
