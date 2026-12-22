# captain's blog

A blog for a group of people who share a sign-in. Posts are written in Markdown and readable by
anyone who can sign in; a choice on each post opens it to everyone. Authors pick the colours of each
post, and can write from a coding agent as well as in the browser.

People sign in with an OpenID Connect provider, such as Microsoft Entra ID.

## Run it

Needs Rust, Node 26, [just](https://just.systems), [bacon](https://dystroy.org/bacon/) and
[Postgres.app](https://postgresapp.com).

```sh
just install
just dev
```

Then open <http://localhost:5173>. Any name signs in there. The database lives in `.pg/`, apart from any other Postgres on
the machine.

`just test` runs the unit and integration tests, `just test-e2e` the browser tests (in Chrome), and
`just lint` the linters.

## Write with an LLM

The blog is a remote MCP server at `/mcp`. With it an agent can list, read, draft and edit its
person's own posts, change who can read them, and upload images. The page `/connect`, in the
profile menu, has the commands for Claude Code and OpenCode, and lists the connected apps.

Connecting opens the blog in the browser, where the person signs in as usual and presses allow. A
connection lasts 30 days, or until it's disconnected on that page.

## Host it

Each release has an image for `linux/amd64`, `ghcr.io/eetu/blog:<version>`, which listens on port
3010. It needs Postgres and these variables:

| Variable             | Value                                                                 |
| -------------------- | --------------------------------------------------------------------- |
| `BLOG_ORIGIN`        | The address people open, such as `https://blog.example.org`           |
| `DATABASE_URL`       | The Postgres database; its tables are created at the first start      |
| `OIDC_ISSUER`        | The provider, such as `https://login.microsoftonline.com/<tenant>/v2.0` |
| `OIDC_CLIENT_ID`     | The blog's client ID there                                            |
| `OIDC_CLIENT_SECRET` | And its secret                                                        |
| `SESSION_KEY`        | A long random value, from `openssl rand -hex 64`                      |

Register `<BLOG_ORIGIN>/auth/callback` as the redirect address at the provider.

## Colour themes

The default is the halo design. The others are plates 126, 155, 273, 307 and 348 of Sanzo Wada's
_A Dictionary of Color Combinations_ (1933). The colour data comes from
[colorcombinations.org](https://colorcombinations.org/) under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with lightness and chroma adjusted for
reading on a screen.
