use crate::build_paths;
use std::path::PathBuf;

use living_voices::provision::comfy::layout::{comfy_dir, comfy_python};
use living_voices::provision::fetch;

use super::helper::{archive_dir, create_dir_all, extract_tar_gz, remove_dir_all, sha256};
use crate::chain::{Base, Link, Step, StepFuture};
use crate::progress::Progress;

const PYTHON_VERSION: &str = "3.12.16";
const PYTHON_RELEASE: &str = "20261026";

#[cfg(windows)]
const PYTHON_ARCH: &str = "x86_64-pc-windows-msvc";
#[cfg(not(windows))]
const PYTHON_ARCH: &str = "x86_64-unknown-linux-gnu";

#[cfg(windows)]
const PYTHON_SHA256: &str = "1f2ab53880fc67ea323398c6388e05af28addc99a8e389209f08a51fdff4b149";
#[cfg(not(windows))]
const PYTHON_SHA256: &str = "ce4f6d0a6cfdb3bed6e44c2f9affd85943c76a42e25ad3a259002f31d6fb8a20";

pub struct FetchPythonStep {
    base: Base,
}

impl FetchPythonStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for FetchPythonStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "python"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::fetch_python().await })
    }
}

impl FetchPythonStep {
    async fn fetch_python() -> Result<(), String> {
        let python = comfy_python(&build_paths());
        if python.is_file() {
            println!("interpreter: {} (cached)", python.display());
            return Ok(());
        }

        let asset = python_asset();
        let tarball = python_tarball(&asset);

        if !tarball.is_file() {
            if let Some(parent) = tarball.parent() {
                create_dir_all(parent)?;
            }

            let url = python_url(&asset);
            println!("downloading {url}");
            let mut progress = Progress::default();
            fetch::to_file(&url, &tarball, |file, written, total| {
                progress.report(&file, written, total)
            })
            .await?;
            progress.finish();
        }

        let expected = crate::env_or("COMFY_PYTHON_SHA256", PYTHON_SHA256);
        let digest = sha256(&tarball)?;
        if digest != expected {
            return Err(format!(
                "{} hashes to {digest}, expected {expected}",
                tarball.display()
            ));
        }

        remove_dir_all(&comfy_dir(&build_paths()).join("python"))?;
        extract_tar_gz(&tarball, &comfy_dir(&build_paths()))?;

        if !python.is_file() {
            return Err(format!(
                "{} did not unpack {}",
                tarball.display(),
                python.display()
            ));
        }

        println!("interpreter: {}", python.display());
        Ok(())
    }
}

fn python_asset() -> String {
    format!(
        "cpython-{}+{}-{}-install_only_stripped.tar.gz",
        crate::env_or("COMFY_PYTHON_VERSION", PYTHON_VERSION),
        crate::env_or("COMFY_PYTHON_RELEASE", PYTHON_RELEASE),
        crate::env_or("COMFY_ARCH", PYTHON_ARCH),
    )
}

fn python_url(asset: &str) -> String {
    match std::env::var("COMFY_PYTHON_URL") {
        Ok(url) => url,
        Err(_) => format!(
            "https://github.com/astral-sh/python-build-standalone/releases/download/{}/{asset}",
            crate::env_or("COMFY_PYTHON_RELEASE", PYTHON_RELEASE)
        ),
    }
}

fn python_tarball(asset: &str) -> PathBuf {
    archive_dir().join(asset)
}
