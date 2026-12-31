# Spontaneous Hindi–English pilot v1

**Both backends struggle with spontaneous code-switching, and neither preserves
English words in Latin script reliably.** TinyASR had the lower error rate and
was far cheaper to run; Qwen3-ASR was close on overall WER but retained fewer
of the reference's Latin-script English words.

## Results

16 clips (151.7 s, 396 reference words, 47 Latin-script reference words), one
per speaker, from the public test split of
[dianavdavidson/indicvoices-hinglish-spontaneous](https://huggingface.co/datasets/dianavdavidson/indicvoices-hinglish-spontaneous)
(revision `ed131c55`). References use the source's mixed-script form: Hindi in
Devanagari, English words in Latin script. Lower is better.

| Backend | WER | CER | Median wall time | p95 wall time | Median peak RSS | Latin words retained |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| TinyASR INT4 (hi pack, beam 4) | 39.6% | 24.8% | 0.76 s | 1.24 s | 92 MiB | 10 / 47 |
| Qwen3-ASR 0.6B Q8 via Voxtype | 42.7% | 27.6% | 6.73 s | 13.91 s | 1,295 MiB | 3 / 47 |

Neither backend returned empty text on these 16 clips. Maximum observed RSS
was 105 MiB (TinyASR) and 1,427 MiB (Qwen).

For context, the earlier [tutorial-speech cohort](conversational-benchmark-v1.md)
scored 39.5% / 50.9% WER. Spontaneous speech was similarly hard for TinyASR
and somewhat easier for Qwen; the Latin-retention failure is common to both.

## Conditions and caveats

Same machine and protocol as the conversational pilot: i5-8250U, CPUs 0–3,
four threads requested per engine, fresh process per clip, order alternated,
explicit `hi` hint, native-script references, Boli 0.2.1. Wall time includes
model loading; RSS is the largest waited process high-water mark.

- The reference spelling of English loanwords is the annotator's choice.
  A recognizer that writes a loanword in Devanagari can be understandable
  while still scoring as an error and failing the Latin-retention count.
  Do not read the Latin count as intelligibility.
- 16 clips from 16 speakers is a pilot, not a language-wide estimate. The
  corpus-level WER difference (157 vs 169 errors over 396 words) is small.
- This dataset mirror carries no license in its Hugging Face card. Boli
  publishes only clip IDs, metrics, and hashes — no audio or transcripts —
  and the selection can be regenerated from the pinned source.

See the [pinned selection](../bench/hinglish-spontaneous-v1.json),
[per-clip results](../bench/hinglish-spontaneous-v1-results.json), and the
[preparation and runner commands](../bench/README.md). Replaying the pinned
selection reproduced the manifest and converted WAVs byte-for-byte.

**Product decision:** keep both desktop backends. TinyASR (with bundled VAD
and per-language packs) remains the Android/mobile default on resource
grounds. Neither backend is good enough yet to claim solved Hinglish;
script-aware scoring and a larger spontaneous set come before any default
change for code-switching.
