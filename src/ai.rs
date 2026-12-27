//! Model-independent, deterministic capability addresses and compact discovery contracts.
//! No embeddings, AI API, runtime IO or third-party dependencies are required.
use crate::{
    core::{ir::CATALOG, library},
    Diagnostic,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct Node {
    pub id: &'static str,
    pub parent: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}
const NODES: &[Node] = &[
    Node { id: "ALPHA", parent: "", title: "Alpha capabilities", description: "Choose core logic, reusable libraries, controlled host operations, static web, interactive apps, or recipes." },
    Node { id: "MODULE", parent: "ALPHA", title: "Ready-made modules", description: "Select a tested reusable function, interactive app or permissioned project bundle by stable ID; customize configuration without regenerating its logic." },
    Node { id: "MODULE.GROUP.LAYOUT", parent: "MODULE", title: "Layout", description: "Reusable module catalog: layout." },
    Node { id: "MODULE.GROUP.INTERACTION", parent: "MODULE", title: "Interaction", description: "Reusable module catalog: interaction." },
    Node { id: "MODULE.GROUP.IDENTITY", parent: "MODULE", title: "Identity", description: "Reusable module catalog: identity." },
    Node { id: "MODULE.GROUP.BACKEND", parent: "MODULE", title: "Backend", description: "Reusable module catalog: backend." },
    Node { id: "MODULE.GROUP.COMMERCE", parent: "MODULE", title: "Commerce", description: "Reusable module catalog: commerce." },
    Node { id: "MODULE.GROUP.BUSINESS", parent: "MODULE", title: "Business", description: "Reusable module catalog: business." },
    Node { id: "MODULE.GROUP.REPORTING", parent: "MODULE", title: "Reporting", description: "Reusable module catalog: reporting." },
    Node { id: "MODULE.GROUP.CONTENT", parent: "MODULE", title: "Content", description: "Reusable module catalog: content." },
    Node { id: "MODULE.GROUP.UTILITIES", parent: "MODULE", title: "Utilities", description: "Reusable module catalog: utilities." },
    Node { id: "MODULE.GROUP.RELIABILITY", parent: "MODULE", title: "Reliability", description: "Reusable module catalog: reliability." },
    Node { id: "MODULE.GROUP.FUNDAMENTALS", parent: "MODULE", title: "Fundamentals", description: "Reusable module catalog: fundamentals." },
    Node { id: "MODULE.GROUP.CALCULATIONS", parent: "MODULE", title: "Calculations", description: "Reusable module catalog: calculations." },
    Node { id: "MODULE.GROUP.TEXT", parent: "MODULE", title: "Text", description: "Reusable module catalog: text." },
    Node { id: "MODULE.GROUP.DATA", parent: "MODULE", title: "Data", description: "Reusable module catalog: data." },
    Node { id: "MODULE.GROUP.WEBSITES", parent: "MODULE", title: "Websites", description: "Reusable module catalog: websites." },
    Node { id: "MODULE.GROUP.INTERFACE", parent: "MODULE", title: "Interface", description: "Reusable module catalog: interface." },
    Node { id: "MODULE.GROUP.GAMES", parent: "MODULE", title: "Games", description: "Reusable module catalog: games." },
    Node { id: "MODULE.GROUP.PRODUCTIVITY", parent: "MODULE", title: "Productivity", description: "Reusable module catalog: productivity." },
    Node { id: "MODULE.GROUP.API_PROJECTS", parent: "MODULE", title: "Api Projects", description: "Reusable module catalog: api-projects." },
    Node { id: "MODULE.GROUP.FULLSTACK", parent: "MODULE", title: "Fullstack", description: "Reusable module catalog: fullstack." },
    Node { id: "CORE", parent: "ALPHA", title: "Core programs", description: "Structured English or compact models; deterministic business and algorithmic logic." },
    Node { id: "CORE.PROGRAM", parent: "CORE", title: "Declarations and functions", description: "Program structure, variables, functions, input, output, imports." },
    Node { id: "CORE.FLOW", parent: "CORE", title: "Control flow", description: "If, choices, loops, validation and errors." },
    Node { id: "CORE.MATH", parent: "CORE", title: "Mathematics", description: "Numbers, ranges, arithmetic, rounding and aggregation." },
    Node { id: "CORE.TEXT", parent: "CORE", title: "Text operations", description: "Text conversion, case, splitting, joining and replacement." },
    Node { id: "CORE.DATA", parent: "CORE", title: "Collections and types", description: "Lists, maps, indexing, lookup, sorting and type inspection." },
    Node { id: "LIBRARY", parent: "ALPHA", title: "Standard library", description: "Reusable source-backed functions requiring named imports." },
    Node { id: "LIBRARY.MATH", parent: "LIBRARY", title: "Math library", description: "std/math: min, max, clamp, average and sign." },
    Node { id: "LIBRARY.TEXT", parent: "LIBRARY", title: "Text library", description: "std/text: whitespace, prefixes, suffixes, repetition and word count." },
    Node { id: "LIBRARY.FLOW", parent: "LIBRARY", title: "Data flow", description: "Source-backed callback map/filter/reduce/slice." },
    Node { id: "LIBRARY.DATA", parent: "LIBRARY", title: "Data library", description: "std/data: unique values, counts, totals, grouping and averages." },
    Node { id: "HOST", parent: "ALPHA", title: "Controlled host operations", description: "Optional Rust feature and explicit caller policy. No arbitrary OS access." },
    Node { id: "HOST.FILE", parent: "HOST", title: "Files", description: "Read and create UTF-8 files by granted alias." },
    Node { id: "HOST.FORMAT", parent: "HOST", title: "Structured data formats", description: "Parse and serialize CSV or JSON." },
    Node { id: "HOST.HTTP", parent: "HOST", title: "HTTP APIs", description: "Exact granted GET and POST endpoints; no redirects." },
    Node { id: "HOST.PROCESS", parent: "HOST", title: "Trusted processes", description: "Exact executable, fingerprint and fixed argument grants; no shell." },
    Node { id: "HOST.JOB", parent: "HOST", title: "Durable jobs", description: "Named SQLite queue grants, leased work, idempotent keys and bounded retry." },
    Node { id: "HOST.DB", parent: "HOST", title: "Databases", description: "Named SQLite query and write statements with bound parameters." },
    Node { id: "WEB", parent: "ALPHA", title: "Static web domain", description: "Separate grammar compiled to HTML/CSS/JS, not a combined Core UI runtime." },
    Node { id: "WEB.PAGE", parent: "WEB", title: "Pages", description: "Website title and pages, layout, styles and navigation." },
    Node { id: "WEB.PAGE.LAYOUT", parent: "WEB.PAGE", title: "Layout and components", description: "Header, footer, section, text, and button components." },
    Node { id: "WEB.PAGE.STYLE", parent: "WEB.PAGE", title: "Styles", description: "Color, alignment, size, dimensions and positioning." },
    Node { id: "WEB.PAGE.NAVIGATION", parent: "WEB.PAGE", title: "Navigation", description: "Button targets within a static site." },
    Node { id: "APP", parent: "ALPHA", title: "Interactive browser apps", description: "Core functions drive live state, events and typed views in the Rust WebAssembly runtime." },
    Node { id: "APP.VIEW", parent: "APP", title: "Typed view nodes", description: "Create bounded maps and lists for text, layouts, forms, buttons and links; no raw DOM or script." },
    Node { id: "APP.DESIGN", parent: "APP", title: "Responsive design", description: "Validated styles, semantic nodes, responsive breakpoints, accessible controls, and motion." },
    Node { id: "APP.STATE", parent: "APP", title: "State and events", description: "APP_INIT, APP_UPDATE, APP_VIEW, optional validation and routes; transactional updates." },
    Node { id: "SERVER", parent: "ALPHA", title: "Backend applications", description: "Opt-in loopback HTTP and WebSocket server, checked routes, role grants, named DB and job adapters; no production credentials in browser." },
    Node { id: "SERVER.HTTP", parent: "SERVER", title: "HTTP and WebSocket", description: "Server request MAP, response MAP, bounded JSON or configured multipart data." },
    Node { id: "SERVER.POLICY", parent: "SERVER", title: "Trusted configuration", description: "Caller-authored routes, auth/session roles, idempotency, nonsecret config and host policies." },
    Node { id: "TOOL", parent: "ALPHA", title: "Developer tools", description: "Packages, canonical formatting, symbols, previews, reproducible builds, benchmarks and isolated sessions." },
    Node { id: "RECIPE", parent: "ALPHA", title: "Runnable recipes", description: "Fictional, verified complete programs and related operations." },
];

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub parent: String,
    pub name: String,
    pub kind: &'static str,
    pub dialect: &'static str,
    pub description: String,
    pub parameters: Vec<String>,
    pub returns: String,
    pub example: String,
    pub constraints: String,
    pub keywords: String,
    pub related: Vec<String>,
    pub builtin_id: Option<u8>,
    pub module: Option<String>,
    pub permission: Option<String>,
}
impl Entry {
    fn new(id: &str, parent: &str, name: &str, kind: &'static str, dialect: &'static str) -> Self {
        Self {
            id: id.into(),
            parent: parent.into(),
            name: name.into(),
            kind,
            dialect,
            description: String::new(),
            parameters: vec![],
            returns: String::new(),
            example: String::new(),
            constraints: String::new(),
            keywords: String::new(),
            related: vec![],
            builtin_id: None,
            module: None,
            permission: None,
        }
    }
}

/// The contract table describes existing runtime behavior, not arbitrary generated APIs.
struct Contract {
    args: &'static [&'static str],
    returns: &'static str,
    example: &'static str,
    constraints: &'static str,
    keywords: &'static str,
}
fn native_contract(id: u8) -> Option<Contract> {
    let (args, returns, example, constraints, keywords): (&[&str], &str, &str, &str, &str) =
        match id {
            1 => (
                &["collection: TEXT|LIST|MAP"],
                "INTEGER",
                "Show length([1, 2])",
                "Length of text in Unicode characters.",
                "size count",
            ),
            2 => (
                &["start: INTEGER", "end: INTEGER"],
                "LIST",
                "Show range(1, 4)",
                "End excluded; ascending range.",
                "sequence numbers",
            ),
            3 => (
                &["values: LIST of NUMBER"],
                "NUMBER",
                "Show sum([2, 3])",
                "Empty list returns 0; checked arithmetic.",
                "total aggregate add",
            ),
            4 => (
                &["items: LIST", "value: ANY"],
                "LIST",
                "Show append([1], 2)",
                "Returns new list, does not mutate source.",
                "push add item",
            ),
            5 => (
                &["value: NUMBER"],
                "NUMBER",
                "Show abs(-5)",
                "Checked integer absolute value.",
                "absolute magnitude",
            ),
            6 => (
                &["value: TEXT"],
                "TEXT",
                "Show uppercase(\"rice\")",
                "Unicode case conversion.",
                "upper capital",
            ),
            7 => (
                &["value: TEXT"],
                "TEXT",
                "Show lowercase(\"RICE\")",
                "Unicode case conversion.",
                "lower small",
            ),
            8 => (
                &[],
                "TEXT",
                "Show input()",
                "Consumes one caller-provided --input value, never prompts.",
                "input argument user",
            ),
            9 => (
                &["value: ANY"],
                "TEXT",
                "Show text(12)",
                "Alpha display text, not JSON serialization.",
                "string convert",
            ),
            10 => (
                &["value: NUMBER|TEXT"],
                "NUMBER",
                "Show number(\"2.5\")",
                "Invalid numeric strings fail.",
                "convert decimal float",
            ),
            11 => (
                &["value: NUMBER|TEXT"],
                "INTEGER",
                "Show integer(\"12\")",
                "Nonintegral or out-of-range values fail.",
                "convert whole integer",
            ),
            12 => (
                &["values: LIST of NUMBER"],
                "NUMBER",
                "Show product([2, 3, 4])",
                "Empty list returns 1.",
                "multiply factorial",
            ),
            13 => (
                &["start: INTEGER", "end: INTEGER"],
                "LIST",
                "Show sequence(1, 3)",
                "End included; ascending range.",
                "range numbers inclusive",
            ),
            14 => (
                &["value: MAP"],
                "LIST",
                "Show keys({\"rice\": 12})",
                "Sorted text keys.",
                "map keys fields",
            ),
            15 => (
                &["value: MAP"],
                "LIST",
                "Show values({\"rice\": 12})",
                "Values in sorted key order.",
                "map values fields",
            ),
            16 => (
                &["collection: LIST|MAP|TEXT", "key: INTEGER|TEXT"],
                "ANY|NOTHING",
                "Show get({\"rice\": 12}, \"rice\") or default 0",
                "Map key must be TEXT; other index nonnegative. Missing returns NOTHING.",
                "safe lookup missing default index",
            ),
            17 => (
                &["collection: LIST|MAP|TEXT", "needle: ANY"],
                "BOOLEAN",
                "Show contains([1, 2], 2)",
                "For MAP or TEXT, needle must be TEXT.",
                "membership search exists",
            ),
            18 => (
                &["collection: LIST|MAP", "key: INTEGER|TEXT"],
                "LIST|MAP",
                "Show remove([1, 2], 0)",
                "List index must exist; copy rather than mutate.",
                "delete remove element",
            ),
            19 => (
                &["left: MAP", "right: MAP"],
                "MAP",
                "Show merge({\"rice\": 1}, {\"rice\": 2})",
                "Right map wins duplicate keys.",
                "combine merge objects",
            ),
            20 => (
                &["collection: LIST|TEXT", "start: INTEGER", "end: INTEGER"],
                "LIST|TEXT",
                "Show slice(\"alpha\", 0, 2)",
                "Zero-based start inclusive/end exclusive; valid bounds.",
                "substring sublist",
            ),
            21 => (
                &["value: TEXT", "separator: TEXT"],
                "LIST",
                "Show split(\"rice,potato\", \",\")",
                "Nonempty separator.",
                "split parse delimiter",
            ),
            22 => (
                &["items: LIST of TEXT", "separator: TEXT"],
                "TEXT",
                "Show join([\"rice\", \"potato\"], \",\")",
                "All elements must be text.",
                "combine join",
            ),
            23 => (
                &["value: TEXT"],
                "TEXT",
                "Show trim(\" rice \" )",
                "Trims surrounding whitespace.",
                "strip whitespace",
            ),
            24 => (
                &["value: TEXT", "search: TEXT", "replacement: TEXT"],
                "TEXT",
                "Show replace(\"rice rice\", \"rice\", \"potato\")",
                "Nonempty search; replace all nonoverlapping matches.",
                "substitute replace text",
            ),
            25 => (
                &["collection: LIST|TEXT"],
                "LIST|TEXT",
                "Show reverse([1, 2])",
                "Returns reversed copy, Unicode scalars for text.",
                "reverse order",
            ),
            26 => (
                &["items: LIST"],
                "LIST",
                "Show sort([3, 1, 2])",
                "Homogeneous numeric or text list, ascending.",
                "sort order rank",
            ),
            27 => (
                &["value: ANY"],
                "TEXT",
                "Show typeof(12)",
                "Returns Alpha type name.",
                "type inspect",
            ),
            28 => (
                &["start: INTEGER", "end: INTEGER", "step: INTEGER"],
                "LIST",
                "Show span(5, 1, -2)",
                "Inclusive range; nonzero signed step.",
                "loop step range",
            ),
            29 => (
                &["value: LIST|MAP|TEXT"],
                "LIST",
                "Show items(\"rice\")",
                "Map keys sorted; text produces Unicode characters.",
                "iterate collection",
            ),
            30 => (
                &["value: NUMBER"],
                "INTEGER",
                "Show floor(2.7)",
                "Round toward negative infinity; i64 bounds.",
                "round down",
            ),
            31 => (
                &["value: NUMBER"],
                "INTEGER",
                "Show ceil(2.1)",
                "Round toward positive infinity; i64 bounds.",
                "round up ceiling",
            ),
            32 => (
                &["value: NUMBER"],
                "INTEGER",
                "Show round(2.5)",
                "Nearest integer; ties away from zero.",
                "round nearest",
            ),
            33 => (
                &["base: NUMBER", "exponent: NUMBER"],
                "NUMBER",
                "Show power(2, 3)",
                "Checked nonnegative integer powers; finite decimal otherwise.",
                "power exponent",
            ),
            34 => (
                &["dividend: INTEGER", "divisor: INTEGER"],
                "INTEGER",
                "Show quotient(7, 2)",
                "Toward zero; divisor nonzero.",
                "integer divide division",
            ),
            35 => (
                &["collection: LIST|TEXT", "needle: ANY"],
                "INTEGER|NOTHING",
                "Show find([1, 2], 2)",
                "Zero-based match; text needle TEXT; missing NOTHING.",
                "find locate position index",
            ),
            46 => (&["value: ANY", "schema: TEXT|MAP"], "MAP", "Show check_schema(4, \"INTEGER\").ok", "Result has ok, value and error; malformed schema and limits are fatal; record fields exact.", "schema record union enum typed list map validation"),
            47 => (&["value: ANY", "schema: TEXT|MAP"], "ANY", "Show require_schema(4, \"INTEGER\")", "Returns original value if valid, otherwise fails. Revalidate after edits.", "require contract record type"),
            48 => (&["value: ANY"], "MAP", "Show result_ok(4).ok", "Successful explicit result; value may be NOTHING.", "result success"),
            49 => (&["message: TEXT"], "MAP", "Show result_error(\"not found\").ok", "Recoverable result, not an exception; branch on ok.", "error result recover failure"),
            50 => (&["name: TEXT"], "TEXT", "Function double with n\n    Return n times 2\nShow function_ref(\"double\")", "Declared user function only; reference is its canonical name, not a host grant.", "callback callable function reference"),
            51 => (&["function: TEXT", "args: LIST"], "ANY", "Function double with n\n    Return n times 2\nShow invoke(function_ref(\"double\"), [3])", "Checks declared target, arguments, runtime type and call limits.", "call callback invoke"),
            52 => (&["function: TEXT", "args: MAP"], "ANY", "Function subtract_values with a, b\n    Return a minus b\nShow invoke_named(\"subtract_values\", {\"b\": 1, \"a\": 5})", "Exact parameter names, case-insensitive; unknown, duplicate or missing keys rejected.", "named argument function"),
            53 => (&["function: TEXT", "args: LIST"], "MAP", "Function test_failure\n    Fail \"no\"\nShow try_invoke(\"test_failure\", []).ok", "Only explicit FAIL/assertion is recoverable; limits, type errors and host errors remain fatal; does not undo side effects.", "try error recover result"),
            62=>(&["operation: TEXT","value: ANY","argument: ANY"],"TEXT|INTEGER",r#"Show date_op("add_days","2024-02-28",1)"#,"ISO date / RFC3339; use explicit date and offset, never system clock.","date timestamp unix weekday time"),
            63=>(&["operation: TEXT","a: TEXT","b: TEXT","scale: INTEGER"],"TEXT|INTEGER",r#"Show decimal_op("add","0.1","0.2",2)"#,"Fixed-point decimal strings, scale 0–18, nearest-even rounding; compare returns -1/0/1.","decimal exact finance money"),
            64=>(&["value: TEXT|LIST","encoding: TEXT"],"MAP",r#"Show bytes_encode("Alpha","utf8")"#,"Checked byte buffer MAP, max 32768 bytes; encoding utf8/hex/base64/list.","binary bytes encode"),
            65=>(&["buffer: MAP","encoding: TEXT"],"TEXT",r#"Show bytes_decode(bytes_encode("Alpha","utf8"),"hex")"#,"Decode only valid UTF-8, hex or base64.","binary bytes decode"),
            66=>(&["buffer: MAP","offset: INTEGER","format: TEXT"],"INTEGER",r#"Show binary_read(binary_pack("i32be",42),0,"i32be")"#,"Formats i16/u16/i32/u32/i64/u64 with le/be suffix; checked bounds/range.","binary endian integer read"),
            67=>(&["format: TEXT","value: INTEGER"],"MAP",r#"Show binary_pack("u16le",258)"#,"Checked integer range; little/big endian formats.","binary endian pack"),
            68=>(&["operation: TEXT","a: INTEGER","b: INTEGER"],"INTEGER",r#"Show bitwise("and",7,3)"#,"and/or/xor/not/shl/shr/ushr; shifts 0–63; explicit 64-bit two's complement.","bitwise bit shift"),
            69=>(&["text: TEXT"],"LIST",r#"Show length(graphemes("👩‍💻"))"#,"Unicode extended grapheme clusters, bounded text/count.","unicode grapheme clusters"),
            70=>(&["pattern: TEXT","text: TEXT"],"LIST",r#"Show regex_find("[0-9]+","a123")[0].text"#,"Safe Unicode regex, byte offsets, captures; pattern 256 bytes, input 64 KiB, match cap.","regex Unicode capture search"),
            72=>(&["shape: LIST INTEGER","data: LIST NUMBER"],"MAP",r#"Show tensor_create([2,2],[1,2,3,4]).shape"#,"Rank 1–6, <=32768 finite values, exact integer conversion.","tensor matrix shape"),
            73=>(&["operation: TEXT","left: MAP","right: MAP|NOTHING"],"MAP|NUMBER",r#"Show tensor_op("dot",tensor_create([2],[1,2]),tensor_create([2],[3,4]))"#,"add/sub/mul/div elementwise, matmul, transpose, dot, solve; bounded finite kernels.","matrix vector multiplication linear solve"),
            74=>(&["operation: TEXT","data: LIST","argument: ANY"],"ANY",r#"Show stats("mean",[1,2,3],nothing)"#,"mean/variance/stdev/median/quantile/rolling_mean/linear_regression/sample; sample requires seed/count; finite f64.","statistics regression sampling time series"),
            75=>(&["operation: TEXT","rows: LIST MAP","contract: ANY"],"LIST|MAP",r#"Show table_op("group_sum",[{"sku":"rice","qty":2}],{"group":"sku","field":"qty"}).rice"#,"select/filter_eq/group_sum/join, bounded rows/operations; joins preserve left/right maps.","dataframe group join filter select"),
            82=>(&["a: SHAPE_MAP","b: SHAPE_MAP"],"BOOLEAN",r#"Show collide({"kind":"rect","x":0,"y":0,"w":5,"h":5},{"kind":"circle","x":4,"y":4,"r":2})"#,"Finite bounded primitives: axis-aligned rectangles and circles; touching edges count.","game physics overlap collision"),
            83=>(&["state: MAP x,y,vx,vy,optional ax,ay","delta_seconds: NUMBER"],"MAP",r#"Show motion_step({"x":0,"y":0,"vx":2,"vy":1},0.5).x"#,"Explicit seconds 0–1; semi-implicit Euler motion, checked bounds, no real clock or hardware access.","game physics position velocity acceleration"),
            76=>(&["labels: LIST TEXT","values: LIST NUMBER","title: TEXT"],"TEXT",r#"Show length(bar_chart(["rice"],[2],"Stock"))"#,"Escaped standalone SVG; nonnegative finite values, up to 50 bars.","chart bar SVG report export"),
            71=>(&["pattern: TEXT","text: TEXT","replacement: TEXT"],"TEXT",r#"Show regex_replace("[0-9]+","a123","x")"#,"Bounded Rust regex replacement; no arbitrary execution or backtracking engine.","regex replace text"),
            _ => return None,
        };
    Some(Contract {
        args,
        returns,
        example,
        constraints,
        keywords,
    })
}
fn host_address_example(
    id: u8,
) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    Some(match id {
        36 => (
            "HOST.FILE.READ_TEXT",
            "HOST.FILE",
            "Show host_read_text(\"stock\")",
            "read file text input path alias",
        ),
        37 => (
            "HOST.FILE.WRITE_TEXT",
            "HOST.FILE",
            "Show host_write_text(\"report\", \"25\")",
            "create new file output write save no overwrite",
        ),
        38 => (
            "HOST.FORMAT.PARSE_CSV",
            "HOST.FORMAT",
            "Show host_parse_csv(\"sku,qty\\nrice,2\")",
            "CSV parse spreadsheet rows",
        ),
        39 => (
            "HOST.FORMAT.PARSE_JSON",
            "HOST.FORMAT",
            "Show host_parse_json(\"{\\\"qty\\\":2}\")",
            "decode parse JSON API body",
        ),
        40 => (
            "HOST.FORMAT.TO_JSON",
            "HOST.FORMAT",
            "Show host_to_json({\"qty\": 2})",
            "encode serialize JSON object",
        ),
        41 => (
            "HOST.HTTP.GET",
            "HOST.HTTP",
            "Show host_http_get(\"stock_api\").status",
            "fetch read HTTP API GET",
        ),
        42 => (
            "HOST.HTTP.POST",
            "HOST.HTTP",
            "Show host_http_post(\"submit\", host_to_json({\"qty\": 2})).status",
            "send write HTTP API POST",
        ),
        43 => (
            "HOST.DB.QUERY",
            "HOST.DB",
            "Show host_db_query(\"stock_query\", [\"rice\"])",
            "database SQLite select read SQL parameters",
        ),
        44 => (
            "HOST.DB.EXECUTE",
            "HOST.DB",
            "Show host_db_execute(\"stock_update\", [8, \"rice\"])",
            "database SQLite update write SQL parameters",
        ),
        45 => (
            "HOST.FORMAT.TO_CSV",
            "HOST.FORMAT",
            "Show host_to_csv([{\"qty\": 2}], [\"qty\"])",
            "serialize CSV spreadsheet report rows",
        ),
        56 => (
            "HOST.JOB.ENQUEUE",
            "HOST.JOB",
            r#"Show host_job_enqueue("reports","report-1",{"date":"today"})"#,
            "job queue enqueue idempotency",
        ),
        57 => (
            "HOST.JOB.CLAIM",
            "HOST.JOB",
            r#"Show host_job_claim("reports")"#,
            "job worker lease claim",
        ),
        58 => (
            "HOST.JOB.COMPLETE",
            "HOST.JOB",
            r#"Show host_job_complete("reports","receipt")"#,
            "job ack complete",
        ),
        59 => (
            "HOST.JOB.RETRY",
            "HOST.JOB",
            r#"Show host_job_retry("reports","receipt")"#,
            "job retry failure lease",
        ),
        77 => (
            "HOST.FILE.REPLACE",
            "HOST.FILE",
            r#"Show host_replace_text("report","old","new")"#,
            "explicit compare atomic replace update file",
        ),
        78 => (
            "HOST.FILE.CSV_PAGE",
            "HOST.FILE",
            r#"Show host_csv_page("stock",0,100).rows"#,
            "CSV stream rows page bounded",
        ),
        79 => (
            "HOST.FILE.REGEX_PAGE",
            "HOST.FILE",
            r#"Show host_regex_page("log","error",0,100).rows"#,
            "regex stream log lines",
        ),
        80 => (
            "HOST.FILE.XLSX_READ",
            "HOST.FILE",
            r#"Show host_xlsx_read("stock","Sheet1",{"row":0,"col":0,"rows":10,"columns":3}).rows"#,
            "Excel XLSX spreadsheet range read",
        ),
        81 => (
            "HOST.FILE.XLSX_WRITE",
            "HOST.FILE",
            r#"Show host_xlsx_write("report","Report",[["Qty"],[2]])"#,
            "Excel XLSX create report write",
        ),
        84 => (
            "HOST.PROCESS.RUN",
            "HOST.PROCESS",
            r#"Show host_process_run("report","").stdout"#,
            "fixed process executable stdin stdout trusted",
        ),
        85 => (
            "HOST.PROCESS.PIPELINE",
            "HOST.PROCESS",
            r#"Show host_process_pipeline(["first","second"],"sample")"#,
            "pipeline explicit aliases bounded output",
        ),
        61 => (
            "HOST.HTTP.PAGE",
            "HOST.HTTP",
            r#"Show host_http_page("products","next",50).status"#,
            "pagination cursor page GET bounded retries",
        ),
        60 => (
            "HOST.JOB.CANCEL",
            "HOST.JOB",
            r#"Show host_job_cancel("reports","report-1")"#,
            "job cancel",
        ),
        55 => (
            "HOST.DB.TRANSACTION",
            "HOST.DB",
            r#"Show host_db_transaction("sale", [[1],[1]])"#,
            "transaction atomic rollback bound parameters",
        ),
        54 => (
            "HOST.EXTENSION.CALL",
            "HOST",
            "Show host_extension_call(\"example@1\", [1])",
            "foreign SDK registered extension alias capability",
        ),
        _ => return None,
    })
}
fn library_example(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "FLOW_MAP" => (
            r#"Function double with x as Integer returns Integer
    Return x times 2
Show flow_map([1,2],function_ref("double"))"#,
            "callback map transform",
        ),
        "FLOW_FILTER" => (
            r#"Function positive with x as Integer returns Boolean
    Return x above 0
Show flow_filter([-1,2],function_ref("positive"))"#,
            "callback filter predicate",
        ),
        "FLOW_REDUCE" => (
            r#"Function add_values with a as Integer,b as Integer returns Integer
    Return a plus b
Show flow_reduce([1,2],0,function_ref("add_values"))"#,
            "fold aggregate reduce",
        ),
        "FLOW_SLICE" => ("Show flow_slice([1,2,3],1,2)", "bounded slice chunk"),
        "MATH_MIN" => ("Show math_min(2, 5)", "smaller minimum"),
        "MATH_MAX" => ("Show math_max(2, 5)", "larger maximum"),
        "MATH_CLAMP" => ("Show math_clamp(25, 0, 20)", "limit bound cap"),
        "MATH_AVERAGE" => ("Show math_average([1, 2, 3])", "mean average"),
        "MATH_SIGN" => ("Show math_sign(-3)", "sign negative positive"),
        "TEXT_IS_BLANK" => ("Show text_is_blank(\" \" )", "empty whitespace"),
        "TEXT_STARTS_WITH" => ("Show text_starts_with(\"rice\", \"ri\")", "prefix begins"),
        "TEXT_ENDS_WITH" => ("Show text_ends_with(\"rice\", \"ce\")", "suffix ends"),
        "TEXT_REPEAT" => ("Show text_repeat(\"a\", 3)", "repeat text"),
        "TEXT_WORD_COUNT" => (
            "Show text_word_count(\"hello Alpha\")",
            "count words whitespace",
        ),
        "DATA_COUNT" => ("Show data_count([1, 2, 1], 1)", "count occurrences"),
        "DATA_UNIQUE" => ("Show data_unique([1, 2, 1])", "deduplicate distinct"),
        "DATA_SUM_FIELD" => (
            "Show data_sum_field([{\"qty\": 2}], \"qty\")",
            "sum total aggregate row field",
        ),
        "DATA_GROUP_COUNT" => (
            "Show data_group_count([{\"sku\": \"rice\"}], \"sku\")",
            "group count product rows category",
        ),
        "DATA_REMOVE_NOTHING" => (
            "Show data_remove_nothing([nothing, 0, 1])",
            "filter missing null",
        ),
        "DATA_AVERAGE_FIELD" => (
            "Show data_average_field([{\"qty\": 2}, {\"qty\": 4}], \"qty\")",
            "average mean row field",
        ),
        _ => return None,
    })
}

// Grammar constructs are distinct from callable capabilities; these examples are
// checked against the actual Core or Web parser, not a generated grammar guess.
struct Grammar {
    id: &'static str,
    name: &'static str,
    dialect: &'static str,
    description: &'static str,
    example: &'static str,
    constraints: &'static str,
    keywords: &'static str,
}
const GRAMMAR: &[Grammar] = &[
    Grammar { id:"CORE.PROGRAM.DECLARE", name:"LET",dialect:"core",description:"Declare and update variables with optional types.",example:"Let stock as integer is 12\nSet stock to stock plus 1\nShow stock",constraints:"One statement per line; declare before assignment; no mandatory semicolon.",keywords:"variable set assignment type integer"},
    Grammar { id:"CORE.PROGRAM.CONSTANT",name:"CONSTANT",dialect:"core",description:"Declare an immutable binding.",example:"Constant rate is 10\nShow rate",constraints:"Cannot reassign or update indexed values of a constant.",keywords:"constant immutable"},
    Grammar { id:"CORE.PROGRAM.FUNCTION",name:"FUNCTION",dialect:"core",description:"Declare reusable functions with parameters and optional types.",example:"Function twice with n as integer returns integer\n    Return n times 2\nShow twice(4)",constraints:"Functions are top-level; typed returns must return on every path; pass main variables as parameters.",keywords:"function call return reusable recursion"},
    Grammar { id:"CORE.PROGRAM.SHOW",name:"SHOW",dialect:"core",description:"Print one or more expression values.",example:"Show 12, \"rice\"",constraints:"Comma-separated expressions; output subject to runtime bounds.",keywords:"print display output"},
    Grammar { id:"CORE.PROGRAM.IMPORT",name:"IMPORT",dialect:"core",description:"Import a registered source-backed library module.",example:"Import \"std/math\"\nShow math_min(2, 5)",constraints:"Exact registered name; after optional PROGRAM header and before functions/body; not a package or file path.",keywords:"module dependencies import library reuse"},
    Grammar { id:"CORE.FLOW.IF",name:"IF",dialect:"core",description:"Conditional execution with an optional OTHERWISE branch.",example:"Let qty is 2\nIf qty above 0\n    Show \"ready\"\nOtherwise\n    Show \"empty\"",constraints:"Condition must be BOOLEAN; indent with spaces.",keywords:"condition else branch"},
    Grammar { id:"CORE.FLOW.CHOOSE",name:"CHOOSE",dialect:"core",description:"Select the first matching WHEN branch.",example:"Let status is \"ready\"\nChoose status\n    When \"ready\"\n        Show 1\n    Otherwise\n        Show 0",constraints:"One selector, ordered cases, optional OTHERWISE; no fallthrough.",keywords:"switch case condition"},
    Grammar { id:"CORE.FLOW.FOR_EACH",name:"FOR EACH",dialect:"core",description:"Iterate list items, sorted map keys or text characters.",example:"For each sku in [\"rice\", \"potato\"]\n    Show sku",constraints:"Indented loop body; BREAK and CONTINUE only inside loops.",keywords:"loop foreach iterate list collection"},
    Grammar { id:"CORE.FLOW.FOR_RANGE",name:"FOR FROM TO STEP",dialect:"core",description:"Repeat over an inclusive signed-step integer range.",example:"For n from 5 to 1 step -2\n    Show n",constraints:"Integer start/end/step; step cannot be zero.",keywords:"loop range iterate step"},
    Grammar { id:"CORE.FLOW.WHILE",name:"WHILE",dialect:"core",description:"Repeat while a Boolean condition is true.",example:"Let count is 0\nWhile count below 3\n    Add 1 to count\nShow count",constraints:"Condition must be BOOLEAN; bounded runtime.",keywords:"loop while repeat"},
    Grammar { id:"CORE.FLOW.REPEAT",name:"REPEAT",dialect:"core",description:"Repeat an instruction block a fixed number of times.",example:"Repeat 3 times\n    Show \"ready\"",constraints:"Count must be a nonnegative integer.",keywords:"loop repeat count times"},
    Grammar { id:"CORE.FLOW.ASSERT",name:"ASSERT",dialect:"core",description:"Validate a Boolean and stop with an optional message on failure.",example:"Let qty is 4\nAssert qty above 0, \"Quantity must be positive\"\nShow qty",constraints:"No exception catching; failed assertion terminates.",keywords:"validate condition guard error"},
    Grammar { id:"CORE.FLOW.FAIL",name:"FAIL",dialect:"core",description:"End execution with an explicit error message.",example:"Fail \"Invalid order\"",constraints:"This example compiles but deliberately fails at runtime; no catch semantics.",keywords:"error fail terminate"},
    Grammar { id:"CORE.DATA.LIST",name:"LIST",dialect:"core",description:"Create immutable lists and access values by zero-based index.",example:"Let rows is [\"rice\", \"potato\"]\nShow rows[0]",constraints:"Strict indexing fails outside list bounds; GET gives NOTHING for missing index.",keywords:"array list indexing"},
    Grammar { id:"CORE.DATA.MAP",name:"MAP",dialect:"core",description:"Create maps with unique text keys and indexed or dot access.",example:"Let stock is {\"rice\": 12}\nSet stock.rice to 20\nShow stock[\"rice\"]",constraints:"Keys case-sensitive; map updates replace the binding, not shared aliases.",keywords:"object dictionary map field update nested"},
    Grammar { id:"WEB.PAGE.DECLARE",name:"PAGE",dialect:"web",description:"Declare a static HTML website title and page identifiers.",example:"WEBSITE \"Carisma demo\"\nPAGE HOME\nTEXT \"Welcome\"",constraints:"Separate Web grammar; compile to static HTML; not a Core function.",keywords:"website page title frontend screen"},
    Grammar { id:"WEB.PAGE.LAYOUT.HEADER",name:"HEADER",dialect:"web",description:"Add a header; it can contain nested text and buttons.",example:"PAGE HOME\nHEADER RED TOP\n    TEXT \"Welcome\" WHITE CENTER",constraints:"TOP/BOTTOM reorder header/footer; fixed positioning is separate.",keywords:"page header layout red top navigation"},
    Grammar { id:"WEB.PAGE.LAYOUT.FOOTER",name:"FOOTER",dialect:"web",description:"Add a footer at the bottom of a page.",example:"PAGE HOME\nFOOTER BLACK BOTTOM\n    TEXT \"Contact\" WHITE",constraints:"May contain children; static content only.",keywords:"footer bottom layout"},
    Grammar { id:"WEB.PAGE.LAYOUT.SECTION",name:"SECTION",dialect:"web",description:"Group components in an HTML section.",example:"PAGE HOME\nSECTION GREEN\n    TEXT \"Products\"",constraints:"Indent children with spaces; no arbitrary HTML or JavaScript.",keywords:"section content container layout"},
    Grammar { id:"WEB.PAGE.LAYOUT.TEXT",name:"TEXT",dialect:"web",description:"Display a quoted text label.",example:"PAGE HOME\nTEXT \"Hello Alpha\" RED CENTER",constraints:"Leaf component; bare color applies to foreground for TEXT.",keywords:"label paragraph text heading"},
    Grammar { id:"WEB.PAGE.LAYOUT.BUTTON",name:"BUTTON",dialect:"web",description:"Add a labeled button in a static page.",example:"PAGE HOME\nBUTTON GREEN TEXT \"Shop\"",constraints:"Leaf component; only supported event is CLICK OPEN PAGE.",keywords:"button action label click"},
    Grammar { id:"WEB.PAGE.STYLE.COLOR",name:"BACKGROUND/COLOR",dialect:"web",description:"Set explicit background or foreground colors.",example:"PAGE HOME\nBACKGROUND WHITE\nHEADER BACKGROUND COLOR RED COLOR WHITE TEXT \"Welcome\"",constraints:"Named colors: RED GREEN BLUE WHITE BLACK YELLOW ORANGE PURPLE GRAY PINK. Avoid duplicate properties.",keywords:"background foreground colors theme red"},
    Grammar { id:"WEB.PAGE.STYLE.ALIGN",name:"ALIGN",dialect:"web",description:"Set text alignment.",example:"PAGE HOME\nTEXT \"Welcome\" ALIGN CENTER",constraints:"LEFT/CENTER/RIGHT.",keywords:"align center left right"},
    Grammar { id:"WEB.PAGE.STYLE.SIZE",name:"SIZE",dialect:"web",description:"Set font size category.",example:"PAGE HOME\nTEXT \"Welcome\" SIZE LARGE",constraints:"SMALL/MEDIUM/LARGE.",keywords:"font size text large"},
    Grammar { id:"WEB.PAGE.STYLE.DIMENSIONS",name:"HEIGHT/WIDTH",dialect:"web",description:"Set pixel width and height on permitted components.",example:"PAGE HOME\nHEADER RED WIDTH 300 PX HEIGHT 60",constraints:"Integer 1–4096; optional PX.",keywords:"width height pixels sizing"},
    Grammar { id:"WEB.PAGE.STYLE.POSITION",name:"FIXED TOP/BOTTOM",dialect:"web",description:"Pin header/footer to top or bottom.",example:"PAGE HOME\nHEADER RED FIXED TOP HEIGHT 60",constraints:"Fixed overlap compensation is not implemented.",keywords:"position sticky fixed top bottom"},
    Grammar { id:"WEB.PAGE.NAVIGATION.OPEN_PAGE",name:"CLICK OPEN PAGE",dialect:"web",description:"Link a button to another declared page.",example:"PAGE HOME\nBUTTON \"Shop\" CLICK OPEN PAGE SHOP\nPAGE SHOP\nTEXT \"Products\"",constraints:"BUTTON only; destination must be declared in the same file. No network routes.",keywords:"click navigation link button page"},
];

// For grammar leaves the parameters describe syntax roles, not positional call arity.
fn grammar_parameters(id: &str) -> &'static [&'static str] {
    match id {
        "CORE.PROGRAM.DECLARE" => &[
            "name: IDENTIFIER",
            "type: OPTIONAL CORE_TYPE",
            "value: EXPRESSION",
        ],
        "CORE.PROGRAM.CONSTANT" => &[
            "name: IDENTIFIER",
            "type: OPTIONAL CORE_TYPE",
            "value: EXPRESSION",
        ],
        "CORE.PROGRAM.FUNCTION" => &[
            "name: IDENTIFIER",
            "parameters: OPTIONAL PARAMETER_LIST",
            "returns: OPTIONAL CORE_TYPE",
            "body: BLOCK",
        ],
        "CORE.PROGRAM.SHOW" => &["values: EXPRESSION_LIST"],
        "CORE.PROGRAM.IMPORT" => &["module: REGISTERED_QUOTED_NAME"],
        "CORE.FLOW.IF" => &[
            "condition: BOOLEAN_EXPRESSION",
            "then: BLOCK_OR_INLINE_ACTION",
            "otherwise: OPTIONAL_BLOCK",
        ],
        "CORE.FLOW.CHOOSE" => &[
            "selector: EXPRESSION",
            "cases: WHEN_EXPRESSION_BLOCK_PAIRS",
            "otherwise: OPTIONAL_BLOCK",
        ],
        "CORE.FLOW.FOR_EACH" => &[
            "binding: IDENTIFIER",
            "collection: LIST|MAP|TEXT",
            "body: BLOCK",
        ],
        "CORE.FLOW.FOR_RANGE" => &[
            "binding: IDENTIFIER",
            "start: INTEGER",
            "end: INTEGER",
            "step: INTEGER",
            "body: BLOCK",
        ],
        "CORE.FLOW.WHILE" => &["condition: BOOLEAN_EXPRESSION", "body: BLOCK"],
        "CORE.FLOW.REPEAT" => &["count: INTEGER", "body: BLOCK"],
        "CORE.FLOW.ASSERT" => &[
            "condition: BOOLEAN_EXPRESSION",
            "message: OPTIONAL_TEXT_EXPRESSION",
        ],
        "CORE.FLOW.FAIL" => &["message: TEXT_EXPRESSION"],
        "CORE.DATA.LIST" => &["items: EXPRESSION_LIST", "index: OPTIONAL_INTEGER"],
        "CORE.DATA.MAP" => &["entries: TEXT_KEY_EXPRESSION_PAIRS", "key: OPTIONAL_TEXT"],
        "WEB.PAGE.DECLARE" => &[
            "website_name: OPTIONAL_QUOTED_TEXT",
            "page_id: IDENTIFIER",
            "components: STATIC_COMPONENTS",
        ],
        "WEB.PAGE.LAYOUT.HEADER" | "WEB.PAGE.LAYOUT.FOOTER" | "WEB.PAGE.LAYOUT.SECTION" => &[
            "page: ACTIVE_OR_EXPLICIT_PAGE",
            "properties: WEB_PROPERTIES",
            "children: OPTIONAL_STATIC_COMPONENTS",
        ],
        "WEB.PAGE.LAYOUT.TEXT" | "WEB.PAGE.LAYOUT.BUTTON" => &[
            "page: ACTIVE_OR_EXPLICIT_PAGE",
            "label: QUOTED_TEXT",
            "properties: WEB_PROPERTIES",
        ],
        "WEB.PAGE.STYLE.COLOR" => &[
            "background: OPTIONAL_NAMED_COLOR",
            "foreground: OPTIONAL_NAMED_COLOR",
        ],
        "WEB.PAGE.STYLE.ALIGN" => &["alignment: LEFT|CENTER|RIGHT"],
        "WEB.PAGE.STYLE.SIZE" => &["size: SMALL|MEDIUM|LARGE"],
        "WEB.PAGE.STYLE.DIMENSIONS" => {
            &["width_or_height: WIDTH|HEIGHT", "pixels: INTEGER_1_TO_4096"]
        }
        "WEB.PAGE.STYLE.POSITION" => &["position: TOP|BOTTOM", "fixed: OPTIONAL_FIXED"],
        "WEB.PAGE.NAVIGATION.OPEN_PAGE" => &["scope: BUTTON", "destination: DECLARED_PAGE_ID"],
        _ => &[],
    }
}

pub struct Catalog {
    nodes: BTreeMap<&'static str, &'static Node>,
    entries: BTreeMap<String, Entry>,
}
impl Catalog {
    pub fn new() -> Result<Self, String> {
        let mut c = Self {
            nodes: NODES.iter().map(|n| (n.id, n)).collect(),
            entries: BTreeMap::new(),
        };
        for (b, name, desc) in CATALOG {
            let mut e = if let Some(sig) = b.host_signature() {
                let (id, parent, example, keywords) =
                    host_address_example(b.id()).ok_or("missing host discovery contract")?;
                let mut e = Entry::new(id, parent, name, "host", "core");
                let names: &[&str] = match b.id() {
                    36 | 41 => &["alias"],
                    37 => &["alias", "content"],
                    38 | 39 => &["text"],
                    40 => &["value"],
                    42 => &["alias", "json_body"],
                    43 | 44 | 55 => &["alias", "parameters"],
                    56 => &["alias", "id", "payload"],
                    57 => &["alias"],
                    58 | 59 => &["alias", "receipt"],
                    60 => &["alias", "id"],
                    61 => &["alias", "cursor", "limit"],
                    77 => &["alias", "expected", "replacement"],
                    78 => &["alias", "offset", "count"],
                    79 => &["alias", "pattern", "offset", "count"],
                    80 => &["alias", "sheet", "range"],
                    81 => &["alias", "sheet", "rows"],
                    84 => &["alias", "stdin"],
                    85 => &["aliases", "stdin"],
                    45 => &["rows", "columns"],
                    54 => &["versioned_alias", "arguments"],
                    _ => return Err("missing host parameter names".into()),
                };
                if names.len() != sig.parameters.len() {
                    return Err("host signature mismatch".into());
                }
                e.parameters = sig
                    .parameters
                    .iter()
                    .zip(names)
                    .map(|(t, n)| format!("{n}: {t}"))
                    .collect();
                e.returns = sig.returns.to_string();
                e.example = example.into();
                e.keywords = keywords.into();
                e.permission = Some(sig.permission.into());
                e.constraints=if b.id()==54 {"Requires exact registered Rust extension or explicitly configured versioned HTTP SDK adapter; no arbitrary loading. Adapter bounds external work; VM validates result."} else {"Requires caller-supplied host and explicit policy; --features host for CLI. Defaults to denied; example is compile-only without an authorized fixture."}.into();
                e
            } else {
                let contract = native_contract(b.id()).ok_or("missing core discovery contract")?;
                if contract.args.len() != b.arity() {
                    return Err(format!("catalog arity mismatch for {name}"));
                }
                let group = match library::builtin_category(b.id()) {
                    "math" => "CORE.MATH",
                    "text" => "CORE.TEXT",
                    "data" => "CORE.DATA",
                    _ => "CORE.PROGRAM",
                };
                let mut e = Entry::new(&format!("{group}.{name}"), group, name, "builtin", "core");
                e.parameters = contract.args.iter().map(|s| s.to_string()).collect();
                e.returns = contract.returns.into();
                e.example = contract.example.into();
                e.constraints = contract.constraints.into();
                e.keywords = contract.keywords.into();
                e
            };
            e.description = desc.to_string();
            e.builtin_id = Some(b.id());
            c.add(e)?;
        }
        for module in library::MODULES {
            let suffix = module
                .name
                .strip_prefix("std/")
                .ok_or("unknown standard library prefix")?
                .to_ascii_uppercase();
            let parent = format!("LIBRARY.{suffix}");
            for f in library::functions(module).map_err(|d| d.to_string())? {
                let short = f
                    .name
                    .strip_prefix(&format!("{suffix}_"))
                    .ok_or("library name must have module prefix")?;
                let (example, keywords) = library_example(&f.name)
                    .ok_or_else(|| format!("missing example for {}", f.name))?;
                let mut e = Entry::new(
                    &format!("{parent}.{short}"),
                    &parent,
                    &f.name,
                    "library",
                    "core",
                );
                e.module = Some(module.name.into());
                e.description = library::description(module, &f).into();
                e.parameters = f
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, p.ty))
                    .collect();
                e.returns = f.returns.to_string();
                e.example = format!("Import {:?}\n{example}", module.name);
                e.keywords = keywords.into();
                e.constraints = format!(
                    "Import {} (version {}); functions are ordinary Alpha code.",
                    module.name, module.version
                );
                c.add(e)?;
            }
        }
        for g in GRAMMAR {
            let parent = g.id.rsplit_once('.').ok_or("invalid grammar address")?.0;
            let mut e = Entry::new(g.id, parent, g.name, "grammar", g.dialect);
            e.description = g.description.into();
            e.parameters = grammar_parameters(g.id)
                .iter()
                .map(|s| s.to_string())
                .collect();
            if e.parameters.is_empty() {
                return Err(format!("missing grammar contract for {}", g.id));
            }
            e.example = g.example.into();
            e.constraints = g.constraints.into();
            e.keywords = g.keywords.into();
            e.returns = "statement or declaration".into();
            c.add(e)?;
        }
        for (id,parent,name,description,params,returns,example,constraints,keywords) in [
            ("APP.STATE.CONTRACT","APP.STATE","APP_INIT/APP_UPDATE/APP_VIEW","Define an interactive Alpha app.", &["APP_INIT(): MAP","APP_UPDATE(state: MAP,event: MAP): MAP","APP_VIEW(state: MAP): MAP"][..],"MAP",r#"Function APP_INIT returns Map
    Return {"n":0}
Function APP_UPDATE with state as Map,event as Map returns Map
    Set state.n to state.n plus 1
    Return state
Function APP_VIEW with state as Map returns Map
    Return {"kind":"column","children":[{"kind":"heading","text":text(state.n)},{"kind":"button","key":"add","label":"Add","action":"increment"}]}"#,"Use alpha app check core SOURCE and app build with --features browser; optional APP_VALIDATE for storage. Events contain action, kind, key, value.","interactive app events live browser counter click update state"),
            ("APP.VIEW.BUTTON","APP.VIEW","button","Click a uniquely keyed control; Alpha supplies the optional payload.",&["kind: button","key: TEXT","label: TEXT","action: TEXT","payload: OPTIONAL ANY","disabled: OPTIONAL BOOLEAN"][..],"view MAP",r#"Let button is {"kind":"button","key":"add","label":"Add","action":"increment","payload":1}"#,"Only approved controls dispatch; browser cannot override payload. APP_UPDATE handles action and APP_VIEW renders state.","button click handler action control"),
            ("APP.VIEW.FORM","APP.VIEW","form","Group input, select, checkbox and submit nodes.",&["kind: form","key: TEXT","label: TEXT","action: TEXT","children: LIST MAP","disabled: OPTIONAL BOOLEAN"][..],"view MAP",r#"Let form is {"kind":"form","key":"note","label":"Note","action":"save","children":[{"kind":"input","key":"title","label":"Title","action":"edit","value":""},{"kind":"submit","key":"save","label":"Save"}]}"#,"No nested forms. Input events provide TEXT; checkbox provides BOOLEAN; select option value must be declared. Submit invokes form action.","forms fields input typing checkbox select validation submit"),
            ("APP.VIEW.LAYOUT","APP.VIEW","column/row/section","Compose reusable typed view maps using normal Alpha functions.",&["kind: column|row|section","children: LIST MAP","label: OPTIONAL TEXT","key: OPTIONAL TEXT"][..],"view MAP",r#"Let view is {"kind":"column","children":[{"kind":"heading","text":"Hello"},{"kind":"status","text":"Ready"}]}"#,"Allowed display nodes: heading/text/status with text; no raw HTML. Rich design is Phase 3.","layout row column list conditional rendering component"),
            ("APP.STATE.ROUTES","APP.STATE","APP_ROUTES","Declare in-page routes and navigation actions.",&["APP_ROUTES(): LIST","state.route: TEXT","route event value: TEXT","route event params: MAP TEXT"][..],"LIST",r#"Function APP_ROUTES returns List
    Return ["home","notes"]"#,"Link nodes must target declared route; APP_UPDATE handles route events and optional state.route_params; browser supports history.","route navigation hash back forward page"),
            ("APP.DESIGN.STYLE","APP.DESIGN","style","Typed styles can be reused as ordinary Alpha maps or component functions.",&["style: MAP","compact: OPTIONAL MAP","wide: OPTIONAL MAP"][..],"styled view MAP",r##"Let view is {"kind":"text","text":"Welcome","style":{"background":"#112233","color":"#FFFFFF","padding":16,"radius":12,"compact":{"padding":8}}}"##,"No raw CSS; fixed breakpoints <=599 and >=900 px; explicit color pairs must satisfy 4.5:1 contrast.","style theme background color padding radius responsive"),
            ("APP.DESIGN.GRID","APP.DESIGN","grid/flex","Create responsive grids or stacks.",&["display: grid|flex|block","columns: INTEGER 1..12","gap: INTEGER pixels","direction: row|column"][..],"styled view MAP",r#"Let grid is {"kind":"column","children":[],"style":{"display":"grid","columns":3,"gap":12,"compact":{"columns":1}}}"#,"Use compact/wide responsive maps. Width/height accepts bounded pixels, auto, 100%, fit-content.","layout grid flex columns responsive spacing sizing"),
            ("APP.DESIGN.SEMANTICS","APP.DESIGN","list/table/anchor/media/dialog","Use semantic containers and accessible controls.",&["list children: item","table children: table_head/table_body","table rows: table_row","cells: table_header/table_cell","anchor: declared route","image/audio/video: bounded base64 MIME and label","dialog: key, action, label, open, children"][..],"view MAP",r#"Let view is {"kind":"list","children":[{"kind":"item","children":[{"kind":"text","text":"One"}]}]}"#,"Media is inline approved MIME, no arbitrary URL or SVG; dialog close/Escape invokes action; one open dialog.","list table media image video audio native anchor dialog accessibility"),
            ("APP.DESIGN.MOTION","APP.DESIGN","timer/animation","Declarative bounded timers and named animations.",&["timer: key, action, interval_ms, optional repeat","animation: none|fade|slide|pulse","animation_ms: INTEGER","transition_ms: INTEGER"][..],"view MAP",r#"Let timer is {"kind":"timer","key":"refresh","action":"tick","interval_ms":1000,"repeat":true}"#,"At most eight timers; intervals 100–60000 ms; browser scheduling is not a precise clock. Motion respects reduced-motion.","timer event animation transition reduced motion"),
            ("APP.VIEW.SCENE","APP.VIEW","canvas/svg/scene3d/chart/frame","Draw bounded graphics, render wireframes and run Alpha game logic via typed input and frame events.",&["canvas/svg: key,action,label,width,height,commands,optional assets","scene3d: vertices,edges,yaw,pitch,scale,color","frame: key,action,interval_ms 16..1000","chart: labels,values"][..],"view MAP",r##"Let scene is {"kind":"canvas","key":"scene","action":"input","label":"Scene","width":320,"height":200,"commands":[{"kind":"circle","x":40,"y":40,"r":10,"color":"#187C73"}]}"##,"Fixed commands, checked dimensions and inline assets only. Input events contain key or bounded x/y; frame value is elapsed milliseconds.","game canvas svg sprite 3D wireframe chart frames physics keyboard touch"),
            ("APP.VIEW.PLATFORM","APP.VIEW","platform/lifecycle/SSR/PWA","Use explicitly granted device aliases and lifecycle events; generate offline/desktop/mobile project output.",&["platform: key,action,label,capability,optional message","lifecycle: key,action","event.value: MAP ok,capability,value"][..],"view MAP",r#"Let button is {"kind":"platform","key":"pick","action":"result","label":"Pick text","capability":"file"}"#,"Default denied; simulator has fictional results; desktop uses limited trusted shell, mobile SDK scaffold is simulator only. SSR is inert until VM hydration.","native camera notifications desktop mobile offline pwa lifecycle platform file picker"),
            ("APP.STATE.API","APP.STATE","request","A one-shot browser request with exact opt-in same-origin endpoint.",&["kind: request","key: TEXT","action: TEXT","endpoint: DECLARED_ALIAS","payload: OPTIONAL JSON_VALUE"][..],"event value MAP",r#"Let request is {"kind":"request","key":"load","endpoint":"stock","action":"loaded"}"#,"Build with --api POLICY; only exact same-origin paths, bounded JSON, explicit optional session and download grants, no raw URL/redirects, no automatic mutation retries. Response value has status,body,error.","client server API fetch same origin"),
            ("SERVER.HTTP.HANDLER","SERVER.HTTP","HTTP handler","A checked public Alpha function handles a configured route.",&["request: MAP with method/path/params/query/body/identity/request_id/config"][..],"MAP status: INTEGER,body: JSON,optional approved headers",r#"Function greeting with request as Map returns Map
    Return {"status":200,"body":{"hello":request.params.name}}"#,"Use alpha server check/serve with --features server and trusted JSON config; loopback only. Schema/role/host grants declared in that config.","backend server HTTP typed route handler"),
            ("SERVER.HTTP.WEBSOCKET","SERVER.HTTP","WebSocket handler","A configured GET upgrade handles bounded JSON messages with the same VM.",&["request.body: JSON message","request.method: WS"][..],"MAP status/body",r#"Function echo_message with request as Map returns Map
    Return {"status":200,"body":request.body}"#,"Explicit websocket route; authentication/role recheck, loopback origin guard, bounded message sizes/lifetime and shared concurrency.","websocket live updates realtime messages"),
            ("SERVER.POLICY.ACCESS","SERVER.POLICY","Server route grants","Operator configuration assigns roles, explicit service bearer or Argon2id password hash env aliases, optional durable opaque sessions, per-route host policies, and nonsecret values.",&["trusted config file; not Alpha code","identity: MAP id/role or NOTHING","config: approved scalar aliases"][..],"server only",r#"Function account with request as Map returns Map
    Return {"status":200,"body":request.identity}"#,"Secrets stay in server process; no raw auth headers sent to Alpha; optional sessions expire/revoke. Loopback developer preview, not production identity provider.","auth sessions RBAC secrets configuration"),
            ("SERVER.POLICY.PASSWORD","SERVER.POLICY","Password sessions","Explicit username and Argon2id password hash, bounded attempts, opaque sessions stored as hashes in SQLite or PostgreSQL.",&["trusted identity password_hash_env","POST /session/password JSON user/password","DELETE /session bearer","sessions database or postgres_url_env"][..],"server only",r#"Function current_user with request as Map returns Map
    Return {"status":200,"body":request.identity}"#,"Run alpha server hash-password on stdin; configure role grants; browser password-login is opt-in, no persistent browser state. Use docs/stockroom-hardening.md; no production identity lifecycle.","password authentication account role session login credential hash"),
            ("SERVER.HTTP.DOWNLOAD","SERVER.HTTP","Download report","Authorized POST returns a generated bounded attachment from Alpha rows/text.",&["trusted route download format/filename","body: MAP sheet/rows (xlsx), LIST rows (csv), TEXT (pdf/text)","browser endpoint download=format"][..],"file attachment",r#"Function report with request as Map returns Map
    Return {"status":200,"body":{"sheet":"Stock","rows":[["SKU","Qty"],["A",9]]}}"#,"Policy-selected filename and MIME only; 2 MiB max, role required, no raw file paths. PDF plain ASCII text. Browser receives metadata only; see Stockroom.","download report excel xlsx pdf csv file export attachment"),
            ("SERVER.POLICY.CLOUD","SERVER.POLICY","Cloud-hosted data","Same Alpha handlers with prepared PostgreSQL transactions and durable session hashes behind reviewed TLS ingress.",&["postgres_pools: url_env","postgres_transactions: alias,pool,steps","sessions.postgres_url_env"][..],"server only",r#"Show host_db_transaction("movement",[[3,"rice"],["order1","rice",3,"manager"]])"#,"Caller grants exact statement/pool; TLS required except numeric-loopback fixture. Apply reviewed schema with a separate owner, no real credentials. See docs/stockroom-hardening.md.","cloud deploy postgres database supabase atomic transaction"),
            ("SERVER.POLICY.DATABASE","SERVER.POLICY","DB migration and remote pool","Operator grants SQLite migrations/transactions and optionally named PostgreSQL pools and transactions.",&["database migrate POLICY ALIAS","HOST_DB_TRANSACTION(alias,parameter_lists)","HOST_DB_QUERY / HOST_DB_EXECUTE exact alias"][..],"database results",r#"Show host_db_transaction("sale",[[3,"rice"],["order1","rice",3]])"#,"No arbitrary SQL; SQLite migrations explicit; remote PostgreSQL TLS required except test loopback; per-grant params and results bounded.","database migration transaction postgres pool prepared"),
            ("TOOL.PACKAGE","TOOL","package","Create and install deterministic local Alpha packages pinned by SHA-256.",&["manifest: LOCKED_PROJECT","name: TEXT","version: MAJOR.MINOR.PATCH","expected_sha256: HEX"][..],"checked package artifact",r#"Show "package example""#,"Commands: package pack NAME VERSION MANIFEST OUTPUT; package verify FILE SHA256; package install FILE SHA256 DIRECTORY. No automatic registry resolution, arbitrary extraction or execution.","package modules publish distribution integrity SHA256"),
            ("TOOL.PROFILE","TOOL","profile/parallel","Measure execution instructions, value peaks, elapsed time and exact ordered results from separate native VM jobs.",&["profile SOURCE","parallel SOURCE FUNCTION JOBS_JSON WORKERS 1..8"][..],"JSON report",r#"Function square with n as Integer returns Integer
    Return n times n
Show square(12)"#,"Native hostless execution, each job has its own limits; logical value counts are not measured RAM. No model token telemetry.","performance profiling timing parallel workers concurrency"),
            ("TOOL.TARGET","TOOL","native-export/wasm-export/embedded","Package the same portable Core program with a native or Wasm VM; exercise a constrained embedded simulator.",&["native-export SOURCE NEW_DIRECTORY","wasm-export SOURCE WASM NEW_DIRECTORY","embedded SOURCE TEMPERATURES_JSON"][..],"target artifact/report",r#"Show 9007199254740993"#,"No direct machine-code lowering, no real hardware. Native Core C ABI uses bounded packets and hostless execution.","wasm native C ABI embedded simulator target export"),
            ("TOOL.IDE","TOOL","ide/format","Use exact declared symbols and canonical semantic formatting.",&["source: CORE_SOURCE","prefix/name: TEXT"][..],"JSON symbols/diagnostics",r#"Function double with x as Integer returns Integer
    Return x times 2
Show double(2)"#,"ide symbols|lint SOURCE; ide complete|definition SOURCE NAME; format SOURCE NEW_FILE. No edits to original source; ambiguous definitions are labeled.","format lint autocomplete definition IDE diagnostics"),
            ("TOOL.PREVIEW","TOOL","preview/app audit","Loopback live preview and initial validated view audit.",&["source: CORE_APP","wasm: matching browser runtime","bind: LOOPBACK"][..],"local preview",r#"Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return {"kind":"heading","level":1,"text":"Preview"}"#,"preview SOURCE WASM 127.0.0.1:PORT needs server,browser; app audit FORMAT INPUT needs browser. No public publish or external host authority.","preview hot reload accessibility security"),
            ("TOOL.BENCHMARK","TOOL","benchmark","Repeat deterministic identical tasks with correctness and execution-time measurement.",&["manifest: LOCAL_JSON","reported model usage: OPTIONAL CALLER_DATA"][..],"JSON measured results",r#"Show 2 plus 3"#,"benchmark MANIFEST, fixed source/model/portable correctness; never infer AI usage from source bytes; optional caller-reported counts only.","benchmark token telemetry accuracy performance"),
            ("TOOL.SESSION","TOOL","Session/REPL","Persistent isolated Rust embedding state and a bounded pure source REPL.",&["program: CORE_IR","init: function returns MAP","update: function MAP,MAP returns MAP"][..],"MAP state",r#"Function SESSION_INIT returns Map
    Return {"count":0}
Function SESSION_UPDATE with state as Map,event as Map returns Map
    Set state.count to state.count plus 1
    Return state"#,"Rust session::Session uses existing VM, default-denied host, transactional state; repl buffer commands :run, :check, :reset, :quit.","embedding SDK persistent state REPL"),
            ("APP.STATE.STORAGE","APP.STATE","APP_VALIDATE","Opt in to version-isolated local persistence and validate restored state.",&["APP_VALIDATE(state: MAP): BOOLEAN","app build --storage"][..],"BOOLEAN",r#"Function APP_VALIDATE with state as Map returns Boolean
    Return check_schema(state,{"record":{"n":"INTEGER"}}).ok"#,"No storage without explicit build flag and validator; data is untrusted, never a security boundary. Avoid sensitive data.","storage persistence restore local validation snapshot"),
        ] {
            let mut e=Entry::new(id,parent,name,"app","core");
            e.description=description.into();e.parameters=params.iter().map(|x|x.to_string()).collect();
            e.returns=returns.into();e.example=example.into();e.constraints=constraints.into();e.keywords=keywords.into();
            c.add(e)?;
        }
        for (id,name,dialect,desc,example,related,conditions) in [
            ("RECIPE.DATA_EXPERIMENT","Deterministic data experiment","core","Exact decimal price, callback transforms, statistics/regression and shaped matrix arithmetic.",include_str!("../examples/data/science.alpha"), &["CORE.DATA.DECIMAL_OP","CORE.MATH.STATS","CORE.MATH.TENSOR_OP","LIBRARY.FLOW.MAP"][..], "Run with Alpha Core; no host policy required."),
            ("RECIPE.STREAM_REPORT","Stream CSV to Excel and SVG","core","Page a granted CSV, aggregate quantities, create separate Excel and chart files.",include_str!("../examples/data/report.alpha"), &["HOST.FILE.CSV_PAGE","HOST.FILE.XLSX_WRITE","CORE.DATA.BAR_CHART"][..], "Run with --features host using explicit example policy; copy sample and policy into a fresh directory to avoid overwriting existing outputs."),
            ("RECIPE.STOCKROOM","Stockroom full-stack trial","core","Fictional stock, role enforcement and browser downloads with SQLite or PostgreSQL.",include_str!("../examples/inventory-app/server.alpha"), &["SERVER.HTTP.HANDLER","SERVER.HTTP.DOWNLOAD","SERVER.POLICY.PASSWORD","SERVER.POLICY.CLOUD"][..], "See examples/inventory-app/README.md and launch.py; no production data or deployment implied."),
            ("RECIPE.CLOUD_SERVICES","Supabase and Firebase REST adapters","core","Exact approved API origins, service-specific credential headers, versioned aliases.",include_str!("../examples/integrations/cloud-services.alpha"), &["HOST.HTTP.GET","SERVER.POLICY.CLOUD"][..], "See examples/integrations/README.md; use only a distinct fictional test project and caller policy. No automatic live credentials or service access."),
            ("RECIPE.HTTP_SERVER","Fictional Alpha HTTP service","core","Typed server route examples for greeting, JSON echo, identity and stock.",include_str!("../examples/server/demo.alpha"), &["SERVER.HTTP.HANDLER","SERVER.POLICY.ACCESS"][..], "Run alpha server check/serve core examples/server/demo.alpha examples/server/demo.json with --features server."),
            ("RECIPE.HTTP_CLIENT","Permissioned Alpha browser client","core","Alpha UI uses an explicitly allowed same-origin API and receives exact typed state.",include_str!("../examples/server/client.alpha"), &["APP.STATE.API","SERVER.HTTP.HANDLER"][..], "Build with --features browser -- app build ... --api examples/server/client.api.json and serve through a configured server client_html grant."),
            ("RECIPE.PERFORMANCE","Exact Core target and profile","core","Portable exact integer and loop on native and Wasm.",include_str!("../examples/performance/exact.alpha"), &["TOOL.PROFILE","TOOL.TARGET"][..], "Use alpha profile, parallel, native-export or wasm-export."),
            ("RECIPE.EMBEDDED_SIM","Temperature indicator simulation","core","Constrained fixture readings and benign indicator state through exact typed extensions.",include_str!("../examples/embedded/temperature.alpha"), &["TOOL.TARGET","HOST.EXTENSION.CALL"][..], "Run alpha embedded examples/embedded/temperature.alpha examples/embedded/temperatures.json; simulated only."),
            ("RECIPE.ARENA","2D Alpha arena","core","Alpha-authored scene commands, physics, input and frame loop.",include_str!("../examples/apps/arena.alpha"), &["APP.VIEW.SCENE"][..], "Build with alpha app build or app pwa."),
            ("RECIPE.WIREFRAME","Alpha 3D wireframe","core","Checked rotation and camera projection through a generic adapter.",include_str!("../examples/apps/wireframe.alpha"), &["APP.VIEW.SCENE"][..], "Build with alpha app build."),
            ("RECIPE.PLATFORM_SIMULATION","Alpha platform simulation","core","Test capability availability and deny-by-default behavior with fictional data.",include_str!("../examples/apps/platform.alpha"), &["APP.VIEW.PLATFORM"][..], "Build with --platform examples/apps/platform.sim.json; no device hardware access."),
            ("RECIPE.STYLED_GAME","Responsive styled tic-tac-toe","core","A one-page Alpha-authored styled game with responsive grid and safe styles.",include_str!("../examples/apps/tictactoe-styled.alpha"), &["APP.DESIGN.STYLE","APP.DESIGN.GRID","APP.VIEW.BUTTON"][..], "Build with alpha app build; no app-specific HTML/CSS/JS."),
            ("RECIPE.DESIGN_GALLERY","Responsive UI gallery","core","Semantic lists, tables, inline media, modal focus, navigation and bounded timer.",include_str!("../examples/apps/gallery.alpha"), &["APP.DESIGN.SEMANTICS","APP.DESIGN.MOTION","APP.DESIGN.GRID"][..], "Build with alpha app build; embedded media only."),
            ("RECIPE.INTERACTIVE_GAME","Interactive tic-tac-toe","core","One-page Alpha app with typed button events and live board state.",include_str!("../examples/apps/tictactoe.alpha"), &["APP.STATE.CONTRACT","APP.VIEW.BUTTON","APP.VIEW.LAYOUT"][..], "Build with alpha app build core SOURCE ALPHA_WASM HTML; generic browser shell only."),
            ("RECIPE.INTERACTIVE_NOTEBOOK","Interactive notebook","core","Form inputs, validation, repeated view, navigation and opt-in local persistence.",include_str!("../examples/apps/notebook.alpha"), &["APP.STATE.CONTRACT","APP.VIEW.FORM","APP.STATE.ROUTES","APP.STATE.STORAGE"][..], "Build with --features browser and app build ... --storage; not a server or security boundary."),
            ("RECIPE.INVENTORY","Inventory ledger","core","Apply receive/dispatch rules to fictional stock.",include_str!("../examples/inventory.alpha"), &["CORE.PROGRAM.FUNCTION","CORE.DATA.MAP","CORE.FLOW.ASSERT","CORE.DATA.GET","CORE.FLOW.CHOOSE"][..], "Run source/model/bytecode without host policy."),
            ("RECIPE.HOST_REPORT","Fictional CSV report","core","Read a granted CSV, aggregate stock and create a new JSON report.",include_str!("../examples/host/inventory.alpha"), &["HOST.FILE.READ_TEXT","HOST.FORMAT.PARSE_CSV","HOST.FORMAT.TO_JSON","HOST.FILE.WRITE_TEXT","LIBRARY.DATA.SUM_FIELD"][..], "Requires --features host and examples/host/policy.json; creates a new sample report, never overwrites."),
            ("RECIPE.WEB_NAVIGATION","Two-page static website","web","A header, button, and navigation between two pages.","WEBSITE \"Shop\"\nPAGE HOME\nHEADER RED TOP\n    TEXT \"Welcome\" WHITE CENTER\nBUTTON \"Shop\" CLICK OPEN PAGE SHOP\nPAGE SHOP\nTEXT \"Products\"", &["WEB.PAGE.DECLARE","WEB.PAGE.LAYOUT.HEADER","WEB.PAGE.LAYOUT.BUTTON","WEB.PAGE.NAVIGATION.OPEN_PAGE"][..], "Compile with alpha compile; static Web domain, separate from Core."),
        ] {
            let mut e=Entry::new(id,"RECIPE",name,"recipe",dialect);e.description=desc.into();e.example=example.into();e.related=related.iter().map(|s|s.to_string()).collect();e.returns="example program".into();e.constraints=conditions.into();e.keywords="workflow example tutorial".into();c.add(e)?;
        }
        let ready_modules = crate::modules::list(None).map_err(|e| e.to_string())?;
        for row in ready_modules["modules"]
            .as_array()
            .ok_or("invalid module listing")?
        {
            let id = row["id"].as_str().ok_or("missing module ID")?;
            let title = row["title"].as_str().ok_or("missing title")?;
            let name = row["name"].as_str().ok_or("missing name")?;
            let group = row["group"].as_str().ok_or("missing group")?;
            let parent = format!(
                "MODULE.GROUP.{}",
                group.to_ascii_uppercase().replace('-', "_")
            );
            let mut e = Entry::new(id, &parent, title, "module", "core");
            e.description=format!("Pre-authored {} module ({}) with checked fixtures. Select by stable MODULE ID instead of generating it from scratch.",title,row["kind"].as_str().unwrap_or("planned"));
            e.example = format!("Show {:?}", format!("alpha module create {name} OUTPUT"));
            e.parameters = vec![
                "configuration: JSON object of known typed fields".into(),
                "optional title/theme for app source".into(),
            ];
            e.returns = "checked Alpha source or project bundle".into();
            e.constraints=format!("Run alpha module inspect {id} for exact defaults, mode and permission requirements, then alpha module create {name} NEW_OUTPUT. Use source for reusable function code; compose ready logic/view entries with a manifest. Host/provider modules require explicit caller grants; no implicit external execution.");
            e.keywords = format!("{} {} {}", name, title, row["aliases"]);
            c.add(e)?;
        }
        for (id, related) in [
            ("CORE.DATA.GET", &["CORE.DATA.MAP", "CORE.DATA.LIST"][..]),
            ("CORE.MATH.SUM", &["LIBRARY.DATA.SUM_FIELD"][..]),
            (
                "HOST.FILE.READ_TEXT",
                &[
                    "HOST.FORMAT.PARSE_CSV",
                    "HOST.FORMAT.PARSE_JSON",
                    "RECIPE.HOST_REPORT",
                ][..],
            ),
            (
                "HOST.FILE.WRITE_TEXT",
                &[
                    "HOST.FORMAT.TO_JSON",
                    "HOST.FORMAT.TO_CSV",
                    "RECIPE.HOST_REPORT",
                ][..],
            ),
            (
                "HOST.HTTP.GET",
                &["HOST.FORMAT.PARSE_JSON", "HOST.HTTP.POST"][..],
            ),
            (
                "HOST.HTTP.POST",
                &["HOST.FORMAT.TO_JSON", "HOST.HTTP.GET"][..],
            ),
            (
                "HOST.DB.QUERY",
                &["HOST.DB.EXECUTE", "LIBRARY.DATA.GROUP_COUNT"][..],
            ),
            (
                "LIBRARY.DATA.GROUP_COUNT",
                &["LIBRARY.DATA.SUM_FIELD", "LIBRARY.DATA.AVERAGE_FIELD"][..],
            ),
            (
                "WEB.PAGE.LAYOUT.HEADER",
                &[
                    "WEB.PAGE.STYLE.COLOR",
                    "WEB.PAGE.STYLE.POSITION",
                    "WEB.PAGE.NAVIGATION.OPEN_PAGE",
                ][..],
            ),
            (
                "WEB.PAGE.NAVIGATION.OPEN_PAGE",
                &["WEB.PAGE.LAYOUT.BUTTON", "RECIPE.WEB_NAVIGATION"][..],
            ),
        ] {
            c.entries
                .get_mut(id)
                .ok_or("missing related capability")?
                .related
                .extend(related.iter().map(|r| r.to_string()));
        }
        if c.nodes.len() != NODES.len() {
            return Err("duplicate node address".into());
        }
        for n in NODES {
            if !n.parent.is_empty() && !c.nodes.contains_key(n.parent) {
                return Err(format!("unknown parent {}", n.parent));
            }
        }
        for e in c.entries.values() {
            if e.related
                .iter()
                .any(|r| !c.entries.contains_key(r) && !c.nodes.contains_key(r.as_str()))
            {
                return Err(format!("invalid related address in {}", e.id));
            }
        }
        Ok(c)
    }
    fn add(&mut self, e: Entry) -> Result<(), String> {
        if !self.nodes.contains_key(e.parent.as_str())
            || self.nodes.contains_key(e.id.as_str())
            || self.entries.contains_key(&e.id)
        {
            return Err(format!("invalid or duplicate capability address {}", e.id));
        }
        self.entries.insert(e.id.clone(), e);
        Ok(())
    }
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }
    pub fn addresses(&self) -> BTreeSet<String> {
        self.nodes
            .keys()
            .map(|s| s.to_string())
            .chain(self.entries.keys().cloned())
            .collect()
    }
    pub fn inspect(&self, address: &str) -> Result<String, String> {
        let id = address.to_ascii_uppercase();
        if self.nodes.contains_key(id.as_str()) {
            return self.browse(&id, 0, 20);
        }
        if let Some(e) = self.entries.get(&id) {
            return entry_json(e);
        }
        // Native IDs are exact executable addresses, not model token IDs.
        if let Ok(n) = address.parse::<u8>() {
            if let Some(e) = self.entries.values().find(|e| e.builtin_id == Some(n)) {
                return entry_json(e);
            }
        }
        Err(
            "unknown capability address; use 'alpha ai search QUERY' or 'alpha ai browse ALPHA'"
                .into(),
        )
    }
    pub fn browse(&self, address: &str, offset: usize, limit: usize) -> Result<String, String> {
        check_limit(limit)?;
        let id = address.to_ascii_uppercase();
        let n = self
            .nodes
            .get(id.as_str())
            .ok_or("unknown branch address; inspect an operation or browse ALPHA")?;
        let mut children: Vec<_> = self
            .nodes
            .values()
            .filter(|x| x.parent == n.id)
            .map(|x| (x.id.to_string(), node_summary(x)))
            .chain(
                self.entries
                    .values()
                    .filter(|x| x.parent == n.id)
                    .map(|x| (x.id.clone(), entry_summary(x))),
            )
            .collect();
        children.sort_by(|a, b| a.0.cmp(&b.0));
        let total = children.len();
        let page = children
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(_, s)| s)
            .collect::<Vec<_>>();
        Ok(object(&[
            ("version", quote("alpha-ai-v1")),
            ("node", node_summary(n)),
            ("total", total.to_string()),
            ("offset", offset.to_string()),
            (
                "next_offset",
                if offset.saturating_add(page.len()) < total {
                    offset.saturating_add(page.len()).to_string()
                } else {
                    "null".into()
                },
            ),
            ("children", array(page)),
        ]))
    }
    pub fn search(&self, query: &str, limit: usize) -> Result<String, String> {
        check_limit(limit)?;
        if query.len() > 160 {
            return Err("search query too long (160 bytes maximum)".into());
        }
        let q = normalize(query);
        let words: Vec<_> = q
            .split_whitespace()
            .filter(|w| {
                !matches!(
                    *w,
                    "a" | "an" | "the" | "to" | "for" | "with" | "of" | "and" | "how" | "can" | "i"
                )
            })
            .collect();
        if words.is_empty() || words.len() > 12 {
            return Err("provide 1–12 meaningful search words".into());
        }
        let mut found = Vec::new();
        for n in self.nodes.values() {
            if let Some(s) = score(&q, &words, n.id, n.title, n.description, "") {
                found.push((s, n.id.to_string(), node_summary(n)));
            }
        }
        for e in self.entries.values() {
            let detail = format!(
                "{} {} {} {}",
                e.description,
                e.keywords,
                e.module.as_deref().unwrap_or(""),
                e.example
            );
            if let Some(s) = score(&q, &words, &e.id, &e.name, &detail, &e.keywords) {
                found.push((s, e.id.clone(), entry_summary(e)));
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let total = found.len();
        let result = found.into_iter().take(limit).map(|(_, _, s)| s).collect();
        Ok(object(&[
            ("version", quote("alpha-ai-v1")),
            ("query", quote(query)),
            ("matches", total.to_string()),
            ("results", array(result)),
            (
                "next",
                quote("Inspect an exact id; if no results, browse ALPHA."),
            ),
        ]))
    }
}
fn check_limit(limit: usize) -> Result<(), String> {
    if !(1..=20).contains(&limit) {
        Err("limit must be 1–20".into())
    } else {
        Ok(())
    }
}
fn normalize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn score(
    q: &str,
    words: &[&str],
    id: &str,
    name: &str,
    details: &str,
    keywords: &str,
) -> Option<usize> {
    let a = normalize(id);
    let n = normalize(name);
    let k = normalize(keywords);
    let d = normalize(details);
    if q == a || q == n {
        return Some(1000);
    }
    let combined = format!("{a} {n} {k} {d}");
    if !words.iter().all(|w| {
        combined
            .split_whitespace()
            .any(|p| p == *w || p.starts_with(*w))
    }) {
        return None;
    }
    Some(
        10 + words
            .iter()
            .map(|w| {
                if n.split_whitespace().any(|p| p == *w) {
                    20
                } else if a.split_whitespace().any(|p| p == *w) {
                    12
                } else if k.split_whitespace().any(|p| p == *w) {
                    8
                } else {
                    1
                }
            })
            .sum::<usize>(),
    )
}

// A small JSON writer keeps default Core dependency-free and correctly escapes text.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < '\u{20}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
pub fn array(items: Vec<String>) -> String {
    format!("[{}]", items.join(","))
}
pub fn object(fields: &[(&str, String)]) -> String {
    format!(
        "{{{}}}",
        fields
            .iter()
            .map(|(k, v)| format!("{}:{v}", quote(k)))
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn string_array(xs: &[String]) -> String {
    array(xs.iter().map(|s| quote(s)).collect())
}
fn optional(s: Option<&str>) -> String {
    s.map_or_else(|| "null".into(), quote)
}
fn node_summary(n: &Node) -> String {
    object(&[
        ("id", quote(n.id)),
        (
            "parent",
            optional((!n.parent.is_empty()).then_some(n.parent)),
        ),
        ("kind", quote("branch")),
        ("name", quote(n.title)),
        ("summary", quote(n.description)),
    ])
}
fn entry_summary(e: &Entry) -> String {
    object(&[
        ("id", quote(&e.id)),
        ("kind", quote(e.kind)),
        ("name", quote(&e.name)),
        ("summary", quote(&e.description)),
    ])
}
fn entry_json(e: &Entry) -> Result<String, String> {
    let compact_example = if e.dialect == "core" {
        Some(
            crate::core::model::Document::from_source(&e.example)
                .map_err(|d| format!("invalid example for {}: {d}", e.id))?
                .compact(),
        )
    } else {
        crate::parse(&e.example).map_err(|d| format!("invalid example for {}: {d}", e.id))?;
        None
    };
    let params = e
        .parameters
        .iter()
        .map(|p| {
            let (name, ty) = p.split_once(':').unwrap_or((p, "ANY"));
            object(&[("name", quote(name.trim())), ("type", quote(ty.trim()))])
        })
        .collect();
    Ok(object(&[
        ("version", quote("alpha-ai-v1")),
        ("id", quote(&e.id)),
        ("parent", quote(&e.parent)),
        ("kind", quote(e.kind)),
        ("dialect", quote(e.dialect)),
        ("name", quote(&e.name)),
        ("summary", quote(&e.description)),
        ("parameters", array(params)),
        (
            "arity",
            if matches!(e.kind, "builtin" | "host" | "library") {
                e.parameters.len().to_string()
            } else {
                "null".into()
            },
        ),
        ("returns", quote(&e.returns)),
        (
            "builtin_id",
            e.builtin_id
                .map_or_else(|| "null".into(), |n| n.to_string()),
        ),
        (
            "compact_operator",
            if e.builtin_id.is_some() {
                quote("$")
            } else if e.kind == "library" {
                quote("@")
            } else {
                "null".into()
            },
        ),
        ("required_import", optional(e.module.as_deref())),
        ("permission", optional(e.permission.as_deref())),
        ("example", quote(&e.example)),
        ("compact_example", optional(compact_example.as_deref())),
        ("constraints", quote(&e.constraints)),
        ("related", string_array(&e.related)),
    ]))
}
pub fn guide() -> String {
    object(&[
        ("version", quote("alpha-ai-v1")),
        ("root", quote("ALPHA")),
        ("compact_example", quote("A1 2 \"Example\"\n(1 p ($ 3 [2 3]))")),
        ("compact_rules", quote("A1 NEXT name; statements (ID opcode args); $ ID invokes native/host, @ NAME invokes library/user; j imports. Inspect supplies compiler-generated compact examples.")),
        ("patch_template", quote("P1 CURRENT_FINGERPRINT\n(= 1 p ($ 3 [2 4]))")),
        ("workflow", array([
            "First check MODULE for a pre-authored solution; otherwise choose Core, static Web, interactive APP, or SERVER.",
            "Browse one branch or search concise English words; inspect exact Alpha address.",
            "Write structured English or compact .alm; validate before running.",
            "For edits, read the current fingerprint and apply a leaf patch to a new file.",
            "Never guess a capability or grant. Host execution requires caller policy."
        ].iter().map(|s|quote(s)).collect())),
        ("commands", array([
            "ai browse ALPHA", "ai plan QUERY", "ai search QUERY [--limit N]", "ai inspect ADDRESS", "ai validate core|model|web|portable FILE", "ai patch MODEL PATCH NEW_MODEL", "model fingerprint MODEL", "model run MODEL", "run SOURCE", "compile WEB_SOURCE HTML", "app check FORMAT INPUT", "app build FORMAT INPUT WASM OUTPUT [--storage] [--api POLICY]", "server check FORMAT INPUT CONFIG", "server serve FORMAT INPUT CONFIG BIND", "database migrate POLICY ALIAS", "database queue-init POLICY ALIAS", "module search QUERY", "module inspect ID", "module create ID NEW_OUTPUT", "module compose MANIFEST OUTPUT"
        ].iter().map(|s|quote(s)).collect())),
        ("boundaries", quote("No unrestricted English or arbitrary host access. Interactive apps use Core view contracts and a browser runtime; static Web remains separate. Local projects use explicit manifests; typed schemas and result/try-invoke contracts are searchable. No measured token savings yet.")),
    ])
}
fn diagnostic_code(message: &str) -> (&'static str, &'static str) {
    let m = message.to_ascii_lowercase();
    if m.contains("unknown function")
        || m.contains("unknown builtin")
        || m.contains("unknown or misplaced instruction")
        || m.contains("unknown capability")
        || m.contains("unknown command")
    {
        ("UNKNOWN_OPERATION","Search the capability tree and inspect an exact address. Do not guess another operation.")
    } else if m.contains("unknown library module") {
        (
            "UNKNOWN_MODULE",
            "Browse LIBRARY and use its exact required_import.",
        )
    } else if m.contains("stale") || m.contains("fingerprint") {
        (
            "STALE_PATCH",
            "Read model fingerprint again and rebuild the patch against the current model.",
        )
    } else if m.contains("duplicate") || m.contains("reserved function") {
        ("NAME_CONFLICT","Use a unique binding or function name; inspect the existing capability before editing.")
    } else if m.contains("argument") || m.contains("expects") || m.contains("type") {
        (
            "CONTRACT_ERROR",
            "Inspect the exact operation's parameter and return contract, then validate again.",
        )
    } else {
        ("INVALID_PROGRAM","Review the reported location and the relevant inspected example; validate again without executing.")
    }
}
pub fn diagnostic_json(format: &str, d: &Diagnostic) -> String {
    let (code, hint) = diagnostic_code(&d.message);
    let id = d
        .message
        .strip_prefix("Instruction @")
        .and_then(|s| s.split(':').next())
        .and_then(|s| s.parse::<usize>().ok());
    object(&[
        ("ok", "false".into()),
        ("format", quote(format)),
        (
            "diagnostic",
            object(&[
                ("code", quote(code)),
                (
                    "line",
                    if d.line == 0 || format == "model" || format == "patch" {
                        "null".into()
                    } else {
                        d.line.to_string()
                    },
                ),
                (
                    "instruction_id",
                    id.or((format == "model" || format == "patch")
                        .then_some(d.line)
                        .filter(|n| *n != 0))
                        .map_or_else(|| "null".into(), |n| n.to_string()),
                ),
                ("message", quote(&d.message)),
                ("next_action", quote(hint)),
            ]),
        ),
    ])
}
