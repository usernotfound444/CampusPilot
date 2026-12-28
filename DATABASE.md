# Database

The per-user SQLite database uses foreign keys, WAL journaling and parameterized SQL. Profiles own immutable policy versions and semesters. Subjects belong to semesters and own class occurrences and grades. Typed records hold assignments, exams, topics, resources, study sessions and other academic entries.

Schema migrations 2–4 add recurring schedules, class details, revision history, reminder delivery state, settings, indexed title search and attachments. On upgrade from an older schema, CampusPilot creates a SQLite backup in the local backups directory before applying migrations. Migrations run in transactions.

Managed files live in the application data directory. Linked files retain their original paths. JSON profile backups contain managed files within the size limits and exclude linked files.
