# Architecture

The React desktop interface invokes Rust commands through Tauri. Rust validates writes, resolves institutional policy versions and calculates attendance and GPA. SQLite stores local records. Core workflows work offline.

The policy module contains pure calculation functions. The store initializes and migrates the database. Feature modules manage recurring classes, planning, exchange, resources and backups. The Windows reminder worker runs through an opt-in per-user scheduled task and uses the same database.

The analytics charts load on demand. Search indexes record titles and subject codes locally. The installer includes the optimized application and requires WebView2.
