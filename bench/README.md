# Evaluation harness

`evaluate.py` measures word error rate (WER), character error rate (CER), and
real-time factor by language. It invokes Boli's local transcription CLI once
per row and adds no Python packages. No audio or references are bundled.

Prepare a UTF-8 tab-separated manifest with this header:

```text
audio	language	reference
/absolute/path/to/sample.wav	en	Reference words spoken in the sample.
```

Then run:

```sh
python3 bench/evaluate.py bench/my-samples.tsv \
  --boli ./target/release/boli \
  --script native \
  --output bench/results.json
```

Each audio path must be a WAV file that Boli/Voxtype can decode. Run an
independent manifest for each model, language hint, or output script and keep
model/runtime versions alongside the JSON. Do not compare WER across different
normalization rules or reference conventions.

Pass `--backend tinyasr` to compare the optional native build. Use 16 kHz mono
PCM16 WAV files and explicit language codes supported by the pack set in
`BOLI_TINYASR_MODEL`. Run a separate manifest for each pack.

For a public multilingual starting point, FLEURS has speech and references in
many languages: [google/fleurs](https://huggingface.co/datasets/google/fleurs).
Select and cite the exact split/configuration, follow its license, and pin the
downloaded audio and manifest outside the repository. This harness does not
claim that one small sample establishes language-wide accuracy.

## Paired conversational and code-switch pilot

See [the v1 report](../docs/conversational-benchmark-v1.md) for measured
results and [the result JSON](conversations-v1-results.json) for per-clip
metrics and executable/model hashes.

`conversations-v1.json` fixes the sampled Parquet shard/row and the SHA-256 of
each source audio and canonical reference. The samples are drawn before either
model runs: one clip per selected speaker, with a fixed seed, from each public
test split. The first three cohorts require 2.5–18 second clips with at least
five reference words. The code-switched cohort requires at least two annotated
English tokens, three Hindi tokens, and excludes the first segment of each
tutorial. The source files can be about 2 GB. The WAVs and reference text are
materialized outside the repository.

| Cohort | Source and domain | Source license |
| --- | --- | --- |
| English | [AMI IHM test](https://huggingface.co/datasets/edinburghcstr/ami), meeting speech, individual headset microphones | CC BY 4.0 |
| Brazilian Portuguese | [MonsoonASR pt-BR test](https://huggingface.co/datasets/VoiceArena/MonsoonASR-pt-BR), conversation | CC BY-NC 4.0 |
| Hindi | [MonsoonASR hi-IN public test](https://huggingface.co/datasets/VoiceArena/MonsoonASR-Open-ASR-leaderboard-hi-IN), conversation | CC BY 4.0 |
| Hindi–English | [MUCS-Hinglish test](https://huggingface.co/datasets/dianavdavidson/MUCS-Hinglish), technical tutorial speech | CC BY 4.0 per dataset card |

Prepare the pinned sample with FFmpeg, Python, and PyArrow:

```sh
uv run --no-project --with pyarrow==24.0.0 python \
  bench/prepare_conversations.py bench/conversations-v1.json /tmp/boli-eval
cargo build --release --locked --features tinyasr
```

Use the [pinned TinyASR model repository](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models)
to unpack `en-ru-uk.tzf`, `en-es-it-pt.tzf`, `hi-mr-ur.tzf` and
`silero_vad.onnx` into a model directory. Supply Qwen3-ASR 0.6B Q8_0 GGUF
and a Voxtype build with its GGUF CPU backend enabled. On Linux 5.3 or newer:

```sh
python3 bench/compare_conversations.py /tmp/boli-eval/manifest.tsv \
  --models /path/to/unpacked-tinyasr \
  --qwen-model /path/to/Qwen3-ASR-0.6B-Q8_0.gguf \
  --cpus 0,1,2,3 --output /tmp/boli-eval/results.json
```

Use `--tiny-beam 1` for greedy TinyASR decoding, or pass a smaller Qwen
GGUF checkpoint through `--qwen-model` to measure that profile. Keep
`--qwen-backend cpu` for comparisons against the v1 baseline.
See the [resource tuning follow-up](../docs/resource-tuning-v1.md) for the
full 48-clip rerun using greedy decoding and Qwen Q4.

Choose CPU IDs from distinct physical cores if available (`lscpu -p=CPU,CORE,SOCKET`).
Each clip runs in a fresh process with an explicit language hint (`hi` for
both Hindi sets), native-script output, and the same CPU affinity and requested
thread count. The runner alternates backend order per clip and uses an
isolated Voxtype configuration. Wall time includes model load and process
startup. The reported p95 uses nearest rank; with 12 clips per cohort it is
the slowest observed clip, not a stable estimate of tail latency. Peak RSS
comes from Linux `wait4`; it accounts for the largest
waited process, not summed process-tree memory. No other benchmark process
should run concurrently.

WER and CER use the shared evaluator's NFKC, case-folded, punctuation and
whitespace normalization and sum edit counts over each cohort. CER includes
normalized spaces. For Hindi conversation, the first listed spelling of each
reference span forms the canonical transcript; this is **not** MonsoonASR's
official orthography-insensitive score. The code-switch cohort also reports
exact Latin reference words retained in a minimum-edit alignment. That score
tests the target spelling/script, so a correct loanword rendered in Devanagari
does not count as retained. Empty hypotheses count as deletions. The results
JSON contains IDs, metrics, and executable/model hashes without speech or
transcripts.

## Spontaneous Hinglish pilot

`prepare_hinglish.py` materializes 16 one-per-speaker clips from the pinned
test split of
[dianavdavidson/indicvoices-hinglish-spontaneous](https://huggingface.co/datasets/dianavdavidson/indicvoices-hinglish-spontaneous)
(revision `ed131c55`), requiring 2.5–18 s duration, at least two annotated
English words, at least three Hindi words, and at least five reference words.
References keep the source's mixed script (Hindi in Devanagari, English in
Latin), so the paired runner's Latin-retention metric applies. The mirror's
Hugging Face card carries no license; results JSON contains only IDs,
metrics, and hashes.

```sh
uv run --no-project --with pyarrow==24.0.0 python \
  bench/prepare_hinglish.py bench/hinglish-spontaneous-v1.json /tmp/boli-hinglish
python3 bench/compare_conversations.py /tmp/boli-hinglish/manifest.tsv \
  --models /path/to/unpacked-tinyasr \
  --qwen-model /path/to/Qwen3-ASR-0.6B-Q8_0.gguf \
  --cpus 0,1,2,3 --output /tmp/boli-hinglish/results.json
```

See the [Hinglish pilot report](../docs/hinglish-spontaneous-v1.md) and
[result JSON](hinglish-spontaneous-v1-results.json).

## Release-to-text latency

Use the same pinned manifest and TinyASR packs as above:

```sh
taskset -c 0,1,2,3 python3 bench/preload_latency.py /tmp/boli-eval/manifest.tsv \
  --models /path/to/unpacked-tinyasr
```

This runs every fourth manifest row (12 clips) with both `--cold` and
preloading, alternating order, beam 4 and four requested threads. A fake
recorder supplies the exact WAV and waits for `stop`. The harness holds for
one second before timing the stop command and replaces `wtype` with a no-op to
avoid typing into the desktop session. Real TinyASR inference and the Unix
socket worker run in both modes as applicable. The harness checks identical
text, cancellation, and removal of recording files and sockets. The Linux
i5-8250U run reported a median of **0.605 s cold / 0.299 s preloaded**.
This measures release-to-text with time available to load in the background;
it is separate from the cold-start table.
