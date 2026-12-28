# Architecture

The React interface invokes typed Tauri commands. Rust validates writes and computes attendance and GPA using SQLite-backed policy versions. The database lives in the operating system’s per-user application data directory. Core operations require no network access.

The policy module contains pure calculation functions. The store module manages transactions and schema initialization. The calculation commands resolve the policy associated with a semester.
