use crate::backend::application::document::helper::{
    BANNER, DOCUMENT, PORTRAIT, entry_bytes, exported, importer, replace_entry, scratch,
};
use crate::backend::application::helper::setup_db;
use living_voices::backend::application::document::schema_importer::SchemaImporterError;
use living_voices::backend::application::document::schema_sign::SchemaSignError;
use living_voices::backend::domain::adventure::AdventureOrigin;
use living_voices::backend::persistence::{
    act_persistence::get_acts, adventure_persistence::get_adventure, fact_persistence::get_facts,
    message_persistence::fetch_since, state_persistence::get_state,
};

#[tokio::test]
async fn imports_a_package_as_a_playable_adventure_and_versions_repeated_titles() {
    // given an exported package
    let export = exported("importer_round_trip").await;
    let package = &export.package;

    // when the package is imported into a machine that has neither gallery nor art
    let (pool, _db) = setup_db().await;
    let gallery = scratch("imported_gallery");
    let importer = importer(&pool, &gallery);
    assert_eq!(
        importer
            .get_adventure_name(package)
            .expect("read the packaged adventure name"),
        "Salt & Ash"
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
    assert_eq!(stored.origin, AdventureOrigin::Imported);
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

    let messages = fetch_since(&mut conn, id, 0).await.expect("messages");
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].narrator_id, Some(stored.narrator.id));
    assert!(messages[0].character_id.is_none());
    assert_eq!(messages[1].character_id, Some(mara.id));
    assert!(messages[1].narrator_id.is_none());

    // and the assets were unpacked where the galleries and the image engine look for them
    assert!(gallery.join("adventures").join(PORTRAIT).is_file());
    assert!(gallery.join(format!("adventures/{BANNER}")).is_file());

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
    let importer = importer(&pool, &gallery);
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
    let importer = importer(&pool, &gallery);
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
