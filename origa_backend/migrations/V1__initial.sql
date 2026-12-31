-- origa_backend schema (task origa#3165). Learning data stays in TrailBase;
-- Postgres carries identity, the OAuth authorization server and the audit log.

CREATE TABLE account (
    id          UUID PRIMARY KEY,
    created_at  TIMESTAMPTZ NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL
);

-- One row per TrailBase user: the upstream login identity and the session
-- tokens the backend uses to read and write learning data on the user's behalf.
CREATE TABLE trailbase_user (
    trailbase_id   UUID PRIMARY KEY,
    account_id     UUID NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    email          TEXT,
    email_verified BOOLEAN NOT NULL,
    access_token   BYTEA NOT NULL,
    refresh_token  BYTEA NOT NULL,
    access_expires_at  TIMESTAMPTZ NOT NULL,
    refresh_expires_at TIMESTAMPTZ NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL,
    updated_at     TIMESTAMPTZ NOT NULL
);
CREATE INDEX trailbase_user_account_idx ON trailbase_user(account_id);

CREATE TABLE identity (
    provider     TEXT NOT NULL,
    subject      TEXT NOT NULL,
    account_id   UUID NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    email        TEXT,
    email_verified BOOLEAN NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (provider, subject)
);
CREATE INDEX identity_email_idx ON identity(email);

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
    account_id  UUID,
    client_id   TEXT,
    event       TEXT NOT NULL,
    detail      JSONB
);
CREATE INDEX audit_log_account_idx ON audit_log(account_id, at);
