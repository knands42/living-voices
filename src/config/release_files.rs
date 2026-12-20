// TODO: Use this struct as a centralized place to get the starndard release files names (used both for provision and for getting rolling-release updates)
#[derive(Debug, Default, Clone)]
pub struct ReleaseFiles {
    pub text_engine_release_file: String,
    pub media_engine_release_file: String,
    pub adapters: &'static [&'static str],
}
