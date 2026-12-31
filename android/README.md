# Boli for Android (prototype)

The Android app captures up to 30 seconds of 16 kHz mono audio with `AudioRecord`,
passes PCM directly to the same Rust decoder used by the Linux TinyASR backend,
and offers Copy and Share. The APK contains no model weights and requests
microphone access as its only app permission. No account, background service,
or network connection is needed for dictation. Audio is held in memory. Going
to the background stops recording and discards that session's result.

The interface is thumb-first: the transcript sits in a card in the middle of
the screen, while import, language, and the large Record button are anchored
at the bottom. Model-pack downloads live in the overflow menu (⋮) at the
top right.

## Build

Requires Linux x86-64, JDK 17, Python 3, `zip`, Android SDK Platform 35, Build Tools
35.0.0, and NDK r27c or newer. Point `JAVA_HOME`, `ANDROID_SDK_ROOT`, and
`ANDROID_NDK_HOME` at those installations, then run:

```sh
rustup target add aarch64-linux-android
bin/build-android
```

The script creates `target/android/boli-debug.apk` and verifies its debug
signature and alignment. The APK targets ARM64 devices running Android 8 or
newer. No separate model download is triggered by the app. This debug APK is
for local testing.

## Download the importable files

The APK contains no speech-recognition model weights. The Silero voice
detector is bundled inside the APK (about 1.9 MB compressed) and unpacked on
first launch, so the only file you need is a language pack. Download one and
import it with the **Import language pack** button; the app accepts the `.gz`
file directly and sets the language field from the pack (with a chooser when
the pack offers several languages). These links are also available in the
app's overflow menu (⋮, top right).

| File | Languages | Download |
| --- | --- | --- |
| `en-ru-uk.tzf.gz` | English, Russian, Ukrainian | [huggingface.co](https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/en-ru-uk.tzf.gz) |
| `hi-mr-ur.tzf.gz` | Hindi, Marathi, Urdu | [huggingface.co](https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/hi-mr-ur.tzf.gz) |
| `en-es-it-pt.tzf.gz` | English, Spanish, Italian, Portuguese | [huggingface.co](https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/en-es-it-pt.tzf.gz) |

More packs are listed in the
[full TinyASR model directory](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models).
Boli holds one imported pack at a time; importing another pack replaces it.
To transfer over USB instead of downloading on the phone:

```sh
adb push en-ru-uk.tzf.gz hi-mr-ur.tzf.gz /sdcard/Download/
```

## Physical-device check

1. Connect an ARM64 phone with USB debugging enabled and authorize this
   computer. Run `adb devices -l` and `adb install -r target/android/boli-debug.apk`.
2. Transfer a [TinyASR language pack and Silero VAD](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models)
   to the phone's Downloads folder. Use `en-ru-uk.tzf.gz` with `en` or
   `hi-mr-ur.tzf.gz` with `hi`, plus `silero_vad.onnx.gz`. In Boli, import
   each through its matching button and enter the corresponding language.
3. Turn on airplane mode. Open Boli, allow microphone access, tap Record,
   speak, then tap Stop. Confirm the transcript and that Copy pastes into a
   second app. Test Share as a separate action.
4. Record at least five runs per language, including one immediately after
   starting the app. Record the phone model, Android version, model revision,
   audio duration, and time from stop to displayed text (the UI shows no
   timing stats). Sample memory externally while decoding, for example with
   repeated `adb shell dumpsys meminfo app.boli` during the decode window;
   that includes model loading and may miss brief allocation peaks.
5. Check permission denial, silence, backgrounding during recording, and
   imports of invalid model files. Verify that a manually pasted transcript
   appears only after Copy is tapped.

This prototype delivers through the foreground app and the clipboard/share
sheet. It has no Android keyboard, automatic language identification, live
partial text, or Android Romanization yet.

## Host JNI smoke test

Compile the test into a scratch directory and run it against the host library.
Use a known English clip converted to signed, little-endian PCM16 at 16 kHz mono:

```sh
cargo build --locked --release --lib --features android
ffmpeg -i sample.wav -ac 1 -ar 16000 -f s16le sample.pcm
javac -d /tmp/boli-jni android/tests/MainActivity.java
java -Djava.library.path="$PWD/target/release" -cp /tmp/boli-jni app.boli.MainActivity \
  models/en-ru-uk.tzf models/silero_vad.onnx en sample.pcm 'expected spoken phrase'
```

This tests real inference through the Java-to-Rust boundary and verifies that
an oversized sample count is rejected. It does not test Android audio or clipboard APIs.
