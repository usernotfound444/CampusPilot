# CampusPilot 1.1.0 build status

This checklist tracks the original master specification. Implementation status describes source coverage. Verification results are recorded separately below. All examples and tests use synthetic records.

| Area | Status | Implementation and limits |
| --- | --- | --- |
| 1–2. Identity and technology | Implemented | Offline Windows desktop application using Tauri, Rust, SQLite and React. |
| 3. Onboarding and profiles | Implemented | Local profiles, explicit policy setup and separately labeled synthetic demo. |
| 4. Semesters | Implemented | Create, edit and archive terms, including future and additional terms. |
| 5. Subjects | Implemented | Credits, course details, type and attendance override. Grading tables are set per semester. |
| 6. Dashboard | Implemented | Stored metrics, configurable widgets, next class, attendance warnings, syllabus progress and quick actions. |
| 7–9. Attendance and institutional rules | Implemented | Status history, corrections, subject and semester thresholds, session types, excused handling, predictions, policy versions and configurable penalties. Estimates identify their policy. |
| 10. Timetable | Partial | Weekly and alternate-week rules, holiday exclusions, conflicts, occurrence edits, calendar views and CSV/ICS exchange. Drag-and-drop remains open. |
| 11. GPA and CGPA | Implemented | Custom scales and mappings, credit weighting, failures, repeated courses and policy versions. Official results are separate. |
| 12. Target simulator | Implemented | Required GPA, best case, feasibility, expected GPA and subject scenarios. |
| 13. Assessments | Implemented | Weighted components, pending work, validation and absolute-grade estimates where configured. |
| 14–15. Exams and assignments | Implemented | Records, countdowns, conflict warnings, preparation notes, deadlines, recurring assignments, attachments and reminders. Optional assignment Kanban remains open. |
| 16. Syllabus | Implemented | Structured topics, states, effort, importance and previewed text, Markdown and CSV import. |
| 17. Study planner | Implemented | Deterministic preview and editable sessions respecting available hours, deadlines and class conflicts. |
| 18. Study timer | Implemented | Stopwatch, countdown, Pomodoro, pause/resume, persisted timer state and completed study history. |
| 19–21. PYQs, resources and labs | Implemented | Local records, metadata, linked and managed attachments, reusable lab templates and reminders. Files remain local. |
| 22. Flashcards | Implemented | Local cards, review ratings, next review dates and revision history. |
| 23. Calendar | Implemented | Month, week, day and list views combine records and class occurrences. Recurring personal events support individual overrides. |
| 24. Reminders | Implemented and verified | Per-user Windows scheduled worker, native toast delivery, history, retry, snooze and dismissal. Delivery requires Windows notification settings and a running computer. |
| 25. Analytics | Implemented | Attendance trends, GPA history, marks, study hours, syllabus, assignments and workload charts with semester and activity-date filters. |
| 26. Goals | Partial | Stored goals and progress from records. Automated suggestions are limited. |
| 27. Search | Implemented | Indexed local metadata search across academic records. File contents are not indexed. |
| 28. Exchange | Implemented | Validated CSV/ICS import preview, column mapping, duplicate detection, printable HTML summaries and JSON backups. Recurring ICS input must be expanded first. |
| 29. Backup | Partial | Manual and scheduled local backup, validation, preview and confirmed restore into a separate profile. Optional encrypted backups remain open. External linked files are excluded. |
| 30. Interface | Implemented | Responsive dark, light and system themes, collapsible searchable navigation, and Ctrl+K record search. |
| 31–32. Privacy and storage | Implemented | Local SQLite, parameterized queries, versioned migrations, managed file boundaries and restricted desktop permissions. Data relies on Windows account protection. |
| 33-35. Performance and verification | Verified with limits | Automated tests, installed desktop workflow, native notification history, migration, recovery and synthetic measurements recorded below. |
| 36. Windows packaging | Verified | Optimized x64 NSIS installer, checksum, clean install, upgrade and uninstall tested on Windows. Unsigned. |
| 37-39. Documentation and publication | Implemented | Guides, release notes and Windows CI workflow maintained. Publication results are linked from the GitHub release. |
| 40-42. Delivery | Verified with limits | Release artifacts and verification evidence recorded below. Remaining limitations are listed explicitly. |

## Verification record

The following checks were performed on Windows x64 with synthetic academic data.

| Check | Result |
| --- | --- |
| Frontend | 10 tests passed, ESLint passed, production TypeScript and Vite build passed. |
| Rust | 25 tests passed with the locked dependencies. Tests cover 75% and 85% thresholds, scales including 4, 5, 7 and 10, policy scopes, overrides, failures, repeated courses and toast XML escaping. Rust formatting passed. Clippy completed with warnings. |
| Desktop | Optimized installed application launched independently of the development server. The workflow exercised 21 navigation destinations, onboarding, subject and semester forms, assignment, recurring timetable, examination, flashcard review and managed resource import. |
| Calculations and persistence | Attendance and grade calculations checked against synthetic records. Timer state survived restart and completed history was recorded. Legacy schema 1 migrated through schema 4 with a backup and preserved its 75% policy. |
| Reminders | A per-user scheduled task ran with the application window closed. The worker recorded successful delivery and the synthetic notification appeared in Windows notification history. The transient banner was not visually observed. |
| Backup | Scheduled backups created files. Preview and confirmed restore created a separate profile. Automated tests also verified round trips and rejection of invalid policy data. |
| Installation | Upgraded from the published 1.0.0 installer to 1.1.0 using the NSIS update flag, uninstalled, clean-installed 1.1.0 and uninstalled again. Both uninstalls removed the installed binary and registry entry. The existing application database modification time was unchanged. |
| Release build | Optimized x64 NSIS build succeeded. Windows reports the installer as unsigned. A local linker reported missing debug symbols for a system library. |

The final installed build reached the rendered window in 1,724 ms and restarted in 963 ms. The application working set was 34,258,944 bytes. The seven-process tree including WebView2 was 410,796,032 bytes. Working-set sums can count shared pages more than once. These are single observations on this machine with synthetic data.

The separate Python SQLite 3.45.1 in-memory benchmark used 100,000 occurrences and 20,000 records, with 30 iterations per query. Median times were 1.080 ms for subject attendance, 4.369 ms for a calendar date, 39.707 ms for indexed title search and 65.583 ms to fetch 20,000 profile records. These measurements do not represent packaged application disk I/O.

The Windows CI investigation found a legacy WinRT dependency binding synchronization imports to the Windows enclave runtime. The notification implementation now uses current Windows bindings. The release import table is checked in CI. See [Windows Rust issue 165915](https://github.com/rust-lang/rust/issues/165915) for the underlying toolchain behavior.

## Screenshots

Actual installed application with synthetic demo records.

- [Overview](docs/screenshots/overview-110.png)
- [Timetable](docs/screenshots/timetable-110.png)
- [Analytics](docs/screenshots/analytics-110.png)

## Remaining limitations

- Timetable drag-and-drop and the optional assignment Kanban view remain open. Editing forms and list views are available.
- Course overrides cover attendance thresholds. Grading tables are configured per semester, so course-specific grading tables remain open.
- Goal progress is calculated from records. Automated goal suggestions are limited.
- Backups are unencrypted and exclude externally linked files. Managed file and backup size limits apply. Protect the Windows account and backup files.
- Search indexes record metadata, not attachment contents. Recurring ICS imports must be expanded before import.
- The study planner uses a daily availability window and a limited planning horizon. Mixed GPA scales are not automatically converted.
- Notification delivery depends on Windows settings, sign-in and power state. Banner visibility, sleep and locked-screen delivery were not independently verified.
- The unsigned installer may trigger SmartScreen. WebView2 installation may require network access. Installation tests used a single Windows machine and a temporary install directory.
- The large-profile benchmark indicates that fetching all records can become slow. Disk and long-duration load testing remain open.
