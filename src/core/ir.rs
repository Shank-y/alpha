//! Alpha Core IR v1: backend-independent typed stack instructions.
use super::{
    ast::{Binary, Unary},
    value::{Type, Value},
};
pub const IR_VERSION: u16 = 1;
// IDs are append-only. The portable binary tag is ID minus one.
macro_rules! capabilities {
    ($( $variant:ident = $id:literal, $name:literal, $arity:literal, $desc:literal; )+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Builtin { $($variant,)+ }
        pub const CATALOG: &[(Builtin, &str, &str)] = &[$((Builtin::$variant, $name, $desc),)+];
        impl Builtin {
            pub fn named(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$variant),)+ _ => None }
            }
            pub const fn arity(self) -> usize { match self { $(Self::$variant => $arity,)+ } }
            pub const fn id(self) -> u8 { match self { $(Self::$variant => $id,)+ } }
            pub const fn from_id(id: u8) -> Option<Self> {
                match id { $($id => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}
capabilities! {
    Length = 1, "LENGTH", 1, "length of text, list or map";
    Range = 2, "RANGE", 2, "integers from start up to but excluding end";
    Sum = 3, "SUM", 1, "sum the numbers in a list";
    Append = 4, "APPEND", 2, "append a value to a list";
    Abs = 5, "ABS", 1, "absolute value";
    Uppercase = 6, "UPPERCASE", 1, "convert text to uppercase";
    Lowercase = 7, "LOWERCASE", 1, "convert text to lowercase";
    Input = 8, "INPUT", 0, "read next provided input";
    Text = 9, "TEXT", 1, "convert value to text";
    Number = 10, "NUMBER", 1, "convert to number";
    Integer = 11, "INTEGER", 1, "convert to integer";
    Product = 12, "PRODUCT", 1, "multiply all numbers in a list";
    Sequence = 13, "SEQUENCE", 2, "integers from start through end (inclusive)";
    Keys = 14, "KEYS", 1, "map keys in sorted order";
    Values = 15, "VALUES", 1, "map values in sorted key order";
    Get = 16, "GET", 2, "index or key lookup; nothing when missing";
    Contains = 17, "CONTAINS", 2, "test whether collection contains item or key";
    Remove = 18, "REMOVE", 2, "copy list without index or map without key";
    Merge = 19, "MERGE", 2, "merge maps, right side wins";
    Slice = 20, "SLICE", 3, "list or text slice, start inclusive end exclusive";
    Split = 21, "SPLIT", 2, "split text by nonempty separator";
    Join = 22, "JOIN", 2, "join text list with separator";
    Trim = 23, "TRIM", 1, "trim surrounding text whitespace";
    Replace = 24, "REPLACE", 3, "replace all matches of nonempty search text";
    Reverse = 25, "REVERSE", 1, "reverse list or text";
    Sort = 26, "SORT", 1, "stable ascending sort of numeric or text list";
    TypeOf = 27, "TYPEOF", 1, "type name of value";
    Span = 28, "SPAN", 3, "inclusive integer range with explicit signed step";
    Items = 29, "ITEMS", 1, "iterate list items, map keys or text characters";
    Floor = 30, "FLOOR", 1, "round number down to exact integer";
    Ceil = 31, "CEIL", 1, "round number up to exact integer";
    Round = 32, "ROUND", 1, "round number to nearest integer, ties away from zero";
    Power = 33, "POWER", 2, "numeric exponentiation with checked integer powers";
    Quotient = 34, "QUOTIENT", 2, "integer division toward zero";
    Find = 35, "FIND", 2, "first matching list index or text character index, nothing if missing";
    FileRead = 36, "HOST_READ_TEXT", 1, "read UTF-8 text from a granted file alias";
    FileWrite = 37, "HOST_WRITE_TEXT", 2, "create a new UTF-8 file at a granted alias; return bytes";
    CsvParse = 38, "HOST_PARSE_CSV", 1, "parse CSV with unique headers into a list of text maps";
    JsonParse = 39, "HOST_PARSE_JSON", 1, "parse JSON text into Alpha values";
    JsonStringify = 40, "HOST_TO_JSON", 1, "serialize Alpha values to JSON text";
    HttpGet = 41, "HOST_HTTP_GET", 1, "GET a granted exact URL; return status and body";
    HttpPost = 42, "HOST_HTTP_POST", 2, "POST a granted exact URL with JSON text; return status and body";
    DbQuery = 43, "HOST_DB_QUERY", 2, "execute a granted read-only SQLite statement with bound parameters";
    DbExecute = 44, "HOST_DB_EXECUTE", 2, "execute a granted SQLite write statement with bound parameters";
    CsvStringify = 45, "HOST_TO_CSV", 2, "write a list of map rows using an explicit list of column names";
    CheckSchema = 46, "CHECK_SCHEMA", 2, "validate a value against a structural schema and return a result";
    RequireSchema = 47, "REQUIRE_SCHEMA", 2, "return a value after validating its structural schema";
    ResultOk = 48, "RESULT_OK", 1, "construct a successful result";
    ResultError = 49, "RESULT_ERROR", 1, "construct a recoverable failure result";
    FunctionRef = 50, "FUNCTION_REF", 1, "resolve a declared user function name to a callable reference";
    Invoke = 51, "INVOKE", 2, "invoke a declared user function with a list of arguments";
    InvokeNamed = 52, "INVOKE_NAMED", 2, "invoke a declared user function with named arguments";
    TryInvoke = 53, "TRY_INVOKE", 2, "invoke a user function and recover its explicit FAIL as a result";
    HostExtension = 54, "HOST_EXTENSION_CALL", 2, "call a trusted explicitly registered versioned host extension";
    DbTransaction = 55, "HOST_DB_TRANSACTION", 2, "run a granted atomic SQLite transaction with per-step parameters";
    JobEnqueue = 56, "HOST_JOB_ENQUEUE", 3, "enqueue a durable job with an idempotency key";
    JobClaim = 57, "HOST_JOB_CLAIM", 1, "atomically claim a due job with a bounded lease";
    JobComplete = 58, "HOST_JOB_COMPLETE", 2, "acknowledge an active leased job";
    JobRetry = 59, "HOST_JOB_RETRY", 2, "retry or fail an active leased job within attempt limits";
    JobCancel = 60, "HOST_JOB_CANCEL", 2, "cancel a queued job by named key";
    HttpPage = 61, "HOST_HTTP_PAGE", 3, "fetch a granted GET page with bounded cursor and limit";
    DateOp = 62, "DATE_OP", 3, "checked deterministic ISO date and RFC3339 operations";
    DecimalOp = 63, "DECIMAL_OP", 4, "fixed-point decimal arithmetic with explicit scale";
    BytesEncode = 64, "BYTES_ENCODE", 2, "create checked byte buffer from UTF-8, hex, base64 or integer list";
    BytesDecode = 65, "BYTES_DECODE", 2, "decode checked byte buffer into text";
    BinaryRead = 66, "BINARY_READ", 3, "checked signed or unsigned endian integer read";
    BinaryPack = 67, "BINARY_PACK", 2, "pack bounded endian integer into bytes";
    Bitwise = 68, "BITWISE", 3, "explicit 64-bit integer bit operations";
    Graphemes = 69, "GRAPHEMES", 1, "split Unicode text into grapheme clusters";
    RegexFind = 70, "REGEX_FIND", 2, "bounded Unicode regex matches and captures";
    RegexReplace = 71, "REGEX_REPLACE", 3, "bounded regex replacement with captures";
    TensorCreate = 72, "TENSOR_CREATE", 2, "create numeric tensor with checked shape and finite data";
    TensorOp = 73, "TENSOR_OP", 3, "checked elementwise, matrix, dot, transpose and solve kernels";
    Stats = 74, "STATS", 3, "bounded statistics, regression, rolling means and deterministic sampling";
    TableOp = 75, "TABLE_OP", 3, "checked selection, filtering, grouping and joining of map rows";
    BarChart = 76, "BAR_CHART", 3, "escaped SVG bar chart from bounded labels and nonnegative values";
    FileReplace = 77, "HOST_REPLACE_TEXT", 3, "compare and atomically replace explicitly granted text file";
    CsvPage = 78, "HOST_CSV_PAGE", 3, "stream a bounded CSV row page from granted file";
    RegexPage = 79, "HOST_REGEX_PAGE", 4, "stream bounded Unicode regex matches from granted text file";
    XlsxRead = 80, "HOST_XLSX_READ", 3, "read a checked range in a granted XLSX workbook";
    XlsxWrite = 81, "HOST_XLSX_WRITE", 3, "create a granted XLSX workbook without executing formulas";
    Collide = 82, "COLLIDE", 2, "checked inclusive 2D rectangle and circle overlap";
    MotionStep = 83, "MOTION_STEP", 2, "integrate bounded 2D position and velocity using explicit seconds";
    ProcessRun = 84, "HOST_PROCESS_RUN", 2, "run a fingerprint-pinned trusted process with fixed arguments and bounded UTF-8 stdin";
    ProcessPipeline = 85, "HOST_PROCESS_PIPELINE", 2, "run up to four granted processes in sequence with bounded UTF-8 output";

}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callable {
    User(usize),
    Builtin(Builtin),
}
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Push(Value),
    Load(usize),
    Declare(usize),
    Store(usize),
    Pop,
    Unary(Unary),
    Binary(Binary),
    Index,
    MakeList(usize),
    MakeMap(usize),
    SetPath(usize),
    Dup,
    Fail,
    CheckRepeat,
    AssertBoolean,
    Jump(usize),
    JumpIfFalse(usize),
    JumpIfTrue(usize),
    Call(Callable, usize),
    Print(usize),
    Return,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    pub op: Op,
    pub line: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub name: String,
    pub ty: Type,
    pub constant: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub(crate) name: String,
    pub(crate) params: usize,
    pub(crate) returns: Type,
    pub(crate) slots: Vec<Slot>,
    pub(crate) code: Vec<Instruction>,
}
impl Function {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn parameters(&self) -> usize {
        self.params
    }
    pub fn returns(&self) -> Type {
        self.returns
    }
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }
    pub fn instructions(&self) -> &[Instruction] {
        &self.code
    }
}
/// Compiler-produced IR. Fields are private to prevent invalid bytecode injection through the safe API.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub(crate) version: u16,
    pub(crate) name: String,
    pub(crate) main: Function,
    pub(crate) functions: Vec<Function>,
}
impl Program {
    pub fn version(&self) -> u16 {
        self.version
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn main(&self) -> &Function {
        &self.main
    }
    pub fn functions(&self) -> &[Function] {
        &self.functions
    }
}
