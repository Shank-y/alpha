-- Operator-reviewed schema for a NEW isolated database only.
CREATE TABLE IF NOT EXISTS stockroom_products (
    sku TEXT PRIMARY KEY CHECK(length(sku) BETWEEN 1 AND 20),
    name TEXT NOT NULL CHECK(length(name) BETWEEN 1 AND 80),
    qty BIGINT NOT NULL DEFAULT 0 CHECK(qty BETWEEN 0 AND 1000000),
    reorder BIGINT NOT NULL CHECK(reorder BETWEEN 0 AND 1000000)
);
CREATE TABLE IF NOT EXISTS stockroom_movements (
    ref TEXT PRIMARY KEY CHECK(length(ref) BETWEEN 1 AND 40),
    sku TEXT NOT NULL REFERENCES stockroom_products(sku),
    delta BIGINT NOT NULL CHECK(delta <> 0), actor TEXT NOT NULL,
    created TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS stockroom_movements_sku ON stockroom_movements(sku);
CREATE TABLE IF NOT EXISTS alpha_sessions_v1 (
    token BYTEA PRIMARY KEY, user_id TEXT NOT NULL, credential BYTEA NOT NULL,
    expires BIGINT NOT NULL
);
CREATE INDEX IF NOT EXISTS alpha_sessions_expiry ON alpha_sessions_v1(expires);
-- Grant only SELECT/INSERT/UPDATE/DELETE on these specific tables to the
-- separately provisioned least-privilege runtime role. Never use an admin URL.
