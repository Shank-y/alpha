#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};
fn text_nodes(v: &Value, out: &mut Vec<String>) {
    if let Some(t) = v["text"].as_str() {
        out.push(t.to_owned());
    }
    if let Some(c) = v["children"].as_array() {
        for x in c {
            text_nodes(x, out);
        }
    }
}
#[test]
fn quantity_relations() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-aj-quantity-relations.json"
    ))
    .unwrap();
    let rows:Vec<Value>=cases.iter().map(|c|{
 let id=&c["id"];let src=c["prompt"].as_str().unwrap();
 let d=match prompt::emit::build(src){
 Err(e)=>json!({"id":id,"outcome":if c["reject"]==true{"safe_rejection"}else{"rejected"},"detail":e.message}),
 Ok(b)=>match App::new(b.program){
 Err(e)=>json!({"id":id,"outcome":"incorrect","detail":e.message}),
 Ok(app)=>{let mut texts=Vec::new(); text_nodes(&app.response()["view"],&mut texts);
 let ok=c["result"].as_str().is_some_and(|t|texts.iter().any(|x|x==t)) && c["unit"].as_str().map_or(true,|t|texts.iter().any(|x|x==t));
 json!({"id":id,"outcome":if c["reject"]==true{"unsafe_acceptance"}else if ok{"correct"}else{"incorrect"},"texts":texts})}
 }
 };d
 }).collect();
    println!("AJ_QUANTITY={}", json!(rows));
    assert_eq!(rows.len(), 26);
}
