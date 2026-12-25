# Contributing

Comments on the design are welcome in issues. Report security problems privately;
see [SECURITY.md](SECURITY.md).

**Code from outside isn't accepted yet.** The apps ship through the App Store, and
other people's AGPL code there needs an extra permission. That rule has to be
written first.

## Checks

```sh
npm ci --ignore-scripts --no-fund --no-audit
npm run lint:markdown
```

- Follow the names and layout in [docs/conventions.md](docs/conventions.md).
- Title changes in conventional-commit form, such as `feat(store): …` or `docs: …`.
- Add changes that affect apps under `Unreleased` in [CHANGELOG.md](CHANGELOG.md).
