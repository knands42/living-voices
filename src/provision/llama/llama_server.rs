//! Supervises the `llama-server` child process.

use super::layout::llama_server_binary;
use crate::core::domain::lora::Lora;
use crate::config::runtime_paths::RuntimePaths;
pub(crate) use crate::provision::llama::engine_profile::EngineProfile;
use crate::provision::util;
use crate::provision::util::log_file;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// Each role binds its own port so a respawn keeps the same URL.
pub const CHAT_PORT: u16 = 11_435;
pub const MEMORY_PORT: u16 = 11_436;
pub const NARRATOR_PORT: u16 = 11_437;
const PORT_SEARCH_LIMIT: u16 = 10;

const READY_TIMEOUT: Duration = Duration::from_secs(45);
const READY_POLL: Duration = Duration::from_millis(500);
const LLAMA_LOG: &str = "llama-server.log";
const READY_PATH: &str = "/health";

pub struct LlamaServer {
    child: Child,
    base_url: String,
    exposed_port: u16,
    log_file: PathBuf,
}

impl LlamaServer {
    pub fn spawn(
        paths: &RuntimePaths,
        model: &Path,
        alias: &str,
        preferred_port: u16,
        profile: &EngineProfile,
        loras: &[Lora],
    ) -> Result<Self, String> {
        let port = util::get_available_port(preferred_port, PORT_SEARCH_LIMIT)?;
        let log = paths.text_engine_dir().join(LLAMA_LOG);
        Self::spawn_at(
            &llama_server_binary(paths),
            model,
            alias,
            port,
            profile,
            loras,
            &paths.llama_loras_dir(),
            &log,
        )
    }

    fn spawn_at(
        binary: &Path,
        model: &Path,
        alias: &str,
        port: u16,
        profile: &EngineProfile,
        loras: &[Lora],
        lora_dir: &Path,
        log: &Path,
    ) -> Result<Self, String> {
        if !binary.is_file() {
            return Err(format!("no llama-server at {}", binary.display()));
        }

        if !model.is_file() {
            return Err(format!("no model file at {}", model.display()));
        }

        let stdout = log_file(log)?;
        let stderr = log_file(&log)?;

        let child = Command::new(binary)
            .arg("--model")
            .arg(model)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("--ctx-size")
            .arg(profile.ctx.to_string())
            .arg("--alias")
            .arg(alias)
            .args(["--gpu-layers", profile.gpu_layers])
            .args([
                "--flash-attn",
                if profile.flash_attn { "on" } else { "off" },
            ])
            .args(["--cache-type-k", profile.kv_type])
            .args(["--cache-type-v", profile.kv_type])
            .arg("--jinja")
            .args(lora_args(loras, lora_dir))
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .map_err(|err| format!("could not start {}: {err}", binary.display()))?;

        Ok(Self {
            child,
            base_url: format!("http://127.0.0.1:{port}"),
            exposed_port: port,
            log_file: log.to_path_buf(),
        })
    }

    pub async fn wait_until_ready(&mut self) -> Result<(), String> {
        let url = format!("{}{}", self.base_url(), READY_PATH);
        let child = &mut self.child;

        let outcome = util::wait_until_ready(&url, READY_POLL, READY_TIMEOUT, LLAMA_LOG, || {
            matches!(child.try_wait(), Ok(None))
        })
        .await;

        if let Err(err) = &outcome {
            log::error!("{err}");
            if let Some(words) = util::tail(&self.log_file, 12) {
                log::error!("{} last words:\n{words}", self.log_file.display());
            }
        }

        outcome
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for LlamaServer {
    fn drop(&mut self) {
        self.stop();
    }
}

impl std::fmt::Debug for LlamaServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlamaServer")
            .field("port", &self.exposed_port)
            .finish_non_exhaustive()
    }
}

fn lora_args(loras: &[Lora], lora_dir: &Path) -> Vec<String> {
    let scaled: Vec<String> = loras
        .iter()
        .map(|lora| format!("{}:{}", lora_dir.join(&lora.name).display(), lora.scale))
        .collect();

    if scaled.is_empty() {
        return Vec::new();
    }

    log::info!("Using LoRA models: {}", scaled.join(","));
    vec!["--lora-scaled".to_string(), scaled.join(",")]
}

/// The log belongs next to the binary, so a test run with a fake server never
/// writes into the real installation.
#[cfg(test)]
mod test {
    use super::{CHAT_PORT, LlamaServer};
    use crate::core::domain::lora::Lora;
    use crate::config::runtime_paths::RuntimePaths;
    use crate::provision::llama::llama_server::{EngineProfile, PORT_SEARCH_LIMIT};
    use crate::provision::util;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = NEXT.fetch_add(1, Ordering::Relaxed);

        std::env::temp_dir().join(format!("lv-server-{name}-{}-{stamp}", std::process::id()))
    }

    /// Written beside the target and renamed, so an exec never sees an inode still open for write.

    /// Spawning a script can hit ETXTBSY on a busy filesystem; retry instead of failing the test.
    fn spawn_for_test(
        binary: &Path,
        model: &Path,
        alias: &str,
        port: u16,
        profile: &EngineProfile,
        loras: &[Lora],
    ) -> Result<LlamaServer, String> {
        let log = binary
            .parent()
            .expect("binary parent")
            .join("llama-server.log");

        for attempt in 0..5 {
            match LlamaServer::spawn_at(
                binary,
                model,
                alias,
                port,
                profile,
                loras,
                &RuntimePaths::default().llama_loras_dir(),
                &log,
            ) {
                Err(err) if err.contains("Text file busy") && attempt < 4 => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                result => return result,
            }
        }

        unreachable!("the loop returns on the last attempt")
    }

    #[cfg(unix)]
    fn install_script(path: &Path, script: &[u8]) {
        use std::os::unix::fs::PermissionsExt;

        let staging = path.with_extension("staged");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        std::fs::write(&staging, script).expect("write");
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        std::fs::rename(&staging, path).expect("install");
    }

    #[cfg(unix)]
    fn fake_server(path: &Path) {
        install_script(path, b"#!/bin/sh\nexec sleep 30\n");
    }

    /// Same stand-in, but it spills the arguments it was given into `argv`.
    #[cfg(unix)]
    fn recording_server(path: &Path, argv: &Path) {
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nexec sleep 30\n",
            argv.display()
        );
        install_script(path, script.as_bytes());
    }

    /// The child writes the file itself, so reading it needs to wait for the shell.
    #[cfg(unix)]
    fn wait_for_argv(argv: &Path) -> Vec<String> {
        for _ in 0..100 {
            if let Ok(text) = std::fs::read_to_string(argv)
                && !text.is_empty()
            {
                return text.lines().map(str::to_string).collect();
            }

            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        panic!("the fake server never recorded its arguments");
    }

    #[test]
    fn spawn_reports_a_missing_binary() {
        // given a model but nothing built yet
        let base = scratch("missing-bin");
        std::fs::create_dir_all(&base).expect("dirs");
        let model = base.join("model.gguf");
        std::fs::write(&model, b"GGUF").expect("write");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");

        // when
        let result = spawn_for_test(
            &base.join("llama-server"),
            &model,
            "test-model",
            port,
            &EngineProfile::chat(),
            &[],
        );

        // then
        let err = result.err().expect("should refuse");
        assert!(err.contains("llama-server"), "error should name it: {err}");

        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn spawn_refuses_a_missing_model() {
        // given a binary but no weights
        let base = scratch("missing-model");
        let binary = base.join("llama-server");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");
        fake_server(&binary);

        // when
        let result = spawn_for_test(
            &binary,
            &base.join("model.gguf"),
            "test-model",
            port,
            &EngineProfile::chat(),
            &[],
        );

        // then
        let err = result.err().expect("should refuse");
        assert!(err.contains("model"), "error should name it: {err}");

        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn spawn_runs_and_stop_kills_the_child() {
        // given a binary that stays alive like a server would
        let base = scratch("lifecycle");
        let binary = base.join("llama-server");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");
        fake_server(&binary);

        let model = base.join("model.gguf");
        std::fs::write(&model, b"GGUF").expect("write");

        // when
        let mut server = spawn_for_test(
            &binary,
            &model,
            "test-model",
            port,
            &EngineProfile::chat(),
            &[],
        )
        .expect("spawn");

        // then it is up, on a port of its own
        assert!(server.is_running(), "child should be alive");
        assert!(
            server.base_url().starts_with("http://127.0.0.1:1143"),
            "unexpected base url: {}",
            server.base_url()
        );

        // when
        server.stop();

        // then
        assert!(!server.is_running(), "child should be dead");

        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn spawn_hands_the_engine_its_offload_and_cache_flags() {
        // given a binary that reports what it was called with
        let base = scratch("flags");
        let binary = base.join("llama-server");
        let argv = base.join("argv.txt");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");
        recording_server(&binary, &argv);

        let model = base.join("model.gguf");
        std::fs::write(&model, b"GGUF").expect("write");

        // when
        let mut server = spawn_for_test(
            &binary,
            &model,
            "test-model",
            port,
            &EngineProfile::chat(),
            &[],
        )
        .expect("spawn");
        let recorded = wait_for_argv(&argv);

        // then the model, context and alias survive the refactor
        assert!(recorded.iter().any(|arg| arg == "8192"), "{recorded:?}");
        assert!(
            recorded.iter().any(|arg| arg == "test-model"),
            "{recorded:?}"
        );

        // and the GPU offload, Flash Attention, quantised cache and jinja are set
        assert_pair(&recorded, "--gpu-layers", "auto");
        assert_pair(&recorded, "--flash-attn", "on");
        assert_pair(&recorded, "--cache-type-k", "q8_0");
        assert_pair(&recorded, "--cache-type-v", "q8_0");
        assert!(recorded.iter().any(|arg| arg == "--jinja"), "{recorded:?}");

        // when
        server.stop();

        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn spawn_keeps_the_memory_profile_to_a_small_gpu_slice() {
        // given a binary that reports what it was called with
        let base = scratch("memory-flags");
        let binary = base.join("llama-server");
        let argv = base.join("argv.txt");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");
        recording_server(&binary, &argv);

        let model = base.join("model.gguf");
        std::fs::write(&model, b"GGUF").expect("write");

        // when the distiller profile is used
        let mut server = spawn_for_test(
            &binary,
            &model,
            "distiller",
            port,
            &EngineProfile::memory(),
            &[],
        )
        .expect("spawn");
        let recorded = wait_for_argv(&argv);

        // then only a couple of layers ride the GPU, so chat keeps the rest
        assert_pair(&recorded, "--gpu-layers", "2");

        // and the quantised cache comes with Flash Attention on
        assert_pair(&recorded, "--flash-attn", "on");
        assert_pair(&recorded, "--cache-type-k", "q8_0");
        assert_pair(&recorded, "--cache-type-v", "q8_0");
        assert!(recorded.iter().any(|arg| arg == "8192"), "{recorded:?}");

        // when
        server.stop();

        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn spawn_applies_each_adapter_at_its_saved_scale() {
        // given a binary that reports what it was called with
        let base = scratch("loras");
        let binary = base.join("llama-server");
        let argv = base.join("argv.txt");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");
        recording_server(&binary, &argv);

        let model = base.join("model.gguf");
        std::fs::write(&model, b"GGUF").expect("write");
        let loras = [Lora::text("tide-voice.gguf", 0.8)];

        // when
        let mut server = spawn_for_test(
            &binary,
            &model,
            "test-model",
            port,
            &EngineProfile::chat(),
            &loras,
        )
        .expect("spawn");
        let recorded = wait_for_argv(&argv);

        // then the adapter is applied at the strength it was saved with
        assert_pair(
            &recorded,
            "--lora-scaled",
            &format!(
                "{}:0.8",
                RuntimePaths::default()
                    .llama_loras_dir()
                    .join("tide-voice.gguf")
                    .display()
            ),
        );
        assert!(
            !recorded
                .iter()
                .any(|arg| arg == "--lora-init-without-apply"),
            "{recorded:?}"
        );

        // when
        server.stop();

        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_server_that_dies_is_reported_without_waiting_out_the_timeout() {
        // given a stand-in that exits instead of ever answering
        let base = scratch("dies-early");
        std::fs::create_dir_all(&base).expect("dirs");
        let model = base.join("model.gguf");
        std::fs::write(&model, b"GGUF").expect("write");
        let binary = base.join("llama-server");
        install_script(&binary, b"#!/bin/sh\nexit 1\n");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");
        let mut server = spawn_for_test(
            &binary,
            &model,
            "test-model",
            port,
            &EngineProfile::chat(),
            &[],
        )
        .expect("spawn");

        // when readiness is awaited
        let started = std::time::Instant::now();
        let err = server
            .wait_until_ready()
            .await
            .expect_err("a dead child never becomes ready");

        // then the log is named, and the wait gave up long before the timeout
        assert!(
            err.contains(super::LLAMA_LOG),
            "error should name the log: {err}"
        );
        assert!(
            started.elapsed() < super::READY_TIMEOUT / 2,
            "waited {:?} on a child that was already gone",
            started.elapsed()
        );

        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    fn assert_pair(argv: &[String], flag: &str, value: &str) {
        let at = argv
            .iter()
            .position(|arg| arg == flag)
            .unwrap_or_else(|| panic!("missing {flag} in {argv:?}"));

        assert_eq!(
            argv.get(at + 1).map(String::as_str),
            Some(value),
            "{flag} should be followed by {value}: {argv:?}"
        );
    }
}
