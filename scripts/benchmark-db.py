"""Measure representative queries on synthetic SQLite data. No student data is read."""
import json
import sqlite3
import statistics
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SQL = ROOT / "src-tauri" / "src"
db = sqlite3.connect(":memory:")
for name in ("schema.sql", "migration_2.sql", "migration_3.sql", "migration_4.sql"):
    db.executescript((SQL / name).read_text(encoding="utf-8"))
db.execute("INSERT INTO profiles VALUES('p','Synthetic','Example','Engineering','Degree',2025,2028,'UTC',1)")
db.execute("INSERT INTO policies(id,profile_id,version,name,body) VALUES('policy','p',1,'Example','{}')")
db.execute("INSERT INTO terms VALUES('t','p','policy','Term','2026','2026-01-01','2026-12-31',0,1)")
db.executemany("INSERT INTO subjects VALUES(?, 't', ?, ?, 3, 'theory', '', NULL)",
               [(f"s{i}", f"Subject {i}", f"C{i}") for i in range(100)])
db.executemany("INSERT INTO occurrences VALUES(?,?,?,?,?,?,?)",
               ((f"o{s}-{i}", f"s{s}", str(i), f"2026-{i%12+1:02}-{i%28+1:02}", "09:00",
                 "lecture", "present" if i % 5 else "absent")
                for s in range(100) for i in range(1000)))
db.executemany("INSERT INTO records VALUES(?,?,?,?,'note',?,?,?)",
               ((f"r{i}", "p", "t", f"s{i%100}", f"Example note {i}", "{}", "2026-01-05")
                for i in range(20000)))
db.commit()
queries = {
    "subject attendance, 1,000 rows": ("SELECT status FROM occurrences WHERE subject_id=?", ("s42",)),
    "calendar date": ("SELECT * FROM occurrences WHERE date=?", ("2026-01-05",)),
    "indexed title search": ("SELECT id,title FROM search_index WHERE search_index MATCH ? AND profile_id=? ORDER BY rank LIMIT 100", ('"Example"*', "p")),
    "profile records": ("SELECT * FROM records WHERE profile_id=? AND kind=? ORDER BY date", ("p", "note")),
}
results = {}
for label, (sql, args) in queries.items():
    times = []
    for _ in range(30):
        start = time.perf_counter()
        rows = db.execute(sql, args).fetchall()
        times.append((time.perf_counter()-start)*1000)
    results[label] = {"rows": len(rows), "median_ms": round(statistics.median(times), 3),
                      "max_ms": round(max(times), 3),
                      "plan": [r[3] for r in db.execute("EXPLAIN QUERY PLAN "+sql, args)]}
print(json.dumps({"sqlite_version": sqlite3.sqlite_version, "storage": "in-memory",
                  "occurrences": 100000, "records": 20000, "iterations": 30,
                  "queries": results}, indent=2))
