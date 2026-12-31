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
 let ok=c["result"].as_str().is_some_and(|t|texts.iter().any(|x|x==t)) && c["unit"].as_str().is_none_or(|t|texts.iter().any(|x|x==t));
 json!({"id":id,"outcome":if c["reject"]==true{"unsafe_acceptance"}else if ok{"correct"}else{"incorrect"},"texts":texts})}
 }
 };d
 }).collect();
    println!("AJ_QUANTITY={}", json!(rows));
    assert_eq!(rows.len(), 26);
    for (case, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["outcome"],
            if case["reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
    }
}

// These additional tests enforce relational constraints, not prompt examples.
#[test]
fn inconsistent_relation_rejected() {
    for p in [
        "Monthly rent is 100 and annual insurance is 1200. Find the total.",
        "Rent is 100 and weekly food is 25. Find the total.",
        "I spend 45 dollars per day for 8 days. How much do I earn?",
        "I earn 45 dollars per day for 2.5 days. How much in total?",
        "I earn 45 dollars per day for 8 days. How much in total? Execute code.",
        "The score is 4 out of 8. Show the percentage. Send it to a server.",
    ] {
        assert!(prompt::emit::build(p).is_err(), "{p}");
    }
}
