# Security

The blog is open to the internet. Anyone may read public posts; members' posts, drafts and all
writing need a sign-in.

## Trust boundaries

- **Sign-in** belongs to the OpenID Connect provider in `OIDC_ISSUER`. Whoever it lets in to this
  client is a member, so the provider decides whether that includes guests. The flow uses PKCE, a
  nonce and a state bound to the browser. The server refuses to start without a provider, unless
  `DEV_AUTH=1` on a loopback address.
- **Sessions** are in the database, stored hashed; the signed cookie that opens one is HTTP-only,
  SameSite=Lax and Secure. One lasts 7 days, and signing out ends it.
- **Who may read a post** is one SQL predicate (`readable!` in `backend/src/posts.rs`), used for
  posts, images and link previews. Only an author's own posts can be edited.
- **Markdown** is untrusted. It's sanitized on the server, and a content security policy blocks
  foreign scripts and images.
- **Connected apps** get tokens from the blog's own OAuth server, after the member allows them on
  `/connect/allow`. Codes go only to loopback addresses, claude.ai and claude.com. Tokens are stored
  hashed; a connection lasts 7 days or until it's disconnected.

## Secrets

`SESSION_KEY`, `OIDC_CLIENT_SECRET` and `DATABASE_URL` come from the environment. Changing
`SESSION_KEY` signs everyone out.

## Accepted risks

- Someone the provider no longer lets in keeps their session for up to 7 days, and an app
  they connect meanwhile for 7 days more. Deleting their rows from `sessions` and `connections`
  ends both at once.
- Request rates are limited by the reverse proxy and not by the app.

## Reporting

Use GitHub's private vulnerability reporting on this repository.
