-- origa#3165, owner's decision 2027-01-01: codes, access tokens, refresh
-- chains and PAR handles live in Postgres, not in the process memory.
-- The record itself is sealed (AES-256-GCM under SECRET_KEY): a leaked
-- dump must not hand over live tokens, and neither must the key: the key
-- column is the SHA-256 of the secret. The lookup columns stay plain, they
-- carry no secret, so cascades and the expiry sweep run in SQL.
ALTER TABLE oauth_record
    ADD COLUMN sealed    BYTEA,
    ADD COLUMN client_id TEXT,
    ADD COLUMN subject   TEXT,
    ADD COLUMN family_id TEXT;
CREATE INDEX oauth_record_family_idx ON oauth_record(kind, family_id)
    WHERE family_id IS NOT NULL;
CREATE INDEX oauth_record_owner_idx ON oauth_record(client_id, subject)
    WHERE client_id IS NOT NULL;
