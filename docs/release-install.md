# Install Alpha beta candidate without Rust

Alpha version **0.16.0-beta.1** has a [public browser beta](https://alpha-studio-beta-none-dbe5.vercel.app/). The desktop builds remain unsigned CI preview artifacts, not public installers.
They do not require an AI service, API key, Cargo, or a global installer.

## Choose the package matching your computer

Only a successful job at the exact reviewed commit verifies a target.

| Computer | Candidate artifact |
|---|---|
| Windows x64 (Intel/AMD) | `alpha-0.16.0-beta.1-x86_64-pc-windows-msvc.zip` |
| Linux x64 | `alpha-0.16.0-beta.1-x86_64-unknown-linux-gnu.zip` |
| Linux ARM64 | `alpha-0.16.0-beta.1-aarch64-unknown-linux-gnu.zip` |
| Mac Apple silicon | `alpha-0.16.0-beta.1-aarch64-apple-darwin.zip` |
| Mac Intel | `alpha-0.16.0-beta.1-x86_64-apple-darwin.zip` |

Packages are built with Rust 1.89.0 from locked dependencies on standard public
GitHub runners; see the [runner specifications](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
Linux native builds link the compatible system OpenSSL 3, glibc, zlib and zstd
libraries of the build environment; additional architectures and operating
system versions are not implied. [Alpha Studio](playground.md) is the separately
verified browser-local candidate.

## Verify and extract

Use the [verified CI run](https://github.com/Shank-y/alpha/actions/runs/52096062306) for the original code commit `aab29d2c5db8ca735cbbcd0dbde1c33950cce3be` and select the release-preview artifact for your target. GitHub requires sign-in to download CI artifacts, and these expire on 2027-01-10. Prefer Studio or the versioned source release after expiration. The outer Actions download is a container
holding the ZIP and its SHA-256 sidecar. Extract the outer container.

1. Compare the ZIP's SHA-256 to the digest independently obtained from the
   trusted run. On Windows PowerShell use `Get-FileHash -Algorithm SHA256 .\alpha-....zip`.
   On macOS use `shasum -a 256 alpha-....zip`; on Linux use
   `sha256sum alpha-....zip`.
2. Extract only the verified archive into a **new** directory (Windows
   `Expand-Archive`, Finder or the system ZIP utility). Do not overwrite
   another Alpha version.
3. Open a terminal in that directory and run the matching binary; if macOS
   or Windows reports an unexpected security warning, do not bypass it.
   These test artifacts are not signed/notarized. Use source builds or the
   reviewed browser beta instead.

Optionally use Python 3.9+ and the installer from the exact same Git commit:

```sh
python scripts/install_alpha.py ARCHIVE TRUSTED_SHA256 NEW_DIRECTORY
```

The installer validates the trusted archive checksum, its complete manifest,
expected platform, entry types and every payload checksum before writing any
file. It refuses a dirty local build, an existing directory or mismatched
target. No administrator or PATH changes are needed.

## First commands

Windows PowerShell in the extracted folder:

```powershell
.\alpha.exe --version
.\alpha.exe run factorial.alpha
.\alpha.exe model run factorial.alm
.\alpha.exe execute factorial.alc
```

macOS/Linux:

```bash
./alpha --version
./alpha run factorial.alpha
./alpha model run factorial.alm
./alpha execute factorial.alc
```

All three examples print `720`. To make your first reusable module, use
`alpha module search calculator` (prefix with the executable path above),
then `alpha module create hello-world hello.alpha` and `alpha run hello.alpha`.
A calculator can be generated with `alpha module create calculator calculator.alpha`
and compiled with `alpha app build core calculator.alpha alpha_lang.wasm calculator.html`.
The generated page uses the real Alpha VM in the bundled Wasm.

The archive contains `example.alp`; its trusted inner SHA-256 is in
`release-info.json`. Install it into a new directory with
`alpha package install example.alp EXPECTED_SHA256 my-project`, then
`alpha project test my-project/alpha.project`.

## Rollback and support

Use side-by-side version directories. To roll back, run the preceding verified
binary and its matching Wasm; do not swap only one component between versions.
Uninstall by deleting only that release directory after preserving your own
programs. Any projects you create outside the installation remain untouched.

The manifest records the exact source commit, compiler version, native Rust
target and toolchain, enabled build features, and each file's digest and size.
The archive includes the project's MIT license, actual third-party license
notices and a dependency manifest. The same inputs produce the same ZIP in a
single pinned build environment; this is not proof of byte-identical binaries
across OSes or separate builds.

Read [security policy](../SECURITY.md) before using any host-enabled program.
Source and browser features are bounded and explicit, but no production
security certification or live external integration is implied.

When moving a project from v0.15, the project lock and portable package compiler
version are intentionally checked. Preserve the old lock/package and source,
review the changed compiler version, then create a new project lock in a copy
with the beta compiler and run the project tests. Do not silently overwrite your
original lock. The Core portable IR and compact formats retain their tested
compatibility; version-pinned packages must be repacked with the new compiler.
