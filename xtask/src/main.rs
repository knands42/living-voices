use std::process::ExitCode;
use crate::llama_task::run_chain;
use crate::llama_task::{Link, build::BuildStep, extract::ExtractStep, fetch::FetchStep, install::InstallStep};

#[cfg(unix)]
mod appimage;
mod cmd;
mod comfy;
mod llama_task;
mod progress;

const USAGE: &str = "\
usage: cargo xtask <task> [step]

tasks:
  llama install    fetch, extract, build and install llama-server (default)
  llama fetch      download the llama.cpp source tarball
  llama extract    unpack it into provision/llama
  llama build      configure and build llama-server with cmake

  comfy install    fetch ComfyUI at the pinned commit, unpack python, build the venv
  comfy bundle     install first, then pack comfyui/ into provision/comfyui-<version>.tar.zst (default)

  appimage build   build the appimage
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
        "appimage" => appimage_step(step.as_deref().unwrap_or("build")).await,
        "help" | "-h" | "--help" | "" => {
            print!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("unknown task `{task}`\n\n{USAGE}")),
    }
}

type Factory = fn(Option<Link>) -> Link;

const FETCH: Factory = |next| Box::new(FetchStep::new(next));
const EXTRACT: Factory = |next| Box::new(ExtractStep::new(next));
const BUILD: Factory = |next| Box::new(BuildStep::new(next));
const INSTALL: Factory = |next| Box::new(InstallStep::new(next));

// each step takes the tail of the chain, so fold from the back
fn chain(factories: &[Factory]) -> Link {
    factories
        .iter()
        .rev()
        .fold(None, |next, make| Some(make(next)))
        .expect("a workflow has at least one step")
}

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
    match step {
        "install" => comfy::install().await,
        "bundle" => comfy::bundle().await,
        _ => Err(format!("unknown comfy step `{step}`\n\n{USAGE}")),
    }
}

#[cfg(unix)]
async fn appimage_step(step: &str) -> Result<(), String> {
    match step {
        "build" => appimage::build().await,
        _ => Err(format!("unknown appimage step `{step}`\n\n{USAGE}")),
    }
}

#[cfg(not(unix))]
async fn appimage_step(_step: &str) -> Result<(), String> {
    Err("appimage builds need a Unix host".to_string())
}

pub(crate) fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}
