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
