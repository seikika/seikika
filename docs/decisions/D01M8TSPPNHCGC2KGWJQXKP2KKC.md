---
id: D01M8TSPPNHCGC2KGWJQXKP2KKC
decided: 2026-12-02T07:16:00Z
---

# The token sheet ships inside the public UI package

## Decision Outcome

`@seikika/design` keeps the Design Tokens Community Group documents. The CSS sheet that applies them ships as `@seikika/ui/tokens.css`. `@seikika/ui` is a published package. A `workspace:` dependency on the private design package makes `pnpm pack` fail, and a published tarball cannot import a package that is not on the registry.

`theme.css` imports `./tokens.css`. The site and the docs theme import `@seikika/ui/tokens.css`. The check in `@seikika/design` still fails if that sheet drifts from the token documents.

This follows [the token decision](./D01M8TRQXY3Z6QWG3SY26BZPKKE.md). The names and values are unchanged. Only the file that ships to npm moved.
