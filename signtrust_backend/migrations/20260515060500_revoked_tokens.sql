-- B20 — JWT revocation list. We add a `jti` (JWT id) claim to every issued
-- token and check this table on each authenticated request. Logout inserts
-- the current jti; revoked_tokens are kept until their original `expires_at`.

CREATE TABLE revoked_tokens (
    jti UUID PRIMARY KEY,
    user_id UUID REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_revoked_tokens_expires_at ON revoked_tokens (expires_at);
