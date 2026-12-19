use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use iced::widget::image::Handle;

static LOGO: OnceLock<Handle> = OnceLock::new();

/// The release mark, embedded so a shipped build needs no asset directory.
pub fn logo() -> Handle {
    LOGO.get_or_init(|| {
        Handle::from_bytes(include_bytes!("../../assets/living-voices.png").to_vec())
    })
    .clone()
}
