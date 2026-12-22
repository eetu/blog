-- A browser signed in until expires_at. The cookie's token is kept as a SHA-256 hash.
CREATE TABLE sessions (
    token_hash bytea PRIMARY KEY,
    user_id    text NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL
);

UPDATE connections SET expires_at = least(expires_at, now() + interval '7 days');
