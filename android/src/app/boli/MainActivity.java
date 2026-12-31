package app.boli;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.PersistableBundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.Menu;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.PopupMenu;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.BufferedInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.Executors;
import java.util.concurrent.ExecutorService;
import java.util.zip.GZIPInputStream;

public final class MainActivity extends Activity {
    static {
        System.loadLibrary("boli");
    }

    private static final int RATE = 16000;
    private static final int MAX_SAMPLES = 30 * RATE;
    private static final int PICK_MODEL = 1;
    private static final int MIC_PERMISSION = 3;
    private static final String READY_MSG = "Ready. Record up to 30 seconds.";
    private static final String NOT_READY_MSG = "Download a pack from the ⋮ menu, then import it.";
    private static final String TIP_MSG = "Tip: more languages in the ⋮ menu";

    private static final int BG = Color.parseColor("#0F1216");
    private static final int SURFACE = Color.parseColor("#1A2027");
    private static final int SURFACE_2 = Color.parseColor("#242D37");
    private static final int BORDER = Color.parseColor("#2E3742");
    private static final int TEXT = Color.parseColor("#F2F5F7");
    private static final int MUTED = Color.parseColor("#9AA5B1");
    private static final int MINT = Color.parseColor("#8CE1B9");
    private static final int RED = Color.parseColor("#E05A4E");
    private static final String MODELS_BASE = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/"
            + "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";

    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final android.os.Handler handler = new android.os.Handler(android.os.Looper.getMainLooper());
    private final Runnable statusTip = new Runnable() {
        @Override
        public void run() {
            String current = status.getText().toString();
            if (current.equals(READY_MSG)) {
                status.setText(TIP_MSG);
            } else if (current.equals(TIP_MSG)) {
                status.setText(READY_MSG);
            }
            handler.postDelayed(this, 6000);
        }
    };
    private volatile boolean stopRequested;
    private volatile boolean cancelled;
    private boolean recording;
    private boolean dictating;
    private boolean busy;

    private Path model;
    private Path vad;
    private EditText language;
    private TextView status;
    private TextView transcript;
    private Button modelButton;
    private Button recordButton;
    private Button copyButton;
    private Button shareButton;

    private static native String nativeTranscribe(
            String model, String vad, String language, short[] pcm, int size) throws IOException;

    private static native String nativeLanguages(String model, String vad) throws IOException;

    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        model = getFilesDir().toPath().resolve("model.tzf");
        vad = getFilesDir().toPath().resolve("silero_vad.onnx");
        ensureBundledVad();

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(BG);
        setContentView(root, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        // Top bar: wordmark left, overflow menu (downloads) right.
        LinearLayout topBar = new LinearLayout(this);
        topBar.setOrientation(LinearLayout.HORIZONTAL);
        topBar.setGravity(Gravity.CENTER_VERTICAL);
        topBar.setPadding(dp(20), dp(10), dp(8), dp(10));
        TextView title = new TextView(this);
        title.setText("Boli");
        title.setTextSize(22);
        title.setTypeface(title.getTypeface(), android.graphics.Typeface.BOLD);
        title.setTextColor(TEXT);
        topBar.addView(title, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        Button overflow = new Button(this);
        overflow.setText("⋮");
        overflow.setTextSize(22);
        overflow.setTextColor(TEXT);
        overflow.setBackgroundColor(Color.TRANSPARENT);
        overflow.setContentDescription("More options");
        overflow.setOnClickListener(view -> showDownloadsMenu(view));
        topBar.addView(overflow, new LinearLayout.LayoutParams(dp(48), dp(48)));
        root.addView(topBar);

        // Transcript card fills the middle.
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(rounded(SURFACE, 20, BORDER));
        card.setPadding(dp(20), dp(20), dp(20), dp(16));
        ScrollView.LayoutParams cardParams = new ScrollView.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        int cardMargin = dp(16);
        cardParams.setMargins(cardMargin, dp(8), cardMargin, dp(8));
        scroll.addView(card, cardParams);
        transcript = new TextView(this);
        transcript.setTextSize(20);
        transcript.setTextColor(TEXT);
        transcript.setHint("Your transcript will appear here.");
        transcript.setHintTextColor(MUTED);
        transcript.setLineSpacing(0, 1.25f);
        transcript.setTextIsSelectable(true);
        card.addView(transcript);
        View spacer = new View(this);
        card.addView(spacer, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams actionsParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        actionsParams.topMargin = dp(16);
        copyButton = actionButton(actions, "Copy", this::copy);
        copyButton.setLayoutParams(new LinearLayout.LayoutParams(0, dp(44), 1));
        shareButton = actionButton(actions, "Share", this::share);
        LinearLayout.LayoutParams shareParams = new LinearLayout.LayoutParams(0, dp(44), 1);
        shareParams.leftMargin = dp(10);
        shareButton.setLayoutParams(shareParams);
        card.addView(actions, actionsParams);
        root.addView(scroll, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));

        // Bottom cluster, anchored in thumb reach.
        LinearLayout bottom = new LinearLayout(this);
        bottom.setOrientation(LinearLayout.VERTICAL);
        bottom.setPadding(dp(16), dp(8), dp(16), dp(24));
        status = new TextView(this);
        status.setGravity(Gravity.CENTER);
        status.setTextSize(14);
        status.setTextColor(MUTED);
        status.setSingleLine(true);
        status.setEllipsize(android.text.TextUtils.TruncateAt.END);
        status.setAccessibilityLiveRegion(TextView.ACCESSIBILITY_LIVE_REGION_POLITE);
        bottom.addView(status);

        LinearLayout imports = new LinearLayout(this);
        imports.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams importsParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        importsParams.topMargin = dp(10);
        modelButton = actionButton(imports, "Import language pack", () -> pickFile(PICK_MODEL));
        modelButton.setLayoutParams(new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(48)));
        bottom.addView(imports, importsParams);

        language = new EditText(this);
        language.setHint("Language code, e.g. en or hi");
        language.setContentDescription("Recognition language code");
        language.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD);
        language.setSingleLine();
        language.setTextSize(16);
        language.setTextColor(TEXT);
        language.setHintTextColor(MUTED);
        language.setBackground(rounded(SURFACE, 14, BORDER));
        language.setPadding(dp(16), 0, dp(16), 0);
        language.setText(getPreferences(MODE_PRIVATE).getString("language", "en"));
        LinearLayout.LayoutParams languageParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(52));
        languageParams.topMargin = dp(10);
        bottom.addView(language, languageParams);

        recordButton = new Button(this);
        recordButton.setText("Record");
        recordButton.setAllCaps(false);
        recordButton.setTextSize(18);
        recordButton.setTypeface(recordButton.getTypeface(), android.graphics.Typeface.BOLD);
        recordButton.setOnClickListener(view -> recordOrStop());
        LinearLayout.LayoutParams recordParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(72));
        recordParams.topMargin = dp(12);
        bottom.addView(recordButton, recordParams);
        root.addView(bottom);
        if (state != null) {
            transcript.setText(state.getString("transcript", ""));
            status.setText(state.getString("status", ""));
        }
        updateControls();
        if (state == null) {
            status.setText(ready() ? READY_MSG : NOT_READY_MSG);
        }
        handler.postDelayed(statusTip, 6000);
        root.setFocusableInTouchMode(true);
        root.requestFocus();
    }

    /** Silero VAD ships inside the APK; unpack it into app storage once. */
    private void ensureBundledVad() {
        if (Files.isRegularFile(vad)) {
            return;
        }
        Path staging = vad.resolveSibling("silero_vad.onnx.tmp");
        try (InputStream input = new GZIPInputStream(getAssets().open("silero_vad.onnx.gz"));
             OutputStream output = Files.newOutputStream(staging)) {
            byte[] block = new byte[32768];
            int count;
            while ((count = input.read(block)) != -1) {
                output.write(block, 0, count);
            }
            Files.move(staging, vad, StandardCopyOption.ATOMIC_MOVE,
                    StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException ignored) {
            // ready() stays false and importing a pack will surface the problem.
            try {
                Files.deleteIfExists(staging);
            } catch (IOException ignoredAgain) {
                // Nothing sensible to do; the status line explains what to import.
            }
        }
    }

    @Override
    public void onSaveInstanceState(Bundle outState) {
        super.onSaveInstanceState(outState);
        outState.putString("transcript", transcript.getText().toString());
        outState.putString("status", status.getText().toString());
    }

    private int dp(float value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private GradientDrawable rounded(int color, int radiusDp, Integer stroke) {
        GradientDrawable drawable = new GradientDrawable();
        drawable.setShape(GradientDrawable.RECTANGLE);
        drawable.setColor(color);
        drawable.setCornerRadius(dp(radiusDp));
        if (stroke != null) {
            drawable.setStroke(dp(1), stroke);
        }
        return drawable;
    }

    private Button actionButton(LinearLayout parent, String title, Runnable action) {
        Button button = new Button(this);
        button.setText(title);
        button.setAllCaps(false);
        button.setTextSize(15);
        button.setTextColor(TEXT);
        button.setBackground(rounded(SURFACE_2, 14, null));
        button.setOnClickListener(view -> action.run());
        parent.addView(button);
        return button;
    }

    private void showDownloadsMenu(View anchor) {
        PopupMenu popup = new PopupMenu(this, anchor);
        Menu menu = popup.getMenu();
        menu.add(0, 1, 0, "Download English pack");
        menu.add(0, 2, 1, "Download Hindi pack");
        menu.add(0, 3, 2, "Download Spanish / Portuguese / Italian pack");
        popup.setOnMenuItemClickListener(item -> {
            switch (item.getItemId()) {
                case 1:
                    openUrl(MODELS_BASE + "en-ru-uk.tzf.gz");
                    break;
                case 2:
                    openUrl(MODELS_BASE + "hi-mr-ur.tzf.gz");
                    break;
                case 3:
                    openUrl(MODELS_BASE + "en-es-it-pt.tzf.gz");
                    break;
                default:
                    break;
            }
            return true;
        });
        popup.show();
    }

    private boolean ready() {
        return Files.isRegularFile(model) && Files.isRegularFile(vad);
    }

    private void updateControls() {
        modelButton.setEnabled(!busy);
        language.setEnabled(!busy);
        recordButton.setText(recording ? "Stop & transcribe" : "Record");
        recordButton.setEnabled(recording || (!busy && ready()));
        if (recording) {
            recordButton.setBackground(rounded(RED, 36, null));
            recordButton.setTextColor(Color.WHITE);
        } else if (recordButton.isEnabled()) {
            recordButton.setBackground(rounded(MINT, 36, null));
            recordButton.setTextColor(Color.parseColor("#10231A"));
        } else {
            recordButton.setBackground(rounded(SURFACE_2, 36, null));
            recordButton.setTextColor(MUTED);
        }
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
        if (request != PICK_MODEL || result != RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        Uri uri = data.getData();
        busy = true;
        updateControls();
        status.setText("Importing local file…");
        worker.execute(() -> {
            try {
                importFile(uri, model, 128L << 20);
                String[] options = new String[0];
                try {
                    String joined = nativeLanguages(model.toString(), vad.toString());
                    if (joined != null && !joined.isEmpty()) {
                        options = joined.split(",");
                    }
                } catch (IOException | RuntimeException ignored) {
                    // Keep whatever language is already selected.
                }
                String[] languages = baseLanguages(options);
                show(() -> {
                    applyImportedLanguage(languages);
                    workFinished(ready() ? READY_MSG : NOT_READY_MSG);
                });
            } catch (IOException | SecurityException error) {
                finishWork("Import failed: " + error.getMessage());
            }
        });
    }

    /** "hi-Deva" and "hi" are one choice for the user; keep the first spelling. */
    private static String[] baseLanguages(String[] options) {
        Set<String> seen = new LinkedHashSet<>();
        List<String> result = new ArrayList<>();
        for (String option : options) {
            String base = option.split("[-_]", 2)[0];
            if (seen.add(base.toLowerCase(Locale.ROOT))) {
                result.add(option);
            }
        }
        return result.toArray(new String[0]);
    }

    private void applyImportedLanguage(String[] options) {
        if (options.length == 0) {
            return;
        }
        String current = language.getText().toString().trim();
        for (String option : options) {
            if (option.equalsIgnoreCase(current)) {
                return;
            }
        }
        if (options.length == 1) {
            setLanguage(options[0]);
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle("Choose language")
                .setSingleChoiceItems(options, 0, (dialog, which) -> {
                    setLanguage(options[which]);
                    dialog.dismiss();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void setLanguage(String code) {
        language.setText(code);
        getPreferences(MODE_PRIVATE).edit().putString("language", code).apply();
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
        recording = true;
        dictating = true;
        busy = true;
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
        String text = nativeTranscribe(model.toString(), vad.toString(), code, pcm, count);
        show(() -> {
            if (!cancelled) {
                transcript.setText(text);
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
        handler.removeCallbacks(statusTip);
        worker.shutdownNow();
        super.onDestroy();
    }
}
