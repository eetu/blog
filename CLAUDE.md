# blog: repo overview

Rust axum backend serving a SvelteKit SPA, with posts and images in Postgres. Repo owner on GitHub:
`eetu`.

```text
backend/      axum API, Markdown rendering, SPA serving; migrations/ run at boot
frontend/     SvelteKit 3 SPA (config in vite.config.ts, `#lib/` imports)
integration/  runs the backend binary against a database per test
scripts/      local Postgres, e2e server
```

## Conventions

- **Who may read a post** is one SQL predicate, `readable!` in `backend/src/posts.rs`. Lists, posts,
  images and link previews all use it. A post someone may not read is a 404, never a 403.
- **Images are in Postgres** because the platform backs that up and not app volumes.
- **Markdown is rendered and sanitized only in `backend/src/markdown.rs`**, for the preview too. The
  frontend puts that HTML on the page as is. Images load only from `/api/images/`.
- **A slug is set at the first publish and never changes.** Saves carry the version they started
  from; a stale one is a 409.
- **An open editor polls the post's version** and takes over a newer text (`follow` in
  `editor.svelte.ts`). Unsaved text is never replaced: it becomes a conflict.
- **Drafts save themselves; a published post changes only on "save".** Who can read it is a separate
  action, applied at once after a question, and never carries unsaved text (`editor.svelte.ts`).
- **The API and the MCP tools share `open_draft`, `own_post` and `save` in `posts.rs`**, so the rules
  for a post are the same in both. `mcp.rs` only words them for a model.
- **The blog is its own OAuth server** (`oauth.rs`), because identity providers rarely let an app
  register itself. `/mcp` takes only the tokens it issues, never the session cookie. Tokens are
  stored hashed. A `client_id` is the app's name and callbacks in base64, so registering stores nothing;
  callbacks may only be on loopback or claude.ai/claude.com.
- **`BLOG_ORIGIN`** is the address people open. Tokens, link previews and upload links are made
  from it, and `/mcp` refuses other hosts.
- **Link previews** (`spa.rs`, `cards.rs`): only a public post shows its title, text and card. Any
  other address looks like the front page, so a preview never tells that a post exists.
- **Themes** are defined in `frontend/src/lib/themes.ts`. After a change run `yarn themes`, which
  writes `themes.css` and `backend/src/themes.json`. Tests check the contrast and that all agree.
- `frontend/src/lib/styles/halo.css` is a verbatim copy from the halo-design skill. Fonts are bundled.

## Working on this repo

`just dev`: frontend :5173, backend :3010, Postgres :5439. The browser tests use :3011.

`DEV_AUTH=1` signs anyone in under any name, on loopback only (`config.rs`). Without it the server
needs an OpenID Connect provider (`provider.rs`) and starts with nothing less. A person is the
provider's `sub`, which some providers make per client: a new client registration is new people.

`just release X.Y.Z` opens the release pull request. Once green, CI's Ship job merges and tags it,
and `release.yaml` builds the image.
