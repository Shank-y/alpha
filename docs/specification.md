# Alpha web domain and word identity specification — v0.1

For general-purpose Alpha v0.2, see [Core language specification](core-language.md) and [Core IR](core-ir.md). The five-bit word identity below is shared across both domains.

This is a deliberately small and testable language specification, not unrestricted natural-language understanding.

## 1. Word identity

ASCII A–Z map to integers 1–26 in 5 bits, most significant bit first. 0 and 27–31 are reserved. Case is normalized. A word of n letters has 5n meaningful bits; concatenation is injective for normalized words because every letter occupies exactly five bits and word boundary/length is preserved. In packed storage, the trailing bits of the final byte must be zero. Numbers, identifiers containing digits/underscores/hyphens, quoted strings and source separators are lexer constructs; a complete binary program-file format is future work.

### Vocabulary index (.abv)

All fixed-width integers are little-endian. The 8-byte magic string is `ALPHAV01`, followed by a u32 record count. Each record has a u16 letter count and ceil(count × 5 / 8) bytes of packed identity (most-significant bit first). Records are strictly sorted by letter count and then unsigned packed bytes. Duplicates, invalid codes, nonzero padding, truncation, unsorted records and trailing bytes are invalid. The reader/writer cap the vocabulary at 2 million records and each vocabulary entry at 1,024 letters. The standalone encoder permits up to 65,535 letters.

## 2. Grammar and context

- Keywords are ASCII case-insensitive. Identifiers are uppercase-normalized and begin with an ASCII letter or digit; later characters may also be underscore or hyphen.
- Double quotation marks delimit literal strings (case-preserving Unicode); supported escapes are double quote, backslash, newline, carriage return and tab. `#` starts a comment outside quoted text.
- Program starts with optional `WEBSITE [NAME] "name"`, then one or more `PAGE id` declarations at consistent indentation. Without WEBSITE, pages start at top level.
- Components are HEADER, FOOTER, SECTION, TEXT and BUTTON. TEXT and BUTTON are leaves; other components may contain children. Indentation uses spaces. Flat page components are legal. A property at a deeper indentation belongs to its closest enclosing component; otherwise it belongs to the active page. A component may explicitly bind to an already declared page with `PAGE id` in the component instruction. Nested instructions follow that component.
- Page-level properties are background, foreground and alignment. They are distinct from component properties.
- `HEADER RED TOP` and `HEADER BACKGROUND COLOR RED POSITION TOP` resolve to the same typed representation.
- Bare recognized colors set background except inside TEXT, where they set foreground. `COLOR RED` or `TEXT COLOR RED` explicitly sets foreground. `BACKGROUND [COLOR] RED` explicitly sets background.
- `TOP` / `BOTTOM` reorder HEADER or FOOTER relative to siblings. `FIXED TOP` / `FIXED BOTTOM` pin to the viewport; fixed overlap compensation is not in v0.1.
- `[ALIGN] LEFT|CENTER|RIGHT` sets text alignment. `[SIZE] SMALL|MEDIUM|LARGE` sets font size. `HEIGHT` / `WIDTH` accept integer 1–4096, optionally followed by PX.
- Container `TEXT "value"` on a nested line introduces a child; inline TEXT with a quoted string labels the component. In TEXT and BUTTON leaf scopes, TEXT with a quoted string declares the label. A TEXT or BUTTON component requires quoted text.
- `CLICK OPEN PAGE id` is supported on BUTTON only. Destinations must exist in the same program; forward navigation references are allowed.
- Duplicate property assignments, missing/ambiguous values, unsupported context, unknown commands, unknown navigation targets and unsafe nesting are errors with source line numbers. Unimplemented English words cannot silently become executable.

## 3. Execution

The compiler translates tokens to typed page/component/name/property structures (IR). The first backend creates one self-contained HTML document containing all declared pages, CSS styling and a small JavaScript hash navigation runtime. Text and identifiers are HTML-escaped; arbitrary code from the source is not executed. Default styling and a few contextual shorthands are specified by the language engine.

The CPU runs the compiled Rust compiler; the generated web program runs in the browser. Alpha is not yet a direct machine-code language. No performance claim has been established.
