//! Backend-neutral typed intermediate representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Header,
    Footer,
    Section,
    Text,
    Button,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Top,
    Bottom,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Properties {
    pub background: Option<&'static str>,
    pub color: Option<&'static str>,
    pub position: Option<Position>,
    pub fixed: bool,
    pub align: Option<Align>,
    pub size: Option<Size>,
    pub height: Option<u16>,
    pub width: Option<u16>,
    pub text: Option<String>,
    pub open: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub kind: Kind,
    pub properties: Properties,
    pub children: Vec<usize>,
    pub line: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: String,
    pub properties: Properties,
    pub children: Vec<usize>,
    pub line: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub pages: Vec<Page>,
    pub components: Vec<Component>,
}
