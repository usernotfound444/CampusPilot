use rusqlite::Connection;
use serde_json::json;

pub fn fixture() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    for sql in [
        include_str!("schema.sql"),
        include_str!("migration_2.sql"),
        include_str!("migration_3.sql"),
        include_str!("migration_4.sql"),
    ] {
        c.execute_batch(sql).unwrap();
    }
    let policy = json!({
        "attendance":{"scope":"both","subjectThreshold":75,"semesterThreshold":85,
            "typeThresholds":{"lab":90},"excused":"exclude","warningThreshold":null,
            "consequences":"","examEligibility":true,"penalties":[]},
        "grading":{"maximum":4,"method":"custom","bands":[{"label":"A","points":4,"minimum":null},
            {"label":"F","points":0,"minimum":null}],"passing":"A","creditWeighted":true,
            "failed":"zero","repeated":"latest","nonCredit":"exclude","rounding":"nearest","decimals":2}
    });
    c.execute("INSERT INTO profiles VALUES('p','Synthetic','Example','Engineering','Degree',2025,2028,'Asia/Kolkata',1)", []).unwrap();
    c.execute(
        "INSERT INTO policies(id,profile_id,version,name,body) VALUES('policy','p',1,'Example',?1)",
        [policy.to_string()],
    )
    .unwrap();
    c.execute(
        "INSERT INTO terms VALUES('t','p','policy','Term','2026','2026-01-01','2026-12-31',0,1)",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO subjects VALUES('s','t','Mathematics','M1',3,'theory','Instructor',80)",
        [],
    )
    .unwrap();
    c
}
