-- An allowed MCP client between the click and its first token: single use, minutes long.
CREATE TABLE connection_codes (
    code_hash    bytea PRIMARY KEY,
    user_id      text NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    client_id    text NOT NULL,
    client_name  text NOT NULL,
    redirect_uri text NOT NULL,
    challenge    text NOT NULL,
    expires_at   timestamptz NOT NULL
);

-- A client that may edit as this user until expires_at. Tokens are kept as SHA-256 hashes.
CREATE TABLE connections (
    id                 uuid PRIMARY KEY,
    user_id            text NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    client_id          text NOT NULL,
    client_name        text NOT NULL,
    access_hash        bytea NOT NULL UNIQUE,
    access_expires_at  timestamptz NOT NULL,
    refresh_hash       bytea NOT NULL UNIQUE,
    spent_refresh_hash bytea,
    refreshed_at       timestamptz NOT NULL DEFAULT now(),
    expires_at         timestamptz NOT NULL,
    created_at         timestamptz NOT NULL DEFAULT now(),
    last_used_at       timestamptz
);
CREATE INDEX connections_user ON connections (user_id);
CREATE INDEX connections_spent ON connections (spent_refresh_hash);
