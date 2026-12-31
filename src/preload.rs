use std::{
    env, fs,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, AsRawFd, OwnedFd},
        unix::net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const WORKER: &str = "__tiny-preload";
const CAPTURE_DEADLINE: Duration = Duration::from_secs(75);
const RESPONSE_DEADLINE: Duration = Duration::from_secs(90);

fn socket(wav: &Path) -> PathBuf {
    wav.with_extension("asr")
}

pub fn start(wav: &Path, language: &str) -> io::Result<()> {
    let path = socket(wav);
    let executable = env::current_exe()?;
    let listener = UnixListener::bind(&path)?;
    let result = Command::new(executable)
        .arg(WORKER)
        .arg(wav)
        .arg(language)
        .stdin(Stdio::from(OwnedFd::from(listener)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result.map(|_| ())
}

pub fn discard(wav: &Path) {
    let path = socket(wav);
    // Connecting and closing wakes a worker waiting for its only request.
    let _ = UnixStream::connect(&path);
    let _ = fs::remove_file(path);
}

pub fn decode(wav: &Path) -> io::Result<Result<String, String>> {
    let mut stream = UnixStream::connect(socket(wav))?;
    stream.set_read_timeout(Some(RESPONSE_DEADLINE))?;
    stream.write_all(b"T")?;
    let mut status = [0];
    stream.read_exact(&mut status)?;
    let mut message = String::new();
    stream.take(1024 * 1024).read_to_string(&mut message)?;
    match status[0] {
        b'O' => Ok(Ok(message)),
        b'E' => Ok(Err(message)),
        _ => Err(io::Error::other("invalid preload response")),
    }
}

pub fn handle_worker(args: &[String]) -> Option<io::Result<()>> {
    match args {
        [command, wav, language] if command == WORKER => Some(worker(Path::new(wav), language)),
        _ => None,
    }
}

fn worker(wav: &Path, language: &str) -> io::Result<()> {
    let listener = UnixListener::from(io::stdin().as_fd().try_clone_to_owned()?);
    let deadline = Instant::now() + CAPTURE_DEADLINE;
    let loaded = super::tiny::load(language);
    let result = serve(listener, deadline, || {
        loaded.and_then(|model| model.transcribe(wav, language))
    });
    let _ = fs::remove_file(socket(wav));
    result
}

fn serve(
    listener: UnixListener,
    deadline: Instant,
    transcribe: impl FnOnce() -> Result<String, String>,
) -> io::Result<()> {
    let mut fd = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        let time_left = deadline.saturating_duration_since(Instant::now());
        if time_left.is_zero() {
            return Ok(());
        }
        // The listener owns fd throughout the wait; poll borrows a single pollfd.
        match unsafe { libc::poll(&mut fd, 1, time_left.as_millis().max(1) as i32) } {
            0 => return Ok(()),
            n if n > 0 => break,
            _ if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => continue,
            _ => return Err(io::Error::last_os_error()),
        }
    }
    let (mut connection, _) = listener.accept()?;
    connection.set_read_timeout(Some(Duration::from_secs(2)))?;
    connection.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut command = [0];
    if connection.read(&mut command)? == 0 || command[0] != b'T' {
        return Ok(());
    }
    let (status, text) = match transcribe() {
        Ok(text) => (b'O', text),
        Err(error) => (b'E', error),
    };
    connection.write_all(&[status])?;
    connection.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_without_a_request_never_decodes() {
        let path = env::temp_dir().join(format!("boli-preload-test-{}", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let result = serve(listener, Instant::now() + Duration::from_millis(10), || {
            panic!("unexpected decode")
        });
        fs::remove_file(path).unwrap();
        result.unwrap();
    }
}
