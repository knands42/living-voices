use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use living_voices::provision::llama::layout::llama_server_binary;
use crate::cmd;
use crate::llama_workflow::{Base, Event, Link, Step, StepFuture};
use crate::llama_workflow::helper::{build_dir, source_dir};

const CMAKE_FLAGS: &[&str] = &[
    "-DBUILD_SHARED_LIBS=OFF",
    "-DGGML_VULKAN=ON",
    "-DGGML_NATIVE=ON",
    "-DLLAMA_BUILD_TESTS=OFF",
    "-DLLAMA_BUILD_EXAMPLES=OFF",
    "-DLLAMA_BUILD_UI=OFF",
    "-DLLAMA_USE_PREBUILT_UI=OFF",
];

struct BuildStep {
    base: Base
}

impl BuildStep {
    pub fn new(next: Option<Link>) -> Self {
        Self { base: Base::new(next) }
    }
}

impl Step for BuildStep {
    fn base(&self) -> &Base { &self.base }
    fn base_mut(&mut self) -> &mut Base { &mut self.base }
    fn name(&self) -> &'static str { "build" }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move {
            self.build()
        })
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
                .args(cmake_flags()),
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

fn remove_dir_all(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("could not remove {}: {err}", dir.display())),
    }
}

fn remove_file(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("could not remove {}: {err}", path.display())),
    }
}

pub fn cmake_flags() -> Vec<String> {
    match std::env::var("LLAMA_CMAKE_FLAGS") {
        Ok(flags) => flags.split_whitespace().map(str::to_string).collect(),
        Err(_) => CMAKE_FLAGS.iter().map(|flag| flag.to_string()).collect(),
    }
}


pub fn clear_ui_cache() -> Result<(), String> {
    let ui = build_dir().join("tools").join("ui");
    remove_dir_all(&ui.join("dist"))?;
    remove_file(&ui.join(".ui-stamp"))
}

pub fn jobs() -> String {
    std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(4)
        .to_string()
}

pub fn built_server() -> PathBuf {
    let name = llama_server_binary()
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();

    let bin = build_dir().join("bin");
    let [nested, flat] = [bin.join("Release").join(&name), bin.join(&name)];
    if nested.is_file() { nested } else { flat }
}

