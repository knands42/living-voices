use crate::backend::application::document::helper::{
    BANNER, DOCUMENT, PORTRAIT, SIGNATURE, entries, entry_bytes, exported,
};
use living_voices::backend::application::document::adventure_document::{
    Document, DocumentSpeaker,
};

#[tokio::test]
async fn exports_a_package_archive_with_the_document_its_seal_and_its_assets() {
    // given an exported package
    let exported = exported("exporter_round_trip").await;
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
    assert_eq!(document.adventure.initial_messages.len(), 2);
    assert!(matches!(
        document.adventure.initial_messages[0].speaker,
        DocumentSpeaker::Narrator
    ));
    assert_eq!(document.adventure.initial_messages[1].text, "Sit still.");
    assert_eq!(document.files.len(), 3);
}
