# Build status

CampusPilot is under development. The application includes profile setup, versioned policies, semester and subject storage, class records, attendance calculations, grade calculations, basic academic records and JSON export.

Remaining work includes comprehensive desktop smoke testing, native reminders and closed-window scheduling, full backup restoration, richer timetable and calendar views, managed resource imports, complete study planning, spaced repetition, detailed laboratory workflows, official semester result entry, broader automated coverage and release verification. The current build is not a finished 1.0 release.

See TESTING.md for commands. Policy versions remain attached to semesters until a user confirms a change.

## Verification

The Windows x64 debug installer was built successfully. The application launched and its onboarding window was captured. Seven Rust policy tests and three frontend tests passed. The frontend build and lint passed.

The installer is unsigned and uses a debug build. Installation, upgrade, uninstall, native reminder delivery, and end-to-end academic workflows remain unverified. A production release build remains outstanding.
