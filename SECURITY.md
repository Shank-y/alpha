# Alpha security policy

Alpha's current release candidate is a **public-beta candidate**, not a published release or certified isolation
system or a production authentication service. Only use fictional or
non-sensitive data when trying pre-release builds.

## What is in scope

| Surface | Permission and isolation boundary | Limitations |
|---|---|---|
| Pure Core source/model/bytecode | No host granted by default; checked compiler, bytecode verifier, metered VM | Limits reduce abuse but are not a proof against every compiler or runtime fault. |
| Browser-local programs | Wasm receives no native host, with app view schema and typed style validation | Studio uses a bounded worker and sandboxed preview; public hosting still requires review. Do not run arbitrary Alpha code on a network server. |
| Generated app browser APIs | Explicit same-origin method/path grants; no inherited cookies; session generations prevent stale protected results from reaching a new identity | Client controls are not authorization; verify every request on the server. Aborting a browser request does not revoke a committed server action. |
| Native host operations | Explicit trusted operator policies, exact aliases, bounded I/O, default deny; no implicit shell or secrets in Alpha source | Policy directory, approved files and executables must remain trusted and not writable by hostile local users. Path checks are not a race-proof OS sandbox. A trusted executable can itself have OS/network access, including descendants. |
| Local server | Loopback-only bind, typed route checks, explicit roles, bounded requests, Argon2id password hashing, hashed/expiring sessions | Public operations require reviewed TLS ingress, operator-managed authentication, DB authorization, durable storage and appropriate shared rate controls. Current login throttle is per process. |
| Provider integrations | Explicit configured HTTPS origin/path, scoped credentials, no redirect following; literal/JSON credential echoes rejected | Provider adapters are fixture-tested. Use trusted endpoints: arbitrary encodings or intentional disclosure cannot be reliably detected. Actual live accounts, OAuth/MFA/payment/mail and provider policies need independent configuration, security review and testing. |

The beta playground has **no default credentials** and must not expose the native
host, process execution, privileged browser access or arbitrary server execution.
An app generated from a module is scoped prototype code; the module catalog does
not certify it for production finance, medical or other critical workloads.

## Release checks

The candidate must pass the repository's locked test/build, browser and
dependency-advisory gates. RustSec checks are a point-in-time scan, not a
guarantee of zero vulnerabilities. Consult
[release dependency triage](docs/release-dependency-triage.md) for disclosed
maintenance risks and [release gates](docs/public-beta-release.md) for evidence.

## Reporting a security issue

Use GitHub's private vulnerability reporting if available for this repository;
otherwise contact the maintainer privately through your established channel.
Do not post real credentials, personal data, private source, or details that
permit immediate exploitation in a public issue. Include the candidate commit,
affected feature/platform, a minimal fictional reproduction and expected versus
observed behavior. The maintainer can coordinate a fix before public disclosure.

No bounty, response-time guarantee, or production support promise is implied.
