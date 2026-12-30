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
