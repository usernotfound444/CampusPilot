# CampusPilot 1.1.0

CampusPilot is an offline-first Windows academic workspace built with Tauri, Rust, SQLite and React. Profiles, policies and academic records remain on the local computer.

![Synthetic demo dashboard](docs/screenshots/overview-110.png)

## Install

Download the Windows x64 NSIS installer from the [release page](https://github.com/usernotfound444/CampusPilot/releases). The installer is unsigned. Windows may display a SmartScreen warning. Verify the published SHA-256 checksum before running it. WebView2 is required and the installer can download its bootstrapper when needed.

## Use

Create a profile and review the institution’s attendance and grading rules during onboarding. Each semester retains its policy version. Settings can create new versions and apply them after explicit confirmation. Entered official results and calculated forecasts are displayed separately. The labeled demo profile contains synthetic records.

The sidebar opens attendance, grades, assessments, timetable, exams, assignments, study planning, calendar, reminders, syllabus, resources, question papers, flashcards, laboratory records, notes, goals, analytics and backup. Use Ctrl+K for local record search. Settings provides theme and dashboard options.

Windows reminders require enabling the per-user scheduled task in Reminders. They run while the user is signed in, subject to Windows notification settings and power state. Scheduled backups use the same task. See [reminder details](REMINDER_ENGINE.md).

## Development

Install Node.js 22 or later, Rust stable, Windows C++ build tools and WebView2. Run:

```powershell
npm ci
npm run tauri -- dev
npm run lint
npm test
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run tauri -- build --target x86_64-pc-windows-msvc
```

The optimized installer is written under `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis`.

## Data and recovery

The application stores data under the current Windows user’s application data directory. Manual and scheduled JSON backups include selected profile data and managed files. Linked originals remain outside the backup. Restore previews and creates a separate profile after confirmation. Backups and the database are not encrypted. Protect the Windows account and backup files accordingly. See [security](SECURITY.md) and [database](DATABASE.md).

The [build checklist](BUILD_STATUS.md) records feature coverage, verification, performance and remaining limitations. Additional details are in the [user guide](USER_GUIDE.md), [testing guide](TESTING.md) and [release notes](RELEASE_NOTES.md).
