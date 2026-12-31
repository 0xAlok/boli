# Validation notes

Checked on 2026-12-30. This is a smoke-test record, not a multilingual accuracy
benchmark.

## Automated checks

- `cargo fmt --check`
- `cargo test --locked` — 9 unit tests
- `cargo clippy --locked --all-targets -- -D warnings`
- `python3 -m unittest discover -s bench/tests` — evaluation metrics and harness
- `bin/build` — optimized release binary

Tests cover CLI option handling, language validation, output parsing for the
Voxtype command, and both transliterator adapters with fake and local runtimes.

## Local Linux smoke tests

- `boli doctor` found `ffmpeg`, `voxtype`, `wtype`, `wl-copy`, `uconv`, and the
  local Qwen3-ASR 0.6B GGUF model.
- `boli start --language auto --script latin`, `boli status`, and `boli cancel`
  completed; the recording state returned to `idle` and no audio file remained.
- `boli transcribe` ran against Qwen3-ASR using the English WAV sample linked
  from the Qwen model card. Voxtype emitted diagnostic lines and a transcript;
  Boli returned only the transcript.

The smoke sample was kept outside the repository. No accuracy, latency, or
memory claim is inferred from one sample. A useful next evaluation should report
WER/CER by language and real-time factor / peak RSS on a named machine, with
dataset and model versions pinned.

## Native TinyASR adapter

The feature-enabled release binary transcribed the same English fixture
through both `--backend tinyasr` and `--backend voxtype`. The TinyASR
adapter used the pinned upstream runtime, English pack, and Silero VAD
described in [the research note](tinyasr.md). TinyASR's feature build
passes 10 Rust tests, including transcript assembly across chunk boundaries.
The smoke test does not establish Hindi–English code-switching accuracy.

## Hyprland listening overlay

- A live Wayland test inspected the `boli-listening` layer and checked that the
  focused window stayed unchanged. Screenshots confirmed that mic activity lit
  the level meter and a phase update displayed “Transcribing…”.
- The full runtime smoke test fed an English speech fixture through FFmpeg at
  a controlled rate, rendered the actual overlay, decoded with TinyASR, and
  checked delivery with a mock typer. The overlay closed and its WAV and meter
  files were removed. This test did not type into a user's app.
- The automated lifecycle test verifies cancellation, idempotent key release
  after cancellation, file cleanup, direct delivery with the same window, and
  clipboard fallback when the target changes. It substitutes external
  executables and runs without a Wayland session.

## TinyASR preload worker

- `bench/preload_latency.py` ran 12 paired clips in fresh processes on CPUs
  0–3 with one second of capture time. Transcripts matched between cold and
  preloaded runs, and recording and socket files were removed afterwards.
- Recorded release-to-text medians: 0.605 s cold / 0.299 s preloaded; a second
  run on a busier desktop reported 0.730 s / 0.446 s. The worker exits after
  the single request, on cancel, or at its 75-second deadline.
- The automated test covers the deadline path without a request; live
  preload behavior was exercised by the latency harness with a simulated
  recorder and `wtype` replaced by a no-op.

## Android prototype

- Cross-built and signed `target/android/boli-debug.apk` with JDK 17, SDK
  Platform 35, Build Tools 35.0.0, and NDK r27c. `apksigner verify` passed,
  `zipalign -c -P 16 4` passed, and ELF load segments report `0x4000` alignment.
  Package inspection reports `arm64-v8a` and only the `RECORD_AUDIO` permission.
- A host JVM sent the pinned English speech fixture as PCM16 through the same
  JNI function the APK uses. It returned the expected phrase and rejected a
  sample count larger than the Java array. The Linux CLI produced the same
  transcript after the shared-core extraction.
- Physical device check on a 2201117TG (spes) running Android 15, with
  airplane mode on for both recordings:
  - English pack, user-spoken English: transcript `What is your name?` from
    5.50 s of audio; 3,122 ms from stop to displayed text (2,799 ms of that
    was native decode including model load) and 134.2 MiB sampled peak PSS.
    Copy set the clipboard and the UI reported `Transcript copied.`
  - Hindi pack, user-spoken Hindi: transcript
    `मेरा नाम आलोक है, तुम्हारा क्या नाम है?` from 4.40 s of audio; 1,843 ms
    to text (1,735 ms decode) and 143.3 MiB sampled peak PSS.
  - Speaking Hindi while the English pack/`en` was selected produced no Hindi
    text; the English portion still transcribed. One explicit language per
    session is the current TinyASR constraint.
  - No crashes were observed in logcat during the checks. Idle memory after
    decoding measured 58 MiB PSS. The app holds one imported language pack at
    a time; switching language means importing that pack.
  - Follow-up fix verified on device: transcript, metrics, and status now
    survive activity recreation via instance state (previously lost when
    Android recreated the activity). A longer Hindi recording
    (`मैं दिल्ली में रहता हूँ, तुम कहाँ रहते हो? …`) transcribed from 8.50 s
    of audio in 2,853 ms to text at 145.2 MiB sampled peak PSS, and remained
    on screen across rotation recreations in both directions. Share delivery
    and permission-denial/backgrounding paths still need an on-device pass.
  - Redesigned thumb-first UI verified on device: the screen launches without
    grabbing keyboard focus, Copy/Share sit at the transcript card's bottom,
    import/language/Record are anchored at the bottom, and the overflow menu
    lists the model-pack downloads.
  - Silero VAD is bundled in the APK (+1.9 MiB compressed; the APK grows from
    ~1.6 MB to ~3.4 MB) and unpacked on first launch, so only a language pack
    needs importing. Fresh-install check: importing the Hindi pack alone went
    straight to Ready. Importing a pack also sets the language field from the
    pack's own language list (chooser dialog when it offers several), and the
    per-decoding stats line was removed from the UI at user request.
