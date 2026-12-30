# Boli

**Offline-first voice typing for Linux.** Start a recording, speak, stop, and
Boli transcribes locally and types into the focused app. No model is loaded by
Boli at idle; the local ASR process is started only after a recording.

> Linux MVP with two local backends: Voxtype GGUF by default and an opt-in
> native TinyASR build. The TinyASR path does not require Voxtype. An
> [ARM64 Android prototype](android/README.md) uses the same Rust decoder.

## What works

- `boli start`, `boli stop`, `boli cancel`, and a compositor-friendly `boli toggle`
- 16 kHz mono recording through `ffmpeg` and PulseAudio/PipeWire-Pulse
- Local transcription through Voxtype's configured GGUF model (Qwen3-ASR 0.6B
  on the developer machine)
- The Qwen3-ASR 0.6B family lists 30 languages, including Hindi, English,
  Chinese, Arabic, Japanese, Korean, and major European languages
- Automatically type into the focused Wayland app with `wtype`, falling back
  to `wl-copy`
- Direct file transcription for testing and scripts
- Optional ICU transliteration to Latin script across supported scripts
- A Roman Hinglish mode for Hindi text, using a bundled transliterator
- No UI process, telemetry, cloud fallback, or always-loaded model

Native-script transcription is the default. `--script latin` uses ICU's
`Any-Latin` transliterator for multilingual script-to-Latin conversion. This
is a general transliteration, not a promise of colloquial Roman Hinglish
spellings. `--script hinglish` is the Hindi-specific casual Roman form. Install
`icu`/`icu-devtools` for `latin`; Python 3 is needed only for `hinglish`.

## Requirements

- Linux with `XDG_RUNTIME_DIR`
- Rust toolchain to build
- `ffmpeg` with PulseAudio input
- For the default backend, [Voxtype](https://github.com/peteonrails/voxtype)
  built with the GGUF engine plus a compatible local GGUF model
- `wtype` for automatic Wayland typing; `wl-copy` is the clipboard fallback

The app doesn't download models. For the Voxtype backend, configure a local
model in Voxtype first, then verify with `voxtype doctor` and `voxtype info models`.

## Build and test

```sh
bin/build
bin/test
bin/install
```

`bin/install` installs the release binary to `~/.local/bin` by default.

## Try TinyASR

Build the optional backend and unpack a language pack and Silero VAD from the
[Telegram model repository](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models).
For example, use `en-ru-uk.tzf.gz` for English or `hi-mr-ur.tzf.gz` for Hindi,
and `silero_vad.onnx.gz` for either pack.

```sh
cargo build --release --locked --features tinyasr
export BOLI_TINYASR_MODEL=/absolute/path/to/en-ru-uk.tzf
export BOLI_TINYASR_VAD=/absolute/path/to/silero_vad.onnx
target/release/boli doctor --backend tinyasr --language en
target/release/boli transcribe sample.wav --backend tinyasr --language en
```

TinyASR needs an explicit language supported by the selected pack. File
transcription expects a 16 kHz mono PCM16 WAV. For a different source format,
convert it first: `ffmpeg -i input.wav -ac 1 -ar 16000 -c:a pcm_s16le sample.wav`.
The CLI uses one TinyASR inference thread by default. Set
`BOLI_TINYASR_THREADS` to increase the CPU budget if needed.
`BOLI_TINYASR_BEAM=1` selects greedy decoding as an opt-in speed setting.
The default beam width is 4.
Recordings made by Boli already use this format. For live capture, use
`boli start --backend tinyasr --language en` and then `boli stop` with the same
model environment. For a compositor binding, set both model variables in the
compositor's environment so the release command can find them.

## Usage

```sh
boli doctor
boli start --language auto --script native
# speak...
boli stop

boli transcribe sample.wav --language hi
boli transcribe sample.wav --language hi --script latin
boli transcribe sample.wav --language hi --script hinglish
boli transcribe sample.wav --paste
```

`stop` types the transcript with `wtype` where possible. If typing isn't
available it copies the transcript and prints a diagnostic. The recording is
stored under `$XDG_RUNTIME_DIR/boli`, in a directory with mode `0700`, and
removed after a transcription attempt or on cancel.
A capture stops collecting audio at 60 seconds; `stop` can still transcribe it.

For a toggle hotkey in Hyprland, add a binding such as:

```ini
bind = SUPER, X, exec, boli toggle
```

For hold-to-talk, bind key-down and key-up separately:

```ini
bind  = , F9, exec, boli start --overlay
bindr = , F9, exec, boli stop --if-recording
bindn = , Escape, exec, boli cancel --if-recording
```

On Omarchy with Lua bindings, the equivalent hold shortcut is:

```lua
o.bind_hold("F9", "Start Boli dictation", "boli start --overlay",
  "Stop Boli dictation", "boli stop --if-recording")
o.bind("Escape", "Cancel Boli dictation", "boli cancel --if-recording",
  { non_consuming = true, transparent = true })
```

To use a dedicated Right Alt on Omarchy, use `"ALT + Alt_R"` instead of `"F9"`
and pass `{ ignore_mods = true }` as the final `o.bind_hold` argument. Choose a key
that does not conflict with another dictation tool, and use a different shortcut
if Right Alt serves as AltGr on your layout. Use `--overlay` with `toggle` if you
prefer press-to-start and press-to-stop.

The optional overlay requires Hyprland and `quickshell`. It uses mic levels from
the same capture stream, leaves focus in the current app, and switches to
“Transcribing…” on release. If another window is focused when the result is
ready, Boli copies it instead of typing there. Escape cancels while recording;
the sample binding passes Escape through to the focused app. The capture,
overlay and model processes run on demand.

## Architecture

```text
compositor / CLI -> ffmpeg capture -> Voxtype local GGUF adapter
                                  -> wtype / wl-copy
```

The CLI is intentionally small and event-driven. Inference happens only after
the user stops recording. The ASR command is isolated in `transcribe()` so a
standalone `transcribe.cpp` or another local adapter can replace it without
changing capture and delivery.

## Roadmap

- Configurable input device, duration limit, and output strategy
- Streaming text previews and native cross-device adapters
- Build a reproducible WER/CER and resource benchmark on public evaluation data

## Research

The market and model decision record is in [`docs/research.md`](docs/research.md);
the first-slice architecture is in [`docs/architecture.md`](docs/architecture.md).
The reproducible WER/CER/RTF harness is described in [`bench/README.md`](bench/README.md).
The [paired conversational pilot](docs/conversational-benchmark-v1.md) reports
accuracy, latency, and memory for both backends across 48 clips.
