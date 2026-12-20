use crate::backend::application::helper::setup_db;
use chrono::Utc;
use living_voices::backend::application::adventure_manager::AdventureManager;
use living_voices::backend::application::document::adventure_document::{
    Document, DocumentAct, DocumentAdventure, DocumentCharacter, DocumentNarrator,
    DocumentProvenance, DocumentState, SCHEMA_VERSION,
};
use living_voices::backend::application::document::schema_exporter::SchemaExporter;
use living_voices::backend::application::document::schema_importer::SchemaImporter;
use living_voices::backend::application::engines::EnginesHandle;
use living_voices::backend::application::gallery::adventure_gallery::AdventureGallery;
use living_voices::backend::application::gallery::character_gallery::CharacterGallery;
use living_voices::backend::application::state::SharedState;
use living_voices::backend::domain::adventure::{Adventure, AdventureStatus, Provenance};
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::domain::lora::Lora;
use living_voices::backend::domain::lore::Lore;
use living_voices::backend::domain::memory::{Act, CharacterCondition, Fact, State};
use living_voices::backend::domain::message::Message;
use living_voices::backend::domain::narrator::Narrator;
use living_voices::backend::persistence::{
    act_persistence::upsert_act,
    adventure_persistence::{insert_adventure, update_adventure},
    characters_persistence::insert_character,
    fact_persistence::upsert_facts,
    lore_persistence::insert_lore,
    message_persistence::insert_messages,
    narrator_persistence::insert_default_narrator,
    state_persistence::upsert_state,
};
use living_voices::config::ConfigHandle;
use living_voices::config::runtime_paths::RuntimePaths;
use sqlx::SqlitePool;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const PORTRAIT: &str = "salt_ash/characters/mara_venn/mara_venn_portrait_0_00001_.png";
pub const BANNER: &str = "salt_ash/presentation/presentation_0_00001_.png";
pub const DOCUMENT: &str = "adventure.json";
pub const SIGNATURE: &str = "signature.json";

pub struct Fixture {
    pub adventure: Adventure,
    pub act: Act,
    pub state: State,
    pub fact: Fact,
}

pub struct Exported {
    pub package: PathBuf,
    pub export_dir: PathBuf,
    pub gallery: PathBuf,
    pub adapter: PathBuf,
    pub adapter_entry: String,
}

impl Drop for Exported {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.export_dir);
        let _ = std::fs::remove_dir_all(&self.gallery);
        let _ = std::fs::remove_file(&self.adapter);
    }
}

pub fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("living_voices_document_{name}_{}", Uuid::new_v4()))
}

pub fn fixture(adapter: &str) -> Fixture {
    // given a drafted adventure with its identity, its cast and its live state
    let id = Uuid::new_v4();
    let mut adventure = Adventure::new(
        id,
        "Salt & Ash",
        "A drowned city",
        Narrator::new(
            Uuid::new_v4(),
            id,
            "The Keeper",
            "Speak in hushed registers.",
        ),
        "tense",
        Lore::new(Uuid::new_v4(), "Salt-and-ash lore."),
        AdventureStatus::Private,
        Utc::now(),
        Utc::now(),
    )
    .with_provenance(Provenance {
        author: "Ada".to_string(),
        license: Some("CC-BY-4.0".to_string()),
    });
    adventure.tags = vec!["noir".to_string()];

    let mut mara = Character::new(
        Uuid::new_v4(),
        "Mara Venn".to_string(),
        "female".to_string(),
        id,
        "A tide-singer",
        "Raised on the tide.",
        CharacterStatus::Present,
        false,
    )
    .with_appearance("sharp jaw, salt-white hair")
    .with_appearance_current_outfit("oilskin coat");
    mara.traits = vec!["speaks in tidal registers".to_string()];
    mara.loras = vec![Lora::image(adapter, 0.8)];
    adventure.add_character(mara);

    adventure.add_character(Character::new(
        Uuid::new_v4(),
        "You".to_string(),
        "male".to_string(),
        id,
        "A dockhand",
        "",
        CharacterStatus::Present,
        true,
    ));

    let act = Act::new(id, 0, "Reach the frozen tavern");
    let state = State::new(Uuid::new_v4(), id)
        .with_day("3".to_string())
        .with_place("The harbour".to_string())
        .with_place_description("Masts frozen mid-swell.".to_string())
        .with_open_threads(vec!["the ledger".to_string()])
        .with_character_conditions(vec![CharacterCondition::new(
            "Mara Venn",
            "left hand bandaged",
        )]);
    let fact = Fact::new("Mara", "owes the harbour master");

    Fixture {
        adventure,
        act,
        state,
        fact,
    }
}

pub fn document(adapter: &str) -> Document {
    let Fixture {
        adventure,
        act,
        state,
        fact,
    } = fixture(adapter);

    Document {
        schema_version: SCHEMA_VERSION,
        adventure: DocumentAdventure {
            key: "salt_ash".to_string(),
            title: adventure.title,
            headline: adventure.headline,
            tone: adventure.tone,
            provenance: DocumentProvenance {
                author: adventure.provenance.author,
                license: adventure.provenance.license,
            },
            authored_at: adventure.created_at,
            tags: adventure.tags,
            lore: adventure.lore.text,
            narrator: DocumentNarrator {
                name: adventure.narrator.name,
                instructions: adventure.narrator.instructions,
            },
            cast: adventure
                .characters
                .iter()
                .map(|character| DocumentCharacter {
                    key: if character.name == "You" {
                        "you".to_string()
                    } else {
                        "mara_venn".to_string()
                    },
                    name: character.name.clone(),
                    gender: character.gender.clone(),
                    headline: character.headline.clone(),
                    backstory: character.backstory.clone(),
                    lore: character.lore.clone(),
                    status: character.status,
                    is_player: character.is_player,
                    traits: character.traits.clone(),
                    tags: character.tags.clone(),
                    relations: character.relations.clone(),
                    message_example: character.message_example.clone(),
                    appearance: character.current_body_or_default().map(str::to_owned),
                    outfit: character.appearance_current_outfit.clone(),
                    adapters: character.loras.clone(),
                })
                .collect(),
            acts: vec![DocumentAct {
                ordinal: act.ordinal,
                goal: act.goal,
                trigger: act.trigger,
            }],
            facts: vec![fact],
            state: DocumentState {
                day: state.day,
                place: state.place,
                place_description: state.place_description,
                characters_present: state.characters_present,
                open_threads: state.open_threads,
                conditions: state.character_conditions,
            },
            initial_messages: Vec::new(),
        },
        files: Vec::new(),
    }
}

pub fn write_gallery(gallery: &Path, adventure: &Adventure) {
    let shots = CharacterGallery::new(gallery).character_directory(&adventure.title, "Mara Venn");
    std::fs::create_dir_all(&shots).expect("create shots dir");
    std::fs::write(shots.join("mara_venn_portrait_0_00001_.png"), b"portrait").expect("shot");

    let banners = AdventureGallery::new(gallery).adventure_presentation_dir(&adventure.title);
    std::fs::create_dir_all(&banners).expect("create presentation dir");
    std::fs::write(banners.join("presentation_0_00001_.png"), b"banner").expect("banner");
}

pub fn adventure_manager(pool: &SqlitePool, gallery: &Path) -> AdventureManager {
    AdventureManager::new(
        SharedState::new(),
        pool.clone(),
        ConfigHandle::default(),
        EnginesHandle::detached(),
        AdventureGallery::new(gallery),
    )
}

pub fn importer(pool: &SqlitePool, gallery: &Path) -> SchemaImporter {
    SchemaImporter::new(
        RuntimePaths::resolve(),
        CharacterGallery::new(gallery),
        AdventureGallery::new(gallery),
        adventure_manager(pool, gallery),
    )
}

pub async fn seed_fixture(
    pool: &SqlitePool,
    adventure: &Adventure,
    act: &Act,
    state: &State,
    fact: &Fact,
) {
    let mut conn = pool.acquire().await.expect("acquire");
    insert_adventure(
        &mut conn,
        adventure.id,
        &adventure.title,
        &adventure.headline,
        &adventure.tone,
        &adventure.provenance.author,
        adventure.tags.clone(),
    )
    .await
    .expect("insert adventure");
    insert_default_narrator(&mut conn, adventure.narrator.id, adventure.id)
        .await
        .expect("insert narrator");
    insert_lore(&mut conn, adventure.id, &adventure.lore)
        .await
        .expect("insert lore");
    for character in &adventure.characters {
        insert_character(&mut conn, adventure.id, character)
            .await
            .expect("insert character");
    }
    upsert_act(&mut conn, act).await.expect("insert act");
    upsert_state(&mut conn, state).await.expect("insert state");
    upsert_facts(&mut conn, adventure.id, std::slice::from_ref(fact))
        .await
        .expect("insert facts");
    let narrator_line = Message::new(
        adventure.id,
        None,
        Some(adventure.narrator.id),
        "The tide turns.",
        false,
    );
    let mara_id = adventure
        .characters
        .iter()
        .find(|character| character.name == "Mara Venn")
        .expect("mara")
        .id;
    let mara_line = Message::new(adventure.id, Some(mara_id), None, "Sit still.", false);
    insert_messages(&mut conn, &[narrator_line, mara_line])
        .await
        .expect("insert messages");
    update_adventure(&mut conn, adventure)
        .await
        .expect("update adventure");
}

pub async fn exported(name: &str) -> Exported {
    let gallery = scratch(&format!("{name}_gallery"));
    let export_dir = scratch(&format!("{name}_export"));

    // one adapter name per test, so the shared engine loras dir never races
    let adapter_name = format!("{name}.safetensors");
    let paths = RuntimePaths::resolve();
    let adapter = paths.comfy_loras_dir().join(&adapter_name);
    std::fs::create_dir_all(adapter.parent().expect("loras dir")).expect("create loras dir");
    std::fs::write(&adapter, b"weights").expect("stage adapter");

    let Fixture {
        adventure,
        act,
        state,
        fact,
    } = fixture(&adapter_name);
    write_gallery(&gallery, &adventure);

    let (pool, _db) = setup_db().await;
    seed_fixture(&pool, &adventure, &act, &state, &fact).await;
    let manager = adventure_manager(&pool, &gallery);
    let exporter = SchemaExporter::new(
        paths,
        CharacterGallery::new(&gallery),
        AdventureGallery::new(&gallery),
        manager,
    )
    .with_export_dir(&export_dir);

    let package = exporter
        .export_adventure(adventure.id)
        .await
        .expect("write package");

    Exported {
        package,
        export_dir,
        gallery,
        adapter,
        adapter_entry: format!("salt_ash/characters/mara_venn/loras/image/{adapter_name}"),
    }
}

pub fn entries(package: &Path) -> Vec<String> {
    let mut archive = ZipArchive::new(BufReader::new(File::open(package).expect("open package")))
        .expect("read package");

    (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .expect("package entry")
                .name()
                .expect("entry name")
                .to_string()
        })
        .collect()
}

pub fn entry_bytes(package: &Path, name: &str) -> Vec<u8> {
    let mut archive = ZipArchive::new(BufReader::new(File::open(package).expect("open package")))
        .expect("read package");
    let mut body = Vec::new();
    archive
        .by_name(name)
        .expect("package entry")
        .read_to_end(&mut body)
        .expect("read entry");

    body
}

/// Rewrites the archive with one entry replaced, the way a hand-edited package would.
pub fn replace_entry(package: &Path, name: &str, body: &[u8]) {
    let contents: Vec<(String, Vec<u8>)> = {
        let mut archive =
            ZipArchive::new(BufReader::new(File::open(package).expect("open package")))
                .expect("read package");

        (0..archive.len())
            .map(|index| {
                let mut entry = archive.by_index(index).expect("package entry");
                let name = entry.name().expect("entry name").to_string();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).expect("read entry");

                (name, bytes)
            })
            .collect()
    };

    let mut zip = ZipWriter::new(BufWriter::new(
        File::create(package).expect("rewrite package"),
    ));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

    for (entry, bytes) in contents {
        let bytes = if entry == name { body } else { &bytes };
        zip.start_file(entry, options).expect("start entry");
        zip.write_all(bytes).expect("write entry");
    }

    zip.finish().expect("finish package");
}
