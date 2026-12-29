# Boli

**Offline-first voice typing for Linux.** Start a recording, speak, stop, and
Boli transcribes locally and types into the focused app. No model is loaded by
Boli at idle; the local ASR process is started only after a recording.

> Early MVP: Boli currently uses Voxtype's local GGUF transcription engine as
> its ASR adapter. This keeps the first version small and uses an existing
> inference runtime rather than adding another copy of a large model to RAM.
> The adapter is local-only; Boli passes `--source local --engine gguf`.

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
- [Voxtype](https://github.com/peteonrails/voxtype) built with the GGUF engine,
  plus a compatible local GGUF model
- `wtype` for automatic Wayland typing; `wl-copy` is the clipboard fallback

The app doesn't download models. Install or configure a local model in Voxtype
first, then verify with `voxtype doctor` and `voxtype info models`.

## Build and test

```sh
bin/build
bin/test
bin/install
```

`bin/install` installs the release binary to `~/.local/bin` by default.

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

For a toggle hotkey in Hyprland, add a binding such as:

```ini
bind = SUPER, X, exec, boli toggle
```

For hold-to-talk, bind key-down and key-up separately:

```ini
bind  = SUPER, X, exec, boli start --language auto
bindr = SUPER, X, exec, boli stop
```

Choose a key that doesn't collide with your existing bindings. `toggle` is
useful on compositors without a release binding. Boli stays out of memory
between key events; only the lightweight capture process persists during speech.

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
- Add a standalone multilingual backend and publish exact model/runtime setup
- Build a reproducible WER/CER and resource benchmark on public evaluation data

## Research

The market and model decision record is in [`docs/research.md`](docs/research.md);
the first-slice architecture is in [`docs/architecture.md`](docs/architecture.md).
The reproducible WER/CER/RTF harness is described in [`bench/README.md`](bench/README.md).
Accuracy and resource numbers will be published only after Boli benchmarks them
on a documented machine and dataset.
