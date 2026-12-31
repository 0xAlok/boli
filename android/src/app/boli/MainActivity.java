package app.boli;

import android.Manifest;
import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.net.Uri;
import android.os.Bundle;
import android.os.Debug;
import android.os.PersistableBundle;
import android.os.SystemClock;
import android.text.InputType;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.BufferedInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Locale;
import java.util.concurrent.Executors;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import java.util.zip.GZIPInputStream;

public final class MainActivity extends Activity {
    static {
        System.loadLibrary("boli");
    }

    private static final int RATE = 16000;
    private static final int MAX_SAMPLES = 30 * RATE;
    private static final int PICK_MODEL = 1;
    private static final int PICK_VAD = 2;
    private static final int MIC_PERMISSION = 3;

    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private volatile boolean stopRequested;
    private volatile boolean cancelled;
    private volatile long stopPressedAt;
    private boolean recording;
    private boolean dictating;
    private boolean busy;

    private Path model;
    private Path vad;
    private EditText language;
    private TextView status;
    private TextView transcript;
    private TextView metrics;
    private Button modelButton;
    private Button vadButton;
    private Button recordButton;
    private Button copyButton;
    private Button shareButton;

    private static native String nativeTranscribe(
            String model, String vad, String language, short[] pcm, int size) throws IOException;

    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        model = getFilesDir().toPath().resolve("model.tzf");
        vad = getFilesDir().toPath().resolve("silero_vad.onnx");

        ScrollView page = new ScrollView(this);
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        int padding = Math.round(24 * getResources().getDisplayMetrics().density);
        content.setPadding(padding, padding, padding, padding);
        page.addView(content, new ScrollView.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        setContentView(page);

        TextView title = new TextView(this);
        title.setText("Boli · Offline dictation");
        title.setTextSize(24);
        content.addView(title);

        TextView downloads = new TextView(this);
        downloads.setText("Download a model pack and the voice detector, then import them below:");
        content.addView(downloads);
        String base = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/"
                + "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";
        button(content, "Download English pack", () -> openUrl(base + "en-ru-uk.tzf.gz"));
        button(content, "Download Hindi pack", () -> openUrl(base + "hi-mr-ur.tzf.gz"));
        button(content, "Download Spanish/Portuguese/Italian pack",
                () -> openUrl(base + "en-es-it-pt.tzf.gz"));
        button(content, "Download Silero VAD", () -> openUrl(base + "silero_vad.onnx.gz"));

        modelButton = button(content, "Import speech model", () -> pickFile(PICK_MODEL));
        vadButton = button(content, "Import voice detector", () -> pickFile(PICK_VAD));
        language = new EditText(this);
        language.setHint("Language code, e.g. en or hi");
        language.setContentDescription("Recognition language code");
        language.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD);
        language.setSingleLine();
        language.setText(getPreferences(MODE_PRIVATE).getString("language", "en"));
        content.addView(language);
        recordButton = button(content, "Record", this::recordOrStop);
        status = new TextView(this);
        status.setAccessibilityLiveRegion(TextView.ACCESSIBILITY_LIVE_REGION_POLITE);
        content.addView(status);
        transcript = new TextView(this);
        transcript.setTextSize(18);
        transcript.setTextIsSelectable(true);
        content.addView(transcript);
        copyButton = button(content, "Copy transcript", this::copy);
        shareButton = button(content, "Share transcript", this::share);
        metrics = new TextView(this);
        content.addView(metrics);
        if (state != null) {
            transcript.setText(state.getString("transcript", ""));
            metrics.setText(state.getString("metrics", ""));
            status.setText(state.getString("status", ""));
        }
        updateControls();
        if (state == null) {
            status.setText(ready() ? "Ready. Record up to 30 seconds." : "Import a language pack and Silero VAD.");
        }
    }

    @Override
    public void onSaveInstanceState(Bundle outState) {
        super.onSaveInstanceState(outState);
        outState.putString("transcript", transcript.getText().toString());
        outState.putString("metrics", metrics.getText().toString());
        outState.putString("status", status.getText().toString());
    }

    private Button button(LinearLayout parent, String title, Runnable action) {
        Button button = new Button(this);
        button.setText(title);
        button.setOnClickListener(view -> action.run());
        parent.addView(button);
        return button;
    }

    private boolean ready() {
        return Files.isRegularFile(model) && Files.isRegularFile(vad);
    }

    private void updateControls() {
        modelButton.setEnabled(!busy);
        vadButton.setEnabled(!busy);
        language.setEnabled(!busy);
        recordButton.setText(recording ? "Stop & transcribe" : "Record");
        recordButton.setEnabled(recording || (!busy && ready()));
        boolean hasText = !transcript.getText().toString().isEmpty();
        copyButton.setEnabled(!busy && hasText);
        shareButton.setEnabled(!busy && hasText);
    }

    private void openUrl(String url) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
        } catch (RuntimeException error) {
            status.setText("No browser available to open the download link.");
        }
    }

    private void pickFile(int request) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .setType("*/*")
                .addCategory(Intent.CATEGORY_OPENABLE);
        startActivityForResult(intent, request);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if ((request != PICK_MODEL && request != PICK_VAD)
                || result != RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        boolean asr = request == PICK_MODEL;
        Uri uri = data.getData();
        busy = true;
        updateControls();
        status.setText("Importing local file…");
        worker.execute(() -> {
            try {
                importFile(uri, asr ? model : vad, asr ? 128L << 20 : 16L << 20);
                finishWork(ready() ? "Ready. Record up to 30 seconds." : "Import the remaining model file.");
            } catch (IOException | SecurityException error) {
                finishWork("Import failed: " + error.getMessage());
            }
        });
    }

    private void importFile(Uri uri, Path destination, long limit) throws IOException {
        Path staging = Files.createTempFile(destination.getParent(), "import-", ".tmp");
        try (InputStream raw = getContentResolver().openInputStream(uri)) {
            if (raw == null) {
                throw new IOException("The selected file is unavailable.");
            }
            try (BufferedInputStream buffered = new BufferedInputStream(raw)) {
                buffered.mark(2);
                boolean gzipped = buffered.read() == 0x1f && buffered.read() == 0x8b;
                buffered.reset();
                try (InputStream input = gzipped ? new GZIPInputStream(buffered) : buffered;
                     OutputStream output = Files.newOutputStream(staging)) {
                    byte[] block = new byte[32768];
                    long total = 0;
                    int count;
                    while ((count = input.read(block)) != -1) {
                        total += count;
                        if (total > limit) {
                            throw new IOException("Model file exceeds the import limit.");
                        }
                        output.write(block, 0, count);
                    }
                    if (total == 0) {
                        throw new IOException("The file is empty.");
                    }
                }
            }
            Files.move(staging, destination, StandardCopyOption.ATOMIC_MOVE,
                    StandardCopyOption.REPLACE_EXISTING);
        } finally {
            Files.deleteIfExists(staging);
        }
    }

    private void recordOrStop() {
        if (recording) {
            stopPressedAt = SystemClock.elapsedRealtime();
            stopRequested = true;
            recording = false;
            status.setText("Transcribing on device…");
            updateControls();
            return;
        }
        if (busy || !ready()) {
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, MIC_PERMISSION);
            return;
        }
        startRecording();
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        if (request == MIC_PERMISSION) {
            if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
                status.setText("Microphone allowed. Tap Record to begin.");
            } else {
                status.setText("Microphone permission is needed to record.");
            }
        }
    }

    private void startRecording() {
        String code = language.getText().toString().trim();
        if (!code.matches("[A-Za-z][A-Za-z0-9-]{0,15}") || "auto".equalsIgnoreCase(code)) {
            status.setText("Enter an explicit language code, such as en or hi.");
            return;
        }
        getPreferences(MODE_PRIVATE).edit().putString("language", code).apply();
        stopRequested = false;
        cancelled = false;
        stopPressedAt = 0;
        recording = true;
        dictating = true;
        busy = true;
        metrics.setText("");
        status.setText("Opening microphone…");
        updateControls();
        worker.execute(() -> {
            short[] pcm = new short[MAX_SAMPLES];
            try {
                int count = capture(pcm);
                if (cancelled) {
                    finishWork("Recording cancelled.");
                } else if (count == 0) {
                    finishWork("No audio captured.");
                } else {
                    decode(pcm, count, code);
                }
            } catch (IOException | IllegalArgumentException | IllegalStateException | SecurityException error) {
                finishWork(cancelled ? "Recording cancelled." : "Dictation failed: " + error.getMessage());
            }
        });
    }

    private int capture(short[] pcm) throws IOException {
        int channel = AudioFormat.CHANNEL_IN_MONO;
        int encoding = AudioFormat.ENCODING_PCM_16BIT;
        int minimum = AudioRecord.getMinBufferSize(RATE, channel, encoding);
        if (minimum <= 0) {
            throw new IOException("16 kHz mono capture is unavailable on this device.");
        }
        final int frame = RATE / 10;
        AudioRecord mic = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE,
                channel, encoding, Math.max(minimum, frame * 2 * Short.BYTES));
        try {
            if (mic.getState() != AudioRecord.STATE_INITIALIZED) {
                throw new IOException("Cannot initialize the microphone.");
            }
            if (cancelled || stopRequested) {
                return 0;
            }
            mic.startRecording();
            if (mic.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) {
                throw new IOException("Cannot start the microphone.");
            }
            show(() -> {
                if (recording) {
                    status.setText("Listening…");
                }
            });
            int count = 0;
            while (!stopRequested && count < pcm.length) {
                int read = mic.read(pcm, count, Math.min(frame, pcm.length - count),
                        AudioRecord.READ_BLOCKING);
                if (read <= 0) {
                    throw new IOException("Microphone stopped delivering audio (" + read + ").");
                }
                count += read;
            }
            return count;
        } finally {
            try {
                if (mic.getRecordingState() == AudioRecord.RECORDSTATE_RECORDING) {
                    mic.stop();
                }
            } finally {
                mic.release();
            }
        }
    }

    private void decode(short[] pcm, int count, String code) throws IOException {
        show(() -> {
            recording = false;
            status.setText("Transcribing on device…");
            updateControls();
        });
        AtomicLong peakPss = new AtomicLong(Debug.getPss());
        ScheduledExecutorService sampler = Executors.newSingleThreadScheduledExecutor();
        sampler.scheduleWithFixedDelay(() -> peakPss.accumulateAndGet(Debug.getPss(), Math::max),
                0, 200, TimeUnit.MILLISECONDS);
        long start = SystemClock.elapsedRealtime();
        String text;
        try {
            text = nativeTranscribe(model.toString(), vad.toString(), code, pcm, count);
        } finally {
            sampler.shutdownNow();
        }
        long elapsed = SystemClock.elapsedRealtime() - start;
        show(() -> {
            if (!cancelled) {
                long latency = stopPressedAt == 0 ? elapsed
                        : SystemClock.elapsedRealtime() - stopPressedAt;
                String measure = String.format(Locale.ROOT,
                        "%.2f s audio · %d ms to text (%d ms decode) · %.1f MiB sampled peak PSS",
                        count / (double) RATE, latency, elapsed, peakPss.get() / 1024.0);
                transcript.setText(text);
                metrics.setText(measure);
            }
            workFinished(cancelled ? "Recording cancelled." : "Transcript ready.");
        });
    }

    private void show(Runnable action) {
        runOnUiThread(() -> {
            if (!isDestroyed() && !isFinishing()) {
                action.run();
            }
        });
    }

    private void finishWork(String message) {
        show(() -> workFinished(message));
    }

    private void workFinished(String message) {
        recording = false;
        dictating = false;
        busy = false;
        status.setText(message);
        updateControls();
    }

    private void copy() {
        ClipData clip = ClipData.newPlainText("Boli transcript", transcript.getText());
        PersistableBundle extras = new PersistableBundle();
        extras.putBoolean("android.content.extra.IS_SENSITIVE", true);
        clip.getDescription().setExtras(extras);
        getSystemService(ClipboardManager.class).setPrimaryClip(clip);
        status.setText("Transcript copied.");
    }

    private void share() {
        Intent intent = new Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_TEXT, transcript.getText().toString());
        startActivity(Intent.createChooser(intent, "Share transcript"));
    }

    @Override
    protected void onStop() {
        if (dictating) {
            cancelled = true;
            stopRequested = true;
        }
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        stopRequested = true;
        cancelled = true;
        worker.shutdownNow();
        super.onDestroy();
    }
}
