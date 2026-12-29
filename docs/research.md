# Market and model scan

Research snapshot: 2026-12-29. This is a product and architecture scan, not an
independent ASR accuracy evaluation.

## What users are asking for

Recent Hacker News posts repeatedly frame the job as voice typing into the
currently focused app, with offline processing and privacy as the differentiator:

- [Show HN: Voice Type](https://github.com/sapountzis/voicetype), Dec 2026
- [Yap](https://github.com/AkuchiS/yap), Jun 2026, 30 points and 14 comments
- [YazSes](https://github.com/MSKazemi/yazses), Sep 2026
- [Speak to AI](https://github.com/AshBuk/speak-to-ai), Oct 2025

The recurring shape is push-to-talk, local recognition, and insertion into other
apps. This argues against making Boli a large transcription workspace.

## Existing Linux projects

- [Voxtype](https://github.com/peteonrails/voxtype) is a Rust/Wayland push-to-talk
  voice typing app. GitHub reported about 1.9k stars and recent activity on
  2026-12-29. Its language and deployment choices are a useful reference for a
  small Linux-native process.
- [Bakbak](https://github.com/pshycodr/bakbak) is a Python offline push-to-talk
  dictation app. GitHub reported about 30 stars and a push on 2026-12-29. It is
  a useful comparison for the user-facing workflow, not a reason to copy its
  implementation.

The product space is active, so Boli should differentiate through the
quality/resource trade-off, multi-language handling, and transparent evaluation,
not by claiming that offline dictation itself is novel.

## Candidate recognition models

### Qwen3-ASR 0.6B

The [Hugging Face model card](https://huggingface.co/Qwen/Qwen3-ASR-0.6B) lists
30 languages, including Hindi, and says it supports language identification,
long audio, and offline/streaming inference. Its Apache-2.0 license and available
GGUF quantizations make it a good broad-coverage candidate for a local Linux
runtime. The model card's benchmark numbers are vendor-reported, not a guarantee
of dictation quality on Boli's target hardware.

### Hima-ASR

The [Hima-ASR model card](https://huggingface.co/Prahaladha/hima-asr) describes
an approximately 0.46B model for 11 Indian languages plus English, with an
explicit mixed-script mode and an int8 ONNX build. That is unusually relevant to
Indic code-switching. However, the card says the model derives from Gemma and
must follow Gemma's terms. It is also Indic-focused, so it is better treated as
an opt-in specialist backend than Boli's general multilingual default.

### Whisper.cpp

[whisper.cpp](https://github.com/ggml-org/whisper.cpp) remains a mature,
portable CPU inference path with a broad multilingual family. Its v1.9.6 release
was published in Nov 2026. It provides a practical fallback and a stable
comparison baseline, though model size/latency varies substantially by variant.

## Product decisions

1. Keep the always-on part small: audio capture and hotkey/status logic only.
   Load ASR weights on demand and release them after a configurable idle window.
2. Separate recording, ASR, text normalization/transliteration, and text
   delivery. No single ASR model should dictate the app's language policy.
3. Support automatic language detection and explicit language selection. Native
   script is the default output; Romanization is optional and language-aware,
   not a global “Hinglish mode.”
4. Ship model choices as documented profiles. Do not silently download gigabytes
   or claim one model is best for every language.
5. Measure real-time factor, peak RSS, cold-start, and WER/CER on a published,
   reproducible sample before making performance or accuracy claims.

## Sources

- [Qwen3-ASR 0.6B model card](https://huggingface.co/Qwen/Qwen3-ASR-0.6B)
- [Hima-ASR model card](https://huggingface.co/Prahaladha/hima-asr)
- [whisper.cpp releases](https://github.com/ggml-org/whisper.cpp/releases)
- [Voxtype repository](https://github.com/peteonrails/voxtype)
- [Bakbak repository](https://github.com/pshycodr/bakbak)
- Hacker News Algolia stories linked above; dates and engagement are a snapshot
  and will change.
