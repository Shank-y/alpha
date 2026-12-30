//! Typed page-property contracts. Phrase matching, allowed values, canonical
//! storage and the expected normalized browser property are separate from
//! the emitter. Adding a property does not require enumerating sentences.
use super::{intent, Token};
use crate::Diagnostic;
use serde_json::{json, Value};

#[derive(Clone, Copy)]
enum Kind {
    Pixels { min: u32, max: u32 },
    Weight,
    Columns,
    Choice(&'static [(&'static str, &'static str)]),
}
#[derive(Clone, Copy)]
pub struct Property {
    pub name: &'static str,
    pub key: &'static str,
    pub css: &'static str,
    aliases: &'static [&'static str],
    kind: Kind,
}
const LAYOUT: &[(&str, &str)] = &[
    ("vertical", "column"),
    ("column", "column"),
    ("horizontal", "row"),
    ("row", "row"),
    ("row-reverse", "row-reverse"),
    ("column-reverse", "column-reverse"),
];
const ALIGN: &[(&str, &str)] = &[
    ("left", "start"),
    ("start", "start"),
    ("right", "end"),
    ("end", "end"),
    ("center", "center"),
    ("centre", "center"),
    ("stretch", "stretch"),
    ("baseline", "baseline"),
];
const JUSTIFY: &[(&str, &str)] = &[
    ("left", "start"),
    ("start", "start"),
    ("right", "end"),
    ("end", "end"),
    ("center", "center"),
    ("centre", "center"),
    ("space between", "space-between"),
    ("space-between", "space-between"),
    ("space around", "space-around"),
    ("space-around", "space-around"),
    ("space evenly", "space-evenly"),
    ("space-evenly", "space-evenly"),
];
const FONTS: &[(&str, &str)] = &[
    ("system", "system-ui"),
    ("system-ui", "system-ui"),
    ("sans serif", "sans-serif"),
    ("sans-serif", "sans-serif"),
    ("serif", "serif"),
    ("monospace", "monospace"),
];
const WRAP: &[(&str, &str)] = &[
    ("wrap", "wrap"),
    ("yes", "wrap"),
    ("on", "wrap"),
    ("nowrap", "nowrap"),
    ("no wrap", "nowrap"),
    ("no", "nowrap"),
    ("off", "nowrap"),
];
pub const PAGE_PROPERTIES: &[Property] = &[
    Property {
        name: "grid columns",
        key: "columns",
        css: "grid-template-columns",
        aliases: &["grid columns", "columns"],
        kind: Kind::Columns,
    },
    Property {
        name: "padding",
        key: "padding",
        css: "padding",
        aliases: &["inner padding", "padding"],
        kind: Kind::Pixels { min: 0, max: 256 },
    },
    Property {
        name: "content gap",
        key: "gap",
        css: "gap",
        aliases: &[
            "content gap",
            "element gap",
            "layout gap",
            "gap between items",
        ],
        kind: Kind::Pixels { min: 0, max: 128 },
    },
    Property {
        name: "font size",
        key: "font_size",
        css: "font-size",
        aliases: &["font size", "text size", "base font size"],
        kind: Kind::Pixels { min: 10, max: 96 },
    },
    Property {
        name: "font weight",
        key: "font_weight",
        css: "font-weight",
        aliases: &["font weight", "text weight"],
        kind: Kind::Weight,
    },
    Property {
        name: "font family",
        key: "font_family",
        css: "font-family",
        aliases: &["font family", "typeface"],
        kind: Kind::Choice(FONTS),
    },
    Property {
        name: "corner radius",
        key: "radius",
        css: "border-radius",
        aliases: &[
            "corner radius",
            "border radius",
            "radius",
            "rounded corners",
        ],
        kind: Kind::Pixels { min: 0, max: 256 },
    },
    Property {
        name: "layout",
        key: "direction",
        css: "flex-direction",
        aliases: &["layout direction", "flex direction", "layout", "direction"],
        kind: Kind::Choice(LAYOUT),
    },
    Property {
        name: "align items",
        key: "align",
        css: "align-items",
        aliases: &["align items", "item alignment"],
        kind: Kind::Choice(ALIGN),
    },
    Property {
        name: "justify content",
        key: "justify",
        css: "justify-content",
        aliases: &["justify content", "content justification", "justify"],
        kind: Kind::Choice(JUSTIFY),
    },
    Property {
        name: "wrap items",
        key: "wrap",
        css: "flex-wrap",
        aliases: &["wrap items", "item wrapping", "flex wrap"],
        kind: Kind::Choice(WRAP),
    },
];
pub fn by_name(name: &str) -> Option<&'static Property> {
    PAGE_PROPERTIES.iter().find(|p| p.name == name)
}
pub fn prefix(tokens: &[Token]) -> Option<(&'static Property, usize)> {
    PAGE_PROPERTIES
        .iter()
        .flat_map(|p| {
            p.aliases.iter().filter_map(move |alias| {
                let words = alias.split_whitespace().collect::<Vec<_>>();
                (tokens.len() >= words.len()
                    && tokens
                        .iter()
                        .zip(&words)
                        .all(|(t, w)| !t.quoted && t.key() == *w))
                .then_some((p, words.len()))
            })
        })
        .max_by_key(|(_, n)| *n)
}
impl Property {
    pub fn parse(&self, tokens: &[Token], line: usize) -> Result<Value, Diagnostic> {
        let tokens = intent::text_value(tokens);
        let bad = || Diagnostic::new(line, format!("Provide a supported value for {}", self.name));
        match self.kind {
            Kind::Pixels { min, max } => {
                let value = intent::spacer(tokens, line)?;
                if !(min..=max).contains(&value) {
                    return Err(Diagnostic::new(
                        line,
                        format!("{} must be {min}–{max} CSS pixels", self.name),
                    ));
                }
                Ok(json!(value))
            }
            Kind::Columns => {
                if tokens.len() != 1 || tokens[0].quoted {
                    return Err(bad());
                }
                let count = super::blocks::whole(&tokens[0].key()).ok_or_else(bad)?;
                if !(1..=12).contains(&count) {
                    return Err(Diagnostic::new(line, "Grid columns must be 1–12"));
                }
                Ok(json!(count))
            }
            Kind::Weight => {
                if tokens.len() != 1 || tokens[0].quoted {
                    return Err(bad());
                }
                let weight = match tokens[0].key().as_str() {
                    "normal" | "regular" => 400,
                    "medium" => 500,
                    "semibold" | "semi-bold" => 600,
                    "bold" => 700,
                    "heavy" | "black" => 900,
                    "light" => 300,
                    number => number.parse::<u32>().map_err(|_| bad())?,
                };
                if !(100..=900).contains(&weight) {
                    return Err(bad());
                }
                Ok(json!(weight))
            }
            Kind::Choice(choices) => {
                if tokens.is_empty() || tokens.len() > 3 || tokens.iter().any(|t| t.quoted) {
                    return Err(bad());
                }
                let words = tokens.iter().map(Token::key).collect::<Vec<_>>().join(" ");
                choices
                    .iter()
                    .find(|(alias, _)| *alias == words)
                    .map(|(_, value)| json!(value))
                    .ok_or_else(bad)
            }
        }
    }
    pub fn canonical(&self, value: &Value) -> Option<String> {
        match self.kind {
            Kind::Pixels { .. } => Some(format!("{} px", value.as_u64()?)),
            Kind::Weight | Kind::Columns => Some(value.as_u64()?.to_string()),
            Kind::Choice(_) => Some(value.as_str()?.to_owned()),
        }
    }
    pub fn expected_css(&self, value: &Value) -> Option<String> {
        match self.kind {
            Kind::Pixels { .. } => Some(format!("{}px", value.as_u64()?)),
            Kind::Columns => Some(format!("repeat({},minmax(0,1fr))", value.as_u64()?)),
            _ => self.canonical(value),
        }
    }
}
pub fn catalog() -> Value {
    json!(PAGE_PROPERTIES.iter().map(|p|{
        let values=match p.kind{
            Kind::Pixels{min,max}=>json!({"type":"length","unit":"px","min":min,"max":max}),
            Kind::Weight=>json!({"type":"integer","min":100,"max":900,"named":["normal","bold","light"]}),
            Kind::Columns=>json!({"type":"integer","min":1,"max":12,"compact":1}),
            Kind::Choice(values)=>json!({"type":"choice","values":values.iter().map(|(_,v)|v).collect::<std::collections::BTreeSet<_>>()}),
        };
        json!({"name":p.name,"aliases":p.aliases,"value":values,"scope":"custom page"})
    }).collect::<Vec<_>>())
}
