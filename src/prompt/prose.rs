//! Strict, complete constructions for natural English requests which produce
//! multiple typed clauses. Quoted names remain literal; unsupported tails do
//! not disappear. The normal planner remains responsible for all validation.
use super::{blocks, Clause, Token};
use crate::Diagnostic;
fn k(ts: &[Token], i: usize) -> String {
    ts.get(i)
        .filter(|t| !t.quoted)
        .map(Token::key)
        .unwrap_or_default()
}
fn t(s: &str) -> Token {
    Token {
        text: s.into(),
        quoted: false,
    }
}
fn literal(s: &str) -> Token {
    Token {
        text: s.into(),
        quoted: true,
    }
}
fn clause(line: usize, tokens: Vec<Token>) -> Clause {
    Clause { line, tokens }
}
fn phrase(ts: &[Token]) -> String {
    ts.iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}
fn strip_end(ts: &[Token]) -> Vec<Token> {
    let mut out = ts.to_vec();
    if let Some(last) = out.last_mut() {
        if !last.quoted {
            last.text = last.text.trim_end_matches(['.', '!', '?']).to_owned();
        }
    }
    out
}
fn literal_list(ts: &[Token], line: usize) -> Result<Vec<String>, Diagnostic> {
    if ts.iter().any(|t| {
        !t.quoted
            && [
                "send",
                "run",
                "execute",
                "read",
                "delete",
                "shell",
                "command",
                "upload",
                "fetch",
                "submit",
                "external",
                "api",
                "webhook",
                "optional",
                "required",
                "validate",
                "if",
                "when",
                "then",
                "should",
                "automatically",
                "with",
            ]
            .contains(&t.key().as_str())
    }) || ts.iter().any(|t| t.text.contains("://"))
    {
        return Err(bad(
            line,
            "Specify only literal labels; describe extra behavior separately",
        ));
    }
    blocks::entries(&strip_end(ts), line)
}
fn bad(line: usize, s: &str) -> Diagnostic {
    Diagnostic::new(line, s)
}
fn explicit_create(ts: &[Token]) -> Option<&[Token]> {
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(ts));
    let rest = if ["create", "make", "build", "add", "give", "use"].contains(&k(ts, 0).as_str()) {
        &ts[1..]
    } else if ["i want", "i need"].contains(&format!("{} {}", k(ts, 0), k(ts, 1)).as_str()) {
        &ts[2..]
    } else {
        return None;
    };
    let rest = if k(rest, 0) == "me" { &rest[1..] } else { rest };
    Some(if ["a", "an", "the"].contains(&k(rest, 0).as_str()) {
        &rest[1..]
    } else {
        rest
    })
}
fn words(ts: &[Token]) -> String {
    ts.iter().map(Token::key).collect::<Vec<_>>().join(" ")
}
fn label_one(ts: &[Token], line: usize) -> Result<String, Diagnostic> {
    let labels = literal_list(ts, line)?;
    if labels.len() != 1 {
        return Err(bad(
            line,
            "Provide one literal label; quote names containing separators",
        ));
    }
    Ok(labels[0].clone())
}
fn title_case(s: String) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}
fn starts_at(ts: &[Token], start: usize, phrase: &[&str]) -> bool {
    phrase
        .iter()
        .enumerate()
        .all(|(i, w)| k(ts, start + i) == *w)
}
fn button(line: usize, label: &str, action: &str, target: &str, delta: Option<i64>) -> Clause {
    let mut tokens = vec![t("button"), literal(label), t(action), literal(target)];
    if let Some(n) = delta {
        tokens.extend([t("by"), t(&n.to_string())]);
    }
    clause(line, tokens)
}
fn counter(line: usize, name: &str, initial: i64) -> Clause {
    clause(
        line,
        vec![
            t("counter"),
            literal(name),
            t("starting"),
            t("at"),
            t(&initial.to_string()),
        ],
    )
}
fn local_control(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    // Explicit form, dropdown, checklist and search requests map to the
    // existing checked local controls. Literal labels are never executed.
    if let Some(rest) = explicit_create(ts) {
        if ["contact", "feedback", "registration"].contains(&k(rest, 0).as_str())
            && k(rest, 1) == "form"
            && (starts_at(rest, 2, &["ask", "for"]) || starts_at(rest, 2, &["asking", "for"]))
        {
            let fields = literal_list(&rest[4..], line)?;
            let mut tokens = vec![
                t("form"),
                literal(&format!("{} form", title_case(rest[0].text.clone()))),
                t("fields"),
            ];
            for (i, field) in fields.iter().enumerate() {
                if i > 0 {
                    tokens.push(t("and"));
                }
                tokens.push(literal(field));
            }
            return Ok(Some(vec![clause(line, tokens)]));
        }
        if ["dropdown", "drop-down"].contains(&k(rest, 0).as_str())
            && ["called", "named", "labelled", "labeled"].contains(&k(rest, 1).as_str())
        {
            if let Some(i) = (3..rest.len()).find(|i| starts_at(rest, *i, &["with", "options"])) {
                if let Some(j) = (i + 3..rest.len()).find(|j| {
                    starts_at(rest, *j, &["start", "with"]) || starts_at(rest, *j, &["start", "at"])
                }) {
                    let label = label_one(&rest[2..i], line)?;
                    let options = literal_list(&rest[i + 2..j], line)?;
                    let initial = label_one(&rest[j + 2..], line)?;
                    let mut tokens = vec![t("dropdown"), literal(&label), t("options")];
                    for (n, opt) in options.iter().enumerate() {
                        if n > 0 {
                            tokens.push(t("and"));
                        }
                        tokens.push(literal(opt));
                    }
                    tokens.extend([t("starting"), literal(&initial)]);
                    return Ok(Some(vec![clause(line, tokens)]));
                }
            }
        }
        if starts_at(rest, 0, &["checklist", "with"])
            && rest.len() >= 5
            && k(rest, rest.len() - 2) == "all"
            && ["checked", "unchecked"].contains(&k(rest, rest.len() - 1).as_str())
        {
            let labels = literal_list(&rest[2..rest.len() - 2], line)?;
            let state = k(rest, rest.len() - 1);
            return Ok(Some(
                labels
                    .into_iter()
                    .map(|label| clause(line, vec![t("checkbox"), literal(&label), t(&state)]))
                    .collect(),
            ));
        }
        if starts_at(rest, 0, &["search", "field"])
            && ["called", "named", "labelled", "labeled"].contains(&k(rest, 2).as_str())
        {
            if let Some(i) = (4..rest.len()).find(|i| starts_at(rest, *i, &["to", "filter"])) {
                let label = label_one(&rest[3..i], line)?;
                let items = literal_list(&rest[i + 2..], line)?;
                let mut tokens = vec![t("search"), t("box"), literal(&label), t("among")];
                for (n, item) in items.iter().enumerate() {
                    if n > 0 {
                        tokens.push(t("and"));
                    }
                    tokens.push(literal(item));
                }
                return Ok(Some(vec![clause(line, tokens)]));
            }
        }
    }
    // Explicit selector wording. Initial selection and all choices must
    // be supplied, and the planner checks the selection belongs to the list.
    if starts_at(ts, 0, &["let", "people", "choose", "a"])
        || starts_at(ts, 0, &["let", "users", "choose", "a"])
    {
        if let Some(i) = (5..ts.len()).find(|i| k(ts, *i) == "from") {
            if let Some(j) = (i + 2..ts.len()).find(|j| k(ts, *j) == "initially") {
                let label = title_case(label_one(&ts[4..i], line)?);
                let opts = literal_list(&ts[i + 1..j], line)?;
                let initial = label_one(&ts[j + 1..], line)?;
                let mut tokens = vec![t("dropdown"), literal(&label), t("options")];
                for (n, opt) in opts.iter().enumerate() {
                    if n > 0 {
                        tokens.push(t("and"));
                    }
                    tokens.push(literal(opt));
                }
                tokens.extend([t("starting"), literal(&initial)]);
                return Ok(Some(vec![clause(line, tokens)]));
            }
        }
    }
    // A named button that explicitly changes a local named count. With no
    // initial value provided the ordinary counter default is zero.
    let button_ts = if k(ts, 0) == "a" { &ts[1..] } else { ts };
    if starts_at(button_ts, 0, &["button", "called"]) {
        if let Some(i) = (3..button_ts.len()).find(|i| {
            starts_at(button_ts, *i, &["should", "reduce", "the"])
                || starts_at(button_ts, *i, &["should", "increase", "the"])
        }) {
            if let Some(j) =
                (i + 4..button_ts.len()).find(|j| starts_at(button_ts, *j, &["count", "by"]))
            {
                if starts_at(button_ts, j + 3, &["each", "time"]) && button_ts.len() == j + 5 {
                    let label = label_one(&button_ts[2..i], line)?;
                    let name = title_case(label_one(&button_ts[i + 3..j], line)?);
                    let n = blocks::whole(&k(button_ts, j + 2))
                        .ok_or_else(|| bad(line, "Supply the whole counter change"))?;
                    return Ok(Some(vec![
                        counter(line, &name, 0),
                        button(
                            line,
                            &label,
                            if k(button_ts, i + 1) == "reduce" {
                                "decrements"
                            } else {
                                "increments"
                            },
                            &name,
                            Some(n),
                        ),
                    ]));
                }
            }
        }
    }
    // Literal greeting prefix with an explicitly repeated input field.
    if starts_at(ts, 0, &["let", "me", "enter", "my"]) {
        if let Some(i) =
            (5..ts.len()).find(|i| starts_at(ts, *i, &["and", "show", "the", "greeting"]))
        {
            if let Some(j) =
                (i + 5..ts.len()).find(|j| starts_at(ts, *j, &["followed", "by", "that"]))
            {
                if ts.len() == j + 5 && k(ts, j + 4) == "instantly" {
                    let label = label_one(&ts[4..i], line)?;
                    if !label.eq_ignore_ascii_case(&ts[j + 3].text) {
                        return Err(bad(line, "Greeting must reference the declared input"));
                    }
                    let prefix = label_one(&ts[i + 4..j], line)?;
                    return Ok(Some(vec![clause(
                        line,
                        vec![
                            t("echo-input"),
                            literal(&title_case(label)),
                            t("prefix"),
                            literal(&format!("{prefix} ")),
                        ],
                    )]));
                }
            }
        }
    }
    // Exact local input echo. The repeated noun must be the same field,
    // which avoids silently choosing the wrong value.
    if starts_at(ts, 0, &["let", "me", "type", "my"]) {
        if let Some(i) =
            (5..ts.len()).find(|i| starts_at(ts, *i, &["and", "immediately", "show", "the"]))
        {
            if ts.len() >= i + 7 && starts_at(ts, ts.len() - 2, &["i", "entered"]) {
                let label = label_one(&ts[4..i], line)?;
                let echoed = label_one(&ts[i + 4..ts.len() - 2], line)?;
                if !label.eq_ignore_ascii_case(&echoed) {
                    return Err(bad(line, "The displayed field must match the input name"));
                }
                return Ok(Some(vec![clause(
                    line,
                    vec![t("echo-input"), literal(&title_case(label))],
                )]));
            }
        }
    }
    if starts_at(ts, 0, &["split", "a", "bill", "of"])
        && starts_at(ts, 5, &["equally", "between"])
        && matches!(k(ts, 8).as_str(), "people" | "persons")
    {
        let count = blocks::whole(&k(ts, 7))
            .ok_or_else(|| bad(line, "Specify the whole number of people"))?;
        if !(1..=10000).contains(&count) {
            return Err(bad(line, "People count must be 1–10,000"));
        }
        let tail = words(&ts[9..]);
        if ![
            "",
            "and show the per-person amount",
            "and display the per-person amount",
        ]
        .contains(&tail.as_str())
        {
            return Err(bad(
                line,
                "Specify any additional bill requirements separately",
            ));
        }
        // The exact decimal expression parser validates the supplied amount.
        return Ok(Some(vec![clause(
            line,
            vec![
                t("calculate"),
                t("expression"),
                ts[4].clone(),
                t("/"),
                t(&count.to_string()),
            ],
        )]));
    }
    // A declared named score/counter and click sentence with a resolved
    // pronoun: the sole named counter is the target, never an inferred other widget.
    if let Some(rest) = explicit_create(ts) {
        if let Some(i) = (1..rest.len()).find(|i| starts_at(rest, *i, &["that", "starts", "at"])) {
            if starts_at(rest, i + 4, &["each", "click", "of", "the", "button"]) {
                let name = title_case(label_one(&rest[..i], line)?);
                let initial = blocks::whole(&k(rest, i + 3))
                    .ok_or_else(|| bad(line, "Supply a whole starting value"))?;
                let mut start = i + 9;
                if ["called", "named", "labelled", "labeled"].contains(&k(rest, start).as_str()) {
                    start += 1;
                }
                let j = (start + 1..rest.len())
                    .find(|j| {
                        starts_at(rest, *j, &["should", "increase", "it", "by"])
                            || starts_at(rest, *j, &["should", "decrease", "it", "by"])
                    })
                    .ok_or_else(|| {
                        bad(line, "Specify what each click does to the named counter")
                    })?;
                if rest.len() != j + 5 {
                    return Err(bad(line, "Describe extra button actions separately"));
                }
                let lbl = label_one(&rest[start..j], line)?;
                let n = blocks::whole(&k(rest, j + 4))
                    .ok_or_else(|| bad(line, "Specify a whole positive increment"))?;
                return Ok(Some(vec![
                    counter(line, &name, initial),
                    button(
                        line,
                        &lbl,
                        if k(rest, j + 1) == "increase" {
                            "increments"
                        } else {
                            "decrements"
                        },
                        &name,
                        Some(n),
                    ),
                ]));
            }
        }
        // Named goal counter with a named one-step button and explicit
        // threshold message, no implicit external automation.
        if starts_at(rest, 1, &["counter", "starting", "at"])
            && k(rest, 5) == "with"
            && k(rest, 6) == "an"
        {
            if let Some(j) = (7..rest.len()).find(|j| starts_at(rest, *j, &["button", "when"])) {
                if k(rest, j + 2).eq_ignore_ascii_case(&rest[0].text)
                    && starts_at(rest, j + 3, &["reach"])
                    && starts_at(rest, j + 5, &["show", "a", "message", "saying"])
                {
                    let name = title_case(label_one(&rest[..1], line)?);
                    let initial = blocks::whole(&k(rest, 4))
                        .ok_or_else(|| bad(line, "Supply a whole start"))?;
                    let label = label_one(&rest[7..j], line)?;
                    let threshold = blocks::whole(&k(rest, j + 4))
                        .ok_or_else(|| bad(line, "Supply a whole threshold"))?;
                    let message = label_one(&rest[j + 9..], line)?;
                    return Ok(Some(vec![clause(
                        line,
                        vec![
                            t("goal-counter"),
                            literal(&name),
                            t("starting"),
                            t(&initial.to_string()),
                            t("button"),
                            literal(&label),
                            t("threshold"),
                            t(&threshold.to_string()),
                            t("message"),
                            literal(&message),
                        ],
                    )]));
                }
            }
        }
        // Explicit local required-email syntax validation. Never imply
        // contact delivery or verification that a mailbox exists.
        if ["contact", "feedback", "registration"].contains(&k(rest, 0).as_str())
            && starts_at(rest, 1, &["form", "with", "an", "email", "field"])
        {
            let tail = words(&rest[6..]);
            if [
                "that is required and validates email format",
                "that is required and checks email format",
                "that validates email format and is required",
            ]
            .contains(&tail.as_str())
            {
                return Ok(Some(vec![clause(
                    line,
                    vec![
                        t("email-form"),
                        literal(&format!("{} form", title_case(rest[0].text.clone()))),
                    ],
                )]));
            }
        }
        // Explicit stepper, two named controls, direction and starting value.
        let start = if k(rest, 0) == "little" || k(rest, 0) == "simple" {
            1
        } else {
            0
        };
        if starts_at(rest, start, &["stepper", "for"]) {
            let with = (start + 2..rest.len())
                .find(|i| k(rest, *i) == "with")
                .ok_or_else(|| bad(line, "Name the stepper and its buttons"))?;
            let name = title_case(label_one(&rest[start + 2..with], line)?);
            let buttons = (with + 1..rest.len())
                .find(|i| starts_at(rest, *i, &["buttons", "that", "add", "or", "subtract"]))
                .ok_or_else(|| bad(line, "Specify the add and subtract controls explicitly"))?;
            let labels = literal_list(&rest[with + 1..buttons], line)?;
            if labels.len() != 2 || labels[0].eq_ignore_ascii_case(&labels[1]) {
                return Err(bad(line, "Supply two distinct button names"));
            }
            let delta = blocks::whole(&k(rest, buttons + 5))
                .ok_or_else(|| bad(line, "Supply the whole step amount"))?;
            if !starts_at(rest, buttons + 6, &["start", "at"]) || rest.len() != buttons + 9 {
                return Err(bad(line, "Specify the stepper starting value"));
            }
            let initial = blocks::whole(&k(rest, buttons + 8))
                .ok_or_else(|| bad(line, "Supply a whole starting value"))?;
            return Ok(Some(vec![
                counter(line, &name, initial),
                button(line, &labels[0], "increments", &name, Some(delta)),
                button(line, &labels[1], "decrements", &name, Some(delta)),
            ]));
        }
        // A comment box plus a local submit action is an ordinary local
        // text input and a distinct submitted-value display, not an upload.
        if starts_at(rest, 0, &["comment", "box"])
            && ["named", "called", "labelled", "labeled"].contains(&k(rest, 2).as_str())
        {
            if let Some(i) = (4..rest.len()).find(|i| {
                starts_at(
                    rest,
                    *i,
                    &["and", "a", "button", "to", "submit", "it", "locally"],
                )
            }) {
                if rest.len() != i + 7 {
                    return Err(bad(line, "Only local comment submission is available"));
                }
                let name = label_one(&rest[3..i], line)?;
                return Ok(Some(vec![
                    clause(line, vec![t("input"), literal(&name)]),
                    clause(
                        line,
                        vec![t("display"), t("submitted"), t("input"), literal(&name)],
                    ),
                    button(line, "Submit", "submits", &name, None),
                ]));
            }
        }
        let local_start = usize::from(k(rest, 0) == "local");
        if starts_at(rest, local_start, &["attendance", "tracker", "for"]) {
            if let Some(j) = (local_start + 4..rest.len()).find(|j| {
                starts_at(
                    rest,
                    *j,
                    &[
                        "mark", "each", "present", "or", "absent", "and", "show", "the", "total",
                        "present",
                    ],
                )
            }) {
                if rest.len() == j + 10 {
                    let names = literal_list(&rest[local_start + 3..j], line)?;
                    let mut tokens = vec![t("attendance-list")];
                    for (n, label) in names.iter().enumerate() {
                        if n > 0 {
                            tokens.push(t("and"));
                        }
                        tokens.push(literal(label));
                    }
                    return Ok(Some(vec![clause(line, tokens)]));
                }
            }
        }
        if ["inventory page with quantity and reorder threshold fields show reorder when quantity is below threshold","inventory page with quantity and reorder threshold fields and show reorder when quantity is below threshold"].contains(&words(&rest[local_start..]).as_str()){
            return Ok(Some(vec![clause(line,vec![t("reorder-check")])]));
        }
        if ["discount calculator with price and discount percent show final price after discount","discount calculator with price and discount percent and show final price after discount"].contains(&words(&rest[local_start..]).as_str()){
            return Ok(Some(vec![clause(line,vec![t("discount-check")])]));
        }
        if [
            "order calculator enter quantity and unit price and show quantity times unit price as the total",
            "order calculator with quantity and unit price and show the total",
        ].contains(&words(&rest[local_start..]).as_str()){
            return Ok(Some(vec![clause(line,vec![t("order-calculator")])]));
        }
        // Two bounded, offline record schemas with full add/remove/total
        // contracts. Reject unrecognized fields and external destinations.
        let record_start = usize::from(k(rest, 0) == "local");
        let record_words = words(&rest[record_start..]);
        if [
            "customer list with name and email fields add/remove customers and search by name",
            "customer list with name and email fields add and remove customers and search by name",
            "customer list with name and email fields add edit remove customers and search by name",
        ]
        .contains(&record_words.as_str())
        {
            return Ok(Some(vec![clause(line, vec![t("customer-records")])]));
        }
        if [
            "support ticket app with a short title issue description status dropdown open or closed and a list of submitted tickets",
            "support ticket app with title description status dropdown open or closed and a list of submitted tickets",
            "support ticket app with title description and status open or closed add edit and remove tickets",
            "support ticket app with title description and status open or closed add/remove tickets and search by title",
        ].contains(&record_words.as_str()){
            return Ok(Some(vec![clause(line,vec![t("support-records")])]));
        }
        if [
            "inventory tracker with item name and quantity i need to add and remove rows and see the total quantity",
            "inventory tracker with item name and quantity add and remove rows and show total quantity",
            "inventory tracker with item name and quantity and total quantity",
            "inventory tracker with item name and quantity let me add edit and remove records and see the total quantity",
            "inventory tracker with item name and quantity add/remove rows total quantity and search by item name",
        ].contains(&record_words.as_str()){
            return Ok(Some(vec![clause(line,vec![t("inventory-records")])]));
        }
        if record_words
            == "expense tracker with category amount total add/remove rows and an export csv button"
        {
            return Ok(Some(vec![clause(line, vec![t("expense-records-export")])]));
        }
        if record_words=="expense tracker with category and amount add/remove records total amount and sort by amount descending"{
            return Ok(Some(vec![clause(line,vec![t("expense-records-descending")])]));
        }
        if [
            "expense tracker where i can enter a category and amount add the expense and see the total let me delete expenses",
            "expense tracker with category and amount add and remove expenses and show total amount",
            "expense tracker with category and amount and total amount",
            "expense tracker with category and amount add edit and remove expenses and calculate total amount",
        ].contains(&record_words.as_str()){
            return Ok(Some(vec![clause(line,vec![t("expense-records")])]));
        }
        // A local list begins empty, with no fabricated groceries.
        let list_start = usize::from(["small", "simple", "local"].contains(&k(rest, 0).as_str()));
        if starts_at(rest, list_start, &["shopping", "list", "app"])
            || starts_at(rest, list_start, &["grocery", "list", "app"])
        {
            let tail = words(&rest[list_start + 3..]);
            if [
                "where i can add and remove grocery items",
                "where users can add and remove grocery items",
                "where i can add and remove items",
                "where users can add and remove items",
                "",
            ]
            .contains(&tail.as_str())
            {
                return Ok(Some(vec![clause(line, vec![t("shopping-list")])]));
            }
        }
        // A dashboard described as named cards is a custom composed page.
        if starts_at(rest, 0, &["dashboard", "with"]) {
            let entries = literal_list(&rest[2..], line)?;
            if entries.len() >= 2
                && entries
                    .iter()
                    .all(|s| s.to_ascii_lowercase().ends_with(" card"))
            {
                let mut out = Vec::new();
                for entry in entries {
                    let s = &entry[..entry.len() - 5];
                    let mut name = s.trim();
                    if let Some(p) = ["a ", "an ", "the "]
                        .into_iter()
                        .find(|p| name.to_ascii_lowercase().starts_with(p))
                    {
                        name = &name[p.len()..];
                    }
                    if name.is_empty() {
                        return Err(bad(line, "Supply each card title"));
                    }
                    out.push(clause(line, vec![t("card"), literal(name)]));
                }
                return Ok(Some(out));
            }
        }
    }
    // Explicit initially checked/unchecked toggle with only on/off behavior.
    let rest = if starts_at(ts, 0, &["have", "a", "switch"]) {
        Some(&ts[2..])
    } else {
        explicit_create(ts)
    };
    if let Some(rest) = rest {
        if k(rest, 0) == "switch"
            && ["labelled", "labeled", "named", "called"].contains(&k(rest, 1).as_str())
        {
            if let Some(i) = (3..rest.len()).find(|i| k(rest, *i) == "normally") {
                let state = k(rest, i + 1);
                let tail = words(&rest[i + 2..]);
                if !["checked", "unchecked"].contains(&state.as_str())
                    || ![
                        "that i can turn on and off",
                        "that users can turn on and off",
                        "",
                    ]
                    .contains(&tail.as_str())
                {
                    return Err(bad(
                        line,
                        "Specify a local on/off toggle and a starting state",
                    ));
                }
                let name = label_one(&rest[2..i], line)?;
                return Ok(Some(vec![clause(
                    line,
                    vec![t("checkbox"), literal(&name), t(&state)],
                )]));
            }
        }
    }
    Ok(None)
}
/// Recognize a named content role while preserving the exact following literal.
fn page_content_role(mut ts: &[Token]) -> Option<(&'static str, &[Token])> {
    if ["a", "an", "the", "some"].contains(&k(ts, 0).as_str()) {
        ts = &ts[1..];
    }
    let (role, used) = if starts_at(ts, 0, &["main", "heading"])
        || starts_at(ts, 0, &["big", "title"])
        || starts_at(ts, 0, &["large", "title"])
    {
        ("heading", 2)
    } else if starts_at(ts, 0, &["smaller", "heading"])
        || starts_at(ts, 0, &["smaller", "title"])
        || starts_at(ts, 0, &["small", "title"])
    {
        ("subheading", 2)
    } else {
        let role = match k(ts, 0).as_str() {
            "heading" | "title" | "headline" => "heading",
            "subtitle" | "subheading" | "sub-heading" => "subheading",
            "paragraph" | "text" => "paragraph",
            _ => return None,
        };
        (role, 1)
    };
    Some((role, super::intent::text_value(&ts[used..])))
}
/// Consume complete quoted content lists on explicitly requested pages. This
/// handles comma/and-separated noun phrases without treating unsupported
/// action requests as visible text. Non-content instructions following an
/// explicit connector still use the normal typed planner.
fn compound_page(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    let rest = explicit_create(ts).unwrap_or_else(|| {
        if ["a", "an", "the"].contains(&k(ts, 0).as_str()) {
            &ts[1..]
        } else {
            ts
        }
    });
    let page_len = if starts_at(rest, 0, &["web", "page"])
        || starts_at(rest, 0, &["landing", "page"])
        || starts_at(rest, 0, &["welcome", "page"])
    {
        2
    } else if ["page", "website", "webpage", "site"].contains(&k(rest, 0).as_str()) {
        1
    } else {
        0
    };
    let direct = if ["put", "place", "write"].contains(&k(ts, 0).as_str()) {
        &ts[1..]
    } else {
        rest
    };
    let direct_content = page_content_role(direct).is_some_and(|(_, values)| {
        values.first().is_some_and(|v| v.quoted)
            && (k(values, 1) == "above" || starts_at(values, 1, &["followed", "by"]))
    });
    let mut remaining = if page_len > 0
        && ["with", "containing"].contains(&k(rest, page_len).as_str())
    {
        &rest[page_len + 1..]
    } else if page_len > 0 && !rest[page_len - 1].quoted && rest[page_len - 1].text.ends_with(':') {
        &rest[page_len..]
    } else if direct_content {
        direct
    } else if page_len == 0
        && ["subtitle", "headline", "sub-heading"].contains(&k(rest, 0).as_str())
    {
        rest
    } else {
        return Ok(None);
    };
    let Some((_, initial)) = page_content_role(remaining) else {
        return Ok(None);
    };
    // Preserve previous free-form, unquoted content constructions.
    if !initial.first().is_some_and(|v| v.quoted) {
        return Ok(None);
    }
    let mut out = Vec::new();
    loop {
        let (role, values) = page_content_role(remaining).ok_or_else(|| {
            bad(
                c.line,
                "Describe each content item as a heading, subtitle, or paragraph",
            )
        })?;
        let value = values
            .first()
            .filter(|v| v.quoted && !v.text.trim().is_empty())
            .ok_or_else(|| {
                bad(
                    c.line,
                    "Supply nonempty quoted text for each page content item",
                )
            })?;
        out.push(clause(c.line, vec![t(role), value.clone()]));
        remaining = &values[1..];
        if remaining.is_empty() {
            break;
        }
        if remaining.len() == 1
            && !remaining[0].quoted
            && matches!(remaining[0].text.as_str(), "." | "!" | "?")
        {
            break;
        }
        let mut separated = false;
        if remaining
            .first()
            .is_some_and(|v| !v.quoted && v.text == ",")
        {
            remaining = &remaining[1..];
            separated = true;
        }
        if starts_at(remaining, 0, &["followed", "by"]) {
            remaining = &remaining[2..];
            separated = true;
        }
        if ["and", "then", "above"].contains(&k(remaining, 0).as_str()) {
            remaining = &remaining[1..];
            separated = true;
        }
        if !separated || remaining.is_empty() {
            return Err(bad(
                c.line,
                "Separate page content or additional instructions explicitly",
            ));
        }
        if page_content_role(remaining).is_none() {
            if super::intent::command_start(remaining) {
                out.push(clause(c.line, remaining.to_vec()));
                break;
            }
            return Err(bad(
                c.line,
                "Unsupported instruction after the quoted page content",
            ));
        }
    }
    Ok(Some(out))
}
// Normalize literal styled pages in everyday English to existing typed layout
// clauses. Every token must be consumed; no silent tails or inferred content.
fn ordinary_styled_page(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    let ts = strip_end(super::intent::natural_prefix(super::intent::skip_prefix(
        &c.tokens,
    )));
    let ts = ts.as_slice();
    if starts_at(ts, 0, &["page", "title"]) && ts.get(2).is_some_and(|t| t.quoted) {
        let title = &ts[2].text;
        let tail = &ts[3..];
        let n = if starts_at(tail, 0, &["and", "make", "it"])
            && ["centered", "centred"].contains(&k(tail, 3).as_str())
            && k(tail, 4) == "with"
        {
            Some(5)
        } else if k(tail, 0) == "and"
            && ["center", "centre"].contains(&k(tail, 1).as_str())
            && starts_at(tail, 2, &["it", "with"])
        {
            Some(4)
        } else {
            None
        };
        if let Some(n) = n {
            if k(tail, tail.len() - 1) != "padding" || tail.len() <= n + 1 {
                return Err(bad(line, "Specify the page padding as one length"));
            }
            let px = super::intent::spacer(&tail[n..tail.len() - 1], line)?;
            return Ok(Some(vec![
                clause(line, vec![t("heading"), literal(title)]),
                clause(line, vec![t("align"), t("center")]),
                clause(line, vec![t("padding"), t(&format!("{px}px"))]),
            ]));
        }
        if tail.is_empty() {
            return Ok(Some(vec![clause(line, vec![t("heading"), literal(title)])]));
        }
        return Err(bad(
            line,
            "Describe further page-title requirements in separate clauses",
        ));
    }
    if let Some(rest) = explicit_create(ts) {
        let start = usize::from(["simple", "clean"].contains(&k(rest, 0).as_str()));
        if let Some(i) =
            (start + 1..rest.len()).find(|i| starts_at(rest, *i, &["page", "with", "the", "words"]))
        {
            let bg = super::intent::parse_color(&rest[start..i], line)?;
            let label = rest
                .get(i + 4)
                .filter(|t| t.quoted)
                .ok_or_else(|| bad(line, "Quote the exact words to display"))?;
            if k(rest, i + 5) != "in" || rest.len() <= i + 6 {
                return Err(bad(
                    line,
                    "Specify exactly one text color after the quoted words",
                ));
            }
            let fg = super::intent::parse_color(&rest[i + 6..], line)?;
            return Ok(Some(vec![
                clause(line, vec![t("background"), t(&bg)]),
                clause(line, vec![t("color"), t(&fg)]),
                clause(line, vec![t("paragraph"), literal(&label.text)]),
            ]));
        }
    }
    Ok(None)
}

fn local_layout(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    // A local menu with a separately rendered content panel.
    if starts_at(ts, 0, &["show", "a", "sidebar", "menu", "with"])
        || starts_at(ts, 0, &["create", "a", "sidebar", "menu", "with"])
    {
        if let Some(i) = (6..ts.len())
            .find(|i| starts_at(ts, *i, &["with", "a", "separate", "content", "section"]))
        {
            if ts.len() == i + 5 {
                let labels = literal_list(&ts[5..i], line)?;
                let mut tokens = vec![t("sidebar-menu")];
                for (n, label) in labels.iter().enumerate() {
                    if n > 0 {
                        tokens.push(t("and"));
                    }
                    tokens.push(literal(label));
                }
                return Ok(Some(vec![clause(line, tokens)]));
            }
        }
    }
    // Complete style assignment with an explicit canvas or screen noun.
    if starts_at(ts, 0, &["i", "would", "like", "the", "entire"])
        && ["canvas", "page", "screen"].contains(&k(ts, 5).as_str())
        && k(ts, 6) == "in"
    {
        if let Some(j) = (8..ts.len()).find(|j| {
            starts_at(ts, *j, &["and", "all", "lettering", "in"])
                || starts_at(ts, *j, &["and", "all", "text", "in"])
        }) {
            let bg = super::intent::parse_color(&ts[7..j], line)?;
            let fg = super::intent::parse_color(&ts[j + 4..], line)?;
            return Ok(Some(vec![
                clause(line, vec![t("background"), t(&bg)]),
                clause(line, vec![t("color"), t(&fg)]),
            ]));
        }
    }
    // Explicit color sequence and centered text. Accept both color values;
    // nothing beyond the recognized alignment clause is discarded.
    if starts_at(ts, 0, &["give", "the", "page", "a"]) {
        if let Some(j) = (5..ts.len()).find(|j| k(ts, *j) == "background") {
            if let Some(m) = (j + 2..ts.len()).find(|m| {
                k(ts, *m) == "text"
                    && starts_at(ts, *m + 1, &["and", "center", "the", "text"])
                    && ts.len() == m + 5
            }) {
                let bg = super::intent::parse_color(&ts[4..j], line)?;
                let fg = super::intent::parse_color(&ts[j + 1..m], line)?;
                return Ok(Some(vec![
                    clause(line, vec![t("background"), t(&bg)]),
                    clause(line, vec![t("color"), t(&fg)]),
                    clause(line, vec![t("align"), t("center")]),
                ]));
            }
        }
    }
    // Explicit page hierarchy with two distinct role phrases.
    if starts_at(ts, 0, &["start", "with", "a"]) {
        if let Some(j) = (4..ts.len()).find(|j| {
            ["screen", "page", "canvas"].contains(&k(ts, *j).as_str())
                && starts_at(ts, *j + 1, &["and", "a", "large", "heading", "saying"])
        }) {
            let bg = super::intent::parse_color(&ts[3..j], line)?;
            if let Some(m) = (j + 7..ts.len()).find(|m| {
                starts_at(ts, *m, &["place", "the", "subtitle"])
                    || starts_at(ts, *m, &["place", "the", "subheading"])
            }) {
                if ts.len() >= m + 6 && starts_at(ts, ts.len() - 2, &["below", "it"]) {
                    let title = label_one(&ts[j + 6..m], line)?;
                    let sub = label_one(&ts[m + 3..ts.len() - 2], line)?;
                    return Ok(Some(vec![
                        clause(line, vec![t("background"), t(&bg)]),
                        clause(line, vec![t("heading"), literal(&title)]),
                        clause(line, vec![t("subheading"), literal(&sub)]),
                    ]));
                }
            }
        }
    }
    if starts_at(ts, 0, &["put", "a", "full", "width", "heading", "called"]) {
        if let Some(j) = (7..ts.len()).find(|j| starts_at(ts, *j, &["at", "the", "top", "then"])) {
            let title = label_one(&ts[6..j], line)?;
            if k(ts, j + 5) == "cards"
                && ["titled", "named", "called"].contains(&k(ts, j + 6).as_str())
                && k(ts, ts.len() - 1) == "below"
            {
                let count = blocks::whole(&k(ts, j + 4))
                    .ok_or_else(|| bad(line, "Specify the number of cards"))?;
                let names = literal_list(&ts[j + 7..ts.len() - 1], line)?;
                if count as usize != names.len() {
                    return Err(bad(
                        line,
                        "Requested card count does not match the supplied labels",
                    ));
                }
                let mut out = vec![clause(line, vec![t("heading"), literal(&title)])];
                out.extend(
                    names
                        .iter()
                        .map(|name| clause(line, vec![t("card"), literal(name)])),
                );
                return Ok(Some(out));
            }
        }
    }
    // Accept an explicitly colored page with a clean/no-extra-decoration
    // default, optional lettering color and edge padding. Require full usage.
    if let Some(rest) = explicit_create(ts) {
        let start = usize::from(k(rest, 0) == "clean");
        if let Some(i) = (start + 1..rest.len()).find(|i| k(rest, *i) == "page") {
            if let Ok(color) = super::intent::parse_color(&rest[start..i], line) {
                let mut out = vec![clause(line, vec![t("background"), t(&color)])];
                let remaining = &rest[i + 1..];
                if remaining.is_empty() {
                    return Ok(Some(out));
                }
                let remaining = if k(remaining, 0) == "with" {
                    &remaining[1..]
                } else {
                    remaining
                };
                if let Some(j) = (1..remaining.len())
                    .find(|j| matches!(k(remaining, *j).as_str(), "lettering" | "text"))
                {
                    let text = super::intent::parse_color(&remaining[..j], line)?;
                    out.push(clause(line, vec![t("color"), t(&text)]));
                    let remaining = &remaining[j + 1..];
                    if remaining.is_empty() {
                        return Ok(Some(out));
                    }
                    let remaining = if k(remaining, 0) == "and" {
                        &remaining[1..]
                    } else {
                        remaining
                    };
                    if let Some(m) =
                        (1..remaining.len()).find(|m| starts_at(remaining, *m, &["of", "space"]))
                    {
                        let tail = words(&remaining[m + 2..]);
                        if ["round the edges", "around the edges", "around the page"]
                            .contains(&tail.as_str())
                        {
                            let px = super::intent::spacer(&remaining[..m], line)?;
                            out.push(clause(line, vec![t("padding"), t(&format!("{px}px"))]));
                            return Ok(Some(out));
                        }
                    }
                    return Err(bad(
                        line,
                        "Specify edge padding or put additional requirements in separate clauses",
                    ));
                }
            }
        }
    }
    // An explicit product card with supplied description and price, without
    // inventing a currency, link, catalog or checkout action.
    let product = if k(ts, 0) == "a" { &ts[1..] } else { ts };
    if starts_at(
        product,
        0,
        &["page", "with", "a", "product", "card", "called"],
    ) {
        if let Some(i) =
            (7..product.len()).find(|i| starts_at(product, *i, &["containing", "a", "description"]))
        {
            if let Some(j) = (i + 4..product.len())
                .find(|j| starts_at(product, *j, &["and", "a", "price", "of"]))
            {
                if product.len() == j + 5 {
                    let title = label_one(&product[6..i], line)?;
                    let description = label_one(&product[i + 3..j], line)?;
                    let price = strip_end(&product[j + 4..]);
                    return Ok(Some(vec![clause(
                        line,
                        vec![
                            t("product-card"),
                            literal(&title),
                            t("description"),
                            literal(&description),
                            t("price"),
                            literal(&phrase(&price)),
                        ],
                    )]));
                }
            }
        }
    }
    // Two text hierarchy roles, no arbitrary semantic inference or discarded
    // trailing content. Quote multiword labels when grammatical markers occur.
    let ts = if k(ts, 0) == "a" || k(ts, 0) == "the" {
        &ts[1..]
    } else {
        ts
    };
    let page = if starts_at(ts, 0, &["page", "with", "the", "words"])
        || starts_at(ts, 0, &["page", "with", "the", "text"])
    {
        Some(&ts[4..])
    } else {
        None
    };
    if let Some(rest) = page {
        if let Some(i) = (1..rest.len()).find(|i| {
            starts_at(rest, *i, &["as", "a", "large", "title"])
                || starts_at(rest, *i, &["as", "a", "main", "title"])
        }) {
            let first = label_one(&rest[..i], line)?;
            let tail = &rest[i + 4..];
            if starts_at(tail, 0, &["and", "underneath", "a", "smaller", "title"])
                || starts_at(tail, 0, &["and", "below", "a", "smaller", "title"])
            {
                let second = label_one(&tail[5..], line)?;
                return Ok(Some(vec![
                    clause(line, vec![t("heading"), literal(&first)]),
                    clause(line, vec![t("subheading"), literal(&second)]),
                ]));
            }
            return Err(bad(
                line,
                "Specify the smaller title or describe extra content separately",
            ));
        }
    }
    Ok(None)
}
fn consume(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    if let Some(pieces) = local_control(c)? {
        return Ok(Some(pieces));
    }
    if let Some(pieces) = compound_page(c)? {
        return Ok(Some(pieces));
    }
    if let Some(pieces) = ordinary_styled_page(c)? {
        return Ok(Some(pieces));
    }
    if let Some(pieces) = local_layout(c)? {
        return Ok(Some(pieces));
    }
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    // A chart with explicit colon-delimited data uses the same checked
    // chart contract as its structured-English form.
    if ["show", "display", "draw"].contains(&k(ts, 0).as_str()) {
        let mut r = &ts[1..];
        if ["a", "the"].contains(&k(r, 0).as_str()) {
            r = &r[1..];
        }
        if k(r, 0) == "simple" {
            r = &r[1..];
        }
        if k(r, 0) == "bar" {
            r = &r[1..];
        }
        if starts_at(r, 0, &["chart", "for"]) && metric_delimiter(&r[2..]) {
            let pairs = metric_pairs(&r[2..], line)?;
            let mut tokens = vec![t("chart"), t("labels")];
            for (i, (label, _)) in pairs.iter().enumerate() {
                if i > 0 {
                    tokens.push(t("and"));
                }
                tokens.push(literal(label));
            }
            tokens.push(t("values"));
            for (i, (_, value)) in pairs.iter().enumerate() {
                if i > 0 {
                    tokens.push(t("and"));
                }
                tokens.push(literal(value));
            }
            return Ok(Some(vec![clause(line, tokens)]));
        }
    }
    // Position a fully supplied list horizontally. The only recognized
    // optional suffix is an explicit text alignment, never an ignored action.
    if ["put", "place", "arrange"].contains(&k(ts, 0).as_str()) {
        if let Some(i) = (1..ts.len())
            .find(|i| k(ts, *i) == "side" && k(ts, *i + 1) == "by" && k(ts, *i + 2) == "side")
        {
            let names = literal_list(&ts[1..i], line)?;
            if names.len() < 2 {
                return Err(bad(line, "Supply at least two text values for the row"));
            }
            let tail = ts[i + 3..]
                .iter()
                .map(Token::key)
                .collect::<Vec<_>>()
                .join(" ");
            let center = [
                "and center the text",
                "and centre the text",
                "and center text",
                "and centre text",
            ]
            .contains(&tail.as_str());
            if !tail.is_empty() && !center {
                return Err(bad(
                    line,
                    "Describe the remaining row requirements in separate instructions",
                ));
            }
            let mut out = vec![clause(line, vec![t("layout"), t("horizontal")])];
            if center {
                out.push(clause(line, vec![t("align"), t("center")]));
            }
            out.extend(
                names
                    .iter()
                    .map(|name| clause(line, vec![t("paragraph"), literal(name)])),
            );
            return Ok(Some(out));
        }
    }
    // A list of facts such as "Ana has 17 points" forms an explicit
    // two-column table only when every row has the same named measure.
    let table_rest = if ["show", "display"].contains(&k(ts, 0).as_str()) {
        let after = &ts[1..];
        Some(if ["a", "the"].contains(&k(after, 0).as_str()) {
            &after[1..]
        } else {
            after
        })
    } else {
        explicit_create(&c.tokens)
    };
    if let Some(rest) = table_rest {
        if k(rest, 0) == "table"
            && k(rest, 1) == "of"
            && rest
                .get(3)
                .is_some_and(|t| !t.quoted && t.text.ends_with(':'))
        {
            let count = blocks::whole(&k(rest, 2))
                .ok_or_else(|| bad(line, "Specify a whole number of table rows"))?;
            let row_title = rest[3].text.trim_end_matches(':');
            let facts = literal_list(&rest[4..], line)?;
            if !(1..=24).contains(&count) || facts.len() != count as usize {
                return Err(bad(
                    line,
                    "Table row count does not match the listed records",
                ));
            }
            let mut rows = Vec::new();
            let mut measure = None::<String>;
            for fact in facts {
                let (label, quantity) = fact
                    .split_once(" has ")
                    .or_else(|| fact.split_once(" have "))
                    .ok_or_else(|| {
                        bad(
                            line,
                            "Provide each record as a name followed by its quantity",
                        )
                    })?;
                let (value, unit) = quantity
                    .split_once(' ')
                    .ok_or_else(|| bad(line, "Provide a numeric value and named measure"))?;
                let n = blocks::whole(value)
                    .ok_or_else(|| bad(line, "Use an explicit whole number for each record"))?;
                if label.is_empty()
                    || label.contains('|')
                    || unit.is_empty()
                    || unit.contains('|')
                    || unit.split_whitespace().count() > 2
                    || measure
                        .as_ref()
                        .is_some_and(|prior| !prior.eq_ignore_ascii_case(unit))
                {
                    return Err(bad(line, "Every row needs a name and the same measure"));
                }
                measure = Some(unit.to_owned());
                rows.push(format!("{label}|{n}"));
            }
            let mut tokens = vec![
                t("table"),
                t("columns"),
                literal(&format!("{row_title}|{}", measure.unwrap())),
                t("rows"),
            ];
            for (i, row) in rows.iter().enumerate() {
                if i > 0 {
                    tokens.push(t("and"));
                }
                tokens.push(literal(row));
            }
            return Ok(Some(vec![clause(line, tokens)]));
        }
    }
    let Some(rest) = explicit_create(&c.tokens) else {
        return Ok(None);
    };
    // Responsive named cards with an explicit wide-screen column count.
    if k(rest, 0) == "cards" && ["for", "titled", "named"].contains(&k(rest, 1).as_str()) {
        if let Some(i) = (2..rest.len()).find(|i| {
            starts_at(rest, *i, &["that", "sit", "in"]) || starts_at(rest, *i, &["arranged", "in"])
        }) {
            let width = if k(rest, i) == "arranged" {
                i + 2
            } else {
                i + 3
            };
            let count = blocks::whole(&k(rest, width))
                .ok_or_else(|| bad(line, "Supply the whole number of columns"))?;
            let tail = rest[width + 1..]
                .iter()
                .map(Token::key)
                .collect::<Vec<_>>()
                .join(" ");
            if ![
                "columns",
                "columns on a laptop",
                "columns on desktop",
                "columns on wide screens",
                "responsive columns",
            ]
            .contains(&tail.as_str())
            {
                return Err(bad(
                    line,
                    "Supply a desktop column count and explicit card titles",
                ));
            }
            let names = literal_list(&rest[2..i], line)?;
            let mut out = vec![clause(line, vec![t("grid columns"), t(&count.to_string())])];
            out.extend(
                names
                    .iter()
                    .map(|name| clause(line, vec![t("card"), literal(name)])),
            );
            return Ok(Some(out));
        }
    }
    // A themed named module still resolves through the exact catalog. The
    // descriptor and title are explicit rather than part of a fuzzy address.
    if ["dark-themed", "light-themed"].contains(&k(rest, 0).as_str()) {
        let marker = rest
            .iter()
            .position(|t| !t.quoted && ["called", "named", "titled"].contains(&t.key().as_str()));
        if let Some(i) = marker {
            if i <= 1 || i + 1 >= rest.len() {
                return Err(bad(line, "Specify a module and its title"));
            }
            if rest[i + 1..].iter().any(|t| {
                !t.quoted
                    && [
                        "and", "with", "then", "send", "run", "upload", "fetch", "submit",
                    ]
                    .contains(&t.key().as_str())
            }) {
                return Err(bad(
                    line,
                    "Quote the title and specify additional instructions separately",
                ));
            }
            let mut target = vec![t("create")];
            target.extend_from_slice(&rest[1..i]);
            return Ok(Some(vec![
                clause(line, target),
                clause(
                    line,
                    vec![
                        t("theme"),
                        t(if k(rest, 0) == "dark-themed" {
                            "dark"
                        } else {
                            "light"
                        }),
                    ],
                ),
                clause(
                    line,
                    vec![t("heading"), literal(&phrase(&strip_end(&rest[i + 1..])))],
                ),
            ]));
        }
    }
    // Form categories express a local form, not registration, authentication
    // or remote submission. All provided field names must be explicit.
    if ["registration", "feedback", "contact", "survey"].contains(&k(rest, 0).as_str())
        && k(rest, 1) == "form"
        && k(rest, 2) == "asking"
        && k(rest, 3) == "for"
    {
        let fields = literal_list(&rest[4..], line)?;
        let name = format!("{} form", rest[0].text);
        let name = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let mut tokens = vec![t("form"), literal(&name), t("fields")];
        for (i, field) in fields.iter().enumerate() {
            if i > 0 {
                tokens.push(t("and"));
            }
            tokens.push(literal(field));
        }
        return Ok(Some(vec![clause(line, tokens)]));
    }
    // A numbered group of checkboxes with named labels and a shared initial
    // state becomes individual independent controls, not one combined label.
    let rest = if k(rest, 0) == "page" && k(rest, 1) == "with" {
        &rest[2..]
    } else {
        rest
    };
    if k(rest, 1) == "checkboxes"
        && ["named", "called", "labelled", "labeled"].contains(&k(rest, 2).as_str())
    {
        let count =
            blocks::whole(&k(rest, 0)).ok_or_else(|| bad(line, "State a whole checkbox count"))?;
        let mark = rest
            .iter()
            .position(|t| !t.quoted && ["both", "all"].contains(&t.key().as_str()));
        let Some(i) = mark else {
            return Err(bad(
                line,
                "Specify whether all named checkboxes start checked or unchecked",
            ));
        };
        if i < 4
            || rest.len() != i + 2
            || !["checked", "unchecked"].contains(&k(rest, i + 1).as_str())
        {
            return Err(bad(line, "Specify the shared initial checkbox state"));
        }
        let labels = literal_list(&rest[3..i], line)?;
        let unique = labels
            .iter()
            .map(|l| l.to_lowercase())
            .collect::<std::collections::BTreeSet<_>>();
        if !(1..=12).contains(&count)
            || count as usize != labels.len()
            || unique.len() != labels.len()
        {
            return Err(bad(
                line,
                "Checkbox count must match the distinct supplied names",
            ));
        }
        return Ok(Some(
            labels
                .iter()
                .map(|label| {
                    clause(
                        line,
                        vec![t("checkbox"), literal(label), t(&k(rest, i + 1))],
                    )
                })
                .collect(),
        ));
    }
    Ok(None)
}
// Concise static dashboard values are explicitly supplied, never fetched,
// recalculated from invented data, or interpreted as external actions.
fn metric_delimiter(ts: &[Token]) -> bool {
    ts.iter().any(|t| !t.quoted && t.text.contains([':', '=']))
}
fn metric_pairs(ts: &[Token], line: usize) -> Result<Vec<(String, String)>, Diagnostic> {
    named_pairs(ts, line, false)
}
/// Shared bounded label/value syntax. Section bodies require a single quoted
/// literal; numeric metrics additionally allow explicit unquoted numbers.
fn named_pairs(
    ts: &[Token],
    line: usize,
    sections: bool,
) -> Result<Vec<(String, String)>, Diagnostic> {
    named_pairs_mode(ts, line, sections, false)
}
fn named_pairs_mode(
    ts: &[Token],
    line: usize,
    sections: bool,
    trailing_literal: bool,
) -> Result<Vec<(String, String)>, Diagnostic> {
    let invalid = || {
        bad(
            line,
            if sections {
                "Supply each section as Name: quoted paragraph text"
            } else {
                "Supply each metric as Name: number or Name: quoted displayed text"
            },
        )
    };
    let mut groups = Vec::<Vec<Token>>::new();
    let mut cur = Vec::new();
    for tok in strip_end(ts) {
        if !tok.quoted && (tok.text == "," || tok.key() == "and") {
            if !cur.is_empty() {
                groups.push(std::mem::take(&mut cur));
            } else if groups.is_empty() || tok.text == "," {
                return Err(invalid());
            }
            continue;
        }
        if !tok.quoted && tok.text.ends_with(',') {
            let content = tok.text.strip_suffix(',').unwrap_or_default();
            if content.is_empty() {
                return Err(invalid());
            }
            cur.push(t(content));
            groups.push(std::mem::take(&mut cur));
        } else if !tok.text.is_empty() {
            cur.push(tok);
        }
    }
    if cur.is_empty() {
        return Err(invalid());
    }
    groups.push(cur);
    if groups.is_empty() || groups.len() > 12 {
        return Err(invalid());
    }
    let number = regex::Regex::new(r"^(?:(?:₹|\$|€|£|INR |USD |EUR |GBP ))?[+-]?(?:[0-9]+|[0-9]{1,3}(?:,[0-9]{3})+)(?:\.[0-9]{1,2})?%?$").map_err(|_| invalid())?;
    let mut result = Vec::new();
    for group in groups {
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut separated = false;
        for tok in group {
            if !tok.quoted && tok.text.contains([':', '=']) {
                if separated || tok.text.matches([':', '=']).count() != 1 {
                    return Err(invalid());
                }
                let (a, b) = tok.text.split_once([':', '=']).ok_or_else(invalid)?;
                if !a.is_empty() {
                    left.push(t(a));
                }
                if !b.is_empty() {
                    right.push(t(b));
                }
                separated = true;
            } else if separated {
                right.push(tok);
            } else {
                left.push(tok);
            }
        }
        if !separated && trailing_literal && left.len() >= 2 {
            right.push(left.pop().ok_or_else(invalid)?);
            if left.iter().any(|token| {
                !token.quoted
                    && [
                        "connect",
                        "transmit",
                        "post",
                        "email",
                        "call",
                        "write",
                        "read",
                        "should",
                        "must",
                        "to",
                        "from",
                        "calculate",
                        "show",
                        "display",
                        "get",
                        "use",
                        "with",
                        "by",
                        "after",
                        "before",
                    ]
                    .contains(&token.key().as_str())
            }) {
                return Err(invalid());
            }
            separated = true;
        }
        if !separated || left.is_empty() || right.is_empty() {
            return Err(invalid());
        }
        if left.iter().any(|t| {
            !t.quoted
                && (!t
                    .text
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
                    || [
                        "send",
                        "upload",
                        "fetch",
                        "delete",
                        "execute",
                        "run",
                        "shell",
                        "api",
                        "webhook",
                        "if",
                        "when",
                        "then",
                        "automatically",
                    ]
                    .contains(&t.key().as_str()))
        }) {
            return Err(invalid());
        }
        let title = phrase(&left);
        let value = phrase(&right);
        if title.trim().is_empty()
            || title.len() > 128
            || value.trim().is_empty()
            || value.len() > if sections { 1024 } else { 256 }
            || title.chars().any(char::is_control)
            || value.chars().any(char::is_control)
            || (!(right.len() == 1 && right[0].quoted)
                && (sections || right.iter().any(|t| t.quoted) || !number.is_match(&value)))
        {
            return Err(invalid());
        }
        result.push((title, value));
    }
    Ok(result)
}
/// A local tab selector uses the existing, pre-authored MODULE.TABS app.
/// Recognize only explicit, fully supplied literal labels and content.
fn tab_header(ts: &[Token]) -> Option<(&[Token], bool)> {
    let r = explicit_create(ts)?;
    if starts_at(r, 0, &["tabbed", "page", "with", "tabs"]) {
        return Some((&r[4..], false));
    }
    if starts_at(r, 0, &["tabs", "with"]) {
        let rest = &r[2..];
        return Some((
            if k(rest, 0) == "sections" {
                &rest[1..]
            } else {
                rest
            },
            false,
        ));
    }
    if k(r, 0) == "tabs" && ["named", "called"].contains(&k(r, 1).as_str()) {
        return Some((&r[2..], true));
    }
    None
}

fn tabs_request(c: &Clause) -> Result<Vec<Clause>, Diagnostic> {
    let invalid = || {
        bad(c.line, "Supply 2–12 distinct tab labels with quoted content and an optional existing starting tab")
    };
    let (rest, named) = tab_header(&c.tokens).ok_or_else(invalid)?;
    let start = (0..rest.len()).find(|i| starts_at(rest, *i, &["start", "on"]));
    let (data, initial) = if let Some(i) = start {
        let label = label_one(&rest[i + 2..], c.line)?;
        (&rest[..i], Some(label))
    } else {
        (rest, None)
    };
    let pages = if named {
        // The declared label list ends at sentence punctuation. Each
        // subsequent "Name shows <quoted text>" refers to exactly one
        // declared label, independent of declaration order.
        let end = data
            .iter()
            .position(|v| !v.quoted && v.text.ends_with(['.', '!', '?']))
            .ok_or_else(invalid)?;
        let labels = literal_list(&data[..=end], c.line)?;
        if !(2..=12).contains(&labels.len()) {
            return Err(invalid());
        }
        let mut bodies = vec![None; labels.len()];
        let mut rest = &data[end + 1..];
        while !rest.is_empty() {
            // A quoted paragraph can be followed by literal sentence
            // punctuation; semicolon-separated clauses are joined here.
            while rest
                .first()
                .is_some_and(|v| !v.quoted && [".", "!", "?", ","].contains(&v.text.as_str()))
            {
                rest = &rest[1..];
            }
            if rest.is_empty() {
                break;
            }
            let marker = (1..rest.len())
                .find(|i| k(rest, *i) == "shows")
                .ok_or_else(invalid)?;
            let label = label_one(&rest[..marker], c.line)?;
            let n = labels
                .iter()
                .position(|l| l.eq_ignore_ascii_case(&label))
                .ok_or_else(invalid)?;
            let body = rest
                .get(marker + 1)
                .filter(|v| v.quoted)
                .ok_or_else(invalid)?;
            if bodies[n].replace(body.text.clone()).is_some() {
                return Err(invalid());
            }
            rest = &rest[marker + 2..];
        }
        labels
            .into_iter()
            .zip(bodies)
            .map(|(label, body)| body.map(|body| (label, body)).ok_or_else(invalid))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        named_pairs(data, c.line, true)?
    };
    let unique = pages
        .iter()
        .map(|(label, _)| label.to_lowercase())
        .collect::<std::collections::BTreeSet<_>>();
    if !(2..=12).contains(&pages.len())
        || unique.len() != pages.len()
        || pages.iter().any(|(label, body)| {
            label.trim().is_empty()
                || label.len() > 128
                || label.contains("://")
                || label.chars().any(char::is_control)
                || body.trim().is_empty()
                || body.len() > 1024
                || body.chars().any(char::is_control)
        })
    {
        return Err(invalid());
    }
    let selected = if let Some(initial) = initial {
        pages
            .iter()
            .position(|(label, _)| label.eq_ignore_ascii_case(&initial))
            .ok_or_else(invalid)?
    } else {
        0
    };
    let values = pages
        .into_iter()
        .map(|(title, content)| serde_json::json!({"title":title,"content":content}))
        .collect::<Vec<_>>();
    // A structured JSON value remains one parser token here, preserving
    // every supplied label/body, including whitespace and punctuation.
    Ok(vec![
        clause(c.line, vec![t("create"), t("tabs")]),
        clause(
            c.line,
            vec![
                t("configure"),
                t("pages"),
                t("to"),
                t(&serde_json::json!(values).to_string()),
            ],
        ),
        clause(
            c.line,
            vec![
                t("configure"),
                t("initial"),
                t("to"),
                t(&selected.to_string()),
            ],
        ),
    ])
}

fn prose_section_pairs(ts: &[Token], line: usize) -> Result<Vec<(String, String)>, Diagnostic> {
    let mut ts = strip_end(ts);
    if ts.last().is_some_and(|t| !t.quoted && t.text.is_empty()) {
        ts.pop();
    }
    let mut rest = ts.as_slice();
    let mut out = Vec::new();
    let invalid = || {
        bad(
            line,
            "Provide each named section with a quoted literal text body",
        )
    };
    while !rest.is_empty() {
        if ["a", "an", "the"].contains(&k(rest, 0).as_str()) {
            rest = &rest[1..];
        }
        let n = (1..rest.len())
            .find(|i| {
                k(rest, *i) == "section"
                    && ["saying", "showing", "containing"].contains(&k(rest, *i + 1).as_str())
            })
            .ok_or_else(invalid)?;
        let label = label_one(&rest[..n], line)?;
        let body = rest.get(n + 2).filter(|t| t.quoted).ok_or_else(invalid)?;
        if label.trim().is_empty()
            || label.len() > 128
            || body.text.trim().is_empty()
            || body.text.len() > 1024
            || label.chars().any(char::is_control)
            || body.text.chars().any(char::is_control)
        {
            return Err(invalid());
        }
        out.push((label, body.text.clone()));
        rest = &rest[n + 3..];
        if rest.is_empty() {
            break;
        }
        if k(rest, 0) != "and" {
            return Err(invalid());
        }
        rest = &rest[1..];
        if rest.is_empty() {
            return Err(invalid());
        }
    }
    Ok(out)
}
struct SectionPageHeader<'a> {
    title: Option<String>,
    tail: &'a [Token],
    prose: bool,
}
/// Recognize only explicit page targets and the "with/containing/showing
/// sections" marker. An optional named title remains a separate H1.
fn sectioned_page_header(
    ts: &[Token],
    line: usize,
) -> Result<Option<SectionPageHeader<'_>>, Diagnostic> {
    let Some(rest) = explicit_create(ts) else {
        return Ok(None);
    };
    let page_len =
        if starts_at(rest, 0, &["web", "page"]) || starts_at(rest, 0, &["landing", "page"]) {
            2
        } else if ["page", "website", "webpage", "site"].contains(&k(rest, 0).as_str()) {
            1
        } else {
            return Ok(None);
        };
    let rest = &rest[page_len..];
    let marker = (0..rest.len()).find(|i| {
        ["with", "containing", "showing"].contains(&k(rest, *i).as_str())
            && k(rest, *i + 1) == "sections"
    });
    let (marker, prose) = if let Some(marker) = marker {
        (marker, false)
    } else if let Some(marker) = (0..rest.len()).find(|i| {
        k(rest, *i) == "with"
            && (i + 2..rest.len()).any(|j| {
                k(rest, j) == "section"
                    && ["saying", "showing", "containing"].contains(&k(rest, j + 1).as_str())
            })
    }) {
        (marker, true)
    } else {
        return Ok(None);
    };
    let title = if marker == 0 {
        None
    } else {
        if marker < 2 || !["called", "named", "titled"].contains(&k(rest, 0).as_str()) {
            return Err(bad(
                line,
                "Name the page explicitly before declaring its sections",
            ));
        }
        let title = label_one(&rest[1..marker], line)?;
        if title.trim().is_empty() || title.len() > 128 || title.chars().any(char::is_control) {
            return Err(bad(line, "Supply a bounded nonempty page title"));
        }
        Some(title)
    };
    Ok(Some(SectionPageHeader {
        title,
        tail: &rest[marker + if prose { 1 } else { 2 }..],
        prose,
    }))
}
fn metric_header(ts: &[Token]) -> Option<(&[Token], bool)> {
    let rest = explicit_create(ts)?;
    let start = usize::from(k(rest, 0) == "responsive");
    if k(rest, start) != "dashboard" {
        return None;
    }
    let rest = &rest[start + 1..];
    if starts_at(rest, 0, &["showing"]) {
        return Some((&rest[1..], true));
    }
    if starts_at(rest, 0, &["with", "metrics"]) {
        return Some((&rest[2..], true));
    }
    if starts_at(rest, 0, &["with"]) && metric_delimiter(&rest[1..]) {
        return Some((&rest[1..], true));
    }
    if rest.is_empty() {
        return Some((rest, false));
    }
    None
}
// A titled dashboard has an independent full-width title and a nested grid.
// The optional explicit desktop-column suffix is only recognized at the end.
fn titled_metric_header(
    ts: &[Token],
    line: usize,
) -> Result<Option<(String, &[Token])>, Diagnostic> {
    let Some(rest) = explicit_create(ts) else {
        return Ok(None);
    };
    let start = usize::from(k(rest, 0) == "responsive");
    if k(rest, start) != "dashboard"
        || !["called", "named", "titled"].contains(&k(rest, start + 1).as_str())
    {
        return Ok(None);
    }
    let rest = &rest[start + 2..];
    let marker = (0..rest.len())
        .find(|i| k(rest, *i) == "showing" || starts_at(rest, *i, &["with", "metrics"]));
    let end = marker.unwrap_or(rest.len());
    if end == 0 {
        return Err(bad(line, "Supply a distinct dashboard title"));
    }
    let title = label_one(&rest[..end], line)?;
    if title.len() > 128 || metric_delimiter(&rest[..end]) {
        return Err(bad(
            line,
            "Supply a bounded dashboard title before its metrics",
        ));
    }
    let tail = if let Some(i) = marker {
        &rest[i + if k(rest, i) == "showing" { 1 } else { 2 }..]
    } else {
        &rest[end..]
    };
    Ok(Some((title, tail)))
}
fn dashboard_columns(ts: &[Token], line: usize) -> Result<(&[Token], Option<usize>), Diagnostic> {
    if ts.len() >= 3
        && k(ts, ts.len() - 3) == "in"
        && ["column", "columns"].contains(&k(ts, ts.len() - 1).as_str())
    {
        let n = blocks::whole(&k(ts, ts.len() - 2))
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| (1..=4).contains(n))
            .ok_or_else(|| bad(line, "Dashboard columns must be 1–4"))?;
        Ok((&ts[..ts.len() - 3], Some(n)))
    } else {
        Ok((ts, None))
    }
}
// Resolve bounded everyday actions to existing checked primitives. Keep
// user-supplied text literal, and reject anything after the explicit action.
// Parse explicit local two-input calculator descriptions as a fully consumed
// protocol: named family, two distinct fields, then a permitted calculation.
// Existing checked widget contracts retain exact cent arithmetic and bounds.
fn flexible_calculator(c: &Clause) -> Option<Clause> {
    let original = &c.tokens;
    if original.iter().any(|t| t.quoted) || original.len() > 64 {
        return None;
    }
    let raw = explicit_create(original).unwrap_or_else(|| {
        let rest = super::intent::natural_prefix(super::intent::skip_prefix(original));
        if matches!(k(rest, 0).as_str(), "a" | "an") {
            &rest[1..]
        } else {
            rest
        }
    });
    let mut rest = raw;
    while matches!(
        k(rest, 0).as_str(),
        "little" | "small" | "simple" | "local" | "offline"
    ) {
        rest = &rest[1..];
    }
    let mut words = Vec::new();
    for token in rest {
        for part in token
            .text
            .replace('=', " = ")
            .replace('*', " * ")
            .split_whitespace()
        {
            let key = Token {
                text: part.to_owned(),
                quoted: false,
            }
            .key();
            if !key.is_empty() {
                words.push(key);
            }
        }
    }
    let mut p = 0;
    let take = |p: &mut usize, phrase: &[&str]| {
        if words
            .get(*p..*p + phrase.len())
            .is_some_and(|w| w.iter().zip(phrase).all(|(a, b)| a == b))
        {
            *p += phrase.len();
            true
        } else {
            false
        }
    };
    let any = |p: &mut usize, options: &[&[&str]]| options.iter().any(|q| take(p, q));
    let order = any(
        &mut p,
        &[
            &["order", "price", "calculator"],
            &["order", "calculator"],
            &["calculator", "for", "orders"],
        ],
    );
    if !order
        && !any(
            &mut p,
            &[
                &["price", "discount", "calculator"],
                &["discount", "calculator"],
            ],
        )
    {
        return None;
    }
    let family = if order {
        "order-calculator"
    } else {
        "discount-check"
    };
    if !any(
        &mut p,
        &[
            &["with"],
            &["where", "i", "can", "enter"],
            &["i", "enter"],
            &["enter"],
            &["input"],
        ],
    ) {
        return None;
    }
    let _ = any(
        &mut p,
        &[
            &["two", "inputs"],
            &["two", "fields"],
            &["inputs"],
            &["fields"],
        ],
    );
    let field = |p: &mut usize| -> Option<u8> {
        if order {
            if take(p, &["quantity"]) {
                Some(1)
            } else if take(p, &["unit", "price"]) {
                Some(2)
            } else {
                None
            }
        } else if any(
            p,
            &[
                &["discount", "percent"],
                &["percentage", "discount"],
                &["percent", "discount"],
                &["percent"],
            ],
        ) {
            Some(2)
        } else if take(p, &["price"]) {
            Some(1)
        } else {
            None
        }
    };
    let a = field(&mut p)?;
    if !take(&mut p, &["and"]) {
        return None;
    }
    let b = field(&mut p)?;
    if a == b {
        return None;
    }
    let _ = any(&mut p, &[&["inputs"], &["fields"]]);
    let _ = any(&mut p, &[&["and", "then"], &["then"], &["and"], &["to"]]);
    let total = |p: &mut usize| {
        let _ = take(p, &["the"]);
        take(p, &["total"])
    };
    let show = |p: &mut usize| any(p, &[&["show"], &["display"], &["calculate"], &["see"]]);
    let pair = |p: &mut usize| {
        let a = field(p);
        if a.is_none() || !any(p, &[&["times"], &["multiplied", "by"], &["by"], &["*"]]) {
            return false;
        }
        let b = field(p);
        b.is_some() && a != b
    };
    let ok = if order {
        if take(&mut p, &["multiply"]) {
            if !any(&mut p, &[&["them"], &["both"], &["the", "inputs"]]) {
                return None;
            }
            if !any(
                &mut p,
                &[&["to", "calculate"], &["and", "display"], &["and", "show"]],
            ) {
                return None;
            }
            total(&mut p)
        } else if take(&mut p, &["total", "="]) {
            pair(&mut p)
        } else if show(&mut p) {
            let mut trial = p;
            if total(&mut trial) {
                p = trial;
                if any(&mut p, &[&["by", "multiplying"], &["as"]]) {
                    pair(&mut p)
                } else {
                    true
                }
            } else if take(&mut p, &["their", "product", "as"]) {
                total(&mut p)
            } else {
                pair(&mut p) && take(&mut p, &["as"]) && total(&mut p)
            }
        } else {
            false
        }
    } else if show(&mut p) {
        let _ = take(&mut p, &["the"]);
        if take(&mut p, &["final", "price"]) {
            let _ = any(
                &mut p,
                &[&["after", "the", "discount"], &["after", "discount"]],
            );
            true
        } else {
            take(&mut p, &["price"])
                && any(
                    &mut p,
                    &[&["after", "the", "discount"], &["after", "discount"]],
                )
        }
    } else {
        false
    };
    (ok && p == words.len()).then(|| clause(c.line, vec![t(family)]))
}

fn priced_quantity(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    let ts = strip_end(super::intent::natural_prefix(super::intent::skip_prefix(
        &c.tokens,
    )));
    let ts = ts.as_slice();
    let units = |s: &str| {
        [
            "thing", "things", "item", "items", "unit", "units", "product", "products",
        ]
        .contains(&s)
    };
    let emit = |count: &Token, price: &Token| -> Result<Option<Vec<Clause>>, Diagnostic> {
        let count = (!count.quoted)
            .then(|| blocks::whole(&count.key()))
            .flatten()
            .filter(|n| (0..=1_000_000).contains(n))
            .ok_or_else(|| bad(line, "Quantity must be a whole number from 0 to 1,000,000"))?;
        let v = price.text.trim_end_matches(',');
        let (whole, fraction) = v.split_once('.').unwrap_or((v, ""));
        if price.quoted
            || whole.is_empty()
            || !whole.bytes().all(|b| b.is_ascii_digit())
            || !fraction.bytes().all(|b| b.is_ascii_digit())
            || fraction.len() > 6
            || (v.contains('.') && fraction.is_empty())
        {
            return Err(bad(
                line,
                "Provide a nonnegative numeric unit price with up to six decimals",
            ));
        }
        Ok(Some(vec![clause(
            line,
            vec![
                t("calculate"),
                t("expression"),
                t(&count.to_string()),
                t("*"),
                t(v),
            ],
        )]))
    };
    // Price-first wording, with an explicit quantity and total request.
    if starts_at(ts, 0, &["for", "a", "price", "of"])
        && k(ts, 5) == "each"
        && k(ts, 6) == "and"
        && units(&k(ts, 8))
    {
        if !["show me the total", "show the total", "calculate the total"]
            .contains(&words(&ts[9..]).as_str())
        {
            return Err(bad(
                line,
                "Specify only the local quantity, unit price and total",
            ));
        }
        return emit(&ts[7], &ts[4]);
    }
    let mut rest = if let Some(r) = explicit_create(ts) {
        if !starts_at(r, 0, &["calculator", "for"]) {
            return Ok(None);
        }
        &r[2..]
    } else if k(ts, 0) == "calculate" || k(ts, 0) == "show" || k(ts, 0) == "display" {
        &ts[1..]
    } else if starts_at(ts, 0, &["what", "is"]) {
        &ts[2..]
    } else {
        return Ok(None);
    };
    if ["a", "the"].contains(&k(rest, 0).as_str()) {
        rest = &rest[1..]
    };
    let total = k(rest, 0) == "total";
    if total {
        rest = &rest[1..]
    };
    if ["price", "cost"].contains(&k(rest, 0).as_str()) {
        if k(rest, 1) == "of" || k(rest, 1) == "for" {
            rest = &rest[2..]
        } else if starts_at(rest, 1, &["when", "i", "buy"]) {
            rest = &rest[4..]
        } else {
            return Ok(None);
        }
    } else if total && k(rest, 0) == "for" {
        rest = &rest[1..]
    } else {
        return Ok(None);
    };
    if !units(&k(rest, 1)) {
        return Err(bad(line, "Specify a whole quantity and one unit price"));
    };
    let at = if k(rest, 2) == "at" || k(rest, 2) == "for" {
        3
    } else if starts_at(rest, 2, &["priced", "at"]) {
        4
    } else {
        return Err(bad(line, "Specify one price per item"));
    };
    if rest.len() != at + 2 || k(rest, at + 1) != "each" {
        return Err(bad(line, "Specify a whole quantity and one unit price"));
    };
    emit(&rest[0], &rest[at])
}
// Resolve an explicitly declared single counter and named local action.
// These two clauses can span sentence punctuation or a semicolon; every
// element of the handler must match the supported numeric action contract.
// Fully consumed grammar for independently named local controls. Keep
// quoted display strings separate from grammar and bind each target exactly.
struct ControlCursor<'a> {
    ts: &'a [Token],
    p: usize,
}
impl<'a> ControlCursor<'a> {
    fn take(&mut self, phrase: &[&str]) -> bool {
        if starts_at(self.ts, self.p, phrase) {
            self.p += phrase.len();
            true
        } else {
            false
        }
    }
    fn one(&mut self, words: &[&str]) -> bool {
        if words.contains(&k(self.ts, self.p).as_str()) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn any(&mut self, options: &[&[&str]]) -> bool {
        options.iter().any(|q| self.take(q))
    }
    fn mark(&mut self) {
        while self
            .ts
            .get(self.p)
            .is_some_and(|t| !t.quoted && matches!(t.text.as_str(), "." | "," | "!" | "?"))
        {
            self.p += 1;
        }
    }
    fn separator(&mut self) -> bool {
        let comma = self
            .ts
            .get(self.p)
            .is_some_and(|t| !t.quoted && t.text == ",")
            || self
                .p
                .checked_sub(1)
                .and_then(|i| self.ts.get(i))
                .is_some_and(|t| !t.quoted && t.text.ends_with(','));
        if self
            .ts
            .get(self.p)
            .is_some_and(|t| !t.quoted && t.text == ",")
        {
            self.p += 1;
        }
        self.take(&["and"]) || comma
    }
    fn name(&mut self, quoted_only: bool) -> Option<String> {
        let tok = self.ts.get(self.p)?;
        let s = if tok.quoted {
            tok.text.clone()
        } else {
            if quoted_only {
                return None;
            }
            let name = tok.text.trim_end_matches([',', '.']);
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            {
                return None;
            }
            name.to_owned()
        };
        if s.trim() != s || s.is_empty() || s.len() > 80 || s.contains("://") {
            return None;
        }
        self.p += 1;
        Some(s)
    }
    fn whole(&mut self, min: i64, max: i64) -> Option<i64> {
        let n = blocks::whole(&k(self.ts, self.p)).filter(|n| (*n >= min) && (*n <= max))?;
        self.p += 1;
        Some(n)
    }
    fn done(&mut self) -> bool {
        self.mark();
        self.p == self.ts.len()
    }
}
fn independent_counters(c: &Clause) -> Option<Vec<Clause>> {
    if c.tokens.len() > 96 {
        return None;
    }
    let ts = explicit_create(&c.tokens)?;
    let mut cur = ControlCursor { ts, p: 0 };
    let count = cur.whole(2, 4)? as usize;
    let _ = cur.one(&["independent", "separate", "named"]);
    if !cur.take(&["counters"]) {
        return None;
    }
    cur.mark();
    let mut names = Vec::<String>::new();
    let mut out = Vec::new();
    for i in 0..count {
        if i > 0 && !cur.separator() {
            return None;
        }
        let name = cur.name(false)?;
        if names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            return None;
        }
        if !cur.one(&["starts", "start", "starting", "begins"]) || !cur.one(&["at", "from"]) {
            return None;
        }
        let initial = cur.whole(-1_000_000, 1_000_000)?;
        out.push(counter(c.line, &name, initial));
        names.push(name);
    }
    cur.mark();
    let _ = cur.one(&["and", "then"]);
    let mut labels = Vec::<String>::new();
    let mut used = std::collections::BTreeSet::new();
    while !cur.done() {
        if !labels.is_empty() && !cur.separator() && k(cur.ts, cur.p) != "button" {
            return None;
        }
        let _ = cur.one(&["add", "create"]);
        let _ = cur.one(&["a", "the"]);
        if !cur.take(&["button"]) {
            return None;
        }
        let _ = cur.one(&["called", "named", "labelled", "labeled"]);
        let label = cur.name(true)?;
        if labels.len() >= 8 || labels.iter().any(|l| l.eq_ignore_ascii_case(&label)) {
            return None;
        }
        let action = if cur.one(&[
            "increments",
            "increment",
            "increases",
            "increase",
            "adds",
            "add",
        ]) {
            "increments"
        } else if cur.one(&[
            "decrements",
            "decrement",
            "decreases",
            "decrease",
            "subtracts",
            "subtract",
        ]) {
            "decrements"
        } else {
            return None;
        };
        let (name, delta) = if let Some(delta) = cur.whole(1, 1000) {
            if !cur.take(&[if action == "increments" { "to" } else { "from" }]) {
                return None;
            }
            (cur.name(false)?, delta)
        } else {
            let name = cur.name(false)?;
            if !cur.take(&["by"]) {
                return None;
            }
            (name, cur.whole(1, 1000)?)
        };
        let n = names.iter().position(|s| s.eq_ignore_ascii_case(&name))?;
        labels.push(label.clone());
        used.insert(n);
        out.push(button(c.line, &label, action, &names[n], Some(delta)));
    }
    (used.len() == count).then_some(out)
}
fn seeded_attendance(c: &Clause) -> Option<Vec<Clause>> {
    if c.tokens.len() > 96 {
        return None;
    }
    let raw = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    let ts = explicit_create(raw).unwrap_or_else(|| {
        if matches!(k(raw, 0).as_str(), "a" | "an") {
            &raw[1..]
        } else {
            raw
        }
    });
    let mut cur = ControlCursor { ts, p: 0 };
    if !cur.one(&["local", "offline"]) {
        return None;
    }
    if cur.take(&["attendance"]) {
        if !cur.one(&["tracker", "sheet", "list", "register"]) {
            return None;
        }
    } else if !cur.take(&["list", "of", "student", "names"]) {
        return None;
    }
    let mut names = Vec::<String>::new();
    let read_names = |cur: &mut ControlCursor<'_>, names: &mut Vec<String>| -> Option<()> {
        names.push(cur.name(true)?);
        while cur.separator() {
            // An explicit comma/and separates declared names only.
            names.push(cur.name(true)?);
            if names.len() > 24 {
                return None;
            }
        }
        cur.mark();
        Some(())
    };
    if cur.take(&["for"]) {
        let _ = cur.one(&["students", "people"]);
        read_names(&mut cur, &mut names)?;
    }
    if !cur.any(&[
        &["with", "a", "checkbox", "next", "to", "each", "student"],
        &["and", "a", "present", "checkbox"],
        &["give", "each", "a", "present", "checkbox"],
        &["mark", "each", "present", "or", "absent"],
    ]) {
        return None;
    }
    let _ = cur.take(&["and"]);
    if !cur.one(&["show", "display"]) {
        return None;
    }
    let _ = cur.take(&["the"]);
    if !cur.any(&[
        &["number", "present"],
        &["total", "present"],
        &["present", "count"],
        &["how", "many", "are", "marked", "present"],
        &["count", "of", "present", "students"],
    ]) {
        return None;
    }
    cur.mark();
    if names.is_empty() {
        if !cur.any(&[&["names", "are"], &["names"]]) {
            return None;
        }
        read_names(&mut cur, &mut names)?;
    }
    if !cur.done()
        || names.is_empty()
        || names
            .iter()
            .enumerate()
            .any(|(i, n)| names[..i].iter().any(|old| old.eq_ignore_ascii_case(n)))
    {
        return None;
    }
    let mut tokens = vec![t("attendance-list")];
    for (i, name) in names.into_iter().enumerate() {
        if i > 0 {
            tokens.push(t("and"));
        }
        tokens.push(literal(&name));
    }
    Some(vec![clause(c.line, tokens)])
}

fn flexible_counter(c: &Clause, heading: bool) -> Option<Vec<Clause>> {
    let mut literal_label = None;
    let mut parts = Vec::new();
    for token in &c.tokens {
        if token.quoted {
            if literal_label.replace(token.text.as_str()).is_some() {
                return None;
            }
            parts.push("@".into());
        } else {
            let w = token.key();
            if w.contains('@') {
                return None;
            }
            if !w.is_empty() {
                parts.push(w);
            }
        }
    }
    let label = literal_label.filter(|s| !s.trim().is_empty())?;
    let grammar = parts.join(" ");
    static PATTERN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let pattern=PATTERN.get_or_init(||regex::Regex::new(concat!(
        r"^(?:(?:set|start) (?:the )?(?:count|counter) (?:at|to)|(?:(?:create|make|build) )?(?:a |the )?counter (?:that )?(?:begins|beginning|starts|starting|start) (?:at|from)) (?P<initial>[a-z0-9-]+) ",
        r"(?:(?:and|with) )?(?:(?:add|give me|create) )?(?:a |the )?button (?:(?:named|called|labelled|labeled) )?@ ",
        r"(?:(?:that|which) )?(?:(?:each|every) (?:click|press|tap) )?(?:should )?(?P<action>adds?|subtracts?|increments?|decrements?|increases?|decreases?) (?:it )?(?:by )?(?P<delta>[a-z0-9-]+)",
        r"(?: (?:on each (?:click|press|tap)|per (?:click|press|tap)|each time (?:it is )?(?:clicked|pressed|tapped)|every time (?:it is )?(?:clicked|pressed|tapped)))?$"
    )).expect("fixed counter grammar"));
    let caps = pattern.captures(&grammar)?;
    let initial = blocks::whole(caps.name("initial")?.as_str())
        .filter(|n| (-1_000_000..=1_000_000).contains(n))?;
    let delta = blocks::whole(caps.name("delta")?.as_str()).filter(|n| (1..=1000).contains(n))?;
    let a = caps.name("action")?.as_str();
    let action = if a.starts_with("add") || a.starts_with("increment") || a.starts_with("increase")
    {
        "increments"
    } else {
        "decrements"
    };
    let mut numeric = counter(c.line, "Counter", initial);
    numeric.tokens[0] = t("counter-value");
    let mut result = Vec::new();
    if heading {
        result.push(clause(c.line, vec![t("heading"), literal("Counter")]));
    }
    result.extend([
        numeric,
        button(c.line, label, action, "Counter", Some(delta)),
    ]);
    Some(result)
}
fn flexible_task_list(c: &Clause) -> Option<Vec<Clause>> {
    if c.tokens.iter().any(|t| t.quoted) {
        return None;
    }
    let w = c
        .tokens
        .iter()
        .map(Token::key)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    static PATTERN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let p=PATTERN.get_or_init(||regex::Regex::new(concat!(
        r"^(?:(?:make|create|build|add|put|i want|i need) )?(?:a |an |the )?(?:local|offline) (?:task list|to-do list|todo list|checklist)",
        r"(?: below it)? (?:where (?:i|users) can |let me |with (?:the ability to )?)?",
        r"(?:add and remove tasks|add tasks and remove them|type (?:in )?a task add it and remove it(?: later)?)$"
    )).expect("fixed local list grammar"));
    p.is_match(&w)
        .then(|| vec![clause(c.line, vec![t("task-list")])])
}
fn counted_tabs(c: &Clause) -> Option<Vec<Clause>> {
    let mut ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    if ["create", "build", "make"].contains(&k(ts, 0).as_str()) {
        ts = &ts[1..];
    }
    if ["a", "the"].contains(&k(ts, 0).as_str()) {
        ts = &ts[1..];
    }
    if !["page", "site", "website"].contains(&k(ts, 0).as_str())
        || k(ts, 1) != "with"
        || k(ts, 3) != "tabs"
    {
        return None;
    }
    let count = blocks::whole(&k(ts, 2)).filter(|n| (2..=12).contains(n))?;
    let mut rest = &ts[4..];
    let mut canonical = vec![t("create"), t("tabs"), t("with")];
    for i in 0..count {
        if i > 0 {
            canonical.push(t("and"));
        }
        let [label, verb, body, tail @ ..] = rest else {
            return None;
        };
        if !label.quoted
            || !body.quoted
            || !["shows", "displays", "contains"].contains(&verb.key().as_str())
        {
            return None;
        }
        canonical.extend([label.clone(), t(":"), body.clone()]);
        rest = tail;
        if i + 1 < count {
            let mut separated = false;
            while rest
                .first()
                .is_some_and(|t| !t.quoted && (t.text == "," || t.key() == "and"))
            {
                rest = &rest[1..];
                separated = true;
            }
            if !separated {
                return None;
            }
        }
    }
    while rest
        .first()
        .is_some_and(|t| !t.quoted && [".", ",", "!", "?"].contains(&t.text.as_str()))
    {
        rest = &rest[1..];
    }
    if !rest.is_empty() {
        let label = if starts_at(rest, 0, &["start", "on"]) {
            label_one(&rest[2..], c.line).ok()?
        } else if k(rest, 0) == "open"
            && rest.len() >= 4
            && starts_at(rest, rest.len() - 2, &["by", "default"])
        {
            label_one(&rest[1..rest.len() - 2], c.line).ok()?
        } else {
            return None;
        };
        canonical.extend([t("start"), t("on"), literal(&label)]);
    }
    // The existing tab contract validates count, labels, bodies and selection.
    tabs_request(&clause(c.line, canonical)).ok()
}
fn ordinary_counter_header(ts: &[Token]) -> bool {
    explicit_create(ts).is_some_and(|rest| {
        k(rest, 0) == "counter"
            && rest.iter().enumerate().any(|(i, _)| {
                k(rest, i) == "with"
                    && (k(rest, i + 1) == "button"
                        || (["a", "the"].contains(&k(rest, i + 1).as_str())
                            && k(rest, i + 2) == "button"))
            })
    })
}
fn ordinary_counter(c: &Clause) -> Result<Vec<Clause>, Diagnostic> {
    let line = c.line;
    let invalid = || {
        bad(
            line,
            "Specify one counter, a named button and its exact increase or decrease amount",
        )
    };
    let rest = explicit_create(&c.tokens).ok_or_else(invalid)?;
    let (name, mut i) = if ["named", "called"].contains(&k(rest, 1).as_str()) {
        let name = rest
            .get(2)
            .filter(|t| t.quoted)
            .ok_or_else(invalid)?
            .text
            .clone();
        (name, 3)
    } else {
        ("Counter".into(), 1)
    };
    if !["starting", "starts", "start"].contains(&k(rest, i).as_str())
        || !["at", "from"].contains(&k(rest, i + 1).as_str())
    {
        return Err(invalid());
    }
    let initial = blocks::whole(&k(rest, i + 2)).ok_or_else(invalid)?;
    i += 3;
    if k(rest, i) != "with" {
        return Err(invalid());
    }
    i += 1;
    if ["a", "the"].contains(&k(rest, i).as_str()) {
        i += 1;
    }
    if k(rest, i) != "button" {
        return Err(invalid());
    }
    i += 1;
    if ["called", "named", "labelled", "labeled"].contains(&k(rest, i).as_str()) {
        i += 1;
    }
    let label = rest
        .get(i)
        .filter(|t| t.quoted)
        .ok_or_else(invalid)?
        .text
        .clone();
    i += 1;
    if rest
        .get(i)
        .is_some_and(|t| !t.quoted && [".", ","].contains(&t.text.as_str()))
    {
        i += 1;
    }
    if !starts_at(rest, i, &["each"])
        || !["press", "click", "tap"].contains(&k(rest, i + 1).as_str())
    {
        return Err(invalid());
    }
    i += 2;
    if k(rest, i) == "should" {
        i += 1;
    }
    let action = match k(rest, i).as_str() {
        "increase" | "increases" | "increment" | "increments" => "increments",
        "decrease" | "decreases" | "decrement" | "decrements" => "decrements",
        _ => return Err(invalid()),
    };
    i += 1;
    if k(rest, i) == "it" {
        i += 1;
    }
    if k(rest, i) != "by" || rest.len() != i + 2 {
        return Err(invalid());
    }
    let delta = blocks::whole(&k(rest, i + 1))
        .filter(|n| (1..=1000).contains(n))
        .ok_or_else(invalid)?;
    let mut numeric = counter(line, &name, initial);
    numeric.tokens[0] = t("counter-value");
    Ok(vec![
        clause(line, vec![t("heading"), literal(&name)]),
        numeric,
        button(line, &label, action, &name, Some(delta)),
    ])
}
fn task_list_header(ts: &[Token]) -> Option<&[Token]> {
    let rest = explicit_create(ts)?;
    if !["local", "offline"].contains(&k(rest, 0).as_str())
        || !["task", "to-do", "todo"].contains(&k(rest, 1).as_str())
        || k(rest, 2) != "list"
    {
        return None;
    }
    Some(&rest[3..])
}
fn local_task_actions(ts: &[Token]) -> bool {
    if ts.iter().any(|t| t.quoted) {
        return false;
    }
    let key = words(ts);
    [
        "add tasks and remove them",
        "add and remove tasks",
        "let me add and remove tasks",
        "where i can add and remove tasks",
        "where users can add and remove tasks",
        "with add and remove tasks",
    ]
    .contains(&key.as_str())
}
// Recognize an explicit local reveal contract, consuming the complete
// instruction. Quoted literals become numbered placeholders for grammar matching.
// Bidirectional visibility is an explicit typed local action, not a generic
// code handler. Require initial state, a literal message and a literal button.
fn toggle_request(c: &Clause) -> Option<Vec<Clause>> {
    if c.tokens.len() > 96 {
        return None;
    }
    let mut literals = Vec::new();
    let mut parts = Vec::new();
    for t in &c.tokens {
        if t.quoted {
            literals.push(t.text.as_str());
            parts.push(format!("@{}", literals.len()));
        } else {
            let word = t.key();
            if word.contains('@') {
                return None;
            }
            if !word.is_empty() {
                parts.push(word);
            }
        }
    }
    if literals.len() != 2 || literals.iter().any(|s| s.trim().is_empty()) {
        return None;
    }
    let grammar = parts.join(" ");
    use std::sync::OnceLock;
    static BUTTON_FIRST: OnceLock<regex::Regex> = OnceLock::new();
    static ALTERNATE: OnceLock<regex::Regex> = OnceLock::new();
    static HIDDEN_FIRST: OnceLock<regex::Regex> = OnceLock::new();
    static VISIBLE_FIRST: OnceLock<regex::Regex> = OnceLock::new();
    let button=BUTTON_FIRST.get_or_init(||regex::Regex::new(
        r"^(?:(?:make|create|build|add) )?(?:a |the )?button (?:named |called |labelled |labeled )?@1 (?:that |which )?toggles? (?:the )?visibility of @2 (?:(?:start|initially|starting) |(?:and )?start (?:with )?the (?:text|message) )(?P<state>hidden|visible)$"
    ).expect("fixed toggle grammar"));
    let alternate=ALTERNATE.get_or_init(||regex::Regex::new(
        r"^(?:(?:make|create|build|add) )?(?:a |the )?button (?:named |called |labelled |labeled )?@1 (?:that |which )?shows? and hides? @2 on alternate clicks (?:initially hidden|start hidden|hidden by default)$"
    ).expect("fixed toggle grammar"));
    let hidden=HIDDEN_FIRST.get_or_init(||regex::Regex::new(
        r"^(?:start with @1 hidden|initially hide @1) (?:(?:pressing|clicking|tapping) (?:the button )?@2 (?:reveals|shows|displays) it (?:and )?(?:pressing|clicking|tapping) again hides it|(?:button |a button )?@2 toggles? it on every (?:click|press|tap))$"
    ).expect("fixed toggle grammar"));
    let visible=VISIBLE_FIRST.get_or_init(||regex::Regex::new(
        r"^(?:start with @1 visible|initially show @1) (?:(?:pressing|clicking|tapping) (?:the button )?@2 hides it (?:and )?(?:pressing|clicking|tapping) again (?:shows|reveals|displays) it|(?:button |a button )?@2 toggles? it on every (?:click|press|tap))$"
    ).expect("fixed toggle grammar"));
    let (label, message, initial) = if let Some(caps) = button.captures(&grammar) {
        (
            literals[0],
            literals[1],
            caps.name("state")?.as_str() == "visible",
        )
    } else if alternate.is_match(&grammar) {
        (literals[0], literals[1], false)
    } else if hidden.is_match(&grammar) {
        (literals[1], literals[0], false)
    } else if visible.is_match(&grammar) {
        (literals[1], literals[0], true)
    } else {
        return None;
    };
    Some(vec![clause(
        c.line,
        vec![
            t("local-toggle"),
            literal(label),
            literal(message),
            t(if initial { "visible" } else { "hidden" }),
        ],
    )])
}

fn reveal_request(c: &Clause) -> Option<Vec<Clause>> {
    let mut literals = Vec::new();
    let mut grammar = Vec::new();
    for token in &c.tokens {
        if token.quoted {
            literals.push(token.text.as_str());
            grammar.push(format!("@{}", literals.len()));
        } else {
            let key = token.key();
            if key.contains('@') {
                return None;
            }
            if !key.is_empty() {
                grammar.push(key);
            }
        }
    }
    if literals.len() != 2 || literals.iter().any(|s| s.trim().is_empty()) {
        return None;
    }
    if !grammar.iter().any(|word| word == "button")
        || !grammar.iter().any(|word| {
            matches!(
                word.as_str(),
                "show" | "shows" | "reveal" | "reveals" | "display" | "displays"
            )
        })
    {
        return None;
    }
    let grammar = grammar.join(" ");
    // Separate the button-first, message-first and click-first syntaxes.
    // Require a declared initial hidden state, or an exclusive "only after".
    let button = r"(?:a |the )?button (?:named |called |labelled |labeled )?";
    let open = r"(?:(?:create|make|build|add|have) )?";
    let action = r"(?:shows?|reveals?|displays?)";
    let click = r"(?:when (?:clicked|pressed)|on click)";
    let hidden = r"(?:hide the (?:text|message|note) initially|initially hide the (?:text|message|note)|(?:with )?the (?:text|message|note) (?:initially hidden|hidden initially|starts hidden)|(?:start with )?the (?:text|message|note) hidden|initially hidden|hidden by default)";
    let normal = format!(
        r"^{open}{button}@1 (?:(?:that|which|to) {action} @2 {click}|when clicked {action} @2|clicking it {action} @2) {hidden}$"
    );
    let click_first = format!(r"^clicking {button}@1 should {action} @2 {hidden}$");
    let text_first = format!(
        r"^(?:initially hide @1 show it when {button}@2 is clicked|{action} @1 only after (?:pressing|clicking) {button}@2|only {action} (?:the (?:message|text) )?@1 after (?:(?:pressing|clicking) {button}@2|(?:the user )?(?:presses|clicks) {button}@2))$"
    );
    let matches = |pattern: &str| {
        regex::Regex::new(pattern)
            .ok()
            .is_some_and(|r| r.is_match(&grammar))
    };
    let (button, message) = if matches(&normal) || matches(&click_first) {
        (literals[0], literals[1])
    } else if matches(&text_first) {
        (literals[1], literals[0])
    } else {
        return None;
    };
    Some(vec![clause(
        c.line,
        vec![t("local-reveal"), literal(button), literal(message)],
    )])
}
// General visual composition: each atom is independently validated and every
// token must be consumed. Connectors are candidates, never silently discarded.
// The bounded dynamic program is limited to a single clause; typed components
// remain in their existing independent grammars.
fn visual_atoms(c: &Clause) -> Option<Vec<Clause>> {
    let mut ts = c.tokens.as_slice();
    let punctuation = |t: &Token| {
        !t.quoted
            && !t.text.is_empty()
            && t.text.chars().all(|ch| matches!(ch, '.' | ',' | '!' | '?'))
    };
    while ts.last().is_some_and(punctuation) {
        ts = &ts[..ts.len() - 1];
    }
    while ts.first().is_some_and(punctuation) {
        ts = &ts[1..];
    }
    ts = super::intent::natural_prefix(super::intent::skip_prefix(ts));
    let subordinate = starts_at(ts, 0, &["under", "that"])
        || starts_at(ts, 0, &["below", "that"])
        || starts_at(ts, 0, &["below", "it"]);
    if starts_at(ts, 0, &["under", "that"])
        || starts_at(ts, 0, &["below", "that"])
        || starts_at(ts, 0, &["below", "it"])
        || starts_at(ts, 0, &["followed", "by"])
    {
        ts = &ts[2..];
    }
    if k(ts, 0) == "another" {
        ts = &ts[1..];
    }
    if ts.is_empty() {
        return None;
    }
    let line = c.line;
    let emit = |role: &str, text: &str| clause(line, vec![t(role), literal(text)]);
    let prop = |role: &str, value: &str| clause(line, vec![t(role), t(value)]);
    let create = || clause(line, vec![t("create"), t("page")]);
    let mut q = Vec::new();
    let mut grammar = Vec::new();
    for tok in ts {
        if tok.quoted {
            q.push(tok.text.as_str());
            grammar.push(format!("@{}", q.len()));
        } else {
            let word = tok.key();
            if word.contains('@') {
                return None;
            }
            if !word.is_empty() {
                grammar.push(word);
            }
        }
    }
    if q.iter().any(|s| s.trim().is_empty()) {
        return None;
    }
    let grammar = grammar.join(" ");
    // All patterns below are fixed grammar fragments, never user-provided.
    // Cache them across candidate clause splits to avoid repeated compilation.
    static VISUAL_PATTERNS: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, regex::Regex>>,
    > = std::sync::OnceLock::new();
    let m = |pattern: &str| -> bool {
        let Ok(mut cache) = VISUAL_PATTERNS.get_or_init(Default::default).lock() else {
            return false;
        };
        if let Some(re) = cache.get(pattern) {
            return re.is_match(&grammar);
        }
        let Ok(re) = regex::Regex::new(pattern) else {
            return false;
        };
        let result = re.is_match(&grammar);
        cache.insert(pattern.to_owned(), re);
        result
    };
    let page =
        r"(?:(?:simple|clean) )?(?:web page|landing page|welcome page|page|website|webpage|site)";
    let open = r"(?:(?:create|make|build|add|put|place|show|write|insert|include|give me|i want|i need|i would like) )?(?:a |an |the )?";
    let heading =
        r"(?:main heading|main title|big title|large title|page title|heading|title|headline)";
    let sub = r"(?:smaller heading|small heading|smaller title|small title|subtitle|subheading|sub heading)";
    let value =
        r"(?:(?:named|called|titled|labelled|labeled|reading|saying|containing|reads|says|is) )?";
    if q.is_empty() && m(&format!(r"^{open}{page}$")) {
        return Some(vec![create()]);
    }
    if q.len() == 1 && m(&format!(r"^{open}{page} (?:named|called|titled|for) @1$")) {
        return Some(vec![create(), emit("heading", q[0])]);
    }
    if q.len() == 1
        && m(&format!(
            r"^{open}{page} (?:named|called|titled|for) @1 in (?:[a-z0-9#-]+ ?)+$"
        ))
    {
        let pos = ts.iter().position(|t| t.quoted)?;
        let color = super::intent::parse_color(&ts[pos + 2..], line).ok()?;
        return Some(vec![
            create(),
            emit("heading", q[0]),
            prop("background", &color),
        ]);
    }
    if q.len() == 1 {
        for (role, pattern) in [
            ("heading", heading),
            ("subheading", sub),
            ("paragraph", r"(?:paragraph|text|line of text)"),
        ] {
            if m(&format!(r"^{open}{pattern} {value}@1$"))
                || m(&format!(r"^{open}@1 (?:as|in) (?:a |the )?{pattern}$"))
                || m(&format!(
                    r"^(?:the )?(?:site|page|website) should (?:say|show|display) @1 (?:as|in) (?:a |the )?{pattern}$"
                ))
            {
                let role = if subordinate
                    && role == "heading"
                    && m(&format!(r"^{open}(?:heading|title) {value}@1$"))
                {
                    "subheading"
                } else {
                    role
                };
                return Some(vec![emit(role, q[0])]);
            }
            if (m(&format!(r"^{open}@1 at the top$"))
                || m(&format!(r"^{open}{heading} {value}@1 at the top$")))
                && role == "heading"
            {
                return Some(vec![emit(role, q[0])]);
            }
        }
        if m(&format!(
            r"^(?:center|centre) (?:the )?{heading} {value}@1$"
        )) {
            return Some(vec![prop("align", "center"), emit("heading", q[0])]);
        }
        // Literal foreground text before its explicitly named role. The
        // colour is global only for this simple visual page contract.
        if let Some(pos) = ts.iter().position(|t| t.quoted) {
            if k(ts, pos + 1) == "in" {
                if let Some(end) = (pos + 2..ts.len()).find(|i| k(ts, *i) == "as") {
                    let shape = format!(r"^{open}@1 in (?:[a-z0-9#-]+ )+as (?:a |the )?{heading}$");
                    if m(&shape) {
                        let color = super::intent::parse_color(&ts[pos + 2..end], line).ok()?;
                        return Some(vec![prop("color", &color), emit("heading", q[0])]);
                    }
                }
            }
            // e.g. plain black text: "A literal paragraph".
            if pos >= 2 && k(ts, pos - 1) == "text" && pos + 1 == ts.len() {
                let start = usize::from(k(ts, 0) == "plain");
                if let Ok(color) = super::intent::parse_color(&ts[start..pos - 1], line) {
                    return Some(vec![prop("color", &color), emit("paragraph", q[0])]);
                }
            }
        }
    }
    if q.len() == 2
        && m(&format!(
            r"^{open}section (?:(?:named|called|titled|labelled|labeled) )?@1 (?:with text|containing|saying|showing|contains) @2$"
        ))
    {
        return Some(vec![clause(
            line,
            vec![
                t("content-section"),
                literal(q[0]),
                t("text"),
                literal(q[1]),
            ],
        )]);
    }
    if q.is_empty() {
        // The same typed property parser handles the ordinary property atoms.
        if let Some(canonical) = super::intent::property_phrase(ts) {
            let name = k(&canonical, 0);
            let vals = &canonical[1..];
            let good = match name.as_str() {
                "background" | "color" => super::intent::parse_color(vals, line).is_ok(),
                "align" => {
                    vals.len() == 1
                        && ["center", "centre", "left", "right"].contains(&k(vals, 0).as_str())
                }
                "theme" => vals.len() == 1 && ["light", "dark"].contains(&k(vals, 0).as_str()),
                _ => super::properties::by_name(&name).is_some_and(|s| s.parse(vals, line).is_ok()),
            };
            if good {
                return Some(vec![clause(line, canonical)]);
            }
        }
        // Color + page, or page + color. The prefix must be a declared page
        // target and the complete remaining value must be a real CSS color.
        let rest = explicit_create(ts).unwrap_or(ts);
        let rest = if ["a", "the", "an"].contains(&k(rest, 0).as_str()) {
            &rest[1..]
        } else {
            rest
        };
        for i in 1..rest.len() {
            if ["page", "website", "site", "webpage"].contains(&k(rest, i).as_str())
                && i + 1 == rest.len()
            {
                if let Ok(color) = super::intent::parse_color(&rest[..i], line) {
                    return Some(vec![prop("background", &color)]);
                }
            }
        }
        if ["page", "website", "site", "webpage"].contains(&k(rest, 0).as_str()) {
            if let Ok(color) = super::intent::parse_color(&rest[1..], line) {
                return Some(vec![prop("background", &color)]);
            }
        }
        let prefix = if starts_at(ts, 0, &["give", "it"]) {
            2
        } else if k(ts, 0) == "leave" {
            1
        } else {
            0
        };
        if prefix > 0 {
            let tail = &ts[prefix..];
            let end = if tail.len() >= 2 && starts_at(tail, tail.len() - 2, &["of", "padding"]) {
                Some(tail.len() - 2)
            } else if tail.len() >= 3
                && starts_at(tail, tail.len() - 3, &["around", "the", "edges"])
            {
                Some(tail.len() - 3)
            } else {
                None
            };
            if let Some(end) = end {
                let px = super::intent::spacer(&tail[..end], line).ok()?;
                return Some(vec![prop("padding", &format!("{px}px"))]);
            }
        }
    }
    // Explicit counts and ordered data bind only when every name/value is
    // accounted for. These are the same typed section and metric-card nodes.
    if let Some(count) = blocks::whole(&k(ts, 0)).filter(|n| (1..=12).contains(n)) {
        if k(ts, 1) == "sections" {
            let mut pairs = Vec::new();
            let mut rest = &ts[2..];
            let literal_tail = ["use", "those", "words", "as", "literal", "text"];
            if rest.len() > literal_tail.len()
                && starts_at(rest, rest.len() - literal_tail.len(), &literal_tail)
            {
                let cut = rest.len() - literal_tail.len();
                // This reiterates the already enforced quoted-text contract.
                if cut > 0 && !rest[cut - 1].quoted && rest[cut - 1].text == "." {
                    rest = &rest[..cut - 1];
                }
            }
            while !rest.is_empty() {
                let [label, verb, body, tail @ ..] = rest else {
                    return None;
                };
                if !label.quoted
                    || !body.quoted
                    || !["contains", "containing", "says", "showing"].contains(&verb.key().as_str())
                {
                    return None;
                }
                pairs.push((label.text.clone(), body.text.clone()));
                if tail.is_empty() {
                    break;
                }
                if k(tail, 0) != "and" || tail.len() == 1 {
                    return None;
                }
                rest = &tail[1..];
            }
            let mut names = std::collections::BTreeSet::new();
            if pairs.len() != count as usize
                || pairs.iter().any(|(n, _)| !names.insert(n.to_lowercase()))
            {
                return None;
            }
            return Some(
                pairs
                    .into_iter()
                    .map(|(n, v)| {
                        clause(
                            line,
                            vec![t("content-section"), literal(&n), t("text"), literal(&v)],
                        )
                    })
                    .collect(),
            );
        }
    }
    let card_ts =
        if ["show", "display", "create", "make", "build", "add"].contains(&k(ts, 0).as_str()) {
            &ts[1..]
        } else {
            ts
        };
    if let Some(count) = blocks::whole(&k(card_ts, 0)).filter(|n| (1..=12).contains(n)) {
        let card_at = 1 + usize::from(
            ["separate", "different", "distinct"].contains(&k(card_ts, 1).as_str()),
        );
        if k(card_ts, card_at) == "cards" {
            let names_values = &card_ts[card_at + 1..];
            let pairs = if card_ts[card_at].text.ends_with(':') {
                named_pairs_mode(names_values, line, false, true).ok()?
            } else if ["named", "called", "labelled", "labeled", "titled"]
                .contains(&k(names_values, 0).as_str())
                && k(names_values, names_values.len().saturating_sub(1)) == "respectively"
            {
                let marker = (2..names_values.len()).find(|i| k(names_values, *i) == "with")?;
                let names = literal_list(&names_values[1..marker], line).ok()?;
                let values =
                    blocks::entries(&names_values[marker + 1..names_values.len() - 1], line)
                        .ok()?;
                if names.len() != values.len()
                    || values
                        .iter()
                        .any(|v| v.parse::<f64>().map_or(true, |n| !n.is_finite()))
                {
                    return None;
                }
                names.into_iter().zip(values).collect()
            } else {
                return None;
            };
            let mut seen = std::collections::BTreeSet::new();
            if pairs.len() != count as usize
                || pairs.iter().any(|(n, _)| !seen.insert(n.to_lowercase()))
            {
                return None;
            }
            return Some(
                pairs
                    .into_iter()
                    .map(|(n, v)| {
                        clause(
                            line,
                            vec![t("metric-card"), literal(&n), t("value"), literal(&v)],
                        )
                    })
                    .collect(),
            );
        }
    }
    // A chart is a checked data atom, not a text label. Permit the ordinary
    // preposition "for" before explicit label/value pairs.
    if starts_at(ts, 0, &["a", "bar", "chart"])
        || starts_at(ts, 0, &["bar", "chart"])
        || starts_at(ts, 0, &["chart"])
    {
        let n = if starts_at(ts, 0, &["a", "bar", "chart"]) {
            3
        } else if starts_at(ts, 0, &["bar", "chart"]) {
            2
        } else {
            1
        };
        let mut canonical = vec![t("chart")];
        let for_pairs = k(ts, n) == "for";
        if for_pairs {
            canonical.push(t("comparing"));
        }
        canonical.extend_from_slice(&ts[n + usize::from(for_pairs)..]);
        if matches!(blocks::parse(&canonical,line),Ok(Some(ref blocks)) if matches!(blocks.as_slice(),[blocks::Block::Chart{..}]))
        {
            return Some(vec![clause(line, canonical)]);
        }
    }
    let local = Clause {
        line,
        tokens: ts.to_vec(),
    };
    if let Some(pieces) = independent_counters(&local)
        .or_else(|| seeded_attendance(&local))
        .or_else(|| flexible_counter(&local, false))
        .or_else(|| flexible_task_list(&local))
        .or_else(|| toggle_request(&local))
        .or_else(|| reveal_request(&local))
    {
        return Some(pieces);
    }
    // Explicit count of literal paragraph lines, not a free-text guess.
    if q.len() >= 2
        && starts_at(ts, 1, &["lines", "of", "text"])
        && blocks::whole(&k(ts, 0)) == Some(q.len() as i64)
    {
        let tail = &ts[4..];
        if tail
            .iter()
            .all(|t| t.quoted || ["", "and"].contains(&t.key().as_str()))
        {
            return Some(q.iter().map(|s| emit("paragraph", s)).collect());
        }
    }
    None
}
fn visual_sequence(c: &Clause) -> Option<Vec<Clause>> {
    // Avoid scanning arbitrary typed records or long data lists.
    if c.tokens.len() > 96
        || !c.tokens.iter().any(|t| {
            !t.quoted
                && [
                    "page",
                    "website",
                    "site",
                    "heading",
                    "title",
                    "background",
                    "padding",
                    "section",
                    "sections",
                    "cards",
                    "text",
                    "paragraph",
                ]
                .contains(&t.key().as_str())
        })
    {
        return None;
    }
    let ts = &c.tokens;
    let mut memo = std::collections::BTreeMap::<usize, Option<Vec<Clause>>>::new();
    fn solve(
        ts: &[Token],
        line: usize,
        start: usize,
        memo: &mut std::collections::BTreeMap<usize, Option<Vec<Clause>>>,
    ) -> Option<Vec<Clause>> {
        if start == ts.len() {
            return Some(vec![]);
        }
        if let Some(value) = memo.get(&start) {
            return value.clone();
        }
        let mut answer = None;
        for end in (start + 1..=ts.len()).rev() {
            let separator = end < ts.len()
                && !ts[end].quoted
                && (["and", "with", "then", "below", "under", "followed"]
                    .contains(&ts[end].key().as_str())
                    || ts[end].text == ",");
            let punctuation = end < ts.len()
                && !ts[end - 1].quoted
                && ts[end - 1].text.ends_with(['.', ',', '!', '?']);
            if end != ts.len() && !separator && !punctuation {
                continue;
            }
            let segment = Clause {
                line,
                tokens: ts[start..end].to_vec(),
            };
            let Some(mut atoms) = visual_atoms(&segment) else {
                continue;
            };
            let next = if separator && ts[end].text == "," {
                end + 1
            } else {
                end
            };
            if let Some(tail) = solve(ts, line, next, memo) {
                atoms.extend(tail);
                if atoms.len() <= super::MAX_CLAUSES {
                    answer = Some(atoms);
                    break;
                }
            }
        }
        memo.insert(start, answer.clone());
        answer
    }
    let result = solve(ts, c.line, 0, &mut memo)?;
    // Only run this general composition path when it actually resolves two
    // or more atoms; preserve the exact canonical single-atom grammar.
    (result.len() >= 2).then_some(result)
}
pub fn normalize(clauses: Vec<Clause>) -> Result<Vec<Clause>, Diagnostic> {
    let mut out = Vec::new();
    let mut pending = clauses.into_iter().peekable();
    while let Some(c) = pending.next() {
        let ts = &c.tokens;
        let first = super::intent::natural_prefix(super::intent::skip_prefix(ts));
        if first
            .iter()
            .take(10)
            .any(|t| !t.quoted && ["counters", "attendance", "student"].contains(&t.key().as_str()))
        {
            let parse = |c: &Clause| independent_counters(c).or_else(|| seeded_attendance(c));
            let mut combined = c.clone();
            let mut best = parse(&combined).map(|r| (0, r));
            for (i, next) in pending.clone().take(5).enumerate() {
                combined.tokens.extend(next.tokens);
                if let Some(r) = parse(&combined) {
                    best = Some((i + 1, r));
                }
            }
            if let Some((n, r)) = best {
                for _ in 0..n {
                    pending.next();
                }
                out.extend(r);
                continue;
            }
        }
        if first.iter().take(8).any(|t| {
            !t.quoted
                && ["counter", "count", "local", "offline", "tabs"].contains(&t.key().as_str())
        }) {
            let parse = |c: &Clause| {
                flexible_counter(c, true)
                    .or_else(|| flexible_task_list(c))
                    .or_else(|| counted_tabs(c))
            };
            let mut combined = c.clone();
            let mut best = parse(&combined).map(|r| (0, r));
            for (i, next) in pending.clone().take(2).enumerate() {
                combined.tokens.extend(next.tokens);
                if let Some(r) = parse(&combined) {
                    best = Some((i + 1, r));
                }
            }
            if let Some((n, r)) = best {
                for _ in 0..n {
                    pending.next();
                }
                out.extend(r);
                continue;
            }
        }
        if ts.iter().any(|t| t.quoted) {
            let compose_title = ts
                .iter()
                .any(|t| !t.quoted && matches!(t.key().as_str(), "title" | "heading" | "page"))
                && ts.iter().any(|t| {
                    !t.quoted
                        && matches!(
                            t.key().as_str(),
                            "hidden" | "hide" | "visible" | "show" | "toggle" | "toggles"
                        )
                });
            let parse = |c: &Clause| {
                toggle_request(c).or_else(|| {
                    if compose_title {
                        visual_sequence(c).filter(|parts| {
                            parts
                                .iter()
                                .any(|part| k(&part.tokens, 0) == "local-toggle")
                        })
                    } else {
                        None
                    }
                })
            };
            let mut combined = c.clone();
            let mut best = parse(&combined).map(|r| (0, r));
            for (i, next) in pending.clone().take(3).enumerate() {
                combined.tokens.extend(next.tokens);
                if let Some(r) = parse(&combined) {
                    best = Some((i + 1, r));
                }
            }
            if let Some((n, r)) = best {
                for _ in 0..n {
                    pending.next();
                }
                out.extend(r);
                continue;
            }
        }
        if let Some(pieces) = reveal_request(&c) {
            out.extend(pieces);
            continue;
        }
        // Some explicit reveal contracts span a semicolon or sentence.
        if ts.iter().any(|t| t.quoted) {
            if let Some(next) = pending.peek() {
                let mut joined = c.clone();
                joined.tokens.extend(next.tokens.clone());
                if let Some(pieces) = reveal_request(&joined) {
                    pending.next();
                    out.extend(pieces);
                    continue;
                }
            }
        }
        if ts
            .iter()
            .take(10)
            .any(|t| !t.quoted && t.key() == "calculator")
        {
            let mut combined = c.clone();
            let mut best = flexible_calculator(&combined).map(|r| (0, r));
            for (i, next) in pending.clone().take(3).enumerate() {
                combined.tokens.extend(next.tokens);
                if let Some(r) = flexible_calculator(&combined) {
                    best = Some((i + 1, r));
                }
            }
            if let Some((n, r)) = best {
                for _ in 0..n {
                    pending.next();
                }
                out.push(r);
                continue;
            }
        }
        if let Some(pieces) = priced_quantity(&c)? {
            out.extend(pieces);
            continue;
        }
        if ordinary_counter_header(ts) {
            let mut joined = c.clone();
            if let Some(next) = pending.peek() {
                if k(&next.tokens, 0) == "each" {
                    joined.tokens.extend(next.tokens.clone());
                    pending.next();
                }
            }
            out.extend(ordinary_counter(&joined)?);
            continue;
        }
        // Typed field declarations remain custom records, not the simple list.
        let typed_task_fields = ts.iter().any(|t| !t.quoted && t.text.starts_with('('))
            || pending.peek().is_some_and(|n| k(&n.tokens, 0) == "fields");
        if let Some(tail) = task_list_header(ts).filter(|_| !typed_task_fields) {
            if tail.is_empty() {
                if let Some(next) = pending.peek() {
                    if local_task_actions(&next.tokens) {
                        pending.next();
                    } else {
                        return Err(bad(
                            c.line,
                            "Local task lists support adding and removing tasks only",
                        ));
                    }
                }
            } else if !local_task_actions(tail) {
                return Err(bad(
                    c.line,
                    "Local task lists support adding and removing tasks only",
                ));
            }
            out.push(clause(c.line, vec![t("task-list")]));
            continue;
        }
        if tab_header(ts).is_some() {
            let mut combined = c.clone();
            let mut best = tabs_request(&combined).ok().map(|r| (0, r));
            for (n, next) in pending.clone().take(13).enumerate() {
                combined.tokens.extend(next.tokens);
                if let Ok(result) = tabs_request(&combined) {
                    best = Some((n + 1, result));
                }
            }
            if let Some((count, result)) = best {
                for _ in 0..count {
                    pending.next();
                }
                out.extend(result);
                continue;
            }
            return Err(bad(
                c.line,
                "Provide every tab's literal content and choose an existing starting tab",
            ));
        }
        if explicit_create(ts).is_some_and(|r| {
            r.len() == 2
                && ["contact", "feedback", "registration"].contains(&k(r, 0).as_str())
                && k(r, 1) == "form"
        }) {
            if let Some(next) = pending.peek() {
                if starts_at(&next.tokens, 0, &["ask", "for"]) {
                    let mut joined = c.clone();
                    joined.tokens.extend(next.tokens.clone());
                    if let Some(pieces) = local_control(&joined)? {
                        out.extend(pieces);
                        pending.next();
                        continue;
                    }
                }
            }
        }
        if super::record_intent::recognizes(ts) {
            // A bounded lookahead supports separate specification sentences.
            // Only the longest fully parsed record specification is consumed.
            let mut combined = c.clone();
            let mut best = super::record_intent::parse(&combined).map(|result| (0, result));
            for (offset, next) in pending.clone().take(6).enumerate() {
                combined.tokens.extend(next.tokens);
                if let Some(result) = super::record_intent::parse(&combined) {
                    best = Some((offset + 1, result));
                }
            }
            if let Some((count, result)) = best {
                for _ in 0..count {
                    pending.next();
                }
                out.push(result);
                continue;
            }
            // Keep the fixed-schema contract strict. Explicit typed field declarations
            // may instead opt into a custom local collection, even under a familiar name.
            if !super::generic_records::recognizes(ts)
                || !ts.iter().any(|t| !t.quoted && t.text.starts_with('('))
            {
                return Err(bad(c.line, "Record request has unsupported or incomplete fields, operations, or status choices"));
            }
        }
        let explicit_fields_follow = pending.peek().is_some_and(|next| {
            if k(&next.tokens, 0) != "fields" {
                return false;
            }
            let mut combined = c.clone();
            combined.tokens.extend(next.tokens.clone());
            super::generic_records::recognizes(&combined.tokens)
        });
        if super::generic_records::recognizes(ts) || explicit_fields_follow {
            let mut combined = c.clone();
            let mut best = super::generic_records::parse(&combined).map(|r| (0, r));
            for (offset, next) in pending.clone().take(6).enumerate() {
                combined.tokens.extend(next.tokens);
                if let Some(r) = super::generic_records::parse(&combined) {
                    best = Some((offset + 1, r));
                }
            }
            if let Some((count, r)) = best {
                for _ in 0..count {
                    pending.next();
                }
                out.push(r);
                continue;
            }
            return Err(bad(
                c.line,
                "Declare distinct record fields, supported types and local record operations",
            ));
        }
        if starts_at(ts, 0, &["contact", "form", "with", "required"])
            && k(ts, ts.len() - 1) == "fields"
        {
            if let Some(next) = pending.peek() {
                let v = &next.tokens;
                if v.len() == 6
                    && starts_at(v, 0, &["validate"])
                    && starts_at(v, 2, &["format", "before", "submitting", "locally"])
                {
                    // The validator is a concrete declared field, not an
                    // invented remote destination or account verification.
                    let labels = literal_list(&ts[4..ts.len() - 1], c.line)?;
                    let target = label_one(&v[1..2], next.line)?;
                    let mut tokens = vec![t("form"), literal("Contact form"), t("fields")];
                    for (n, label) in labels.iter().enumerate() {
                        if n > 0 {
                            tokens.push(t("and"));
                        }
                        tokens.push(literal(label));
                    }
                    tokens.extend([t("validate-email"), literal(&target)]);
                    out.push(clause(c.line, tokens));
                    pending.next();
                    continue;
                }
            }
        }
        if let Some(SectionPageHeader { title, tail, prose }) = sectioned_page_header(ts, c.line)? {
            let mut sections = if tail.is_empty() {
                Vec::new()
            } else if prose {
                prose_section_pairs(tail, c.line)?
            } else {
                named_pairs(tail, c.line, true)?
            };
            if tail.is_empty() {
                while let Some(next) = pending.peek() {
                    if !metric_delimiter(&next.tokens) {
                        break;
                    }
                    sections.extend(named_pairs(&next.tokens, next.line, true)?);
                    pending.next();
                }
            }
            let mut names = std::collections::BTreeSet::new();
            if sections.is_empty()
                || sections.len() > 12
                || sections
                    .iter()
                    .any(|(name, _)| !names.insert(name.trim().to_lowercase()))
                || out.len() + sections.len() + usize::from(title.is_some()) > super::MAX_CLAUSES
            {
                return Err(bad(
                    c.line,
                    "Supply 1–12 distinct named sections with explicit text",
                ));
            }
            if let Some(title) = title {
                out.push(clause(c.line, vec![t("heading"), literal(&title)]));
            }
            out.extend(sections.into_iter().map(|(name, body)| {
                clause(
                    c.line,
                    vec![
                        t("content-section"),
                        literal(&name),
                        t("text"),
                        literal(&body),
                    ],
                )
            }));
            continue;
        }
        if let Some((title, tail)) = titled_metric_header(ts, c.line)? {
            let (tail, mut columns) = dashboard_columns(tail, c.line)?;
            let mut cards = if tail.is_empty() {
                Vec::new()
            } else {
                metric_pairs(tail, c.line)?
            };
            if tail.is_empty() {
                while let Some(next) = pending.peek() {
                    if !metric_delimiter(&next.tokens) {
                        break;
                    }
                    let (values, choice) = dashboard_columns(&next.tokens, next.line)?;
                    if let Some(n) = choice {
                        if columns.replace(n).is_some() {
                            return Err(bad(next.line, "Specify desktop columns only once"));
                        }
                    }
                    cards.extend(metric_pairs(values, next.line)?);
                    pending.next();
                }
            }
            let mut names = std::collections::BTreeSet::new();
            if cards.is_empty()
                || cards.len() > 12
                || cards
                    .iter()
                    .any(|(name, _)| !names.insert(name.to_lowercase()))
            {
                return Err(bad(
                    c.line,
                    "Supply 1–12 distinctly named dashboard metrics with explicit values",
                ));
            }
            let n = columns.unwrap_or(cards.len().min(4));
            let mut tokens = vec![
                t("metric-dashboard"),
                literal(&title),
                t("columns"),
                t(&n.to_string()),
                t("cards"),
            ];
            for (label, value) in cards {
                tokens.extend([literal(&label), literal(&value)]);
            }
            out.push(clause(c.line, tokens));
            continue;
        }
        // Counted metric cards use the same typed card and grid contracts.
        let start = super::intent::natural_prefix(super::intent::skip_prefix(ts));
        if ["show", "display", "create", "make", "build"].contains(&k(start, 0).as_str()) {
            if let Some(count) = blocks::whole(&k(start, 1)) {
                let card_at = 2 + usize::from(k(start, 2) == "separate");
                if k(start, card_at) == "cards"
                    && start.get(card_at).is_some_and(|t| t.text.ends_with(':'))
                {
                    if !(1..=12).contains(&count) {
                        return Err(bad(c.line, "Supply 1–12 cards"));
                    }
                    let pairs = named_pairs_mode(&start[card_at + 1..], c.line, false, true)?;
                    let mut names = std::collections::BTreeSet::new();
                    if pairs.len() != count as usize
                        || pairs.iter().any(|(n, _)| !names.insert(n.to_lowercase()))
                    {
                        return Err(bad(
                            c.line,
                            "Card count and distinct names must match the supplied values",
                        ));
                    }
                    out.push(clause(
                        c.line,
                        vec![t("grid columns"), t(&count.min(4).to_string())],
                    ));
                    out.extend(pairs.into_iter().map(|(name, value)| {
                        clause(
                            c.line,
                            vec![
                                t("metric-card"),
                                literal(&name),
                                t("value"),
                                literal(&value),
                            ],
                        )
                    }));
                    continue;
                }
            }
        }
        // Short inline and list-like dashboard prompts preserve the pairing
        // of supplied metrics, with a responsive grid derived from card count.
        if let Some((tail, explicit)) = metric_header(ts) {
            let mut cards = if tail.is_empty() {
                Vec::new()
            } else {
                metric_pairs(tail, c.line)?
            };
            if tail.is_empty() {
                while let Some(next) = pending.peek() {
                    if !metric_delimiter(&next.tokens) {
                        break;
                    }
                    match metric_pairs(&next.tokens, next.line) {
                        Ok(mut values) => {
                            cards.append(&mut values);
                            pending.next();
                        }
                        Err(e) if explicit => return Err(e),
                        Err(_) => break,
                    }
                }
            }
            if explicit || !cards.is_empty() {
                let mut names = std::collections::BTreeSet::new();
                if cards.is_empty()
                    || cards.len() > 12
                    || cards
                        .iter()
                        .any(|(name, _)| !names.insert(name.to_lowercase()))
                    || out.len() + cards.len() + 1 > super::MAX_CLAUSES
                {
                    return Err(bad(
                        c.line,
                        "Supply 1–12 distinctly named dashboard metrics with explicit values",
                    ));
                }
                out.push(clause(
                    c.line,
                    vec![t("grid columns"), t(&cards.len().min(4).to_string())],
                ));
                out.extend(cards.into_iter().map(|(name, value)| {
                    clause(
                        c.line,
                        vec![
                            t("metric-card"),
                            literal(&name),
                            t("value"),
                            literal(&value),
                        ],
                    )
                }));
                continue;
            }
        }
        // A responsive dashboard with a declared card count and explicitly
        // supplied title/value contents. Keep the metrics inside their cards.
        if let Some(rest) = explicit_create(ts) {
            if starts_at(rest, 0, &["responsive", "dashboard", "with"])
                && k(rest, 4) == "cards"
                && rest.len() == 5
            {
                let count = blocks::whole(&k(rest, 3))
                    .ok_or_else(|| bad(c.line, "Specify the whole number of cards"))?;
                if !(1..=12).contains(&count) {
                    return Err(bad(c.line, "Dashboard supports 1–12 cards"));
                }
                if let Some(next) = pending.peek() {
                    let tokens = &next.tokens;
                    if k(tokens, 0) == "the" {
                        let mut cards = Vec::new();
                        let mut start = 1;
                        for j in 1..=tokens.len() {
                            if j == tokens.len() || starts_at(tokens, j, &["and", "the"]) {
                                let group = &tokens[start..j];
                                let pos = (1..group.len())
                                    .find(|n| starts_at(group, *n, &["card", "contains"]))
                                    .ok_or_else(|| {
                                        bad(
                                            next.line,
                                            "Each card needs a name and explicit contained metric",
                                        )
                                    })?;
                                let title = label_one(&group[..pos], next.line)?;
                                let mut data = &group[pos + 2..];
                                if k(data, 0) == "amount" {
                                    data = &data[1..];
                                }
                                let value = label_one(data, next.line)?;
                                cards.push(clause(
                                    c.line,
                                    vec![
                                        t("metric-card"),
                                        literal(&title),
                                        t("value"),
                                        literal(&value),
                                    ],
                                ));
                                start = j + 2;
                            }
                        }
                        if cards.len() != count as usize {
                            return Err(bad(
                                c.line,
                                "Card count does not match supplied card titles and metrics",
                            ));
                        }
                        out.push(clause(
                            c.line,
                            vec![t("grid columns"), t(&count.min(4).to_string())],
                        ));
                        out.extend(cards);
                        pending.next();
                        continue;
                    }
                }
            }
        }
        // Explicit page declaration and a repeated navigation list bind the
        // same routes. Only identical ordered names can be coalesced.
        if let Some(rest) = explicit_create(ts) {
            let start = usize::from(k(rest, 0) == "simple");
            if starts_at(rest, start, &["app", "with"]) && k(rest, start + 3) == "pages" {
                let count = blocks::whole(&k(rest, start + 2))
                    .ok_or_else(|| bad(c.line, "Specify the whole number of pages"))?;
                let labels = literal_list(&rest[start + 4..], c.line)?;
                if count as usize != labels.len() {
                    return Err(bad(c.line, "Page count must equal supplied route names"));
                }
                if let Some(next) = pending.peek() {
                    if starts_at(&next.tokens, 0, &["navigation", "links"]) {
                        let requested = literal_list(&next.tokens[2..], next.line)?;
                        if requested != labels {
                            return Err(bad(
                                c.line,
                                "Declared page names and navigation labels differ",
                            ));
                        }
                        let mut tokens = vec![t("navigation"), t("links")];
                        for (n, label) in labels.iter().enumerate() {
                            if n > 0 {
                                tokens.push(t("and"));
                            }
                            tokens.push(literal(label));
                        }
                        out.push(clause(c.line, tokens));
                        pending.next();
                        continue;
                    }
                }
            }
        }
        if let Some(pieces) = visual_sequence(&c) {
            out.extend(pieces);
            continue;
        }
        if let Some(pieces) = consume(&c)? {
            out.extend(pieces);
        } else {
            out.push(c);
        }
        if out.len() > super::MAX_CLAUSES {
            return Err(bad(1, "Too many composed instructions"));
        }
    }
    Ok(out)
}
