# TinyASR and cross-device Boli

Research snapshot: 2026-12-30. **Prototype TinyASR as Boli's portable,
low-resource backend. Keep Qwen available until we have measured conversational
and code-switched quality on the same audio.**

## Evidence

The [TinyASR runtime](https://github.com/dkaraush/tinyasr) exposes a Rust library,
C API, and WebAssembly build. The [Telegram model card](https://huggingface.co/TelegramMessenger/TinyASR)
describes INT4 packs of roughly 30–38 MiB compressed across 75 languages and
script variants. English/Russian/Ukrainian and Hindi/Marathi/Urdu are **separate
packs**. The disk size is per pack, and the model card and runtime README report
roughly 100 and 120 MiB of RAM respectively; neither is a whole-app memory budget.
The engine supports live partial text, a full-context pass, Silero voice activity
detection, and optional language detection via TinyLID.

The current [API](https://github.com/dkaraush/tinyasr/blob/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/include/tinyasr.h)
requires exactly one recognition language per session. TinyLID can choose the
language before a session; it does not solve changes of language within a sentence.
That makes Hindi–English names and phrases a release gate, and transliteration
cannot restore words the recognizer missed.

Selected [upstream FLEURS results](https://dkaraush.github.io/tinyasr/benchmark.html),
WER % (lower is better; 400 clips per row):

| Language | TinyASR | Qwen3-ASR 0.6B | Whisper Small |
| --- | ---: | ---: | ---: |
| English | 7.77 | 4.30 | 6.69 |
| Hindi | 10.37 | 18.98 | 67.55 |
| Spanish | 5.74 | 4.81 | 5.71 |
| Arabic | 5.03 | 17.97 | 27.98 |

These are upstream results for the configurations listed there. They don't
measure Boli's Q8 model or guarantee dictation quality on noisy, accented, or
mixed-language audio. Hima remains a candidate for Indic speech and explicit
mixed-script output; Parakeet v3 and Whisper are useful comparison baselines.

### Local smoke test

On an Arch Linux laptop (Core i5-8250U), a temporary native C API harness ran
TinyASR `c2e03f2` with the English pack and Silero VAD (Hugging Face revision
`0b8ad96`), beam 4, against the same roughly 15-second English speech clip
used in [Boli's initial validation](validation.md). Both engines received
16 kHz mono audio; TinyASR read preconverted float PCM, and Boli read PCM WAV
through Voxtype 1.4.0 and its Qwen3-ASR 0.6B Q8_0 GGUF. Three sequential
fresh-process runs after an initial smoke run:

| Path | Median wall time | Median `wait4` max RSS |
| --- | ---: | ---: |
| TinyASR native harness | 0.89 s | 74.0 MiB |
| Boli through Voxtype/Qwen | 7.48 s | 163.4 MiB |

Both produced useful text. This is a one-clip check of the two executable
paths, including startup, with warm disk caches. RSS is the OS-reported
maximum, not aggregate process-tree memory, GPU memory, or a phone measurement.
No WER was estimated on this clip.

## What to borrow

- **Telegram:** Download only selected language packs; load the pack on demand.
  Start with explicit language selection, then add TinyLID limited to installed
  languages. Show partial text while speaking and commit one final result after
  the second pass so edits don't jump around in the target app.
- **[Voxtype](https://github.com/peteonrails/voxtype) and [Bakbak](https://github.com/pshycodr/bakbak):**
  Keep the fast push-to-talk interaction, explicit model setup, and clipboard
  fallback. Voxtype now also publishes macOS builds. Bakbak's model handling and
  Indic support are useful product references. Both are dictation apps rather
  than embedding libraries.
- **[Handy](https://github.com/cjpais/Handy):** Use its Linux/macOS/Windows
  distribution and per-OS hotkey and paste handling as a desktop reference.
  The [community TinyASR iPhone keyboard](https://news.ycombinator.com/item?id=51115913)
  illustrates the trade-off of a companion app with an active microphone;
  don't make a continuously active mic the default.

## Implementation direction

Keep PCM processing, model selection and script conversion in a shared Rust
core. Put audio capture, hotkeys, storage, and text delivery in platform
adapters. Move Python-based Hinglish output and shell-based transliteration
behind portable implementations before shipping them on phones.

1. The opt-in [TinyASR adapter](../README.md#try-tinyasr) now runs beside Qwen.
   Compare them using the [evaluation harness](../bench/README.md). Add conversational Hindi,
   Hindi–English code-switching, English, Spanish and Arabic clips. Measure
   release-to-final latency, peak RSS and accuracy; score English terms within
   mixed utterances separately from Romanization quality.
2. Build an Android app and a browser demo first to prove the shared core on
   ARM and WASM. The browser can dictate into its own UI and copy text. Android
   can add an opt-in input method after the in-app workflow works.
3. Keep Linux bindings, then add macOS and Windows hotkey/insert adapters
   with clipboard fallback. Start iOS with in-app dictation and copy/share:
   [Apple's custom keyboard extensions cannot access the microphone](https://developer.apple.com/library/archive/documentation/General/Conceptual/ExtensibilityPG/CustomKeyboard.html).

The pinned source and model card are Apache-2.0. The published `tinyasr 0.1.0`
crate metadata still reports GPL-3.0-or-later; verify license and API alignment
before replacing the reviewed source pin with a registry dependency.
