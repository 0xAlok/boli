# Boli architecture

## Product boundary

Boli is an offline voice-typing product for desktop and mobile. The current
Linux CLI provides recording and text delivery; the cross-device design shares
recognition and text processing while each platform owns input and presentation.
There is no always-open editor or cloud dependency.

## Push-to-talk interaction

Use the Voxtype hold-to-talk flow as the desktop reference. Allow a standalone
modifier such as Right Alt where the platform supports it, with a configurable
chord as a fallback. Right Alt can be AltGr on some layouts, so don't reserve it
globally by default. The shortcut starts capture on press and finishes on
release; repeated key-down events do not start new sessions.

| State | Desktop overlay | Mobile and browser |
| --- | --- | --- |
| Listening | A small, non-focus-stealing overlay shows a mic level driven by audio capture and, when available, partial text. | A visible mic control shows the same level and preview inside the app. |
| Finishing | Keep the overlay visible with a short “Transcribing…” state while the final pass runs. | Keep the preview visible until final text is ready. |
| Done | Insert the final text once; show when clipboard fallback was used. Dismiss the overlay. | Show final text for copy/share or hand it to an opted-in input method. |
| Cancelled or failed | Dismiss on cancel; show a brief, useful error on failure without inserting partial text. | Keep errors next to the mic control; cancel clears the preview. |

The overlay must not take keyboard focus. If the original destination changes
or can't be safely identified, prefer clipboard delivery to typing into the
wrong app. Show “Listening” only after capture is ready, and stop capture on
release or cancel. The level indicator and preview are active only for the
current session. Ship a mic-level overlay with batch dictation first; attach
live partials when a streaming backend is available.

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

- No model loaded at startup. With TinyASR, a one-recording worker process
  loads the model while capture runs, decodes on release, then exits.
  `--cold` skips that worker. If it cannot start, Boli falls back to loading
  on release.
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

See [TinyASR and cross-device Boli](tinyasr.md) for the proposed portable
backend and validation plan.
