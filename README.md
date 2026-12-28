# CampusPilot 1.0.0

CampusPilot is an offline-first academic workspace for Windows. The desktop app uses Tauri, Rust, SQLite and React.

![CampusPilot onboarding](docs/screenshots/onboarding.png)

## Development

Install Node.js, Rust stable, the Windows C++ build tools and WebView2. Run `npm ci`, then `npm run tauri -- dev`. Use `npm run build`, `npm run lint` and `cargo test --manifest-path src-tauri/Cargo.toml` for checks. Build an installer with `npm run tauri -- build`.

## Data and policies

Create a profile and review its institution policy during setup. Every semester retains a policy version. Settings can create new versions and explicitly apply them to a semester. Official grades entered by the user remain separate from predictions.

See BUILD_STATUS.md for implementation and verification limits.
