use std::path::{Path, PathBuf};

use super::layout::{
    CHAT_MODEL_FILE, CHAT_MODEL_URL, MEMORY_MODEL_FILE, MEMORY_MODEL_URL, NARRATOR_MODEL_FILE,
    NARRATOR_MODEL_URL, PERSONA_MODEL_FILE, PERSONA_MODEL_URL, PROVIDED_ADAPTERS, adapter_url,
    llama_dir, llama_models_dir,
};
use crate::config::runtime_paths::RuntimePaths;
use crate::provision::fetch;

fn is_present_at(path: &Path, file: &str) -> bool {
    path.file_name().is_some_and(|name| name == file) && path.is_file()
}

/// One file already on disk is one download skipped; anything else is fetched
/// into `dir` and kept under its own name.
async fn ensure_in<F>(
    dir: PathBuf,
    file: &str,
    url: &str,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(String, u64, Option<u64>),
{
    let path = dir.join(file);

    if is_present_at(&path, file) {
        return Ok(path);
    }

    let written = fetch::to_file(url, &path, on_progress).await?;

    if !is_present_at(&path, file) {
        return Err(format!("{} downloaded {written} bytes", path.display()));
    }

    Ok(path)
}

pub async fn ensure<F>(
    paths: &RuntimePaths,
    file: &str,
    url: &str,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(String, u64, Option<u64>),
{
    ensure_in(llama_models_dir(paths), file, url, on_progress).await
}

pub async fn ensure_cast_model<F>(paths: &RuntimePaths, on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(String, u64, Option<u64>),
{
    ensure(paths, CHAT_MODEL_FILE, CHAT_MODEL_URL, on_progress).await
}

pub async fn ensure_narrator_model<F>(
    paths: &RuntimePaths,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(String, u64, Option<u64>),
{
    ensure(paths, NARRATOR_MODEL_FILE, NARRATOR_MODEL_URL, on_progress).await
}

pub async fn ensure_persona_model<F>(
    paths: &RuntimePaths,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(String, u64, Option<u64>),
{
    ensure(paths, PERSONA_MODEL_FILE, PERSONA_MODEL_URL, on_progress).await
}

pub async fn ensure_memory_model<F>(paths: &RuntimePaths, on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(String, u64, Option<u64>),
{
    ensure(paths, MEMORY_MODEL_FILE, MEMORY_MODEL_URL, on_progress).await
}

/// The voice adapters the builder offers out of the box. They come down with the
/// models because each one only fits the llama-3.1-8b base the chat engine serves.
pub async fn ensure_adapters<F>(
    paths: &RuntimePaths,
    mut on_progress: F,
) -> Result<Vec<PathBuf>, String>
where
    F: FnMut(String, u64, Option<u64>),
{
    let dir = llama_dir(paths).join("loras");
    let mut paths = Vec::with_capacity(PROVIDED_ADAPTERS.len());

    for file in PROVIDED_ADAPTERS {
        let url = adapter_url(file);
        paths.push(ensure_in(dir.clone(), file, &url, &mut on_progress).await?);
    }

    Ok(paths)
}

#[cfg(test)]
mod test {
    use super::{PROVIDED_ADAPTERS, adapter_url, ensure_in};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("lv-adapter-{name}-{}", std::process::id()))
    }

    /// A one-shot HTTP server: answers the first request with `body` and exits.
    fn serve_once(body: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");

        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });

        format!("http://{addr}/sarcasm.gguf")
    }

    #[tokio::test]
    async fn an_adapter_is_fetched_into_the_lora_dir_and_then_kept() {
        // given a one-shot server and an empty loras directory
        let dir = scratch("fetches");
        let _ = std::fs::remove_dir_all(&dir);
        let url = serve_once(b"GGUF-lora");

        // when
        let first = ensure_in(dir.clone(), "sarcasm.gguf", &url, |_, _, _| {})
            .await
            .expect("download");

        // then the adapter sits under the loras directory with the served bytes
        assert_eq!(first.parent(), Some(dir.as_path()));
        assert_eq!(std::fs::read(&first).expect("read"), b"GGUF-lora");

        // and the next setup run takes it from disk: the server is gone, so a
        // second download attempt would fail
        let again = ensure_in(dir.clone(), "sarcasm.gguf", &url, |_, _, _| {})
            .await
            .expect("cached");
        assert_eq!(again, first);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn every_provided_adapter_url_names_its_file() {
        for file in PROVIDED_ADAPTERS {
            let url = adapter_url(file);
            assert!(url.ends_with(file), "{url} does not name {file}");
        }
    }
}
