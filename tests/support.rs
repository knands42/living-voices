use living_voices::config::{Config, ConfigHandle, ImageModel, Settings, TextModel};

pub fn cast_config(cast: TextModel) -> ConfigHandle {
    text_config(cast, TextModel::default())
}

pub fn memory_config(memory: TextModel) -> ConfigHandle {
    text_config(TextModel::default(), memory)
}

pub fn text_config(cast: TextModel, memory: TextModel) -> ConfigHandle {
    let mut settings = Settings::default();
    settings.models.cast = cast;
    settings.models.memory = memory;

    ConfigHandle::new(Config {
        settings,
        ..Config::default()
    })
}

pub fn image_config(image: ImageModel) -> ConfigHandle {
    let mut settings = Settings::default();
    settings.models.image = image;

    ConfigHandle::new(Config {
        settings,
        ..Config::default()
    })
}

pub fn narrator_config(mut narrator: TextModel) -> ConfigHandle {
    narrator.enabled = true;

    let mut settings = Settings::default();
    settings.models.cast = narrator.clone();
    settings.models.narrator = narrator;

    ConfigHandle::new(Config {
        settings,
        ..Config::default()
    })
}
