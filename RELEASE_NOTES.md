# CampusPilot 1.1.0

This Windows x64 prerelease expands the local academic workspace with recurring scheduling, calendar, assessments, assignments, exams, study planning and history, learning resources, flashcards, labs, goals, analytics, search and backup restoration.

Institution-specific policies remain versioned per semester. Changing a historical semester’s policy requires confirmation. Forecasts and official entered results remain separate.

The installer contains an optimized release build. Windows reminders use an opt-in per-user scheduled task. Windows notification settings and power state can affect delivery. The installer is unsigned and Windows SmartScreen may warn about the publisher.

See the published SHA-256 checksums and [build status](BUILD_STATUS.md) for verification results and remaining limitations. Existing data is preserved during additive migrations, with a database backup created before upgrading an older schema.

## Windows notification compatibility

Native notifications use current Windows bindings. CI checks the release executable for incorrect synchronization imports.
