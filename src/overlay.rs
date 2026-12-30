use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const LEVEL_FILTER: &str = concat!(
    "aresample=16000,aformat=channel_layouts=mono,asetnsamples=n=1600:p=0,",
    "astats=metadata=1:reset=1:measure_perchannel=none:measure_overall=RMS_level,",
    "ametadata=mode=print:key=lavfi.astats.Overall.RMS_level:file=-:direct=1",
);

pub struct Overlay {
    meter: PathBuf,
    phase: PathBuf,
}

impl Overlay {
    pub fn for_capture(wav: &Path) -> Self {
        Self {
            meter: wav.with_extension("meter"),
            phase: wav.with_extension("phase"),
        }
    }

    pub fn create_meter(&self) -> io::Result<File> {
        File::create_new(&self.meter)
    }

    pub fn start(&self, directory: &Path) -> io::Result<()> {
        let config = directory.join("overlay.qml");
        fs::write(&config, include_bytes!("../share/overlay.qml"))?;
        self.set_phase("starting")?;
        Command::new("quickshell")
            .arg("--path")
            .arg(config)
            .env("BOLI_OVERLAY_METER", &self.meter)
            .env("BOLI_OVERLAY_PHASE", &self.phase)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(())
    }

    pub fn set_phase(&self, phase: &str) -> io::Result<()> {
        let temporary = self.phase.with_extension("phase.tmp");
        fs::write(&temporary, phase)?;
        fs::rename(temporary, &self.phase)
    }

    pub fn close(&self) {
        for path in [&self.phase, &self.meter] {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn active_window() -> Option<String> {
    let output = Command::new("hyprctl").arg("activewindow").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let output = std::str::from_utf8(&output.stdout).ok()?;
    let id = output
        .lines()
        .next()?
        .strip_prefix("Window ")?
        .split_whitespace()
        .next()?;
    id.bytes()
        .all(|byte| byte.is_ascii_hexdigit())
        .then(|| id.to_owned())
}
