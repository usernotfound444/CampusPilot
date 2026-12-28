"""Create a synthetic version-1 database in a new desktop QA directory."""
import json
import sqlite3
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
dest = Path(sys.argv[1]).resolve()
if dest.parent != (root / ".tools").resolve() or not dest.name.startswith("desktop-qa-"):
    raise ValueError("Expected an isolated desktop QA directory")
db_path = dest / "campuspilot.db"
if db_path.exists():
    raise FileExistsError(db_path)
db = sqlite3.connect(db_path)
db.executescript((root / "src-tauri/src/schema.sql").read_text(encoding="utf-8"))
policy = {
    "attendance": {"scope":"subject","subjectThreshold":75,"semesterThreshold":None,
                   "typeThresholds":{},"excused":"exclude","warningThreshold":None,
                   "consequences":"","examEligibility":True,"penalties":[]},
    "grading": {"maximum":4,"method":"custom","bands":[{"label":"A","points":4,"minimum":None},
                {"label":"F","points":0,"minimum":None}],"passing":"A","creditWeighted":True,
                "failed":"zero","repeated":"latest","nonCredit":"exclude","rounding":"nearest","decimals":2}
}
db.execute("INSERT INTO profiles VALUES('legacy-p','Synthetic legacy','Example','Engineering','Degree',2025,2028,'UTC',1)")
db.execute("INSERT INTO policies(id,profile_id,version,name,body) VALUES('legacy-policy','legacy-p',1,'Legacy',?)",
           (json.dumps(policy),))
db.execute("INSERT INTO terms VALUES('legacy-t','legacy-p','legacy-policy','Legacy term','2026','2026-01-01','2026-12-31',0,0)")
db.execute("INSERT INTO subjects VALUES('legacy-s','legacy-t','Legacy subject','L1',3,'theory','',NULL)")
db.execute("INSERT INTO occurrences VALUES('legacy-o','legacy-s','key','2026-01-05','09:00','lecture','present')")
db.commit()
db.close()
