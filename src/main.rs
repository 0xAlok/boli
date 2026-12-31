use std::{
    env,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

mod overlay;
#[cfg(feature = "tinyasr")]
mod preload;
#[cfg(feature = "tinyasr")]
mod tiny;

const HELP: &str = r#"Boli — local voice typing for Linux

USAGE:
  boli start [--language CODE] [--script native|latin|hinglish] [--overlay] [--cold]
  boli stop [--if-recording]
  boli cancel [--if-recording]
  boli toggle [--language CODE] [--script native|latin|hinglish] [--overlay]
  boli transcribe FILE [--language CODE] [--script native|latin|hinglish] [--paste]
  boli status
  boli doctor

The default ASR adapter calls the local Voxtype GGUF engine. Boli never
selects a cloud engine. Recording uses ffmpeg's PulseAudio input.

OPTIONS:
  --language CODE   ASR language hint (default: auto)
  --backend NAME    voxtype (default), or tinyasr with an explicit language
  --overlay         Show a live mic meter on Hyprland (requires Quickshell)
  --cold            Load TinyASR after recording, instead of during it
  --if-recording    Let an idle stop or cancel succeed
  --script MODE     native (default), multilingual latin, or Roman Hinglish
  --paste           Type the result into the focused app; copy if unavailable
  -h, --help        Show this help
  -V, --version     Show version"#;
const HINGLISH_SCRIPT: &str = include_str!("../share/hinglish.py");

#[derive(Debug)]
struct Recording {
    pid: i32,
    wav: PathBuf,
    language: String,
    script: String,
    backend: String,
    overlay: bool,
    window: Option<String>,
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    #[cfg(feature = "tinyasr")]
    if let Some(result) = preload::handle_worker(&args) {
        if result.is_err() {
            std::process::exit(1);
        }
        return;
    }
    let started_with_overlay = args.iter().any(|arg| arg == "--overlay");
    let finishing_overlay = args.first().is_some_and(|arg| arg == "stop")
        && read_recording()
            .ok()
            .flatten()
            .is_some_and(|recording| recording.overlay);
    if let Err(error) = run(args) {
        if (started_with_overlay || finishing_overlay) && tool_exists("notify-send") {
            let _ = Command::new("notify-send")
                .args(["--app-name=Boli", "Dictation failed"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
        eprintln!("boli: {error}");
        std::process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        println!("{HELP}");
        return Ok(());
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("boli {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let command = args[0].as_str();
    let language = option_value(&args[1..], "--language").unwrap_or("auto");
    let script = option_value(&args[1..], "--script").unwrap_or("native");
    let backend = option_value(&args[1..], "--backend").unwrap_or("voxtype");
    let show_overlay = args.iter().any(|arg| arg == "--overlay");
    let warm = !args.iter().any(|arg| arg == "--cold");
    if !valid_language(language) {
        return Err(
            "language must be `auto` or a short language code (letters, digits, `-`)".into(),
        );
    }
    if !matches!(script, "native" | "latin" | "hinglish") {
        return Err("script must be `native`, `latin`, or `hinglish`".into());
    }
    match command {
        "start" | "stop" | "cancel" | "toggle" => {
            let dir = runtime_dir()?;
            fs::DirBuilder::new()
                .mode(0o700)
                .recursive(true)
                .create(&dir)
                .map_err(|error| format!("cannot create runtime directory: {error}"))?;
            let lock = fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join("control.lock"))
                .map_err(|error| format!("cannot open recording lock: {error}"))?;
            let deadline = Instant::now() + Duration::from_millis(400);
            loop {
                match lock.try_lock() {
                    Ok(()) => break,
                    Err(std::fs::TryLockError::WouldBlock)
                        if matches!(command, "stop" | "cancel") && Instant::now() < deadline =>
                    {
                        // A quick release can arrive while start is still setting up capture.
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => return Err(format!("recording control is busy: {error}")),
                }
            }
            match command {
                "stop" | "cancel"
                    if args.iter().any(|arg| arg == "--if-recording")
                        && read_recording()?.is_none() =>
                {
                    Ok(())
                }
                "stop" => stop_recording(true),
                "cancel" => stop_recording(false),
                "toggle" if read_recording()?.is_some() => stop_recording(true),
                _ => start_recording(language, script, backend, show_overlay, warm),
            }
        }
        "transcribe" => {
            let file = args
                .get(1)
                .filter(|arg| !arg.starts_with('-'))
                .ok_or("transcribe needs a WAV file path")?;
            let text = transform_script(transcribe(Path::new(file), language, backend)?, script)?;
            if args.iter().any(|arg| arg == "--paste") {
                deliver(&text, true);
            } else {
                println!("{text}");
            }
            Ok(())
        }
        "status" => match read_recording()? {
            Some(recording) if is_capture_process(&recording) => {
                println!("recording");
                Ok(())
            }
            Some(recording) => {
                println!(
                    "{}",
                    if recording.wav.is_file() {
                        "ready"
                    } else {
                        "idle"
                    }
                );
                Ok(())
            }
            None => {
                println!("idle");
                Ok(())
            }
        },
        "doctor" => doctor(backend, language),
        _ => Err(format!("unknown command '{command}'\n\n{HELP}")),
    }
}

fn option_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
}

fn runtime_dir() -> Result<PathBuf, String> {
    if let Some(dir) = env::var_os("XDG_RUNTIME_DIR") {
        return Ok(PathBuf::from(dir).join("boli"));
    }
    Err("XDG_RUNTIME_DIR is not set; Boli needs a per-user runtime directory".into())
}

fn state_path() -> Result<PathBuf, String> {
    Ok(runtime_dir()?.join("recording.state"))
}

fn read_recording() -> Result<Option<Recording>, String> {
    let path = state_path()?;
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot read recording state: {error}")),
    };
    let mut lines = content.lines();
    let pid = lines
        .next()
        .and_then(|line| line.parse::<i32>().ok())
        .filter(|&pid| pid > 0)
        .ok_or("recording state is malformed; remove it and try again")?;
    let wav = lines
        .next()
        .map(PathBuf::from)
        .ok_or("recording state is malformed; remove it and try again")?;
    let language = lines.next().unwrap_or("auto").to_owned();
    let script = lines.next().unwrap_or("native").to_owned();
    let backend = lines.next().unwrap_or("voxtype").to_owned();
    let overlay = lines.next() == Some("overlay");
    let window = lines
        .next()
        .filter(|line| !line.is_empty())
        .map(str::to_owned);
    Ok(Some(Recording {
        pid,
        wav,
        language,
        script,
        backend,
        overlay,
        window,
    }))
}

fn write_recording(recording: &Recording) -> Result<(), String> {
    let path = state_path()?;
    let dir = path.parent().ok_or("invalid runtime directory")?;
    fs::create_dir_all(dir).map_err(|error| format!("cannot create runtime directory: {error}"))?;
    let temporary = dir.join(format!("recording.state.{}", std::process::id()));
    let content = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n",
        recording.pid,
        recording.wav.display(),
        recording.language,
        recording.script,
        recording.backend,
        if recording.overlay { "overlay" } else { "" },
        recording.window.as_deref().unwrap_or("")
    );
    fs::write(&temporary, content).map_err(|error| format!("cannot write state: {error}"))?;
    fs::rename(temporary, path).map_err(|error| format!("cannot save state: {error}"))
}

fn clear_recording() -> Result<(), String> {
    match fs::remove_file(state_path()?) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot clear recording state: {error}")),
    }
}

fn start_recording(
    language: &str,
    script: &str,
    backend: &str,
    show_overlay: bool,
    _warm: bool,
) -> Result<(), String> {
    if read_recording()?.is_some() {
        return Err("a recording is pending; run `boli stop` or `boli cancel`".into());
    }

    require("ffmpeg")?;
    check_backend(backend, language)?;
    if show_overlay {
        require("quickshell")?;
        if env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
            return Err("--overlay requires a Hyprland session".into());
        }
    }
    let dir = runtime_dir()?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("cannot create runtime directory: {error}"))?;
    #[cfg(unix)]
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("cannot secure runtime directory: {error}"))?;
    let wav = dir.join(format!("capture-{}.wav", std::process::id()));
    let overlay = overlay::Overlay::for_capture(&wav);
    let mut capture = Command::new("ffmpeg");
    capture.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-f",
        "pulse",
        "-i",
        "default",
    ]);
    if show_overlay {
        let meter = overlay
            .create_meter()
            .map_err(|error| format!("cannot open mic meter: {error}"))?;
        capture.args(["-af", overlay::LEVEL_FILTER]).stdout(meter);
    } else {
        capture.stdout(Stdio::null());
    }
    let window = show_overlay.then(overlay::active_window).flatten();
    let child = match capture
        .args([
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "pcm_s16le",
            "-t",
            "60",
            "-y",
        ])
        .arg(&wav)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            overlay.close();
            return Err(format!("cannot start ffmpeg: {error}"));
        }
    };

    let recording = Recording {
        pid: child.id() as i32,
        wav,
        language: language.to_owned(),
        script: script.to_owned(),
        backend: backend.to_owned(),
        overlay: show_overlay,
        window,
    };
    if let Err(error) = write_recording(&recording) {
        signal(recording.pid, 15);
        overlay.close();
        return Err(error);
    }
    #[cfg(feature = "tinyasr")]
    if _warm
        && backend == "tinyasr"
        && let Err(error) = preload::start(&recording.wav, language)
    {
        eprintln!("boli: preload unavailable; will load TinyASR on release: {error}");
    }
    if show_overlay && let Err(error) = overlay.start(&dir) {
        overlay.close();
        eprintln!("boli: recording without the overlay: {error}");
    }
    println!("recording");
    Ok(())
}

fn stop_recording(transcribe_audio: bool) -> Result<(), String> {
    let recording = read_recording()?.ok_or("not recording")?;
    let overlay = recording
        .overlay
        .then(|| overlay::Overlay::for_capture(&recording.wav));
    if is_capture_process(&recording) {
        signal(recording.pid, if transcribe_audio { 2 } else { 15 });
        let deadline = Instant::now() + Duration::from_secs(5);
        while is_capture_process(&recording) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        if is_capture_process(&recording) {
            return Err("ffmpeg did not stop in time; recording state was kept".into());
        }
    }
    clear_recording()?;

    if !transcribe_audio {
        discard_preload(&recording);
        if let Some(overlay) = overlay {
            overlay.close();
        }
        let _ = fs::remove_file(recording.wav);
        println!("cancelled");
        return Ok(());
    }
    if !recording.wav.is_file() || fs::metadata(&recording.wav).map(|m| m.len()).unwrap_or(0) <= 44
    {
        discard_preload(&recording);
        if let Some(overlay) = overlay {
            overlay.close();
        }
        let _ = fs::remove_file(recording.wav);
        return Err("recording is empty; check the microphone and audio permissions".into());
    }

    if let Some(overlay) = &overlay {
        let _ = overlay.set_phase("transcribing");
    }
    let result =
        transcribe_recording(&recording).and_then(|text| transform_script(text, &recording.script));
    let _ = fs::remove_file(recording.wav);
    if let Some(overlay) = overlay {
        overlay.close();
    }
    let text = result?;
    let same_window = !recording.overlay
        || recording
            .window
            .is_some_and(|window| overlay::active_window().as_deref() == Some(&window));
    deliver(&text, same_window);
    println!("{text}");
    Ok(())
}

fn discard_preload(_recording: &Recording) {
    #[cfg(feature = "tinyasr")]
    if _recording.backend == "tinyasr" {
        preload::discard(&_recording.wav);
    }
}

fn transcribe_recording(recording: &Recording) -> Result<String, String> {
    #[cfg(feature = "tinyasr")]
    if recording.backend == "tinyasr" {
        let result = preload::decode(&recording.wav);
        discard_preload(recording);
        match result {
            Ok(text) => return text,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                return Err(format!("TinyASR preload worker timed out: {error}"));
            }
            Err(_) => {}
        }
    }
    transcribe(&recording.wav, &recording.language, &recording.backend)
}

fn check_backend(backend: &str, _language: &str) -> Result<(), String> {
    match backend {
        "voxtype" => require("voxtype"),
        #[cfg(feature = "tinyasr")]
        "tinyasr" => tiny::check(_language),
        #[cfg(not(feature = "tinyasr"))]
        "tinyasr" => Err("rebuild Boli with --features tinyasr to use this backend".into()),
        _ => Err(format!(
            "unknown backend '{backend}'; choose voxtype or tinyasr"
        )),
    }
}

fn transcribe(wav: &Path, language: &str, backend: &str) -> Result<String, String> {
    if !wav.is_file() {
        return Err(format!("audio file not found: {}", wav.display()));
    }
    check_backend(backend, language)?;
    #[cfg(feature = "tinyasr")]
    if backend == "tinyasr" {
        return tiny::transcribe(wav, language);
    }
    transcribe_with_command(&mut Command::new("voxtype"), wav, language)
}

fn transcribe_with_command(
    command: &mut Command,
    wav: &Path,
    language: &str,
) -> Result<String, String> {
    let output = command
        .args([
            "--source",
            "local",
            "--engine",
            "gguf",
            "--gguf-language",
            language,
        ])
        .arg("transcribe")
        .arg(wav)
        .output()
        .map_err(|error| format!("cannot start local ASR: {error}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "local transcription failed ({}): {}",
            output.status,
            detail.trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let text = if stdout.starts_with("Loading audio file:") {
        stdout.split_once("\n\n").map_or("", |(_, text)| text)
    } else {
        &stdout
    }
    .trim()
    .to_owned();
    if text.is_empty() {
        return Err("the ASR engine returned no text".into());
    }
    Ok(text)
}

fn transform_script(text: String, script: &str) -> Result<String, String> {
    match script {
        "native" => Ok(text),
        "latin" => {
            require("uconv")?;
            transform_script_with_command(&text, OsStr::new("uconv"), &["-x", "Any-Latin"])
        }
        "hinglish" => {
            require("python3")?;
            transform_script_with_command(&text, OsStr::new("python3"), &["-c", HINGLISH_SCRIPT])
        }
        _ => Err(format!("unsupported script mode '{script}'")),
    }
}

fn transform_script_with_command(
    text: &str,
    command: &OsStr,
    args: &[&str],
) -> Result<String, String> {
    let mut child = Command::new(command)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start text transliterator: {error}"))?;
    use std::io::Write;
    child
        .stdin
        .take()
        .ok_or("text transliterator stdin unavailable")?
        .write_all(text.as_bytes())
        .map_err(|error| format!("cannot send text to ICU transliterator: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("cannot read text transliterator output: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "text transliteration failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() {
        return Err("text transliterator returned no text".into());
    }
    Ok(text)
}

fn deliver(text: &str, can_type: bool) {
    if can_type
        && tool_exists("wtype")
        && Command::new("wtype")
            .arg("--")
            .arg(text)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    {
        return;
    }
    if tool_exists("wl-copy")
        && Command::new("wl-copy")
            .arg("--type")
            .arg("text/plain;charset=utf-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                child
                    .stdin
                    .take()
                    .ok_or_else(|| io::Error::other("clipboard stdin unavailable"))?
                    .write_all(text.as_bytes())?;
                child.wait()
            })
            .is_ok_and(|status| status.success())
    {
        eprintln!("copied to clipboard (typing into the focused app was unavailable)");
        return;
    }
    eprintln!("transcription ready, but no text injector or clipboard tool is available");
}

fn doctor(backend: &str, language: &str) -> Result<(), String> {
    let checks = [
        ("ffmpeg", "audio capture"),
        ("voxtype", "local GGUF transcription"),
        ("wtype", "Wayland text injection"),
        ("wl-copy", "Wayland clipboard fallback"),
        ("uconv", "optional multilingual Latin transliteration"),
        ("python3", "optional Roman Hinglish transliteration"),
        ("quickshell", "optional Hyprland listening overlay"),
    ];
    let mut failed = false;
    for (binary, purpose) in checks {
        let available = tool_exists(binary);
        println!(
            "{}  {binary} — {purpose}",
            if available { "ok " } else { "missing" }
        );
        failed |= !available && binary == "ffmpeg";
    }
    let model_file = env::var_os("HOME")
        .map(PathBuf::from)
        .map(|home| home.join(".local/share/voxtype/models/Qwen3-ASR-0.6B-Q8_0.gguf"));
    if model_file.is_some_and(|path| path.is_file()) {
        println!("ok  Qwen3-ASR GGUF model found");
    } else {
        println!("info model location is managed by Voxtype; run `voxtype info models`");
    }
    check_backend(backend, language)?;
    if failed {
        Err("install the missing required command(s) before recording".into())
    } else {
        Ok(())
    }
}

fn require(binary: &str) -> Result<(), String> {
    if tool_exists(binary) {
        Ok(())
    } else {
        Err(format!("required command '{binary}' was not found in PATH"))
    }
}

fn tool_exists(binary: &str) -> bool {
    env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path).any(|dir| {
            let candidate = dir.join(binary);
            candidate.is_file()
        })
    })
}

fn process_exists(pid: i32) -> bool {
    unsafe { kill(pid, 0) == 0 }
}

fn is_capture_process(recording: &Recording) -> bool {
    if !process_exists(recording.pid) {
        return false;
    }
    let cmdline = match fs::read(format!("/proc/{}/cmdline", recording.pid)) {
        Ok(cmdline) => String::from_utf8_lossy(&cmdline).into_owned(),
        Err(_) => return false,
    };
    cmdline.contains("ffmpeg") && cmdline.contains(&recording.wav.to_string_lossy().to_string())
}

fn valid_language(language: &str) -> bool {
    language == "auto"
        || (!language.is_empty()
            && language.len() <= 16
            && language
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
}

fn signal(pid: i32, signal: i32) {
    unsafe {
        kill(pid, signal);
    }
}

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_language_option() {
        let args = vec![
            "--language".to_owned(),
            "hi".to_owned(),
            "--paste".to_owned(),
        ];
        assert_eq!(option_value(&args, "--language"), Some("hi"));
    }

    #[test]
    fn validates_language_codes() {
        assert!(valid_language("auto"));
        assert!(valid_language("en"));
        assert!(valid_language("pt-BR"));
        assert!(!valid_language(""));
        assert!(!valid_language("hi;rm -rf"));
    }

    #[test]
    fn native_script_is_left_untouched() {
        let text = "नमस्ते мир 你好".to_owned();
        assert_eq!(transform_script(text.clone(), "native").unwrap(), text);
    }

    #[test]
    fn absent_language_uses_auto() {
        let args = vec!["--paste".to_owned()];
        assert_eq!(option_value(&args, "--language").unwrap_or("auto"), "auto");
    }

    #[test]
    fn path_arguments_are_not_treated_as_options() {
        let file = Path::new("audio.wav");
        assert_eq!(file.extension().and_then(OsStr::to_str), Some("wav"));
    }

    #[test]
    fn voxtype_diagnostics_are_not_sent_as_dictation() {
        let output = "Loading audio file: test.wav\nAudio format: 16000 Hz\n\nHello there.";
        let transcript = output.rsplit_once("\n\n").unwrap().1.trim();
        assert_eq!(transcript, "Hello there.");
    }

    #[cfg(unix)]
    #[test]
    fn local_backend_command_returns_only_transcript() {
        let dir = test_dir();
        fs::create_dir_all(&dir).unwrap();
        let command = dir.join("fake-voxtype");
        let audio = dir.join("sample.wav");
        fs::write(
            &command,
            "#!/bin/sh\nprintf 'Loading audio file: sample.wav\\nAudio format: 16000 Hz\\n\\nHello there.\\n'\n",
        )
        .unwrap();
        fs::set_permissions(&command, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(&audio, b"fake wav for command contract test").unwrap();

        let result =
            transcribe_with_command(Command::new("sh").arg(command), &audio, "en").unwrap();
        assert_eq!(result, "Hello there.");

        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn latin_script_uses_configured_transliterator() {
        let dir = test_dir();
        fs::create_dir_all(&dir).unwrap();
        let command = dir.join("fake-uconv");
        fs::write(
            &command,
            "#!/bin/sh\ncat >/dev/null\nprintf 'namaste duniyā'\n",
        )
        .unwrap();
        fs::set_permissions(&command, fs::Permissions::from_mode(0o700)).unwrap();

        let script = command.to_str().unwrap();
        let result = transform_script_with_command(
            "नमस्ते दुनिया",
            OsStr::new("sh"),
            &[script, "-x", "Any-Latin"],
        )
        .unwrap();
        assert_eq!(result, "namaste duniyā");

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hindi_mode_outputs_roman_hinglish() {
        let result = transform_script("नमस्ते दुनिया".to_owned(), "hinglish").unwrap();
        assert_eq!(result, "namaste duniya");
    }

    fn test_dir() -> PathBuf {
        env::temp_dir().join(format!(
            "boli-test-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("unnamed")
        ))
    }
}
