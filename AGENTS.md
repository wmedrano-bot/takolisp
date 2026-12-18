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

When adding or modifying functionality, add or update unit tests in the corresponding module and ensure `cargo test` passes before finishing.

### Test Design & Naming

- Test behaviors, not methods.
- Each unit test should test a single behavior.
- Use the `<scenario>_<expectation>` naming scheme.

## Formatting & Linting

CI enforces formatting and strict Clippy lints:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
```
