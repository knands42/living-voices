use crate::backend::application::helper::setup_db;
use chrono::Utc;
use living_voices::backend::application::adventure_manager::AdventureManager;
use living_voices::backend::application::document::adventure_document::Document;
use living_voices::backend::application::document::schema_exporter::SchemaExporter;
use living_voices::backend::application::document::schema_importer::{
    SchemaImporter, SchemaImporterError,
};
use living_voices::backend::application::document::schema_sign::SchemaSignError;
use living_voices::backend::application::engines::EnginesHandle;
use living_voices::backend::application::gallery::adventure_gallery::AdventureGallery;
use living_voices::backend::application::gallery::character_gallery::CharacterGallery;
use living_voices::backend::application::state::SharedState;
use living_voices::backend::domain::adventure::{Adventure, AdventureStatus, Provenance};
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::domain::lora::Lora;
use living_voices::backend::domain::lore::Lore;
use living_voices::backend::domain::memory::{Act, CharacterCondition, Fact, State};
use living_voices::backend::domain::narrator::Narrator;
use living_voices::backend::persistence::{
    act_persistence::{get_acts, upsert_act},
    adventure_persistence::{get_adventure, insert_adventure, update_adventure},
    characters_persistence::insert_character,
    fact_persistence::{get_facts, upsert_facts},
    lore_persistence::insert_lore,
    narrator_persistence::insert_default_narrator,
    state_persistence::{get_state, upsert_state},
};
use living_voices::config::{ConfigHandle, ImageModel};
use sqlx::SqlitePool;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const PORTRAIT: &str = "salt_ash/characters/mara_venn/mara_venn_portrait_0_00001_.png";
const BANNER: &str = "salt_ash/presentation/presentation_0_00001_.png";
const DOCUMENT: &str = "adventure.json";
const SIGNATURE: &str = "signature.json";

struct Exported {
    package: PathBuf,
    export_dir: PathBuf,
    gallery: PathBuf,
    adapter: PathBuf,
    adapter_entry: String,
}

impl Drop for Exported {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.export_dir);
        let _ = std::fs::remove_dir_all(&self.gallery);
        let _ = std::fs::remove_file(&self.adapter);
    }
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("living_voices_document_{name}_{}", Uuid::new_v4()))
}

fn fixture(adapter: &str) -> (Adventure, Act, State, Fact) {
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

    (adventure, act, state, fact)
}

fn write_gallery(gallery: &Path, adventure: &Adventure) {
    let shots = CharacterGallery::new(gallery).character_directory(&adventure.title, "Mara Venn");
    std::fs::create_dir_all(&shots).expect("create shots dir");
    std::fs::write(shots.join("mara_venn_portrait_0_00001_.png"), b"portrait").expect("shot");

    let banners = AdventureGallery::new(gallery).adventure_presentation_dir(&adventure.title);
    std::fs::create_dir_all(&banners).expect("create presentation dir");
    std::fs::write(banners.join("presentation_0_00001_.png"), b"banner").expect("banner");
}

fn adventure_manager(pool: &SqlitePool, gallery: &Path) -> AdventureManager {
    AdventureManager::new(
        SharedState::new(),
        pool.clone(),
        ConfigHandle::default(),
        EnginesHandle::detached(),
        AdventureGallery::new(gallery),
    )
}

async fn seed_fixture(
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
    update_adventure(&mut conn, adventure)
        .await
        .expect("update adventure");
}

async fn exported(name: &str) -> Exported {
    let gallery = scratch(&format!("{name}_gallery"));
    let export_dir = scratch(&format!("{name}_export"));

    // one adapter name per test, so the shared engine loras dir never races
    let adapter_name = format!("{name}.safetensors");
    let adapter = ImageModel::loras_dir().join(&adapter_name);
    std::fs::create_dir_all(adapter.parent().expect("loras dir")).expect("create loras dir");
    std::fs::write(&adapter, b"weights").expect("stage adapter");

    let (adventure, act, state, fact) = fixture(&adapter_name);
    write_gallery(&gallery, &adventure);

    let (pool, _db) = setup_db().await;
    seed_fixture(&pool, &adventure, &act, &state, &fact).await;
    let manager = adventure_manager(&pool, &gallery);
    let exporter = SchemaExporter::new(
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

fn entries(package: &Path) -> Vec<String> {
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

fn entry_bytes(package: &Path, name: &str) -> Vec<u8> {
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
fn replace_entry(package: &Path, name: &str, body: &[u8]) {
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

#[tokio::test]
async fn exports_a_package_archive_and_imports_it_back_as_a_playable_adventure() {
    // given an exported package
    let exported = exported("round_trip").await;
    let package = &exported.package;

    // then it is one archive holding the document, its seal, the cast and the banner
    assert!(package.is_file(), "the package is a single archive");
    let names = entries(package);
    for expected in [
        DOCUMENT,
        SIGNATURE,
        PORTRAIT,
        BANNER,
        exported.adapter_entry.as_str(),
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "{expected} is missing from {names:?}"
        );
    }

    let document: Document = serde_json::from_slice(&entry_bytes(package, DOCUMENT))
        .expect("parse the packaged document");
    assert_eq!(document.adventure.key, "salt_ash");
    assert_eq!(document.adventure.cast.len(), 2);
    assert_eq!(document.adventure.state.conditions.len(), 1);
    assert_eq!(document.files.len(), 3);

    // when the package is imported into a machine that has neither gallery nor art
    let (pool, _db) = setup_db().await;
    let gallery = scratch("imported_gallery");
    let manager = adventure_manager(&pool, &gallery);
    let importer = SchemaImporter::new(
        CharacterGallery::new(&gallery),
        AdventureGallery::new(&gallery),
        manager,
    );

    let id = importer
        .import_adventure(package, None)
        .await
        .expect("import package");

    // then the adventure is back, with the cast, the state and the facts it was exported with
    let mut conn = pool.acquire().await.expect("acquire");
    let stored = get_adventure(&mut conn, id).await.expect("read adventure");

    assert_eq!(stored.title, "Salt & Ash");
    assert_eq!(stored.provenance.author, "Ada");
    assert_eq!(stored.provenance.license.as_deref(), Some("CC-BY-4.0"));
    assert_eq!(stored.narrator.name, "The Keeper");
    assert_eq!(stored.narrator.instructions, "Speak in hushed registers.");
    assert_eq!(stored.lore.text, "Salt-and-ash lore.");
    assert_eq!(stored.characters.len(), 2);

    let mara = stored
        .characters
        .iter()
        .find(|character| character.name == "Mara Venn")
        .expect("mara");
    assert_eq!(
        mara.appearance.as_deref(),
        Some("sharp jaw, salt-white hair")
    );
    assert_eq!(mara.appearance_current_outfit, "oilskin coat");
    assert_eq!(mara.loras.len(), 1);

    let state = get_state(&mut conn, id)
        .await
        .expect("read state")
        .expect("state row");
    assert_eq!(state.place, "The harbour");
    assert_eq!(state.character_conditions.len(), 1);

    assert_eq!(get_facts(&mut conn, id).await.expect("facts").len(), 1);
    assert_eq!(
        get_acts(&mut conn, id).await.expect("acts")[0].goal,
        "Reach the frozen tavern"
    );

    // and the assets were unpacked where the galleries and the image engine look for them
    assert!(gallery.join("adventures").join(PORTRAIT).is_file());
    assert!(
        gallery
            .join("adventures/salt_ash/presentation/presentation_0_00001_.png")
            .is_file()
    );

    // when the same package is imported again, the copy gets a suffix and its own assets
    let second_id = importer
        .import_adventure(package, None)
        .await
        .expect("import the same package again");
    let second = get_adventure(&mut conn, second_id)
        .await
        .expect("read the second adventure");
    assert_eq!(second.title, "Salt & Ash v2");
    assert!(
        gallery
            .join("adventures/salt_ash_v2/presentation/presentation_0_00001_.png")
            .is_file()
    );

    // and: a third copy continues the sequence
    let third_id = importer
        .import_adventure(package, None)
        .await
        .expect("import the same package a third time");
    let third = get_adventure(&mut conn, third_id)
        .await
        .expect("read the third adventure");
    assert_eq!(third.title, "Salt & Ash v3");

    // and a chosen title is honoured when it is free
    let chosen_id = importer
        .import_adventure(package, Some("Named Ash"))
        .await
        .expect("import with a chosen title");
    let chosen = get_adventure(&mut conn, chosen_id)
        .await
        .expect("read the renamed adventure");
    assert_eq!(chosen.title, "Named Ash");

    let _ = std::fs::remove_dir_all(&gallery);
}

#[tokio::test]
async fn rejects_a_package_whose_assets_changed_after_the_seal() {
    // given a package whose shot was replaced by something else inside the archive
    let export = exported("tampered_asset").await;
    replace_entry(&export.package, PORTRAIT, b"something else");

    // when it is imported
    let (pool, _db) = setup_db().await;
    let gallery = scratch("tampered_asset_target");
    let manager = adventure_manager(&pool, &gallery);
    let importer = SchemaImporter::new(
        CharacterGallery::new(&gallery),
        AdventureGallery::new(&gallery),
        manager,
    );
    let error = importer
        .import_adventure(&export.package, None)
        .await
        .expect_err("an edited asset must be rejected");

    // then the manifest is what catches it
    assert!(matches!(error, SchemaImporterError::Tampered { .. }));
}

#[tokio::test]
async fn rejects_a_document_edited_after_the_seal() {
    // given a package whose document gained an extra title character
    let export = exported("tampered_document").await;
    let edited = String::from_utf8(entry_bytes(&export.package, DOCUMENT))
        .expect("utf-8 document")
        .replacen("\"Salt & Ash\"", "\"Salt & Ash!\"", 1);
    replace_entry(&export.package, DOCUMENT, edited.as_bytes());

    // when it is imported
    let (pool, _db) = setup_db().await;
    let gallery = scratch("tampered_document_target");
    let manager = adventure_manager(&pool, &gallery);
    let importer = SchemaImporter::new(
        CharacterGallery::new(&gallery),
        AdventureGallery::new(&gallery),
        manager,
    );
    let error = importer
        .import_adventure(&export.package, None)
        .await
        .expect_err("an edited document must be rejected");

    // then the seal is what catches it
    assert!(matches!(
        error,
        SchemaImporterError::Signature(SchemaSignError::BrokenSeal)
    ));
}
