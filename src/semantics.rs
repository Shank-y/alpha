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
    Text=>("TEXT","component/property/core type/core builtin"), Button=>("BUTTON","component"),
    Background=>("BACKGROUND","property"), Color=>("COLOR","property"), Position=>("POSITION","property"),
    Align=>("ALIGN","property"), Size=>("SIZE","property"), Height=>("HEIGHT","property"), Width=>("WIDTH","property"),
    Red=>("RED","color"), Green=>("GREEN","color"), Blue=>("BLUE","color"), White=>("WHITE","color"),
    Black=>("BLACK","color"), Yellow=>("YELLOW","color"), Orange=>("ORANGE","color"), Purple=>("PURPLE","color"),
    Gray=>("GRAY","color"), Pink=>("PINK","color"),
    Top=>("TOP","position"), Bottom=>("BOTTOM","position"), Fixed=>("FIXED","position"),
    Left=>("LEFT","alignment"), Center=>("CENTER","alignment"), Right=>("RIGHT","alignment"),
    Small=>("SMALL","size"), Medium=>("MEDIUM","size"), Large=>("LARGE","size"),
    Px=>("PX","unit"), Click=>("CLICK","event"), Open=>("OPEN","action"),
    Program=>("PROGRAM","core declaration"), Let=>("LET","core declaration"), Variable=>("VARIABLE","core declaration"),
    Constant=>("CONSTANT","core declaration"), Set=>("SET","core action"), To=>("TO","core relation"),
    Be=>("BE","core relation"), As=>("AS","core relation"),
    Integer=>("INTEGER","core type"), Number=>("NUMBER","core type"), Boolean=>("BOOLEAN","core type"),
    List=>("LIST","core type"), Any=>("ANY","core type"), Nothing=>("NOTHING","core value/type"),
    True=>("TRUE","core value"), False=>("FALSE","core value"),
    Print=>("PRINT","core action"), Show=>("SHOW","core action"), Display=>("DISPLAY","core action"),
    If=>("IF","core control"), Then=>("THEN","core control"), Else=>("ELSE","core control"), Otherwise=>("OTHERWISE","core control"),
    While=>("WHILE","core control"), Repeat=>("REPEAT","core control"), Times=>("TIMES","core operator/control"),
    For=>("FOR","core control"), Each=>("EACH","core control"), In=>("IN","core relation"),
    Break=>("BREAK","core control"), Continue=>("CONTINUE","core control"),
    Function=>("FUNCTION","core declaration"), With=>("WITH","core relation"), Returns=>("RETURNS","core relation"),
    Return=>("RETURN","core control"), Call=>("CALL","core action"),
    Plus=>("PLUS","core operator"), Minus=>("MINUS","core operator"), Multiply=>("MULTIPLY","core operator"),
    Divided=>("DIVIDED","core operator"), Divide=>("DIVIDE","core operator"), By=>("BY","core relation"),
    Modulo=>("MODULO","core operator"), And=>("AND","core operator"), Or=>("OR","core operator"), Not=>("NOT","core operator"),
    Is=>("IS","core operator"), Equal=>("EQUAL","core operator"), Equals=>("EQUALS","core operator"),
    Above=>("ABOVE","core operator"), Below=>("BELOW","core operator"), Greater=>("GREATER","core operator"),
    Less=>("LESS","core operator"), Than=>("THAN","core relation"), At=>("AT","core relation"),
    Least=>("LEAST","core operator"), Most=>("MOST","core operator"),
    Add=>("ADD","core action"), Subtract=>("SUBTRACT","core action"), From=>("FROM","core relation"),
    Length=>("LENGTH","core builtin"), Range=>("RANGE","core builtin"), Sum=>("SUM","core builtin"),
    Append=>("APPEND","core builtin"), Abs=>("ABS","core builtin"), Uppercase=>("UPPERCASE","core builtin"),
    Lowercase=>("LOWERCASE","core builtin"), Input=>("INPUT","core builtin"),
    Product=>("PRODUCT","core builtin"), Sequence=>("SEQUENCE","core builtin"),
    Of=>("OF","contextual relation"), Numbers=>("NUMBERS","contextual relation"),
    Import=>("IMPORT","contextual module"),
    Map=>("MAP","core type"), Assert=>("ASSERT","core action"), Fail=>("FAIL","core action"),
    Choose=>("CHOOSE","core control"), When=>("WHEN","core control"),
    Step=>("STEP","contextual relation"), Default=>("DEFAULT","contextual relation"),
    Keys=>("KEYS","contextual builtin"), Values=>("VALUES","contextual builtin"), Get=>("GET","contextual builtin"), Contains=>("CONTAINS","contextual builtin"), Remove=>("REMOVE","contextual builtin"), Merge=>("MERGE","contextual builtin"), Slice=>("SLICE","contextual builtin"), Split=>("SPLIT","contextual builtin"), Join=>("JOIN","contextual builtin"), Trim=>("TRIM","contextual builtin"), Replace=>("REPLACE","contextual builtin"), Reverse=>("REVERSE","contextual builtin"), Sort=>("SORT","contextual builtin"), TypeOf=>("TYPEOF","contextual builtin"), Span=>("SPAN","contextual builtin"), Items=>("ITEMS","contextual builtin"), Floor=>("FLOOR","contextual builtin"), Ceil=>("CEIL","contextual builtin"), Round=>("ROUND","contextual builtin"), Power=>("POWER","contextual builtin"), Quotient=>("QUOTIENT","contextual builtin"), Find=>("FIND","contextual builtin")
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
