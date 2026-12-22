CREATE TABLE users (
    id         text PRIMARY KEY,
    name       text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- published_at NULL = a draft only its author sees. public = readable without signing in.
CREATE TABLE posts (
    id           uuid PRIMARY KEY,
    author_id    text NOT NULL REFERENCES users (id),
    slug         text UNIQUE,
    title        text NOT NULL DEFAULT '',
    body         text NOT NULL DEFAULT '',
    theme        text NOT NULL DEFAULT 'halo',
    public       boolean NOT NULL DEFAULT false,
    version      integer NOT NULL DEFAULT 1,
    published_at timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    CHECK (published_at IS NULL OR slug IS NOT NULL)
);
CREATE INDEX posts_published ON posts (published_at DESC);
CREATE INDEX posts_author ON posts (author_id);

CREATE TABLE images (
    id         uuid PRIMARY KEY,
    post_id    uuid NOT NULL REFERENCES posts (id) ON DELETE CASCADE,
    mime       text NOT NULL,
    bytes      bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX images_post ON images (post_id);
