# AGENTS.md

Guidelines for AI agents working in the `takolisp` repository.

## Unit Tests

- Run the full test suite:
  ```bash
  cargo test
  ```
- Run a specific test or module by name:
  ```bash
  cargo test <test_name_or_module>
  ```
- Verify benchmark targets still compile:
  ```bash
  cargo bench --no-run
  ```

Ensure `cargo test` passes before finishing. Temporary tests written while debugging or verifying a change are welcome, but prune them before finishing unless they add lasting regression value.

### Test Design & Naming

- Test behaviors, not methods; each test should verify a single behavior.
- Prefer testing at the highest practical level (e.g., VM/public API). Don't duplicate coverage with lower-level unit tests unless isolating a subtle invariant or edge case that's hard to trigger from above.
- Only keep tests that guard against realistic, non-obvious regressions. Skip trivial getters/constructors, thin wrappers, static `Display` strings, and re-testing shared validation (like arity checks) on every caller.
- Use the `<scenario>_<expectation>` naming scheme.

## Formatting & Linting

CI enforces formatting and strict Clippy lints:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
```
