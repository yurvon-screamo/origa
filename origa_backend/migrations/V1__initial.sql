-- origa_backend schema (task origa#3165). Learning data stays in TrailBase;
-- Postgres carries the account sessions, the OAuth authorization server and
-- the audit log.

-- One row per TrailBase user; the TrailBase user id is the account and the
-- OAuth subject. TrailBase already matches a login by (provider, provider
-- user id) and keeps one provider per user, so the backend keeps no identity
-- table of its own. The tokens are the session
-- the backend uses to read and write learning data on the user's behalf.
CREATE TABLE trailbase_user (
    trailbase_id   TEXT PRIMARY KEY,
    provider       TEXT NOT NULL,
    email          TEXT,
    email_verified BOOLEAN NOT NULL,
    access_token   BYTEA NOT NULL,
    refresh_token  BYTEA NOT NULL,
    -- Epoch seconds; simple integers, no timestamp arithmetic in SQL.
    access_expires_at  BIGINT NOT NULL,
    refresh_expires_at BIGINT NOT NULL,
    created_at     BIGINT NOT NULL,
    updated_at     BIGINT NOT NULL
);
-- oauth-as Storage records as JSONB: the library owns the shapes.
CREATE TABLE oauth_client (
    client_id  TEXT PRIMARY KEY,
    record     JSONB NOT NULL,
    expires_at TIMESTAMPTZ
);
CREATE TABLE oauth_record (
    kind        TEXT NOT NULL,
    key         TEXT NOT NULL,
    record      JSONB NOT NULL,
    expires_at  TIMESTAMPTZ,
    PRIMARY KEY (kind, key)
);
CREATE INDEX oauth_record_expiry_idx ON oauth_record(expires_at);

CREATE TABLE audit_log (
    id          BIGSERIAL PRIMARY KEY,
    at          TIMESTAMPTZ NOT NULL,
    trailbase_id TEXT,
    client_id   TEXT,
    event       TEXT NOT NULL,
    detail      JSONB
);
CREATE INDEX audit_log_account_idx ON audit_log(trailbase_id, at);
