# TinyASR versus Qwen: conversational pilot v1

**TinyASR was faster and used less CPU memory on all four cohorts. Both
engines struggled on code-switched speech.** TinyASR had lower corpus WER
on the Hindi and Hindi–English cohorts but returned empty text for three of
the 12 code-switched clips. Qwen returned text for all 12 and led on English.

## Results

One paired run on 48 clips (6 min 5.5 s), with 12 distinct speakers per
cohort. Each cell shows **TinyASR / Qwen**. Lower is better.

| Cohort | WER | CER | Median wall time | p95 wall time | Median peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| English meetings | 18.8% / 13.0% | 9.7% / 5.1% | 0.57 / 2.10 s | 0.82 / 3.91 s | 74 / 1,238 MiB |
| Brazilian Portuguese conversation | 18.0% / 17.6% | 11.6% / 8.7% | 0.62 / 3.62 s | 0.84 / 5.81 s | 78 / 1,294 MiB |
| Hindi conversation | 21.8% / 25.0% | 15.5% / 12.9% | 0.67 / 5.66 s | 1.03 / 11.76 s | 91 / 1,294 MiB |
| Hindi–English tutorials | 39.5% / 50.9% | 35.5% / 40.3% | 0.60 / 3.92 s | 0.98 / 9.05 s | 82 / 1,238 MiB |

- Across all 48 clips, median wall time was **0.60 s / 3.78 s**, p95 was
  **0.95 s / 10.53 s**, and maximum observed RSS was **114 / 1,424 MiB**.
- On the code-switch cohort, TinyASR reproduced **27 of 44 Latin reference
  words** in the correct alignment; Qwen reproduced **23 of 44**. A loanword
  written in Devanagari does not count for this script-sensitive measure.
- TinyASR's three empty outputs are included as deletions in the WER. The
  clips contained nonzero audio (RMS −18.7 to −13.8 dBFS), and direct
  TinyASR decoding outside Boli reproduced all three empty outputs. A
  separate Silero probe peaked at 1.000 on each clip. Adding 500 ms of
  silence at either end yielded words on one clip (`hi-en-tutorials-1-146`)
  and left the other two empty. This does not identify the cause or validate
  padding as a fix. Qwen's error rates on those individual clips were also
  high, so a fallback is not guaranteed recovery.

## Conditions and reproducibility

- Intel Core i5-8250U, Linux 7.3.10-6-omarchy, logical CPUs 0–3 (four
  physical cores), four threads requested for each backend. The machine
  was running its normal desktop session; these are not isolated lab timings.
- TinyASR runtime `c2e03f2` and packs/VAD from Telegram model revision
  `0b8ad96`. Qwen3-ASR 0.6B Q8_0 through Voxtype 1.4.0, forced to its CPU
  backend. The benchmark uses the Boli code at `a42a353`, with `--release`
  and Rust 1.95.0; WAV conversion used FFmpeg 9.1.
- Explicit language hints, `hi` for both Hindi sets, native output, shared
  input WAVs, fresh process per trial, and order alternated per clip. Wall time
  includes startup and model loading. The model files were read for hashing
  before timed trials. RSS is the largest waited process high-water mark,
  not summed memory or a mobile measurement.
- Hindi WER uses the first spelling in each reference-lattice span. It is
  sensitive to orthography and not the official MonsoonASR score. Hindi's
  WER and CER disagree on the winner in this pilot. With 12 clips in each
  cohort, the p95 is just the slowest observed clip. Tutorial speech does
  not stand in for unscripted Hinglish conversation.

See the [protocol and data sources](../bench/README.md), [pinned
selection](../bench/conversations-v1.json), and [per-clip results and
checksums](../bench/conversations-v1-results.json). Replaying the pinned
selection reproduced the TSV and all 48 converted WAVs byte-for-byte.

**Product decision:** keep TinyASR as the mobile candidate on resource grounds.
Keep both desktop backends available. Before changing defaults, investigate
the empty outputs and evaluate spontaneous Hindi–English on unseen speakers
with an orthography-aware score in addition to exact Latin-term retention.
