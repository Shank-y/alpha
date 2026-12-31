#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};

fn view(a: &App) -> Value {
    a.response()["view"].clone()
}
fn descendants<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(v);
    if let Some(cs) = v["children"].as_array() {
        for c in cs {
            descendants(c, out);
        }
    }
}
fn control(a: &App, label: &str) -> Value {
    let v = view(a);
    let mut nodes = vec![];
    descendants(&v, &mut nodes);
    let hits = nodes
        .into_iter()
        .filter(|n| {
            matches!(
                n["kind"].as_str(),
                Some("input" | "checkbox" | "button" | "select")
            ) && n["label"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(label))
        })
        .collect::<Vec<_>>();
    assert_eq!(hits.len(), 1, "{label}: {v}");
    hits[0].clone()
}
fn event(a: &mut App, label: &str, value: Value) {
    let n = control(a, label);
    a.dispatch(n["key"].as_str().unwrap(), value).unwrap();
}
fn click(a: &mut App, label: &str) {
    event(a, label, Value::Null)
}
fn add(a: &mut App, fields: &[&str], values: &[Value]) {
    for (label, value) in fields.iter().zip(values) {
        event(a, label, value.clone());
    }
    click(a, "Add");
}
fn rows(a: &App) -> Vec<Vec<String>> {
    let v = view(a);
    let mut nodes = vec![];
    descendants(&v, &mut nodes);
    let bodies = nodes
        .into_iter()
        .filter(|v| v["kind"] == "table_body")
        .collect::<Vec<_>>();
    assert_eq!(bodies.len(), 1);
    bodies[0]["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let cells = row["children"].as_array().unwrap();
            cells[..cells.len() - 1]
                .iter()
                .map(|c| c["children"][0]["text"].as_str().unwrap().to_owned())
                .collect()
        })
        .collect()
}
fn verify_rows(a: &App, expected: &[&[&str]]) {
    assert_eq!(
        rows(a),
        expected
            .iter()
            .map(|r| r.iter().map(|s| s.to_string()).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    )
}
fn status(a: &App, expected: &str) {
    let v = view(a);
    let mut ns = vec![];
    descendants(&v, &mut ns);
    assert!(
        ns.iter()
            .any(|n| n["kind"] == "status" && n["text"] == expected),
        "{expected}: {v}"
    );
}
fn snap(a: &App) -> Value {
    json!({"rows":rows(a),"view":view(a)})
}
fn exercise(id: &str, a: &mut App) -> Vec<Value> {
    let mut observations = vec![];
    match id {
        "AM01" | "AM07" => {
            let (fields, first, second, old, new, other) = if id == "AM01" {
                (
                    ["plant name", "Date watered"],
                    "Fern",
                    "Pine",
                    "2026-12-10",
                    "2026-12-12",
                    "2026-12-11",
                )
            } else {
                (
                    ["Pet", "Last Checkup Date"],
                    "Milo",
                    "Luna",
                    "2026-11-08",
                    "2026-11-11",
                    "2026-11-09",
                )
            };
            assert_eq!(control(a, fields[1])["input_type"], "date");
            add(a, &fields, &[json!(first), json!(old)]);
            add(a, &fields, &[json!(second), json!(other)]);
            verify_rows(a, &[&[first, old], &[second, other]]);
            observations.push(snap(a));
            click(a, &format!("Edit {first}"));
            event(a, fields[1], json!(new));
            click(a, "Save");
            verify_rows(a, &[&[first, new], &[second, other]]);
            observations.push(snap(a));
        }
        "AM02" | "AM08" => {
            let (fields, n1, n2, v1, v2, status_prefix) = if id == "AM02" {
                (
                    ["Name", "Fee", "Paid"],
                    "Lea",
                    "Ravi",
                    "50",
                    "70",
                    "Count Paid = Yes",
                )
            } else {
                (
                    ["Invoice", "Amount", "Cleared"],
                    "INV1",
                    "INV2",
                    "150",
                    "75",
                    "Count Cleared = Yes",
                )
            };
            assert_eq!(control(a, fields[2])["kind"], "checkbox");
            add(a, &fields, &[json!(n1), json!(v1), json!(true)]);
            add(a, &fields, &[json!(n2), json!(v2), json!(false)]);
            verify_rows(a, &[&[n1, v1, "Yes"], &[n2, v2, "No"]]);
            status(a, &format!("{status_prefix}: 1"));
            observations.push(snap(a));
            click(a, &format!("Edit {n2}"));
            event(a, fields[2], json!(true));
            click(a, "Save");
            verify_rows(a, &[&[n1, v1, "Yes"], &[n2, v2, "Yes"]]);
            status(a, &format!("{status_prefix}: 2"));
            observations.push(snap(a));
        }
        "AM03" | "AM09" => {
            let (fields, n1, p1, n2, p2) = if id == "AM03" {
                (
                    ["Book", "Borrower", "Returned"],
                    "Paper Moon",
                    "Ira",
                    "River Journey",
                    "Sam",
                )
            } else {
                (
                    ["Equipment", "Person", "Returned"],
                    "Tripod",
                    "Anil",
                    "Camera",
                    "Mira",
                )
            };
            assert_eq!(control(a, fields[2])["kind"], "checkbox");
            add(a, &fields, &[json!(n1), json!(p1), json!(false)]);
            add(a, &fields, &[json!(n2), json!(p2), json!(true)]);
            verify_rows(a, &[&[n1, p1, "No"], &[n2, p2, "Yes"]]);
            observations.push(snap(a));
            click(a, &format!("Remove {n1}"));
            verify_rows(a, &[&[n2, p2, "Yes"]]);
            observations.push(snap(a));
        }
        "AM04" | "AM10" => {
            let (fields, n1, p1, c1, n2, p2, c2) = if id == "AM04" {
                (
                    ["Model", "Customer", "Cost"],
                    "E-bike",
                    "Uma",
                    "90",
                    "Fan",
                    "Kai",
                    "25",
                )
            } else {
                (
                    ["Device", "Client", "Repair Cost"],
                    "Desk Lamp",
                    "Jaya",
                    "280",
                    "Mixer",
                    "Dev",
                    "150",
                )
            };
            add(a, &fields, &[json!(n1), json!(p1), json!(c1)]);
            add(a, &fields, &[json!(n2), json!(p2), json!(c2)]);
            // Observe insertion and numeric order independently.
            event(a, "Sort", json!("Insertion"));
            verify_rows(a, &[&[n1, p1, c1], &[n2, p2, c2]]);
            observations.push(snap(a));
            event(a, "Search", json!(p2));
            verify_rows(a, &[&[n2, p2, c2]]);
            observations.push(snap(a));
            event(a, "Search", json!(""));
            verify_rows(a, &[&[n1, p1, c1], &[n2, p2, c2]]);
            event(a, "Sort", json!(format!("{} ascending", fields[2])));
            verify_rows(a, &[&[n2, p2, c2], &[n1, p1, c1]]);
            observations.push(snap(a));
        }
        "AM05" | "AM11" => {
            let (fields, n1, v1, n2, v2, vsum) = if id == "AM05" {
                (["Order", "Boxes", "Delivered"], "A", "4", "B", "6", "10")
            } else {
                (
                    ["Shipment", "Parcels", "Dispatched"],
                    "ShipA",
                    "8",
                    "ShipB",
                    "7",
                    "15",
                )
            };
            let prefix = format!("Total {} where {} = Yes", fields[1], fields[2]);
            assert_eq!(control(a, fields[2])["kind"], "checkbox");
            add(a, &fields, &[json!(n1), json!(v1), json!(true)]);
            add(a, &fields, &[json!(n2), json!(v2), json!(false)]);
            verify_rows(a, &[&[n1, v1, "Yes"], &[n2, v2, "No"]]);
            status(a, &format!("{prefix}: {v1}"));
            observations.push(snap(a));
            click(a, &format!("Edit {n2}"));
            event(a, fields[2], json!(true));
            click(a, "Save");
            verify_rows(a, &[&[n1, v1, "Yes"], &[n2, v2, "Yes"]]);
            status(a, &format!("{prefix}: {vsum}"));
            observations.push(snap(a));
        }
        "AM06" | "AM12" => {
            let (fields, n1, v1, n2, v2, n3, v3, avg2, avg3) = if id == "AM06" {
                (
                    ["Student", "Marks"],
                    "X",
                    "80",
                    "Y",
                    "60",
                    "Z",
                    "40",
                    "70",
                    "60",
                )
            } else {
                (
                    ["Player", "Score"],
                    "Kay",
                    "18",
                    "Jo",
                    "10",
                    "Lou",
                    "2",
                    "14",
                    "10",
                )
            };
            let prefix = format!("Average {}", fields[1]);
            status(a, &format!("{prefix}: No records"));
            add(a, &fields, &[json!(n1), json!(v1)]);
            add(a, &fields, &[json!(n2), json!(v2)]);
            verify_rows(a, &[&[n1, v1], &[n2, v2]]);
            status(a, &format!("{prefix}: {avg2}"));
            observations.push(snap(a));
            add(a, &fields, &[json!(n3), json!(v3)]);
            verify_rows(a, &[&[n1, v1], &[n2, v2], &[n3, v3]]);
            status(a, &format!("{prefix}: {avg3}"));
            observations.push(snap(a));
        }
        _ => panic!("unknown scenario {id}"),
    }
    observations
}
#[test]
fn observe_frozen_record_roles() {
    let suite: Value =
        serde_json::from_str(include_str!("../benchmarks/phase-am-record-roles.json")).unwrap();
    let mut rows = Vec::new();
    for case in suite["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let source = case["prompt"].as_str().unwrap();
        let mut row = json!({"id":id});
        match prompt::emit::build(source) {
            Err(d) => {
                row["compiled"] = json!(false);
                row["diagnostic"] = json!(d.message);
                assert_eq!(case["expect_reject"], true, "{row}");
            }
            Ok(b) => {
                assert_ne!(case["expect_reject"], true, "{id}");
                assert!(b.interactive, "{id}");
                row["compiled"] = json!(true);
                row["interactive"] = json!(b.interactive);
                let mut app = App::new(b.program).unwrap();
                row["initial_view"] = view(&app);
                row["verification"] = b.verification;
                row["observations"] = json!(exercise(id, &mut app));
            }
        }
        rows.push(row);
    }
    assert_eq!(rows.len(), 24);
    println!("AM_FIRST_OBSERVATIONS={}", json!({"rows":rows}));
}

#[test]
fn aggregate_rounding_recovery_and_isolation() {
    let b = prompt::emit::build(
        "Create a register with Player and Score. Add players and show the average score.",
    )
    .unwrap();
    let mut a = App::new(b.program).unwrap();
    add(&mut a, &["Player", "Score"], &[json!("A"), json!("1")]);
    add(&mut a, &["Player", "Score"], &[json!("B"), json!("0")]);
    add(&mut a, &["Player", "Score"], &[json!("C"), json!("0")]);
    status(&a, "Average Score: 0.33 (rounded to 2 decimals)");
    click(&mut a, "Edit C");
    event(&mut a, "Score", json!("bad"));
    click(&mut a, "Save");
    status(&a, "Enter valid field values");
    verify_rows(&a, &[&["A", "1"], &["B", "0"], &["C", "0"]]);
    status(&a, "Average Score: 0.33 (rounded to 2 decimals)");
    event(&mut a, "Score", json!("2"));
    click(&mut a, "Save");
    status(&a, "Average Score: 1");
    click(&mut a, "Remove A");
    click(&mut a, "Remove B");
    click(&mut a, "Remove C");
    status(&a, "Average Score: No records");
}
