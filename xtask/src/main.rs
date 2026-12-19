use crate::chain::{Factory, chain, run_chain};
use crate::provision::comfy::{
    assert_installed::AssertInstalledStep, create_venv::CreateVenvStep,
    fetch_python::FetchPythonStep, fetch_source::FetchSourceStep, pack::PackStep,
};
use crate::provision::llama::{
    build::BuildStep, extract::ExtractStep, fetch::FetchStep, install::InstallStep,
};
use std::process::ExitCode;

mod chain;
mod cmd;
mod progress;
mod provision;
mod release;

pub(crate) fn build_paths() -> living_voices::workspace::RuntimePaths {
    living_voices::workspace::RuntimePaths::at(living_voices::workspace::repo_root())
}

const USAGE: &str = "\
usage: cargo xtask <task> [step]

tasks:
  llama install    fetch, extract, build and install llama-server (default)
  llama fetch      download the llama.cpp source tarball
  llama extract    unpack it into provision/llama
  llama build      configure and build llama-server with cmake

  comfy install    fetch ComfyUI at the pinned commit, unpack python, build the venv
  comfy bundle     install first, then pack comfyui/ into provision/comfyui-<version>-<os>.tar.zst (default)

  release          build the native package (AppImage on Linux, zip + installer on Windows)
";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let task = args.next().unwrap_or_default();
    let step = args.next();

    match task.as_str() {
        "llama" => llama_step(step.as_deref().unwrap_or("install")).await,
        "comfy" => comfy_step(step.as_deref().unwrap_or("bundle")).await,
        "release" | "appimage" => release_step(step.as_deref().unwrap_or("build")).await,
        "help" | "-h" | "--help" | "" => {
            print!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("unknown task `{task}`\n\n{USAGE}")),
    }
}

const FETCH: Factory = |next| Box::new(FetchStep::new(next));
const EXTRACT: Factory = |next| Box::new(ExtractStep::new(next));
const BUILD: Factory = |next| Box::new(BuildStep::new(next));
const INSTALL: Factory = |next| Box::new(InstallStep::new(next));

const COMFY_SOURCE: Factory = |next| Box::new(FetchSourceStep::new(next));
const COMFY_PYTHON: Factory = |next| Box::new(FetchPythonStep::new(next));
const COMFY_VENV: Factory = |next| Box::new(CreateVenvStep::new(next));
const COMFY_ASSERT: Factory = |next| Box::new(AssertInstalledStep::new(next));
const COMFY_PACK: Factory = |next| Box::new(PackStep::new(next));

async fn llama_step(step: &str) -> Result<(), String> {
    let factories: &[Factory] = match step {
        "fetch" => &[FETCH],
        "extract" => &[FETCH, EXTRACT],
        "build" => &[FETCH, EXTRACT, BUILD],
        "install" => &[FETCH, EXTRACT, BUILD, INSTALL],
        _ => return Err(format!("unknown llama step `{step}`\n\n{USAGE}")),
    };

    let mut head = chain(factories);
    run_chain(head.as_mut()).await
}

async fn comfy_step(step: &str) -> Result<(), String> {
    let factories: &[Factory] = match step {
        "install" => &[COMFY_SOURCE, COMFY_PYTHON, COMFY_VENV, COMFY_ASSERT],
        "bundle" => &[
            COMFY_SOURCE,
            COMFY_PYTHON,
            COMFY_VENV,
            COMFY_ASSERT,
            COMFY_PACK,
        ],
        _ => return Err(format!("unknown comfy step `{step}`\n\n{USAGE}")),
    };

    let mut head = chain(factories);
    run_chain(head.as_mut()).await
}

#[cfg(unix)]
async fn release_step(step: &str) -> Result<(), String> {
    match step {
        "build" => release::appimage::build().await,
        _ => Err(format!("unknown release step `{step}`\n\n{USAGE}")),
    }
}

#[cfg(windows)]
async fn release_step(step: &str) -> Result<(), String> {
    match step {
        "build" => release::windows::build().await,
        _ => Err(format!("unknown release step `{step}`\n\n{USAGE}")),
    }
}

pub(crate) fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}
