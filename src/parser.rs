use crate::{
    ir::{Component, Kind, Program, Properties},
    lexer::{lex, Token},
    semantics::Keyword::{self, *},
    Diagnostic,
};
use std::collections::{HashMap, HashSet};

fn key(t: Option<&Token>) -> Option<Keyword> {
    t.and_then(Token::keyword)
}
fn expected(line: usize, what: &str) -> Diagnostic {
    Diagnostic::new(line, format!("expected {what}"))
}
fn ident(t: Option<&Token>, line: usize) -> Result<String, Diagnostic> {
    match t {
        Some(t)
            if !matches!(t, Token::Literal(_))
                && !t.spelling().is_empty()
                && t.spelling().as_bytes()[0].is_ascii_alphanumeric() =>
        {
            Ok(t.spelling().to_owned())
        }
        _ => Err(expected(line, "page identifier")),
    }
}
fn literal(t: Option<&Token>, line: usize) -> Result<String, Diagnostic> {
    match t {
        Some(Token::Literal(s)) => Ok(s.clone()),
        _ => Err(expected(line, "quoted text")),
    }
}
fn kind(k: Keyword) -> Option<Kind> {
    Some(match k {
        Header => Kind::Header,
        Footer => Kind::Footer,
        Section => Kind::Section,
        Text => Kind::Text,
        Button => Kind::Button,
        _ => return None,
    })
}
fn is_property(k: Keyword) -> bool {
    k.color().is_some()
        || matches!(
            k,
            Background
                | Color
                | Position
                | Align
                | Size
                | Height
                | Width
                | Top
                | Bottom
                | Fixed
                | Left
                | Center
                | Right
                | Small
                | Medium
                | Large
                | Click
        )
}
fn leaf(k: Kind) -> bool {
    matches!(k, Kind::Text | Kind::Button)
}
#[derive(Clone, Copy)]
enum Scope {
    Page,
    Component(Kind),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Property {
    Background,
    Color,
    Position,
    Fixed,
    Align,
    Size,
    Height,
    Width,
    Text,
    Open,
}
fn allowed(s: Scope, p: Property) -> bool {
    match s {
        Scope::Page => matches!(p, Property::Background | Property::Color | Property::Align),
        Scope::Component(k) => match p {
            Property::Open => k == Kind::Button,
            Property::Position | Property::Fixed => matches!(k, Kind::Header | Kind::Footer),
            _ => true,
        },
    }
}
fn property_name(p: Property) -> &'static str {
    match p {
        Property::Background => "background",
        Property::Color => "color",
        Property::Position => "position",
        Property::Fixed => "fixed",
        Property::Align => "alignment",
        Property::Size => "size",
        Property::Height => "height",
        Property::Width => "width",
        Property::Text => "text",
        Property::Open => "navigation action",
    }
}
fn check(scope: Scope, prop: Property, exists: bool, line: usize) -> Result<(), Diagnostic> {
    if !allowed(scope, prop) {
        return Err(Diagnostic::new(
            line,
            format!("{} is not supported in this context", property_name(prop)),
        ));
    }
    if exists {
        return Err(Diagnostic::new(
            line,
            format!("duplicate {} property", property_name(prop)),
        ));
    }
    Ok(())
}
fn properties(
    tokens: &[Token],
    p: &mut Properties,
    scope: Scope,
    line: usize,
) -> Result<(), Diagnostic> {
    let mut i = 0;
    macro_rules! assign {
        ($prop:ident,$field:ident,$value:expr) => {{
            check(scope, Property::$prop, p.$field.is_some(), line)?;
            p.$field = Some($value);
        }};
    }
    while i < tokens.len() {
        let t = &tokens[i];
        i += 1;
        if let Token::Literal(s) = t {
            assign!(Text, text, s.clone());
            continue;
        }
        let k = t.keyword().ok_or_else(|| {
            Diagnostic::new(line, format!("unknown or misplaced word {}", t.spelling()))
        })?;
        match k {
            Background | Color => {
                if k == Background && key(tokens.get(i)) == Some(Color) {
                    i += 1;
                }
                let c = key(tokens.get(i))
                    .and_then(Keyword::color)
                    .ok_or_else(|| expected(line, "a known color"))?;
                i += 1;
                if k == Background {
                    assign!(Background, background, c);
                } else {
                    assign!(Color, color, c);
                }
            }
            Text => {
                if key(tokens.get(i)) == Some(Color) {
                    i += 1;
                    let c = key(tokens.get(i))
                        .and_then(Keyword::color)
                        .ok_or_else(|| expected(line, "a known text color"))?;
                    i += 1;
                    assign!(Color, color, c);
                } else {
                    let s = literal(tokens.get(i), line)?;
                    i += 1;
                    assign!(Text, text, s);
                }
            }
            Top | Bottom | Position => {
                let v = if k == Position {
                    let v = key(tokens.get(i));
                    i += 1;
                    v
                } else {
                    Some(k)
                };
                let v = match v {
                    Some(Top) => crate::ir::Position::Top,
                    Some(Bottom) => crate::ir::Position::Bottom,
                    _ => return Err(expected(line, "TOP or BOTTOM")),
                };
                assign!(Position, position, v);
            }
            Fixed => {
                check(scope, Property::Fixed, p.fixed, line)?;
                p.fixed = true;
            }
            Align | Left | Center | Right => {
                let v = if k == Align {
                    let v = key(tokens.get(i));
                    i += 1;
                    v
                } else {
                    Some(k)
                };
                let v = match v {
                    Some(Left) => crate::ir::Align::Left,
                    Some(Center) => crate::ir::Align::Center,
                    Some(Right) => crate::ir::Align::Right,
                    _ => return Err(expected(line, "LEFT, CENTER or RIGHT")),
                };
                assign!(Align, align, v);
            }
            Size | Small | Medium | Large => {
                let v = if k == Size {
                    let v = key(tokens.get(i));
                    i += 1;
                    v
                } else {
                    Some(k)
                };
                let v = match v {
                    Some(Small) => crate::ir::Size::Small,
                    Some(Medium) => crate::ir::Size::Medium,
                    Some(Large) => crate::ir::Size::Large,
                    _ => return Err(expected(line, "SMALL, MEDIUM or LARGE")),
                };
                assign!(Size, size, v);
            }
            Height | Width => {
                let value = match tokens.get(i) {
                    Some(Token::Atom(s)) if s.bytes().all(|b| b.is_ascii_digit()) => {
                        s.parse::<u16>().ok().filter(|n| (1..=4096).contains(n))
                    }
                    _ => None,
                }
                .ok_or_else(|| expected(line, "dimension from 1 to 4096 PX"))?;
                i += 1;
                if key(tokens.get(i)) == Some(Px) {
                    i += 1;
                }
                if k == Height {
                    assign!(Height, height, value);
                } else {
                    assign!(Width, width, value);
                }
            }
            Click => {
                if key(tokens.get(i)) != Some(Open) || key(tokens.get(i + 1)) != Some(Page) {
                    return Err(expected(line, "CLICK OPEN PAGE identifier"));
                }
                let id = ident(tokens.get(i + 2), line)?;
                i += 3;
                assign!(Open, open, id);
            }
            _ if k.color().is_some() => {
                let c = k.color().unwrap();
                if matches!(scope, Scope::Component(Kind::Text)) {
                    assign!(Color, color, c);
                } else {
                    assign!(Background, background, c);
                }
            }
            _ => {
                return Err(Diagnostic::new(
                    line,
                    format!("unknown or misplaced word {}", k.spelling()),
                ))
            }
        }
    }
    Ok(())
}
pub fn parse(source: &str) -> Result<Program, Diagnostic> {
    if source.len() > crate::input::TEXT_LIMIT {
        return Err(Diagnostic::new(1, "source exceeds 1 MiB compiler limit"));
    }
    let mut program = Program {
        name: "Untitled".to_owned(),
        pages: vec![],
        components: vec![],
    };
    let mut named = false;
    let mut current_page: Option<usize> = None;
    let mut page_indent = 0;
    let mut page_ids = HashMap::<String, usize>::new();
    let mut stack: Vec<(usize, usize)> = vec![];
    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        if raw.trim().is_empty() || raw.trim_start().starts_with('#') {
            continue;
        }
        let prefix = raw
            .chars()
            .take_while(|c| c.is_whitespace())
            .collect::<String>();
        if prefix.bytes().any(|b| b != b' ') {
            return Err(Diagnostic::new(line, "use spaces for indentation"));
        }
        let indent = prefix.len();
        let t = lex(raw.trim(), line)?;
        if t.is_empty() {
            continue;
        }
        let head = key(t.first()).ok_or_else(|| {
            Diagnostic::new(line, format!("unknown declaration {}", t[0].spelling()))
        })?;
        if head == Website {
            if named || !program.pages.is_empty() || indent != 0 {
                return Err(Diagnostic::new(
                    line,
                    "WEBSITE must appear once, before pages, at top level",
                ));
            }
            let offset = if key(t.get(1)) == Some(Name) { 2 } else { 1 };
            if t.len() != offset + 1 {
                return Err(expected(line, "WEBSITE NAME \"name\""));
            }
            program.name = literal(t.get(offset), line)?;
            named = true;
            continue;
        }
        if head == Page {
            if current_page.is_some() && indent != page_indent {
                return Err(Diagnostic::new(
                    line,
                    "all PAGE declarations must share indentation",
                ));
            }
            if current_page.is_none() && !named && indent != 0 {
                return Err(Diagnostic::new(
                    line,
                    "PAGE must be top level without WEBSITE",
                ));
            }
            let id = ident(t.get(1), line)?;
            if page_ids.contains_key(&id) {
                return Err(Diagnostic::new(line, format!("duplicate page {id}")));
            }
            let mut page = crate::ir::Page {
                id: id.clone(),
                properties: Properties::default(),
                children: vec![],
                line,
            };
            properties(&t[2..], &mut page.properties, Scope::Page, line)?;
            let next = program.pages.len();
            program.pages.push(page);
            page_ids.insert(id, next);
            current_page = Some(next);
            page_indent = indent;
            stack.clear();
            continue;
        }
        let active =
            current_page.ok_or_else(|| Diagnostic::new(line, "declare PAGE before components"))?;
        if indent < page_indent {
            return Err(Diagnostic::new(line, "unexpected indentation outside PAGE"));
        }
        while stack.last().is_some_and(|(i, _)| *i >= indent) {
            stack.pop();
        }
        let parent = stack.last().map(|(_, idx)| *idx);
        let parent_kind = parent.map(|idx| program.components[idx].kind);
        let text_property =
            head == Text && (key(t.get(1)) == Some(Color) || parent_kind.is_some_and(leaf));
        if is_property(head) || text_property {
            if let Some(idx) = parent {
                let node = &mut program.components[idx];
                properties(&t, &mut node.properties, Scope::Component(node.kind), line)?;
            } else {
                properties(&t, &mut program.pages[active].properties, Scope::Page, line)?;
            }
            continue;
        }
        let kind = kind(head).ok_or_else(|| {
            Diagnostic::new(line, format!("unknown declaration {}", head.spelling()))
        })?;
        if parent_kind.is_some_and(leaf) {
            return Err(Diagnostic::new(
                line,
                "TEXT and BUTTON cannot contain components",
            ));
        }
        if stack.len() >= 64 {
            return Err(Diagnostic::new(line, "maximum component nesting is 64"));
        }
        let mut args = t[1..].to_vec();
        // Find the optional PAGE binding without confusing it with a navigation target.
        let mut locations = Vec::new();
        let mut j = 0;
        while j < args.len() {
            match key(args.get(j)) {
                Some(Click)
                    if key(args.get(j + 1)) == Some(Open) && key(args.get(j + 2)) == Some(Page) =>
                {
                    j += 4
                }
                Some(Page) => {
                    locations.push(j);
                    j += 2;
                }
                _ => j += 1,
            }
        }
        if locations.len() > 1 {
            return Err(Diagnostic::new(line, "multiple explicit PAGE targets"));
        }
        let target = if let Some(&at) = locations.first() {
            if parent.is_some() {
                return Err(Diagnostic::new(
                    line,
                    "explicit PAGE is allowed only on page-level components",
                ));
            }
            let id = ident(args.get(at + 1), line)?;
            let target = *page_ids.get(&id).ok_or_else(|| {
                Diagnostic::new(line, format!("unknown page {id}; declare it first"))
            })?;
            args.drain(at..at + 2);
            target
        } else {
            active
        };
        let mut node = Component {
            kind,
            properties: Properties::default(),
            children: vec![],
            line,
        };
        properties(&args, &mut node.properties, Scope::Component(kind), line)?;
        let idx = program.components.len();
        program.components.push(node);
        if let Some(parent) = parent {
            program.components[parent].children.push(idx);
        } else {
            program.pages[target].children.push(idx);
        }
        stack.push((indent, idx));
    }
    if program.pages.is_empty() {
        return Err(Diagnostic::new(1, "at least one PAGE is required"));
    }
    let page_ids: HashSet<_> = program.pages.iter().map(|p| p.id.as_str()).collect();
    for n in &program.components {
        if leaf(n.kind) && n.properties.text.is_none() {
            return Err(Diagnostic::new(
                n.line,
                "TEXT and BUTTON require quoted text",
            ));
        }
        if n.properties.fixed && n.properties.position.is_none() {
            return Err(Diagnostic::new(n.line, "FIXED requires TOP or BOTTOM"));
        }
        if let Some(id) = &n.properties.open {
            if !page_ids.contains(id.as_str()) {
                return Err(Diagnostic::new(
                    n.line,
                    format!("unknown navigation page {id}"),
                ));
            }
        }
    }
    Ok(program)
}
