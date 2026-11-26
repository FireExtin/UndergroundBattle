use super::*;
use serde_json::{json, Value};

fn read(value: Value, handwritten: &[&str]) -> Result<BTreeMap<String, CardPlan>, String> {
    load(
        &[&value.to_string()],
        &BTreeSet::from(["card"]),
        &handwritten.iter().copied().collect(),
    )
}
fn ability(op: Value) -> Value {
    json!([{"id":"card","abilities":[{"key":"ability","label":"ability","activation":"play","timing":"Fast","ops":[op]}]}])
}
#[test]
fn strict_fields_and_closed_ops() {
    assert!(read(json!([{"id":"card","vanilla":true,"unexpected":0}]), &[]).is_err());
    assert!(read(ability(json!({"op":"teleport"})), &[]).is_err());
    assert!(read(ability(json!({"op":"apply","effects":[{"op":"destroyMatching","filter":{"op":"hidden","extra":0}}]})), &[]).is_err());
}
#[test]
fn providers_and_vanilla() {
    let card = json!({"id":"card","vanilla":true});
    assert!(read(json!([card]), &[]).is_ok());
    assert!(read(json!([card, card]), &[]).is_err());
    assert!(read(json!([card]), &["card"]).is_err());
    assert!(read(json!([{"id":"card"}]), &[]).is_err());
    assert!(read(json!([{"id":"absent","vanilla":true}]), &[]).is_err());
}
#[test]
fn nested_references_require_declared_slots() {
    let movement = json!({"op":"move","entity":{"op":"target","slot":0},"to":{"op":"ownerHand"},"journal":"moved"});
    let mut row = ability(
        json!({"op":"apply","effects":[{"op":"if","condition":{"op":"sourceAlive"},"then":[movement]}]}),
    );
    assert!(read(row.clone(), &[]).is_err());
    row[0]["abilities"][0]["targets"] =
        json!([{"zone":"Board","kind":"Character","relation":"Any"}]);
    assert!(read(row, &[]).is_ok());
}

#[test]
fn duplicate_json_shards_share_the_provider_namespace() {
    let shard = r#"[{"id":"card","vanilla":true}]"#;
    assert!(load(&[shard, shard], &BTreeSet::from(["card"]), &BTreeSet::new()).is_err());
}
