use living_voices::config::runtime_paths::RuntimePaths;
use living_voices::config::{
    Config, ConfigHandle, ImageModel, ReleaseFiles, Settings, TextModel, TextRole,
};
use living_voices::provision::manifest::Component;

fn blank_config() -> Config {
    Config::default()
}

#[test]
fn text_endpoints_route_chat_and_memory_separately() {
    // given a config that still holds the fallback endpoints
    let config = blank_config();
    assert_eq!(
        config.settings.models.cast.base_url,
        "http://localhost:11434/v1"
    );
    assert_eq!(
        config.settings.models.memory.base_url,
        "http://localhost:11434/v1"
    );

    // when pointed at two engines, trailing slashes included
    let handle = ConfigHandle::new(config);
    handle.set_text_endpoints("http://127.0.0.1:11435/", "http://127.0.0.1:11436/");
    let settings = handle.settings();

    // then chat and memory keep their own OpenAI surface
    assert_eq!(settings.models.cast.base_url, "http://127.0.0.1:11435/v1");
    assert_eq!(settings.models.memory.base_url, "http://127.0.0.1:11436/v1");
    assert_eq!(settings.models.image.base_url, "http://localhost:8188");
}

#[test]
fn text_endpoints_keep_every_other_text_setting() {
    // given a config with a tuned memory model
    let mut config = blank_config();
    config.settings.models.memory.model = "distiller".to_string();
    config.settings.models.memory.temperature = 0.1;

    // when
    let handle = ConfigHandle::new(config);
    handle.set_text_endpoints("http://127.0.0.1:11435", "http://127.0.0.1:11436");
    let settings = handle.settings();

    // then only the endpoint moved
    assert_eq!(settings.models.memory.model, "distiller");
    assert_eq!(settings.models.memory.temperature, 0.1);
}

#[test]
fn the_code_defaults_still_ask_the_gate() {
    // given the defaults the binary ships, with no file behind them
    // when
    let config = blank_config();

    // then
    assert!(config.needs_setup());
    assert!(config.settings.models.image.enabled);
    assert!(!config.settings.models.narrator.enabled);
}

#[test]
fn the_gate_answer_is_written_into_config_toml() {
    // given a config file in a scratch directory
    let dir = std::env::temp_dir().join(format!("lv_config_{}", uuid::Uuid::new_v4()));
    let mut config = blank_config();
    config.config_file = dir.join("config.toml");
    assert!(config.needs_setup());

    // when the player turns the narrator engine on and the media engine off
    config
        .set_custom_config(true, false)
        .expect("write config.toml");

    let written = std::fs::read_to_string(dir.join("config.toml")).expect("read config.toml");
    let reloaded: Settings = toml::from_str(&written).expect("parse config.toml");
    std::fs::remove_dir_all(&dir).expect("clean up");

    // then each answer is a setting in that one file, not a second config
    assert!(reloaded.models.narrator.enabled);
    assert!(!reloaded.models.image.enabled);
    assert!(reloaded.setup.prompted_gate);

    // and the running config agrees with it
    assert!(config.settings.models.narrator.enabled);
    assert!(!config.settings.models.image.enabled);
    assert!(!config.needs_setup());
}

#[cfg(debug_assertions)]
#[test]
fn a_local_config_overrides_only_the_keys_it_sets() {
    // given a base config and a local file that changes one key
    let dir = std::env::temp_dir().join(format!("lv_config_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create dir");
    let base = dir.join("config.toml");
    let local = dir.join("config-local.toml");
    std::fs::write(
        &base,
        "[models.cast]\nmodel = \"base-model\"\ntemperature = 0.5\n",
    )
    .expect("write base");
    std::fs::write(&local, "[models.cast]\ntemperature = 0.9\n").expect("write local");

    // when the local layer is applied on top
    let settings = Settings::load_with_override(&base, &local);
    std::fs::remove_dir_all(&dir).expect("clean up");

    // then the local key wins and every untouched base key survives
    assert_eq!(settings.models.cast.temperature, 0.9);
    assert_eq!(settings.models.cast.model, "base-model");
}

#[cfg(debug_assertions)]
#[test]
fn an_invalid_local_config_leaves_the_base_config_untouched() {
    // given a local file whose value has the wrong type
    let dir = std::env::temp_dir().join(format!("lv_config_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create dir");
    let base = dir.join("config.toml");
    let local = dir.join("config-local.toml");
    std::fs::write(
        &base,
        "[models.cast]\nmodel = \"base-model\"\ntemperature = 0.5\n",
    )
    .expect("write base");
    std::fs::write(&local, "[models.cast]\ntemperature = \"hot\"\n").expect("write local");

    // when the local layer is applied on top
    let settings = Settings::load_with_override(&base, &local);
    std::fs::remove_dir_all(&dir).expect("clean up");

    // then the broken layer is dropped and the base still holds
    assert_eq!(settings.models.cast.temperature, 0.5);
    assert_eq!(settings.models.cast.model, "base-model");
}

#[test]
fn a_published_endpoint_reaches_every_holder() {
    // given a handle that more than one holder cloned while the fallback still stood
    let handle = ConfigHandle::new(blank_config());
    let chat_handler = handle.clone();
    let narrator_role = handle.clone();
    assert_eq!(
        chat_handler.cast().base_url,
        "http://localhost:11434/v1",
        "a holder starts on the fallback endpoint"
    );
    assert_eq!(
        narrator_role.narrator().base_url,
        "http://localhost:11434/v1",
        "a role with no weights of its own rides the cast engine"
    );

    // when the spawned engine publishes the ports it actually bound
    handle.set_text_endpoints("http://127.0.0.1:11435/", "http://127.0.0.1:11436/");
    handle.set_narrator_endpoint("http://127.0.0.1:11437/");

    // then every holder reads the new endpoint on its next call, not its next rebuild
    assert_eq!(chat_handler.cast().base_url, "http://127.0.0.1:11435/v1");
    assert_eq!(chat_handler.persona().base_url, "http://127.0.0.1:11435/v1");
    assert_eq!(chat_handler.memory().base_url, "http://127.0.0.1:11436/v1");
    assert_eq!(
        chat_handler.narrator().base_url,
        "http://127.0.0.1:11435/v1"
    );

    // and a narrator given its own weights answers from its own engine
    let mut split = blank_config();
    split.settings.models.narrator.enabled = true;
    split.settings.setup.prompted_gate = true;
    let split = ConfigHandle::new(split);
    split.set_text_endpoints("http://127.0.0.1:11435/", "http://127.0.0.1:11436/");
    split.set_narrator_endpoint("http://127.0.0.1:11437/");

    // then this build, which ships the role the cast weights, keeps it on the cast
    // engine and still gives it the temperature written for the narrating eyes
    assert!(!split.runs_narrator_engine());
    assert_eq!(split.narrator().base_url, "http://127.0.0.1:11435/v1");
    assert_eq!(split.narrator().temperature, 0.7);
    assert_eq!(split.cast().base_url, "http://127.0.0.1:11435/v1");
}

#[test]
fn a_solo_adventure_answers_with_the_persona_voice() {
    // given a cast model and a persona model sampled differently, on one engine
    let mut config = blank_config();
    config.settings.models.cast.model = "cast-weights".to_string();
    config.settings.models.cast.temperature = 0.85;
    config.settings.models.persona.model = "persona-weights".to_string();
    config.settings.models.persona.temperature = 0.9;
    let handle = ConfigHandle::new(config);
    handle.set_chat_endpoint("http://localhost:11435/");

    // then a populated adventure samples with the cast model
    assert_eq!(handle.text_role(), TextRole::Cast);
    assert_eq!(handle.text().model, "cast-weights");
    assert_eq!(handle.text().temperature, 0.85);

    // when a solo adventure opens, the same engine serves the persona voice
    handle.set_text_role(TextRole::Persona);
    assert_eq!(handle.text().model, "persona-weights");
    assert_eq!(handle.text().temperature, 0.9);
    assert_eq!(
        handle.text().base_url,
        "http://localhost:11435/v1",
        "one engine, whichever role is on it"
    );

    // and a narrator without weights of its own follows the role that is on it
    assert_eq!(handle.narrator().model, "persona-weights");
    assert_eq!(handle.narrator().temperature, 0.7);
}

#[test]
fn a_spawned_endpoint_is_published_without_touching_the_file() {
    // given a handle backed by a config file, and a holder taken before the spawn
    let dir = std::env::temp_dir().join(format!("lv_config_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create dir");
    let mut config = blank_config();
    config.config_dir = dir.clone();
    config.config_file = dir.join("config.toml");
    std::fs::write(&config.config_file, "").expect("write");
    let handle = ConfigHandle::new(config);
    let holder = handle.clone();

    // when a spawned server publishes the ports it bound
    handle.set_chat_endpoint("http://127.0.0.1:11437/");
    handle.set_memory_endpoint("http://127.0.0.1:11438/");

    // then every holder sees them, and the file keeps the fallback: the port is
    // searched again on the next launch, so persisting it would point at a dead one
    assert_eq!(holder.cast().base_url, "http://127.0.0.1:11437/v1");
    assert_eq!(holder.memory().base_url, "http://127.0.0.1:11438/v1");
    assert_eq!(
        std::fs::read_to_string(&handle.config_file()).expect("read"),
        ""
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn engine_data_lives_in_stable_home_directories() {
    // given a writable root
    let root = std::env::temp_dir().join(format!("lv_paths_{}", uuid::Uuid::new_v4()));
    let paths = RuntimePaths::at(&root);

    // then model and adapter data sit outside versioned engine components
    assert_eq!(paths.llama_models_dir(), root.join("llama/models"));
    assert_eq!(paths.llama_loras_dir(), root.join("llama/loras"));
    assert_eq!(paths.comfy_models_dir(), root.join("comfyui/models"));
    assert_eq!(paths.comfy_loras_dir(), root.join("comfyui/models/loras"));
    assert_eq!(paths.comfy_output_dir(), root.join("comfyui/output"));

    // while the engine binaries stay under the replaceable engine store
    assert!(paths.text_engine_dir().starts_with(root.join("engines")));
    assert!(paths.media_engine_dir().starts_with(root.join("engines")));
}

#[test]
fn release_files_expose_the_standard_provision_and_update_names() {
    // given the default release file names
    let files = ReleaseFiles::default();

    // then the updater and provisioning resolve the same media bundle
    assert_eq!(
        files.media_engine_release_file,
        living_voices::provision::comfy::layout::comfy_bundle_name()
    );

    // and the text asset follows the platform release convention
    assert!(files.text_engine_release_file.starts_with("llama-server-"));
    assert!(
        files
            .text_engine_release_file
            .contains(std::env::consts::OS)
    );
    assert_eq!(
        files.adapters,
        living_voices::provision::llama::layout::PROVIDED_ADAPTERS
    );
}

#[test]
fn adapters_live_in_their_stable_loras_dir_and_the_dir_is_created() {
    // given an isolated writable root
    let root = std::env::temp_dir().join(format!("lv_loras_{}", uuid::Uuid::new_v4()));
    let paths = RuntimePaths::at(&root);

    // when each model resolves its adapter directory
    let image = ImageModel::loras_dir(&paths);
    let text = TextModel::loras_dir(&paths);

    // then each lands under the stable model root and exists for the next copy
    assert_eq!(image, paths.comfy_loras_dir());
    assert_eq!(image, root.join("comfyui/models/loras"));
    assert!(image.is_dir(), "{image:?}");
    assert_eq!(text, paths.llama_loras_dir());
    assert_eq!(text, root.join("llama/loras"));
    assert!(text.is_dir(), "{text:?}");

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn legacy_engine_models_move_into_the_stable_directories() {
    // given models and adapters left inside installed engine component dirs
    let root = std::env::temp_dir().join(format!("lv_adopt_{}", uuid::Uuid::new_v4()));
    let paths = RuntimePaths::at(&root);
    let store = paths.engine_store();
    let old_llama_models = store.component_dir(Component::Text).join("models");
    let old_llama_loras = store.component_dir(Component::Text).join("loras");
    let old_comfy_models = store.component_dir(Component::Media).join("models");
    std::fs::create_dir_all(&old_llama_models).expect("llama models dir");
    std::fs::create_dir_all(&old_llama_loras).expect("llama loras dir");
    std::fs::create_dir_all(&old_comfy_models).expect("comfy models dir");
    std::fs::write(old_llama_models.join("cast.gguf"), b"cast").expect("write cast");
    std::fs::write(old_llama_loras.join("voice.gguf"), b"voice").expect("write voice");
    std::fs::write(old_comfy_models.join("flux.safetensors"), b"flux").expect("write flux");

    // when adopted on startup
    paths.adopt_legacy_models().expect("adopt legacy models");

    // then existing files are available under the stable roots
    assert_eq!(
        std::fs::read(paths.llama_models_dir().join("cast.gguf")).expect("read cast"),
        b"cast"
    );
    assert_eq!(
        std::fs::read(paths.llama_loras_dir().join("voice.gguf")).expect("read voice"),
        b"voice"
    );
    assert_eq!(
        std::fs::read(paths.comfy_models_dir().join("flux.safetensors")).expect("read flux"),
        b"flux"
    );

    std::fs::remove_dir_all(&root).ok();
}
