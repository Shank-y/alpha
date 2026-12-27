# Your first 10 minutes with Alpha

Alpha is a programming language, not a chatbot. Its compiler understands a
defined, readable grammar and a compact AI format. No Alpha account or AI
API key is needed. The 0.16.0-beta.1 candidate is not a public production
release; use sample data only.

## Choose your route

- **Just want to try code:** Alpha Studio runs the real compiler in a browser.
  The candidate is not hosted publicly. If you have the reviewed Studio
  artifact, extract its files into a new folder and serve that folder with
  `python -m http.server --bind 127.0.0.1 8080`, then open
  `http://127.0.0.1:8080`. Follow [Studio setup](playground.md) for source
  builds. No native host, external API or account access is available in Studio.
- **Want to build locally or use an AI coding assistant:** choose a verified
  [desktop package](release-install.md) or build from source. A package runs
  without Rust; the source checkout requires Git and Rust 1.89 or newer.
  Record the tested commit. Do not download from unreviewed branches.
- **Want to try on a phone:** use the Code, Modules and Results sections in the reviewed browser preview
  when available. Mobile viewport/touch tests are not physical phone tests;
  a ZIP alone is not a mobile installation.

## Try your first program

In Studio, open the default example and press **Run program**. You should see
`Hello, Alpha!` and `10`. Select **Input and math**, type `21` into Program
inputs, and run again to get `42`. Select **Convert format** and run again:
the answer stays the same, because both formats use the same virtual machine.

For an installed desktop executable, open a terminal in its folder. On
Windows replace every `./alpha` below with `.\alpha.exe`. Keep a copy of
your own programs outside the installation directory.

```sh
./alpha --version
./alpha run factorial.alpha
./alpha model run factorial.alm
./alpha execute factorial.alc
```

Each factorial command prints `720`. To write your own program, save this
as `first.alpha` using a plain-text editor:

```text
Program "First calculation"
Show integer(input()) times 2
```

```sh
./alpha check first.alpha
./alpha run first.alpha --input 21
./alpha model import first.alpha first.alm
./alpha model run first.alm --input 21
```

Both runs print `42`. If validation fails, read the diagnostic and correct
the reported line. Alpha does not interpret an arbitrary English paragraph as
code.

## Build a calculator rather than rewriting one

In Studio, search **calculator** in Module library, choose **Basic calculator**,
set an app title and theme, and generate into the editor. Save any code you
want to keep first: generation replaces the current editor. Then choose
**Build & preview**. In the resulting app, enter 8.5 and 2, choose multiply,
and press Run. The result should be 17. Use **Download HTML** to export the
checked app, or **Download source** to save the Alpha program.

From the installed CLI, the equivalent workflow is:

```sh
./alpha module search calculator
./alpha module inspect MODULE.CALCULATOR
./alpha module create calculator my-calculator.alpha --title "My calculator" --theme dark
./alpha app check core my-calculator.alpha
./alpha app build core my-calculator.alpha alpha_lang.wasm my-calculator.html
```

Open the generated HTML in a browser. The math and app behavior come from
checked Alpha code, not AI-generated JavaScript. The static HTML adapter and
Wasm runtime are generated automatically. Native-host and multi-file project
modules have different requirements: inspect them before using them.

## Let a coding AI find its way

A tool-enabled AI can start with this same guide and [AGENTS.md](../AGENTS.md).
It needs permission to read the candidate source and run its compiler, not
your production credentials. Give it a specific small task, then tell it to:

1. Run `alpha ai guide` and `alpha ai search "calculator" --limit 4`.
2. Inspect the selected exact address with `alpha ai inspect ADDRESS`;
   inspect any module's configuration with `alpha module inspect ADDRESS`.
3. Generate or write Alpha code. Use `alpha ai validate core FILE` (or
   `model` for compact source) before running. For an app, also run
   `alpha app check core FILE`.
4. Fix actual diagnostics, repeat the same tests, and show the resulting
   program and outputs. Do not silently replace Alpha with another language.

Here `alpha` refers to your installed binary (use its full executable path)
or `cargo run --locked --` in the source checkout. The stable addresses
are Alpha's, not an AI provider's token IDs. Alpha doesn't include a hosted
AI model. A chat-only AI may suggest source but cannot verify its execution.

## Give meaningful feedback

Send the maintainer a short report or open an [issue](https://github.com/Shank-y/alpha/issues)
with this checklist:

- Candidate commit / version, operating system, browser or AI model (if used)
- What you tried, the smallest non-private sample and the command
- Expected result vs actual result, complete diagnostic and retries
- Did you find the operation or module easily? What was missing?
- If usage numbers are available, include how they were measured

Never include real passwords, API keys or private files. Follow the
[security policy](../SECURITY.md) for vulnerabilities, rather than posting
an exploit detail or secrets in a public issue. Alpha's [scope and limits](release-support.md)
are separate from its future roadmap. AI token savings remain unmeasured.
