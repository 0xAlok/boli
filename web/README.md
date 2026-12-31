# Boli web demo

A single-page demo (`index.html`) that runs TinyASR speech recognition in the
browser via WebAssembly. Record with the microphone or transcribe an audio
file; language packs (~32 MB) and the Silero voice detector download once
from Hugging Face (pinned revision `0b8ad96`) and are cached in the browser
(Cache Storage). No audio leaves the device.

The page uses the single-threaded upstream WASM build (Apache-2.0) — see
`fetch-wasm.sh`, which downloads it pinned by commit and SHA-256. The
multi-threaded build upstream uses needs cross-origin isolation headers
that a plain static host may not send, so this demo deliberately avoids it.

## Run locally

```sh
web/fetch-wasm.sh
python3 -m http.server 8977 --bind 127.0.0.1 --directory web
# open http://127.0.0.1:8977/
```

## Headless smoke test

`bench/web_smoke.mjs` serves the page, feeds a WAV fixture through Chrome's
fake media device, clicks Record/Stop, and checks the transcript:

```sh
node bench/web_smoke.mjs /path/to/16k-mono.wav /tmp/boli-web.png
```

## Deployment

`.github/workflows/pages.yml` deploys this directory with GitHub Pages
(Actions build). It runs `fetch-wasm.sh` during deployment; the WASM binary
itself is not committed.
