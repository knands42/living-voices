use super::helper::{build_dir, built_server, remove_dir_all, source_dir};
use crate::chain::{Base, Link, Step, StepFuture};
use crate::cmd;
use std::fs;
use std::path::Path;
use std::process::Command;

const DEFAULT_CUDA_ARCHITECTURES: &str = "75;80;86;89;90;120;121";

const CMAKE_FLAGS: &[&str] = &[
    "-DBUILD_SHARED_LIBS=OFF",
    "-DGGML_VULKAN=ON",
    "-DGGML_NATIVE=ON",
    "-DLLAMA_BUILD_TESTS=OFF",
    "-DLLAMA_BUILD_EXAMPLES=OFF",
    "-DLLAMA_BUILD_UI=OFF",
    "-DLLAMA_USE_PREBUILT_UI=OFF",
];

pub struct BuildStep {
    base: Base,
}

impl BuildStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for BuildStep {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn name(&self) -> &'static str {
        "build"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { self.build() })
    }
}

impl BuildStep {
    fn build(&self) -> Result<(), String> {
        let source = source_dir();
        if !source.join("CMakeLists.txt").is_file() {
            return Err(format!(
                "{} holds no CMakeLists.txt, run `cargo xtask llama extract` first",
                source.display()
            ));
        }

        clear_ui_cache()?;

        cmd::run(
            Command::new("cmake")
                .arg("-B")
                .arg(build_dir())
                .arg("-S")
                .arg(&source)
                .args(cmake_flags()?),
            "cmake configure",
        )?;

        cmd::run(
            Command::new("cmake")
                .arg("--build")
                .arg(build_dir())
                .arg("--config")
                .arg("Release")
                .arg("-j")
                .arg(jobs())
                .arg("--target")
                .arg("llama-server"),
            "cmake build",
        )?;

        let server = built_server();
        if !server.is_file() {
            return Err(format!("cmake did not produce {}", server.display()));
        }

        println!("engine: {}", server.display());
        Ok(())
    }
}

fn remove_file(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("could not remove {}: {err}", path.display())),
    }
}

fn cmake_flags() -> Result<Vec<String>, String> {
    if let Ok(flags) = std::env::var("LLAMA_CMAKE_FLAGS") {
        return Ok(flags.split_whitespace().map(str::to_string).collect());
    }

    let backend = crate::env_or("LLAMA_BACKEND", "vulkan");
    let native = crate::env_or("LLAMA_NATIVE", "ON");
    let mut flags: Vec<String> = CMAKE_FLAGS
        .iter()
        .map(|flag| match *flag {
            "-DGGML_NATIVE=ON" => format!("-DGGML_NATIVE={native}"),
            other => other.to_string(),
        })
        .collect();

    match backend.as_str() {
        "vulkan" => {}
        "cuda" => {
            flags.retain(|flag| flag != "-DGGML_VULKAN=ON");
            flags.push("-DGGML_VULKAN=OFF".to_string());
            flags.push("-DGGML_CUDA=ON".to_string());
            let architectures =
                crate::env_or("LLAMA_CUDA_ARCHITECTURES", DEFAULT_CUDA_ARCHITECTURES);
            flags.push(format!("-DCMAKE_CUDA_ARCHITECTURES={architectures}"));
        }
        other => {
            return Err(format!(
                "unknown LLAMA_BACKEND `{other}`; expected `vulkan` or `cuda`"
            ));
        }
    }

    Ok(flags)
}

fn clear_ui_cache() -> Result<(), String> {
    let ui = build_dir().join("tools").join("ui");
    remove_dir_all(&ui.join("dist"))?;
    remove_file(&ui.join(".ui-stamp"))
}

fn jobs() -> String {
    std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(4)
        .to_string()
}
