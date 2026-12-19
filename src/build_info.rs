use crate::backend::persistence::migrator::schema_version;

#[derive(Debug, Clone, Copy)]
pub struct BuildInfo {
    pub app_version: &'static str,
    pub schema_version: i64,
}

impl BuildInfo {
    pub fn current() -> Self {
        Self {
            app_version: env!("CARGO_PKG_VERSION"),
            schema_version: schema_version(),
        }
    }

    pub fn log(&self) {
        log::info!(
            "Living Voices {} (schema {})",
            self.app_version,
            self.schema_version
        );
    }
}
