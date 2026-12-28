use crate::{
    policy::{self, GradeInput, Policy},
    store::Database,
};
use rusqlite::params;
use serde_json::{json, Value};

fn e(x: impl std::fmt::Display) -> String {
    x.to_string()
}
#[tauri::command]
pub fn calculate(db: tauri::State<Database>, term: String) -> Result<Value, String> {
    let c = db.0.lock().map_err(e)?;
    let (body,profile,complete):(String,String,bool)=c.query_row("SELECT p.body,t.profile_id,t.schedule_complete FROM terms t JOIN policies p ON p.id=t.policy_id WHERE t.id=?1",[&term],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(e)?;
    let pol: Policy = serde_json::from_str(&body).map_err(e)?;
    policy::validate(&pol)?;
    let a = &pol.attendance;
    let mut stmt = c
        .prepare("SELECT id,name,threshold FROM subjects WHERE term_id=?1")
        .map_err(e)?;
    let subjects = stmt
        .query_map([&term], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<f64>>(2)?,
            ))
        })
        .map_err(e)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(e)?;
    let mut results = Vec::new();
    let (mut total_p, mut total_h, mut total_remaining) = (0, 0, 0);
    for (id, name, override_t) in subjects {
        let mut q = c
            .prepare("SELECT kind,status,date FROM occurrences WHERE subject_id=?1")
            .map_err(e)?;
        let occurrences = q
            .query_map([&id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(e)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(e)?;
        let statuses: Vec<String> = occurrences.iter().map(|x| x.1.clone()).collect();
        let (p, h) = policy::counts(&statuses, &a.excused);
        total_p += p;
        total_h += h;
        let remaining = complete.then(|| {
            occurrences
                .iter()
                .filter(|x| {
                    x.1 == "unrecorded" && x.2 >= chrono::Local::now().date_naive().to_string()
                })
                .count() as u32
        });
        total_remaining += remaining.unwrap_or(0);
        let threshold = policy::subject_threshold(a, override_t);
        let pred = threshold
            .map(|t| policy::predict(p, h, t, remaining, None))
            .transpose()?;
        let mut types = Vec::new();
        for (kind, t) in &a.type_thresholds {
            let st = occurrences
                .iter()
                .filter(|x| &x.0 == kind)
                .map(|x| x.1.clone())
                .collect::<Vec<_>>();
            let (tp, th) = policy::counts(&st, &a.excused);
            let rem = complete.then(|| {
                occurrences
                    .iter()
                    .filter(|x| {
                        &x.0 == kind
                            && x.1 == "unrecorded"
                            && x.2 >= chrono::Local::now().date_naive().to_string()
                    })
                    .count() as u32
            });
            types.push(
                json!({"kind":kind,"threshold":t,"prediction":policy::predict(tp,th,*t,rem,None)?}),
            );
        }
        let penalty = if h == 0 {
            0.0
        } else {
            a.penalties
                .iter()
                .filter(|r| p as f64 / h as f64 * 100.0 < r.below)
                .map(|r| r.grade_points)
                .fold(0.0, f64::max)
        };
        results.push(json!({"id":id,"name":name,"threshold":threshold,"prediction":pred,"types":types,"attended":p,"conducted":h,"penalty":penalty}));
    }
    let semester = if a.scope != "subject" {
        a.semester_threshold
            .map(|t| {
                policy::predict(
                    total_p,
                    total_h,
                    t,
                    complete.then_some(total_remaining),
                    None,
                )
            })
            .transpose()?
    } else {
        None
    };
    let mut q=c.prepare("SELECT s.id,s.credits,g.grade,g.source,g.course_key FROM grades g JOIN subjects s ON s.id=g.subject_id WHERE s.term_id=?1").map_err(e)?;
    let grade_rows = q
        .query_map([&term], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .map_err(e)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(e)?;
    let mut official = Vec::new();
    let mut predicted = Vec::new();
    for (id, credits, grade, source, key) in grade_rows {
        let input = GradeInput {
            course_key: key,
            order: 0,
            credits,
            grade,
        };
        if source == "official" {
            official.push(input)
        } else {
            let penalty = results
                .iter()
                .find(|x| x["id"] == id)
                .and_then(|x| x["penalty"].as_f64())
                .unwrap_or(0.0);
            let mut adjusted = input;
            if penalty > 0.0 {
                // Apply a configured points deduction only to predicted results.
                let original = pol
                    .grading
                    .bands
                    .iter()
                    .find(|b| b.label == adjusted.grade)
                    .ok_or("Unknown grade.")?
                    .points;
                let target = (original - penalty).max(0.0);
                if let Some(b) = pol
                    .grading
                    .bands
                    .iter()
                    .filter(|b| b.points <= target)
                    .max_by(|a, b| a.points.total_cmp(&b.points))
                {
                    adjusted.grade = b.label.clone();
                } else {
                    return Err("Penalty produces a grade outside the configured table.".into());
                }
            }
            predicted.push(adjusted);
        }
    }
    let sgpa = policy::gpa(&official, &pol.grading)?;
    let mut forecast = official.clone();
    for row in predicted {
        if !forecast.iter().any(|x| x.course_key == row.course_key) {
            forecast.push(row)
        }
    }
    let predicted_sgpa = policy::gpa(&forecast, &pol.grading)?;
    let mut cumulative = Vec::new();
    let mut compatible = true;
    let mut q = c
        .prepare(
            "SELECT DISTINCT p.body FROM terms t JOIN policies p ON p.id=t.policy_id WHERE t.profile_id=?1 AND t.end_date<=(SELECT end_date FROM terms WHERE id=?2) AND EXISTS(SELECT 1 FROM subjects s JOIN grades g ON g.subject_id=s.id WHERE s.term_id=t.id AND g.source='official')",
        )
        .map_err(e)?;
    let bodies = q
        .query_map(params![profile, term], |r| r.get::<_, String>(0))
        .map_err(e)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(e)?;
    for b in bodies {
        let other: Policy = serde_json::from_str(&b).map_err(e)?;
        if serde_json::to_value(&other.grading).map_err(e)?
            != serde_json::to_value(&pol.grading).map_err(e)?
        {
            compatible = false;
        }
    }
    if compatible {
        let mut q=c.prepare("SELECT g.course_key,s.credits,g.grade,CAST(strftime('%s',t.end_date) AS INTEGER) FROM grades g JOIN subjects s ON s.id=g.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1 AND t.end_date<=(SELECT end_date FROM terms WHERE id=?2) AND g.source='official' ORDER BY t.end_date").map_err(e)?;
        cumulative = q
            .query_map(params![profile, term], |r| {
                Ok(GradeInput {
                    course_key: r.get(0)?,
                    credits: r.get(1)?,
                    grade: r.get(2)?,
                    order: r.get(3)?,
                })
            })
            .map_err(e)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(e)?;
    }
    let cgpa = if compatible {
        policy::gpa(&cumulative, &pol.grading)?
    } else {
        None
    };
    Ok(
        json!({"subjects":results,"attended":total_p,"conducted":total_h,"semester":semester,"sgpa":sgpa,"predictedSgpa":predicted_sgpa,"cgpa":cgpa,"compatible":compatible,"policy":pol}),
    )
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    subject: String,
    grade: String,
}
#[tauri::command]
pub fn simulate(
    db: tauri::State<Database>,
    term: String,
    current: f64,
    completed: f64,
    remaining: f64,
    target: f64,
    expected: Option<f64>,
    scenarios: Option<Vec<Scenario>>,
) -> Result<Value, String> {
    let c = db.0.lock().map_err(e)?;
    let body: String = c
        .query_row(
            "SELECT p.body FROM policies p JOIN terms t ON t.policy_id=p.id WHERE t.id=?1",
            [&term],
            |r| r.get(0),
        )
        .map_err(e)?;
    let policy: Policy = serde_json::from_str(&body).map_err(e)?;
    policy::validate(&policy)?;
    let (required, feasible) = policy::forecast(
        current,
        completed,
        remaining,
        target,
        policy.grading.maximum,
    )?;
    let maximum = policy.grading.maximum;
    if expected.is_some_and(|x| !x.is_finite() || x < 0.0 || x > maximum) {
        return Err("Expected GPA must be within the configured scale.".into());
    }
    let total = completed + remaining;
    let best_case = (current * completed + maximum * remaining) / total;
    let projected = expected.map(|x| (current * completed + x * remaining) / total);
    let mut seen = std::collections::HashSet::new();
    let (mut credits, mut points) = (0.0, 0.0);
    let mut contributions = Vec::new();
    for scenario in scenarios.unwrap_or_default() {
        if !seen.insert(scenario.subject.clone()) {
            return Err("Duplicate subject scenario.".into());
        }
        let (name, weight): (String, f64) = c
            .query_row(
                "SELECT name,credits FROM subjects WHERE id=?1 AND term_id=?2",
                params![scenario.subject, term],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(e)?;
        let value = policy
            .grading
            .bands
            .iter()
            .find(|b| b.label == scenario.grade)
            .ok_or("Unknown scenario grade.")?
            .points;
        credits += weight;
        points += weight * value;
        contributions.push(
            json!({"subject":name,"credits":weight,"points":value,"weightedPoints":weight*value}),
        );
    }
    if credits > remaining + 1e-9 {
        return Err("Subject credits exceed the planned remaining credits.".into());
    }
    let scenario_projected =
        if credits > 0.0 && ((remaining - credits).abs() < 1e-9 || expected.is_some()) {
            Some(
                (current * completed
                    + points
                    + expected.unwrap_or(0.0) * (remaining - credits).max(0.0))
                    / total,
            )
        } else {
            None
        };
    Ok(
        json!({"required":required,"feasible":feasible,"bestCase":best_case,"projected":projected,"contributions":contributions,"scenarioProjected":scenario_projected}),
    )
}
#[tauri::command]
pub fn attendance_simulation(
    p: u32,
    h: u32,
    threshold: f64,
    remaining: Option<u32>,
    future_present: Option<u32>,
) -> Result<policy::Prediction, String> {
    policy::predict(p, h, threshold, remaining, future_present)
}
#[tauri::command]
pub fn grade_from_marks(
    db: tauri::State<Database>,
    term: String,
    marks: f64,
) -> Result<String, String> {
    if !marks.is_finite() || !(0.0..=100.0).contains(&marks) {
        return Err("Marks must be between 0 and 100 percent.".into());
    }
    let c = db.0.lock().map_err(e)?;
    let body: String = c
        .query_row(
            "SELECT p.body FROM policies p JOIN terms t ON t.policy_id=p.id WHERE t.id=?1",
            [term],
            |r| r.get(0),
        )
        .map_err(e)?;
    let p: Policy = serde_json::from_str(&body).map_err(e)?;
    if p.grading.method != "absolute" {
        return Err("Relative and custom grading require an entered grade.".into());
    }
    p.grading
        .bands
        .iter()
        .filter(|b| b.minimum.is_some_and(|m| marks >= m))
        .max_by(|a, b| {
            a.minimum
                .unwrap_or(0.0)
                .total_cmp(&b.minimum.unwrap_or(0.0))
        })
        .map(|b| b.label.clone())
        .ok_or_else(|| "No grade band covers these marks.".into())
}
