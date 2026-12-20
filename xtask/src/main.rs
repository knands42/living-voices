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

pub(crate) fn build_paths() -> living_voices::config::runtime_paths::RuntimePaths {
    living_voices::config::runtime_paths::RuntimePaths::at(
        living_voices::config::runtime_paths::repo_root(),
    )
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

  release          build the app-only package (AppImage on Linux, installer on Windows)
  manifest [dir]   write dist/release-manifest.json from dist plus extra asset dirs
  release-file <kind> [variant] [backend]
                   print a standard engine release asset filename (text or media)
  path <name>      print a runtime path (text-engine, media-engine, comfy-output, comfy-models, comfy-bundle, llama-server)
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
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let task = raw.first().map(String::as_str).unwrap_or_default();
    let step = raw.get(1).map(String::as_str);
    let rest: &[String] = if raw.len() > 1 { &raw[1..] } else { &[] };

    match task {
        "llama" => llama_step(step.unwrap_or("install")).await,
        "comfy" => comfy_step(step.unwrap_or("bundle")).await,
        "release" | "appimage" => release_step(step.unwrap_or("build")).await,
        "manifest" => manifest_step(rest),
        "release-file" => release_file_step(
            step.ok_or_else(|| format!("missing release file kind\n\n{USAGE}"))?,
            raw.get(2).map(String::as_str),
            raw.get(3).map(String::as_str),
        ),
        "path" => path_step(step.ok_or_else(|| format!("missing path name\n\n{USAGE}"))?),
        "help" | "-h" | "--help" | "" => {
            print!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("unknown task `{task}`\n\n{USAGE}")),
    }
}

fn manifest_step(extra_dirs: &[String]) -> Result<(), String> {
    let output_dir = release::dist_dir();
    let mut manifest = living_voices::provision::manifest::ReleaseManifest::current();
    manifest.collect_dir(&output_dir)?;
    for dir in extra_dirs {
        manifest.collect_dir(std::path::Path::new(dir))?;
    }

    let path = manifest.write(&output_dir)?;
    println!("manifest: {}", path.display());
    Ok(())
}

fn path_step(name: &str) -> Result<(), String> {
    use living_voices::provision::comfy::layout::comfy_bundle;
    use living_voices::provision::llama::layout::llama_server_install_path;

    let paths = build_paths();
    let path = match name {
        "text-engine" => paths.text_engine_dir(),
        "text-models" => paths.llama_models_dir(),
        "llama-server" => llama_server_install_path(&paths),
        "media-engine" => paths.media_engine_dir(),
        "comfy-output" => paths.comfy_output_dir(),
        "comfy-models" => paths.comfy_models_dir(),
        "comfy-bundle" => comfy_bundle(&paths),
        other => {
            return Err(format!(
                "unknown path `{other}`; expected text-engine, text-models, llama-server, media-engine, comfy-output, comfy-models or comfy-bundle"
            ));
        }
    };

    println!("{}", path.display());
    Ok(())
}

fn release_file_step(
    kind: &str,
    variant: Option<&str>,
    backend: Option<&str>,
) -> Result<(), String> {
    use living_voices::config::release_files::{
        DEFAULT_TEXT_ENGINE_BACKEND, DEFAULT_TEXT_ENGINE_VARIANT, media_engine_release_file,
        text_engine_release_file,
    };

    let name = match kind {
        "text" => text_engine_release_file(
            variant.unwrap_or(DEFAULT_TEXT_ENGINE_VARIANT),
            backend.unwrap_or(DEFAULT_TEXT_ENGINE_BACKEND),
        ),
        "media" => media_engine_release_file(std::env::consts::OS),
        other => {
            return Err(format!(
                "unknown release file kind `{other}`; expected text or media"
            ));
        }
    };

    println!("{name}");
    Ok(())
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
