# Contributing to Dependency Radar

Thank you for contributing to **Dependency Radar**.

## Standards

- **Language**: Keep code identifiers, UI copy, errors, docs, fixtures, commit messages, and progress receipts in **English**.
- **Privacy & safety**: Never execute scanned repositories, never add default outbound telemetry/requests, and never commit secrets, `.env` files, keys, or private lockfiles.
- **Honest verification**: Only record checks you actually ran. Do not invent test results, coverage numbers, or cross-OS build statuses.
- **Workflow ledger**: Track numbered tasks with `node tools/flow.mjs check` and keep `context/progress/NN.json` accurate.

## Local Checks Before Submitting

```bash
node tools/flow.mjs check
cargo test --workspace --offline
pnpm check:contracts
pnpm typecheck
pnpm lint:js
pnpm test:js
pnpm build:web
```

## License

By submitting a contribution, you agree that your contribution may be licensed under the project's provisional license ([Apache-2.0](LICENSE)).
