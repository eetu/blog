# Changelog

The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-23

### Added

- An open editor shows changes a coding agent or another tab saves, within a few seconds. With
  unsaved text, it asks which version to keep.
- A post you come back to shows its latest text without a reload.

### Changed

- Signing in lasts 7 days instead of 30, and so does a coding agent's connection. Everyone signs
  in again once after this update.

### Fixed

- The `#` link beside a heading no longer covers the heading's last letters.

### Security

- Signing out ends the session itself, so a copy of its cookie stops working too.
- Link preview pictures are drawn once and kept, so repeated requests cost little.

## [0.1.0] - 2026-12-22

### Added

- Posts in Markdown with images, tables, footnotes and highlighted code, in one of six colour
  themes. Drafts save themselves.
- Each post is for members only or public. A public post has its own link preview.
- Sign-in with any OpenID Connect provider.
- An MCP server for drafting and editing posts from a coding agent.

[Unreleased]: https://github.com/eetu/blog/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/eetu/blog/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/eetu/blog/releases/tag/v0.1.0
