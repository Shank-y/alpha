# Stockroom hardening — developer preview

These changes close the first app's identified gaps without claiming general
production security or a hosted release.

## Credentials and persistent sessions

A trusted server config identity selects exactly one bearer_env (legacy
explicit service credential) or password_hash_env (operator-managed user
password verifier). Generate a verifier with alpha server hash-password
(reads password from standard input, prints only its salted Argon2id PHC
hash). Use an approved password manager and secret store; never commit
passwords, hash files, tokens, or production data. Parameters are fixed to
19 MiB, two iterations, and one lane, as recommended by the
[OWASP password storage guidance](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html).
POST /session/password accepts a bounded exact JSON {user,password} object,
verifies known and unknown accounts with the same KDF, limits attempts per
account and globally, and issues a random short-lived opaque token. Only
explicit authenticated endpoints receive it; browser stores it in memory.
Legacy bearer sessions remain compatible. DELETE /session revokes the
token. Roles are enforced on the server, not only by hiding buttons.

Optional sessions.database names an existing relative SQLite file; optional
sessions.postgres_url_env uses a separate TLS PostgreSQL pool and precreated
alpha_sessions_v1 table. Select only one. Session stores save SHA-256 token
hashes, expiry, account ID and a verifier fingerprint; no raw bearer token.
Changed verifiers invalidate old sessions. Shared PostgreSQL supports multiple
server processes, with bounded session creation transactions and checks on
each request. The local rate limiter does not coordinate across processes;
a production environment needs TLS ingress, distributed throttling, account
enrollment/reset/MFA, logging/security review and secret rotation.

## File downloads

A trusted server POST route with roles may declare download format and safe
filename, e.g. {"format":"xlsx","filename":"stock-report.xlsx"}. Successful
handler result has body {"sheet":"Stock","rows":[["SKU","Qty"],["A",9]]};
the generic encoder creates workbook bytes without arbitrary disk paths.
Formats xlsx, pdf (bounded plain printable ASCII text), csv (scalar rows with
formula injection protection), text are supported. No HTML or script
downloads; content-disposition attachment, no-store and nosniff. File bytes
are bounded to 2 MiB. Authenticated browser endpoint aliases explicitly opt
into download with the same format. Browser verifies MIME and attachment
filename, downloads a Blob, returns only {filename,bytes} to Alpha. No
persistent server file needed; repeated download is safe.

## Cloud compatibility

Named PostgreSQL transaction grants use the same HOST_DB_TRANSACTION
operation as local SQLite and preserve expected-row rollback semantics.
Both stock and session DBs are external with TLS verification by default.
The real local CI service exercises two separate server instances, stock
atomicity, duplicate rollback and revocation across instances. The supplied
container bundles the actual Alpha VM/backend, generated Wasm frontend, and
generic reverse proxy; it expects managed TLS ingress and a new independent
database, not local SQLite on ephemeral storage. No public deployment has
been performed. Vercel's Hobby/serverless path requires compatible container
support or separate reviewed function adapter and durable storage.

## Supabase and Firebase

See [cloud adapters](../examples/integrations/README.md) for permissioned data
REST recipes. Unit tests verify exact allowed hosts, credential header
selection and rejected malicious hosts/paths/keys. Real service account
integration and token acquisition are not claimed without a dedicated test
project and explicit credentials; do not use existing company databases.
