//! A binary-keyed computational dictionary. Ordinary dictionary words are not commands.
use crate::encoding::WordId;
use std::{collections::HashMap, sync::OnceLock};
macro_rules! keywords {
    ($($variant:ident => ($word:literal, $category:literal)),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Keyword {$($variant),+}
        impl Keyword {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const fn spelling(self)-> &'static str {match self {$(Self::$variant=>$word),+}}
            pub const fn category(self)-> &'static str {match self {$(Self::$variant=>$category),+}}
        }
    }
}
keywords! {
    Website=>("WEBSITE","declaration"), Name=>("NAME","property"), Page=>("PAGE","declaration"),
    Header=>("HEADER","component"), Footer=>("FOOTER","component"), Section=>("SECTION","component"),
    Text=>("TEXT","component/property"), Button=>("BUTTON","component"),
    Background=>("BACKGROUND","property"), Color=>("COLOR","property"), Position=>("POSITION","property"),
    Align=>("ALIGN","property"), Size=>("SIZE","property"), Height=>("HEIGHT","property"), Width=>("WIDTH","property"),
    Red=>("RED","color"), Green=>("GREEN","color"), Blue=>("BLUE","color"), White=>("WHITE","color"),
    Black=>("BLACK","color"), Yellow=>("YELLOW","color"), Orange=>("ORANGE","color"), Purple=>("PURPLE","color"),
    Gray=>("GRAY","color"), Pink=>("PINK","color"),
    Top=>("TOP","position"), Bottom=>("BOTTOM","position"), Fixed=>("FIXED","position"),
    Left=>("LEFT","alignment"), Center=>("CENTER","alignment"), Right=>("RIGHT","alignment"),
    Small=>("SMALL","size"), Medium=>("MEDIUM","size"), Large=>("LARGE","size"),
    Px=>("PX","unit"), Click=>("CLICK","event"), Open=>("OPEN","action")
}
pub fn lookup(id: &WordId) -> Option<Keyword> {
    static MAP: OnceLock<HashMap<WordId, Keyword>> = OnceLock::new();
    MAP.get_or_init(|| {
        Keyword::ALL
            .iter()
            .map(|&k| {
                (
                    WordId::encode(k.spelling()).expect("valid static keyword"),
                    k,
                )
            })
            .collect()
    })
    .get(id)
    .copied()
}
pub fn lookup_word(word: &str) -> Option<Keyword> {
    WordId::encode(word).ok().and_then(|id| lookup(&id))
}
impl Keyword {
    pub fn color(self) -> Option<&'static str> {
        use Keyword::*;
        Some(match self {
            Red => "#ff0000",
            Green => "#008000",
            Blue => "#0000ff",
            White => "#ffffff",
            Black => "#000000",
            Yellow => "#ffff00",
            Orange => "#ffa500",
            Purple => "#800080",
            Gray => "#808080",
            Pink => "#ffc0cb",
            _ => return None,
        })
    }
}
