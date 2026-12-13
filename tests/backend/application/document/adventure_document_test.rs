use crate::backend::application::helper::setup_db;
use chrono::Utc;
use living_voices::backend::application::document::schema_exporter::{
    AdventureFiles, export_adventure, write_package,
};
use living_voices::backend::application::document::schema_importer::{
    SchemaImporterError, import_adventure, read_package,
};
use living_voices::backend::application::gallery::adventure_gallery::AdventureGallery;
use living_voices::backend::application::gallery::character_gallery::CharacterGallery;
use living_voices::backend::domain::adventure::{Adventure, AdventureStatus, Provenance};
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::domain::lora::Lora;
use living_voices::backend::domain::lore::Lore;
use living_voices::backend::domain::memory::{Act, CharacterCondition, Fact, State};
use living_voices::backend::domain::narrator::Narrator;
use living_voices::backend::persistence::{
    act_persistence::get_acts, adventure_persistence::get_adventure, fact_persistence::get_facts,
    state_persistence::get_state,
};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const PORTRAIT: &str = "characters/mara_venn/mara_venn_portrait_0_00001_.png";
const ADAPTER: &str = "characters/mara_venn/mara_venn.safetensors";
const BANNER: &str = "lore/presentation_0_00001_.png";

struct Exported {
    package: PathBuf,
    gallery: PathBuf,
    loras: PathBuf,
}

impl Drop for Exported {
    fn drop(&mut self) {
        for dir in [&self.package, &self.gallery, &self.loras] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("living_voices_document_{name}_{}", Uuid::new_v4()))
}

fn fixture() -> (Adventure, Act, State, Fact) {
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
    mara.loras = vec![Lora::image("mara_venn.safetensors", 0.8)];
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

fn write_assets(gallery: &Path, loras: &Path, adventure: &Adventure) {
    let shots = CharacterGallery::new(gallery).character_directory(&adventure.title, "Mara Venn");
    std::fs::create_dir_all(&shots).expect("create shots dir");
    std::fs::write(shots.join("mara_venn_portrait_0_00001_.png"), b"portrait").expect("shot");

    let banners = AdventureGallery::new(gallery).presentation_dir(&adventure.title);
    std::fs::create_dir_all(&banners).expect("create presentation dir");
    std::fs::write(banners.join("presentation_0_00001_.png"), b"banner").expect("banner");

    std::fs::create_dir_all(loras).expect("create loras dir");
    std::fs::write(loras.join("mara_venn.safetensors"), b"weights").expect("adapter");
}

fn exported(name: &str) -> Exported {
    let gallery = scratch(&format!("{name}_gallery"));
    let loras = scratch(&format!("{name}_loras"));
    let package = scratch(&format!("{name}_package"));

    let (adventure, act, state, fact) = fixture();
    write_assets(&gallery, &loras, &adventure);

    let files = AdventureFiles {
        characters: CharacterGallery::new(&gallery),
        adventure: AdventureGallery::new(&gallery),
        loras: loras.clone(),
    };

    let document = export_adventure(&adventure, vec![&act], &state, vec![&fact]);
    write_package(&adventure, document, &files, &package).expect("write package");

    Exported {
        package,
        gallery,
        loras,
    }
}

#[tokio::test]
async fn exports_a_package_and_imports_it_back_as_a_playable_adventure() {
    // given an exported package
    let exported = exported("round_trip");
    let package = &exported.package;

    // then the document, its seal, the cast and the banner sit where the layout says
    assert!(package.join("adventure.json").is_file());
    assert!(package.join("signature.json").is_file());
    assert!(package.join(PORTRAIT).is_file());
    assert!(package.join(ADAPTER).is_file());
    assert!(package.join(BANNER).is_file());

    let document = read_package(package).expect("read package");
    assert_eq!(document.adventure.key, "salt_ash");
    assert_eq!(document.adventure.cast.len(), 2);
    assert_eq!(document.adventure.state.conditions.len(), 1);
    assert_eq!(document.files.len(), 3);

    // when the package is imported into a machine that has neither gallery nor weights
    let (pool, _db) = setup_db().await;
    let gallery = scratch("imported_gallery");
    let loras = scratch("imported_loras");
    let target = AdventureFiles {
        characters: CharacterGallery::new(&gallery),
        adventure: AdventureGallery::new(&gallery),
        loras: loras.clone(),
    };

    let id = import_adventure(&pool, &target, package)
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

    // and the assets landed where the galleries and the image engine look for them
    assert!(gallery.join("adventures/salt_ash").join(PORTRAIT).is_file());
    assert!(
        gallery
            .join("adventures/salt_ash")
            .join("presentation/presentation_0_00001_.png")
            .is_file()
    );
    assert!(loras.join("mara_venn.safetensors").is_file());

    let _ = std::fs::remove_dir_all(&gallery);
    let _ = std::fs::remove_dir_all(&loras);
}

#[test]
fn rejects_a_package_whose_assets_changed_after_the_seal() {
    // given a package whose shot was replaced by something else
    let exported = exported("tampered_asset");
    std::fs::write(exported.package.join(PORTRAIT), b"something else").expect("tamper");

    // when it is read back
    let error = read_package(&exported.package).expect_err("an edited asset must be rejected");

    // then the manifest is what catches it
    assert!(matches!(error, SchemaImporterError::Tampered { .. }));
}

#[test]
fn rejects_a_document_edited_after_the_seal() {
    // given a package whose document gained an extra title character
    let exported = exported("tampered_document");
    let document = std::fs::read_to_string(exported.package.join("adventure.json"))
        .expect("read document")
        .replacen("\"Salt & Ash\"", "\"Salt & Ash!\"", 1);
    std::fs::write(exported.package.join("adventure.json"), document).expect("tamper");

    // when it is read back
    let error = read_package(&exported.package).expect_err("an edited document must be rejected");

    // then the seal is what catches it
    assert!(matches!(
        error,
        SchemaImporterError::Signature(
            living_voices::backend::application::document::schema_sign::SchemaSignError::BrokenSeal
        )
    ));
}
