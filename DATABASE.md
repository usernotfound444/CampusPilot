# Database

SQLite uses foreign keys, WAL journaling, parameterized statements and unique class occurrence keys. Profiles own policy versions and semesters. Subjects belong to semesters and own occurrences and grades. Supplemental academic records use a typed kind and JSON body.

Schema version 1 is initialized on startup. Back up data before applying future schema changes.
