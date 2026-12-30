use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};

struct Session(PathBuf);

impl Session {
    fn fixture(&self, name: &str, body: &str) {
        let path = self.0.join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn boli(&self, args: &[&str], window: &str) -> Output {
        let path = env::join_paths(
            std::iter::once(self.0.clone()).chain(env::split_paths(&env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_boli"))
            .args(args)
            .env("PATH", path)
            .env("XDG_RUNTIME_DIR", &self.0)
            .env("HYPRLAND_INSTANCE_SIGNATURE", "test")
            .env("BOLI_TEST_DIR", &self.0)
            .env("BOLI_TEST_WINDOW", window)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn start(&self) -> PathBuf {
        self.boli(&["start", "--overlay"], "abc");
        let state = fs::read_to_string(self.0.join("boli/recording.state")).unwrap();
        let wav = PathBuf::from(state.lines().nth(1).unwrap());
        // The simulated capture opens the WAV only after installing its signal handlers.
        let deadline = Instant::now() + Duration::from_secs(4);
        while !wav.exists() {
            assert!(Instant::now() < deadline, "capture did not open its WAV");
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            fs::read_to_string(wav.with_extension("phase")).unwrap(),
            "starting"
        );
        wav
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_removed(wav: &Path) {
    for path in [
        wav.to_owned(),
        wav.with_extension("meter"),
        wav.with_extension("phase"),
    ] {
        assert!(!path.exists(), "{} was retained", path.display());
    }
}

#[test]
fn overlay_records_cancels_and_copies_when_focus_changes() {
    let session =
        Session(env::temp_dir().join(format!("boli-overlay-test-{}", std::process::id())));
    fs::create_dir(&session.0).unwrap();
    session.fixture(
        "ffmpeg",
        r#"#!/usr/bin/env python3
import pathlib, signal, sys
signal.signal(signal.SIGINT, lambda *_: sys.exit(0))
signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
signal.alarm(10)
print("lavfi.astats.Overall.RMS_level=-16", flush=True)
pathlib.Path(sys.argv[-1]).write_bytes(b"x" * 100)
signal.pause()
"#,
    );
    session.fixture("quickshell", "#!/bin/sh\nexit 0\n");
    session.fixture(
        "hyprctl",
        "#!/bin/sh\nprintf 'Window %s -> Test\\n' \"$BOLI_TEST_WINDOW\"\n",
    );
    session.fixture(
        "wtype",
        "#!/bin/sh\nprintf '%s' \"$2\" > \"$BOLI_TEST_DIR/typed\"\n",
    );
    session.fixture("wl-copy", "#!/bin/sh\ncat > \"$BOLI_TEST_DIR/copied\"\n");
    session.fixture(
        "voxtype",
        "#!/bin/sh\n[ \"$(cat \"${8%.wav}.phase\")\" = transcribing ] || exit 1\nprintf 'Boli test.\\n'\n",
    );

    let wav = session.start();
    session.boli(&["cancel", "--if-recording"], "abc");
    assert_removed(&wav);
    session.boli(&["cancel", "--if-recording"], "abc");
    session.boli(&["stop", "--if-recording"], "abc");

    let wav = session.start();
    let output = session.boli(&["stop"], "def");
    assert_eq!(output.stdout, b"Boli test.\n");
    assert_eq!(fs::read(session.0.join("copied")).unwrap(), b"Boli test.");
    assert!(!session.0.join("typed").exists());
    assert_removed(&wav);

    let wav = session.start();
    session.boli(&["stop"], "abc");
    assert_eq!(fs::read(session.0.join("typed")).unwrap(), b"Boli test.");
    assert_removed(&wav);
}
