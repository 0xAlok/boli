# Boli architecture

## Product boundary

Boli is a small Linux voice-typing service: start recording with a hotkey or
command, stop, recognize locally, and insert the result into the focused app.
There is no always-open editor or cloud dependency.

## Pipeline

```text
hotkey / CLI
    -> capture mono PCM at 16 kHz
    -> local ASR adapter (model loaded only while needed)
    -> optional language-aware text transform
    -> clipboard + paste or configured text injector
```

Each stage has a narrow interface so a faster backend can be added without
rewriting hotkey or injection code. Native script remains the default. Output
script and recognition language are separate settings.

## Runtime goals

- No model loaded at startup.
- No polling loop when idle; react to commands and audio-device events.
- Keep model choice and download explicit; expose cold-start and inference time.
- Bound recording length and temporary audio lifetime.
- Never send audio or transcripts over the network.
- Clipboard injection is the portable baseline; direct keyboard injection is an
  optional Linux integration with clear dependency diagnostics.

## First implementation boundary

The first working slice should prove the full local path with one installed
backend and leave a tested adapter boundary for other models. Avoid a speculative
automatic model router: the user should know which model is active, and routing
must be justified by measured quality rather than model-card claims.
