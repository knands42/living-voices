use std::ffi::OsStr;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Avoid creating console windows when spawning a cmd on windows.
pub(crate) fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let mut command = Command::new(program);
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }

    #[cfg(not(windows))]
    {
        Command::new(program)
    }
}

/// Sizes for progress lines: `0 B`, `1023 B`, `1.5 KiB`, `6.0 GiB`.
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    let mut value = bytes as f64;
    let mut unit = 0;

    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub async fn wait_until_ready(
    url: &str,
    ready_pool: Duration,
    ready_timeout: Duration,
    log_file_name: &str,
    mut is_running: impl FnMut() -> bool,
) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + ready_timeout;

    while tokio::time::Instant::now() < deadline {
        if !is_running() {
            return Err(format!(
                "exited before answering {url}, its last words are in {log_file_name}"
            ));
        }

        if let Ok(response) = reqwest::get(url).await
            && response.status().is_success()
        {
            return Ok(());
        }

        tokio::time::sleep(ready_pool).await;
    }

    Err(format!(
        "never answered {url} (waited {ready_timeout:?}, see {log_file_name})"
    ))
}

pub(crate) fn get_available_port(
    preferred_port: u16,
    port_search_limit: u16,
) -> Result<u16, String> {
    let last = preferred_port.saturating_add(port_search_limit);

    (preferred_port..=last)
        .find(|port| TcpListener::bind(("127.0.0.1", *port)).is_ok())
        .ok_or_else(|| format!("no free port in {preferred_port}..={last}"))
}

pub fn log_file(path: &Path) -> Result<Stdio, String> {
    if let Some(parent) = path.parent()
        && let Err(err) = std::fs::create_dir_all(parent)
    {
        return Err(format!("could not create {}: {err}", parent.display()));
    }

    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map(Stdio::from)
        .map_err(|err| format!("could not open {}: {err}", path.display()))
}

/// Reads the last `lines` lines of a file.
pub fn tail(path: &Path, lines: usize) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut kept: Vec<&str> = text.lines().rev().take(lines).collect();
    kept.reverse();

    (!kept.is_empty()).then(|| kept.join("\n"))
}

#[cfg(test)]
mod test {
    use super::get_available_port;
    use std::net::TcpListener;

    #[test]
    fn tail_reads_only_the_last_words() {
        // given a log whose reason sits at the bottom
        let path = std::env::temp_dir().join(format!("lv-tail-{}.log", std::process::id()));
        let lines: Vec<String> = (1..=30).map(|n| format!("line {n}")).collect();
        std::fs::write(&path, lines.join("\n")).expect("write");

        // when only the last three are wanted
        let tail = super::tail(&path, 3).expect("readable");

        // then they come back in order, and nothing above them
        assert_eq!(tail, "line 28\nline 29\nline 30");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn first_free_port_skips_a_taken_port() {
        // given a port somebody else already holds
        let taken = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
        let taken_port = taken.local_addr().expect("addr").port();

        // when
        let next = get_available_port(taken_port, 10).expect("a free port");

        // then it moved on instead of answering with the busy one
        assert_ne!(next, taken_port);
        assert!(next > taken_port);
    }
}
