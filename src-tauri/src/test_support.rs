use rusqlite::Connection;
use serde_json::json;

pub fn trace(message: &str) {
    if std::env::var_os("CAMPUSPILOT_TEST_TRACE").is_some() {
        eprintln!("test trace: {message}");
    }
}

pub fn fixture() -> Connection {
    trace("open fixture");
    let c = Connection::open_in_memory().unwrap();
    for (index, statement) in include_str!("schema.sql").split(';').enumerate() {
        if !statement.trim().is_empty() {
            trace(&format!(
                "schema statement {index}: {}",
                statement.trim().lines().next().unwrap_or("")
            ));
            c.execute_batch(statement).unwrap();
        }
    }
    for sql in [
        include_str!("migration_2.sql"),
        include_str!("migration_3.sql"),
        include_str!("migration_4.sql"),
    ] {
        trace("apply fixture schema");
        c.execute_batch(sql).unwrap();
    }
    trace("insert fixture records");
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
    trace("fixture ready");
    c
}
