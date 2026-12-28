# Verification

Run `npm test`, `npm run lint`, `npm run build`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check` and `cargo test --locked --manifest-path src-tauri/Cargo.toml`.

For the Windows desktop smoke test, first build the release installer, then run `node scripts/desktop-smoke.mjs` from the repository root. It launches the optimized executable with a separate synthetic data directory under `.tools`, exercises navigation and records, registers a uniquely named test task, runs it with the window closed, verifies backup restoration and cleans up the task. It uses Node.js 22 or later, Python and Windows Task Scheduler. The script captures the synthetic overview screenshot in `docs/screenshots`. The local test data stays under the ignored `.tools` directory.

Run `python scripts/benchmark-db.py` for an in-memory SQLite benchmark using synthetic data and query plans. The Python SQLite version and in-memory storage differ from the packaged application’s SQLite and disk behavior. Recorded measurements and remaining verification limits are in [BUILD_STATUS.md](BUILD_STATUS.md).
