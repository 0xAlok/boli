# Resource tuning: greedy TinyASR and Qwen Q4

We reran all 48 clips from the [paired conversational pilot](conversational-benchmark-v1.md)
on the same laptop and four-core CPU budget. Both engines start a fresh
process for each clip. This is a comparison across two runs in a normal
desktop session, not an interleaved microbenchmark of the settings.

| Profile | Median to transcript | p95 | Max peak RSS | Corpus WER |
| --- | ---: | ---: | ---: | ---: |
| TinyASR, beam 4 | 0.60 s | 0.95 s | 114 MiB | 23.4% |
| TinyASR, greedy | 0.60 s | 0.99 s | 111 MiB | 23.1% |
| Qwen 0.6B Q8_0 | 3.78 s | 10.53 s | 1,424 MiB | 25.3% |
| Qwen 0.6B Q4_K_M | 3.73 s | 8.93 s | 1,178 MiB | 31.3% |

**Qwen Q4 saves roughly 246 MiB of observed peak RSS (17%)**, and the
checkpoint shrinks from 811 MiB to 562 MiB on disk. The median changed by
only 0.05 s. English WER stayed at 13.0%, but Portuguese WER rose from 17.6%
to 23.4%, Hindi from 25.0% to 34.3%, and Hindi–English from 50.9% to 58.1%.
Exact Latin terms retained on the code-switch set fell from 23/44 to 4/44.
Q4 is worth considering for English when RAM is tight; keep Q8 for multilingual
use on this evidence.

**Greedy TinyASR didn't lower median latency.** It did return text on two
of the three previously empty code-switch clips, while code-switch corpus
WER stayed at 39.5% and exact Latin terms retained moved from 27/44 to 26/44.
Keep greedy opt-in (`BOLI_TINYASR_BEAM=1`) until it can be compared on a larger
sample.

A separate diagnostic used the same TinyASR model and beam 4 on every fourth
manifest row (12 clips). Timing `Model::load` separately from PCM decoding
gave medians of **0.306 s to load** and **0.238 s to decode**. These are
separate medians from the diagnostic, not parts to subtract from the full
benchmark median. Loading during microphone capture could hide a meaningful
part of release-to-text latency while still freeing memory afterward; it
would not reduce the measured cold process-start latency.

## Reproduction

Follow the [paired protocol](../bench/README.md) and use
[`Qwen3-ASR-0.6B-Q4_K_M.gguf` from revision `7e7c69a`](https://huggingface.co/handy-computer/Qwen3-ASR-0.6B-gguf/blob/7e7c69a577fa2725dfedbe34b5e999336e30a19b/Qwen3-ASR-0.6B-Q4_K_M.gguf)
with `--qwen-model` and `--tiny-beam 1`. The [tuned run JSON](../bench/conversations-v1-tuned-results.json)
contains all per-clip metrics and hashes. It matches the base run's 48 clip
IDs, CPU affinity, and TinyASR model files. The tuned Boli binary was built
from `2790dd2`. These are Linux CPU numbers, not physical Android measurements.
