//! Compositional English grammar for the checked, local record schemas.
//! Every remaining word must match a field, an operation or its grammar.
//! This is intentionally not a bag-of-words / fuzzy success classifier.
use super::{Clause, Token};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Schema {
    Inventory,
    Expense,
    Customer,
    Support,
}
impl Schema {
    fn name(self) -> &'static str {
        match self {
            Self::Inventory => "inventory-records",
            Self::Expense => "expense-records",
            Self::Customer => "customer-records",
            Self::Support => "support-records",
        }
    }
    fn mask(self) -> u8 {
        if self == Self::Support {
            7
        } else {
            3
        }
    }
    fn fields(self) -> &'static [(&'static [&'static str], u8)] {
        match self {
            Self::Inventory => &[(&["item", "name"], 1), (&["quantity"], 2)],
            Self::Expense => &[(&["category"], 1), (&["amount"], 2)],
            Self::Customer => &[(&["name"], 1), (&["email"], 2)],
            Self::Support => &[
                (&["short", "title"], 1),
                (&["title"], 1),
                (&["issue", "description"], 2),
                (&["description"], 2),
                (&["status"], 4),
            ],
        }
    }
    fn objects(self) -> &'static [&'static str] {
        match self {
            Self::Inventory => &["item", "items"],
            Self::Expense => &["expense", "expenses"],
            Self::Customer => &["customer", "customers", "contact", "contacts"],
            Self::Support => &["ticket", "tickets"],
        }
    }
}

#[derive(Clone)]
struct Cursor {
    words: Vec<String>,
    pos: usize,
}
impl Cursor {
    fn new(ts: &[Token]) -> Self {
        let mut words = Vec::new();
        for t in ts {
            if t.quoted {
                // Do not reinterpret user-provided literal content as verbs.
                words.push(format!("\0{}", t.text));
                continue;
            }
            let word = t.key();
            if word == "add/remove" {
                words.extend(["add".into(), "remove".into()]);
            } else if !word.is_empty() {
                words.push(word);
            }
        }
        Self { words, pos: 0 }
    }
    fn peek(&self) -> &str {
        self.words.get(self.pos).map(String::as_str).unwrap_or("")
    }
    fn end(&self) -> bool {
        self.pos == self.words.len()
    }
    fn take(&mut self, phrase: &[&str]) -> bool {
        if self
            .words
            .get(self.pos..self.pos + phrase.len())
            .is_some_and(|s| s.iter().zip(phrase).all(|(a, b)| a == b))
        {
            self.pos += phrase.len();
            true
        } else {
            false
        }
    }
    fn one(&mut self, options: &[&str]) -> bool {
        if options.contains(&self.peek()) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn any(&mut self, phrases: &[&[&str]]) -> bool {
        phrases.iter().any(|p| self.take(p))
    }
    fn field(&mut self, schema: Schema) -> Option<u8> {
        // A quoted exact schema label is data, never an instruction.
        if let Some(value) = self.peek().strip_prefix('\0') {
            let bit = schema.fields().iter().find_map(|(words, bit)| {
                value.eq_ignore_ascii_case(&words.join(" ")).then_some(*bit)
            })?;
            self.pos += 1;
            return Some(bit);
        }
        schema
            .fields()
            .iter()
            .find_map(|(p, b)| self.take(p).then_some(*b))
    }
    fn statuses(&mut self) -> bool {
        self.one(&["dropdown"]);
        self.take(&["open", "or", "closed"]) || self.take(&["closed", "or", "open"])
    }
}
fn header(ts: &[Token]) -> Option<(Schema, Cursor)> {
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(ts));
    let mut c = Cursor::new(ts);
    if !c.one(&["create", "build", "make", "give", "use"])
        && !c.any(&[&["i", "want"], &["i", "need"]])
    {
        return None;
    }
    c.one(&["me"]);
    c.one(&["a", "an", "the"]);
    // Local/simple/size adjectives never change the underlying schema.
    while c.one(&["simple", "local", "little", "small", "offline"]) {}
    let schema = if ["inventory", "stock"].contains(&c.peek()) {
        c.pos += 1;
        c.one(&["register", "tracker", "list"])
            .then_some(Schema::Inventory)?
    } else if ["expense", "expenses"].contains(&c.peek()) {
        c.pos += 1;
        c.one(&["log", "tracker", "register", "list"])
            .then_some(Schema::Expense)?
    } else if ["customer", "contacts", "contact"].contains(&c.peek()) {
        c.pos += 1;
        c.one(&["list", "directory", "register"])
            .then_some(Schema::Customer)?
    } else if c.any(&[
        &["help", "desk", "ticket"],
        &["helpdesk", "app", "for", "local", "support", "tickets"],
        &["support", "tickets"],
        &["support", "ticket"],
    ]) {
        c.one(&["app", "register", "tracker", "list"]);
        Schema::Support
    } else {
        return None;
    };
    Some((schema, c))
}

/// True only for explicit record schema headings, not unrelated page controls.
pub(super) fn recognizes(ts: &[Token]) -> bool {
    header(ts).is_some()
}

/// Parse a record request after fully consuming its tokens. Unknown fields,
/// incompatible options, unsupported status values, and unknown tails fail.
pub(super) fn parse(c: &Clause) -> Option<Clause> {
    let (schema, mut p) = header(&c.tokens)?;
    let bare = p.end();
    let mut fields = 0u8;
    let mut status_values = false;
    let mut descending = false;
    let mut export = false;
    while !p.end() {
        // These introductory phrases each bind to the next concrete operation.
        if p.any(&[
            &["i", "should", "be", "able", "to"],
            &["where", "i", "can", "enter"],
            &["where", "i", "enter"],
            &["where", "users", "can", "enter"],
            &["that", "records"],
            &["let", "me"],
            &["i", "need", "to"],
            &["i", "can"],
            &["i", "should"],
            &["i", "want", "to"],
            &["the", "fields", "are"],
            &["fields", "are"],
            &["fields", "called"],
            &["use"],
            &["allow"],
            &["with"],
            &["plus"],
            &["then"],
            &["and"],
            &["or"],
        ]) && p.end()
        {
            return None;
        }
        let declared_count = if p.any(&[&["two", "fields", "called"], &["two", "fields"]]) {
            Some(2)
        } else if p.any(&[&["three", "fields", "called"], &["three", "fields"]]) {
            Some(3)
        } else {
            None
        };
        if declared_count.is_some_and(|n| n != schema.mask().count_ones()) {
            return None;
        }
        if p.one(&["fields", "enter"]) && p.end() {
            return None;
        }
        if schema == Schema::Support && p.take(&["status", "can", "be"]) {
            if status_values || !p.statuses() {
                return None;
            }
            status_values = true;
            continue;
        }
        // Articles before a named field are grammatical, not new labels.
        let _ = p.one(&["a", "an"]);
        // A field list is a typed set, not an order-dependent phrase.
        if let Some(bit) = p.field(schema) {
            if fields & bit != 0 {
                return None;
            }
            fields |= bit;
            if schema == Schema::Support && bit == 4 && p.statuses() {
                status_values = true;
            }
            p.any(&[
                &["are", "the", "fields"],
                &["for", "the", "fields"],
                &["fields"],
            ]);
            continue;
        }
        if p.one(&[
            "add",
            "adding",
            "edit",
            "editing",
            "update",
            "updating",
            "change",
            "changing",
            "modify",
            "modifying",
            "remove",
            "removing",
            "delete",
            "deleting",
        ]) {
            p.one(&["a", "an", "the", "new"]);
            if !p.one(schema.objects()) {
                p.one(&[
                    "record", "records", "row", "rows", "entry", "entries", "them", "it",
                    "control", "controls",
                ]);
            }
            continue;
        }
        if matches!(schema, Schema::Inventory | Schema::Expense) {
            let mut q = p.clone();
            if q.one(&["show", "see", "calculate", "display"]) {
                q.one(&["the"]);
                let ok = if schema == Schema::Inventory {
                    q.take(&["total", "quantity"])
                } else {
                    q.any(&[
                        &["total", "amount"],
                        &["their", "total"],
                        &["sum", "of", "amounts"],
                        &["total"],
                    ])
                };
                if ok {
                    p = q;
                    continue;
                }
            }
            // "plus total amount/quantity" is equally explicit.
            if (schema == Schema::Inventory && p.take(&["total", "quantity"]))
                || (schema == Schema::Expense && p.any(&[&["total", "amount"], &["total"]]))
            {
                continue;
            }
        }
        if schema == Schema::Support
            && p.any(&[
                &["list", "of", "submitted", "tickets"],
                &["show", "the", "list", "of", "submitted", "tickets"],
            ])
        {
            continue;
        }
        let searched = match schema {
            Schema::Inventory => {
                p.any(&[&["search", "by", "item", "name"], &["search", "by", "name"]])
            }
            Schema::Customer => p.any(&[
                &["search", "by", "name"],
                &["search", "their", "names"],
                &["find", "customers", "by", "name"],
            ]),
            Schema::Support => p.take(&["search", "by", "title"]),
            Schema::Expense => p.take(&["search", "by", "category"]),
        };
        if searched {
            continue;
        }
        if schema == Schema::Expense && p.take(&["sort", "by", "amount", "descending"]) {
            if descending {
                return None;
            }
            descending = true;
            continue;
        }
        if schema == Schema::Expense
            && p.any(&[
                &["an", "export", "csv", "button"],
                &["export", "csv", "button"],
                &["export", "csv"],
                &["download", "csv"],
            ])
        {
            if export {
                return None;
            }
            export = true;
            continue;
        }
        return None;
    }
    if !bare && (fields != schema.mask() || schema == Schema::Support && !status_values) {
        return None;
    }
    if descending && export {
        return None;
    }
    let name = if descending {
        "expense-records-descending"
    } else if export {
        "expense-records-export"
    } else {
        schema.name()
    };
    Some(Clause {
        line: c.line,
        tokens: vec![Token {
            text: name.into(),
            quoted: false,
        }],
    })
}
