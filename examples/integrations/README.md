# Cloud service adapters (developer preview)

The same Alpha host_extension_call operation is permission-scoped to the exact
caller-approved alias, HTTPS URL and method. Configure your **own fictional
test project**; do not run this example with the placeholder host.

- Supabase Data REST: the policy requires a modern publishable key on the
  apikey header, optionally a user JWT on Authorization. Elevated
  secret keys are intentionally rejected. Configure Row Level Security (RLS).
  Persistent relational data can also use Alpha's TLS-verified PostgreSQL
  adapter with named prepared statements and transactions.
- Firebase: the policy requires an exact Cloud Firestore REST document URL
  and a caller-managed Firebase ID token (subject to Security Rules), or a
  separately authorized OAuth token (subject to IAM).
- Tokens and keys come from environment aliases and are not returned to
  Alpha. Only service-specific approved hosts/paths are accepted, no
  credentials in URLs, no redirects or arbitrary dynamic endpoints.
- Access-token acquisition/refresh, user sign-up, password reset, MFA,
  Firestore transactions and production IAM/RLS review are outside this
  preview. The current samples exercise bounded JSON GET/POST; no live
  provider credentials or accounts were accessed during tests.

Official references: [Supabase API keys](https://supabase.com/docs/guides/getting-started/api-keys),
[Firestore REST](https://firebase.google.com/docs/firestore/use-rest-api).

Copy the example policy, replace only explicit fictional project endpoints
and configure the environment via your own secret manager. Then use:
    alpha run examples/integrations/cloud-services.alpha --input supabase --host-policy YOUR_POLICY
Use firebase to select the other granted provider. No automatic network
request happens on compiler check.
