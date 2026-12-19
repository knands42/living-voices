use crate::backend::application::document::helper::document;
use living_voices::backend::application::document::adventure_document::{Document, SCHEMA_VERSION};

#[test]
fn document_round_trips_through_json_and_rejects_unknown_fields() {
    // given a filled document
    let document = document("mara.safetensors");

    // when encoded and decoded
    let encoded = serde_json::to_vec(&document).expect("encode document");
    let decoded: Document = serde_json::from_slice(&encoded).expect("decode document");

    // then every field survives and the schema version is carried
    assert_eq!(decoded, document);
    assert_eq!(decoded.schema_version, SCHEMA_VERSION);

    // and an unknown field is rejected
    let mut value: serde_json::Value = serde_json::from_slice(&encoded).expect("json value");
    value["unexpected"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Document>(value).is_err());
}
