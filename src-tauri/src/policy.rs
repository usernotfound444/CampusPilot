use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttendancePolicy {
    pub scope: String,
    pub subject_threshold: Option<f64>,
    pub semester_threshold: Option<f64>,
    pub type_thresholds: HashMap<String, f64>,
    pub excused: String,
    pub warning_threshold: Option<f64>,
    pub consequences: String,
    pub exam_eligibility: bool,
    pub penalties: Vec<Penalty>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Penalty {
    pub below: f64,
    pub grade_points: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeBand {
    pub label: String,
    pub points: f64,
    pub minimum: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradingPolicy {
    pub maximum: f64,
    pub method: String,
    pub bands: Vec<GradeBand>,
    pub passing: String,
    pub credit_weighted: bool,
    pub failed: String,
    pub repeated: String,
    pub non_credit: String,
    pub rounding: String,
    pub decimals: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub attendance: AttendancePolicy,
    pub grading: GradingPolicy,
}
fn percent(x: f64) -> bool {
    x.is_finite() && (0.0..=100.0).contains(&x)
}
pub fn validate(p: &Policy) -> Result<(), String> {
    let a = &p.attendance;
    if !matches!(a.scope.as_str(), "subject" | "semester" | "both")
        || (a.scope != "semester" && a.subject_threshold.is_none())
        || (a.scope != "subject" && a.semester_threshold.is_none())
    {
        return Err("Configure the required attendance thresholds.".into());
    }
    if a.subject_threshold
        .into_iter()
        .chain(a.semester_threshold)
        .chain(a.warning_threshold)
        .chain(a.type_thresholds.values().copied())
        .chain(a.penalties.iter().map(|x| x.below))
        .any(|x| !percent(x))
        || a.penalties
            .iter()
            .any(|x| !x.grade_points.is_finite() || x.grade_points < 0.0)
        || !matches!(a.excused.as_str(), "exclude" | "present" | "absent")
        || a.type_thresholds
            .keys()
            .any(|k| !matches!(k.as_str(), "lecture" | "lab" | "tutorial" | "other"))
    {
        return Err("Invalid attendance policy values.".into());
    }
    let g = &p.grading;
    if !g.maximum.is_finite()
        || g.maximum <= 0.0
        || !matches!(g.method.as_str(), "absolute" | "relative" | "custom")
        || !matches!(g.failed.as_str(), "zero" | "points" | "exclude")
        || !matches!(g.repeated.as_str(), "all" | "latest" | "highest")
        || !matches!(g.non_credit.as_str(), "exclude" | "include")
        || !matches!(g.rounding.as_str(), "nearest" | "floor" | "ceil" | "none")
        || g.decimals > 6
        || g.bands.is_empty()
    {
        return Err("Configure a valid grading policy.".into());
    }
    let mut labels = HashSet::new();
    if g.bands.iter().any(|b| {
        b.label.trim().is_empty()
            || !labels.insert(b.label.clone())
            || !b.points.is_finite()
            || b.points < 0.0
            || b.points > g.maximum
            || b.minimum.is_some_and(|x| !percent(x))
            || (g.method == "absolute" && b.minimum.is_none())
    }) || !labels.contains(&g.passing)
    {
        return Err("Grade labels, points, passing grade and thresholds must be valid.".into());
    }
    Ok(())
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Prediction {
    pub attended: u32,
    pub conducted: u32,
    pub percentage: Option<f64>,
    pub eligible: Option<bool>,
    pub max_absences: Option<u32>,
    pub recovery: Option<u32>,
    pub recovery_possible: Option<bool>,
    pub projected: Option<f64>,
    pub remaining: Option<u32>,
}
pub fn predict(
    p: u32,
    h: u32,
    threshold: f64,
    remaining: Option<u32>,
    future_present: Option<u32>,
) -> Result<Prediction, String> {
    if p > h
        || !percent(threshold)
        || future_present.zip(remaining).is_some_and(|(a, b)| a > b)
        || future_present.is_some() && remaining.is_none()
    {
        return Err("Invalid attendance inputs.".into());
    }
    let t = threshold / 100.0;
    let eligible = if h == 0 {
        None
    } else {
        Some((p as f64) * 100.0 >= threshold * h as f64)
    };
    let max_absences = if t == 0.0 {
        None
    } else {
        Some(((p as f64 / t - h as f64 + 1e-10).floor().max(0.0)).min(u32::MAX as f64) as u32)
    };
    let recovery = if eligible == Some(true) || h == 0 {
        Some(0)
    } else if t == 1.0 {
        None
    } else {
        Some(
            ((t * h as f64 - p as f64) / (1.0 - t) - 1e-10)
                .ceil()
                .max(0.0)
                .min(u32::MAX as f64) as u32,
        )
    };
    let recovery_possible = remaining.map(|r| recovery.is_some_and(|n| n <= r));
    let projected = remaining.zip(future_present).and_then(|(r, a)| {
        let total = h as u64 + r as u64;
        if total == 0 {
            None
        } else {
            Some((p as f64 + a as f64) / total as f64 * 100.0)
        }
    });
    Ok(Prediction {
        attended: p,
        conducted: h,
        percentage: (h > 0).then(|| p as f64 / h as f64 * 100.0),
        eligible,
        max_absences,
        recovery,
        recovery_possible,
        projected,
        remaining,
    })
}
pub fn counts(statuses: &[String], excused: &str) -> (u32, u32) {
    let (mut p, mut h) = (0, 0);
    for s in statuses {
        match s.as_str() {
            "present" => {
                p += 1;
                h += 1
            }
            "absent" => h += 1,
            "excused" if excused == "present" => {
                p += 1;
                h += 1
            }
            "excused" if excused == "absent" => h += 1,
            _ => (),
        }
    }
    (p, h)
}
pub fn subject_threshold(policy: &AttendancePolicy, override_value: Option<f64>) -> Option<f64> {
    override_value.or(if policy.scope != "semester" {
        policy.subject_threshold
    } else {
        None
    })
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeInput {
    pub course_key: String,
    pub order: i64,
    pub credits: f64,
    pub grade: String,
}
pub fn gpa(rows: &[GradeInput], g: &GradingPolicy) -> Result<Option<f64>, String> {
    let mut selected: Vec<(&GradeInput, f64)> = Vec::new();
    for row in rows {
        if !row.credits.is_finite() || row.credits < 0.0 {
            return Err("Invalid credits.".into());
        }
        if row.credits == 0.0 && g.non_credit == "exclude" {
            continue;
        }
        let band = g
            .bands
            .iter()
            .find(|b| b.label == row.grade)
            .ok_or("Unknown grade.")?;
        let failed = band.points
            < g.bands
                .iter()
                .find(|b| b.label == g.passing)
                .ok_or("Missing passing grade.")?
                .points;
        if failed && g.failed == "exclude" {
            continue;
        }
        let points = if failed && g.failed == "zero" {
            0.0
        } else {
            band.points
        };
        if g.repeated != "all" {
            if let Some(i) = selected
                .iter()
                .position(|(r, _)| r.course_key == row.course_key)
            {
                let (old, old_points) = selected[i];
                if (g.repeated == "latest" && row.order >= old.order)
                    || (g.repeated == "highest"
                        && (points > old_points || points == old_points && row.order >= old.order))
                {
                    selected[i] = (row, points);
                }
                continue;
            }
        }
        selected.push((row, points));
    }
    let (mut sum, mut weight) = (0.0, 0.0);
    for (row, points) in selected {
        let w = if g.credit_weighted { row.credits } else { 1.0 };
        sum += points * w;
        weight += w;
    }
    if weight == 0.0 {
        return Ok(None);
    }
    let v = sum / weight;
    let scale = 10_f64.powi(g.decimals as i32);
    Ok(Some(match g.rounding.as_str() {
        "nearest" => (v * scale).round() / scale,
        "floor" => (v * scale).floor() / scale,
        "ceil" => (v * scale).ceil() / scale,
        _ => v,
    }))
}
pub fn forecast(
    current: f64,
    completed: f64,
    remaining: f64,
    target: f64,
    maximum: f64,
) -> Result<(Option<f64>, bool), String> {
    if [current, completed, remaining, target, maximum]
        .iter()
        .any(|x| !x.is_finite() || *x < 0.0)
        || maximum <= 0.0
        || current > maximum
        || target > maximum
        || completed + remaining == 0.0
    {
        return Err("Invalid forecast inputs.".into());
    }
    if remaining == 0.0 {
        return Ok((None, current >= target));
    }
    let required = (target * (completed + remaining) - current * completed) / remaining;
    Ok((Some(required.max(0.0)), required <= maximum))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn grading(max: f64) -> GradingPolicy {
        GradingPolicy {
            maximum: max,
            method: "custom".into(),
            bands: vec![
                GradeBand {
                    label: "A".into(),
                    points: max,
                    minimum: None,
                },
                GradeBand {
                    label: "B".into(),
                    points: max / 2.0,
                    minimum: None,
                },
                GradeBand {
                    label: "F".into(),
                    points: 0.0,
                    minimum: None,
                },
            ],
            passing: "B".into(),
            credit_weighted: true,
            failed: "zero".into(),
            repeated: "all".into(),
            non_credit: "exclude".into(),
            rounding: "none".into(),
            decimals: 2,
        }
    }
    fn row(key: &str, order: i64, credits: f64, grade: &str) -> GradeInput {
        GradeInput {
            course_key: key.into(),
            order,
            credits,
            grade: grade.into(),
        }
    }
    #[test]
    fn attendance_boundaries() {
        for (p, h, t) in [(17, 20, 85.0), (3, 4, 75.0), (1, 2, 50.0), (0, 4, 0.0)] {
            assert_eq!(predict(p, h, t, None, None).unwrap().eligible, Some(true));
        }
        assert_eq!(
            predict(16, 20, 85.0, Some(10), Some(8)).unwrap().recovery,
            Some(7)
        );
        assert_eq!(
            predict(17, 20, 85.0, None, None).unwrap().max_absences,
            Some(0)
        );
        assert_eq!(
            predict(9, 10, 100.0, Some(20), None).unwrap().recovery,
            None
        );
        assert_eq!(predict(0, 0, 85.0, None, None).unwrap().percentage, None);
        assert!(predict(2, 1, 85.0, None, None).is_err());
        assert!(predict(1, 1, 101.0, None, None).is_err());
        assert!(predict(1, 1, 85.0, Some(1), Some(2)).is_err());
    }
    #[test]
    fn projection_and_excused() {
        let x = predict(16, 20, 85.0, Some(3), Some(2)).unwrap();
        assert_eq!(x.recovery_possible, Some(false));
        assert!((x.projected.unwrap() - 18.0 / 23.0 * 100.0).abs() < 1e-9);
        let s: Vec<String> = ["present", "absent", "excused", "cancelled", "unrecorded"]
            .map(String::from)
            .to_vec();
        assert_eq!(counts(&s, "exclude"), (1, 2));
        assert_eq!(counts(&s, "present"), (2, 3));
        assert_eq!(counts(&s, "absent"), (1, 3));
    }
    #[test]
    fn scales_weights_failures() {
        for max in [4.0, 5.0, 7.0, 10.0, 12.5] {
            let mut g = grading(max);
            let rows = vec![
                row("a", 1, 3.0, "A"),
                row("b", 1, 1.0, "F"),
                row("c", 1, 0.0, "A"),
            ];
            assert_eq!(gpa(&rows, &g).unwrap(), Some(max * 0.75));
            g.failed = "exclude".into();
            assert_eq!(gpa(&rows, &g).unwrap(), Some(max));
            g.credit_weighted = false;
            g.non_credit = "include".into();
            assert_eq!(gpa(&rows, &g).unwrap(), Some(max));
        }
    }
    #[test]
    fn replacements() {
        let rows = vec![
            row("a", 1, 2.0, "F"),
            row("a", 2, 2.0, "B"),
            row("a", 3, 2.0, "A"),
            row("b", 2, 2.0, "B"),
        ];
        let mut g = grading(10.0);
        assert_eq!(gpa(&rows, &g).unwrap(), Some(5.0));
        g.repeated = "latest".into();
        assert_eq!(gpa(&rows, &g).unwrap(), Some(7.5));
        g.repeated = "highest".into();
        assert_eq!(gpa(&rows, &g).unwrap(), Some(7.5));
        let rows = vec![row("a", 1, 1.0, "A"), row("a", 2, 1.0, "B")];
        assert_eq!(gpa(&rows, &g).unwrap(), Some(10.0));
        g.repeated = "latest".into();
        assert_eq!(gpa(&rows, &g).unwrap(), Some(5.0));
    }
    #[test]
    fn target_feasibility() {
        assert_eq!(
            forecast(8.0, 40.0, 20.0, 9.0, 10.0).unwrap(),
            (Some(11.0), false)
        );
        assert_eq!(
            forecast(8.0, 40.0, 20.0, 8.5, 10.0).unwrap(),
            (Some(9.5), true)
        );
        assert!(forecast(11.0, 1.0, 1.0, 8.0, 10.0).is_err());
    }
    #[test]
    fn policy_scopes() {
        let a = AttendancePolicy {
            scope: "both".into(),
            subject_threshold: Some(83.3),
            semester_threshold: Some(91.0),
            type_thresholds: HashMap::from([("lab".into(), 95.0)]),
            excused: "exclude".into(),
            warning_threshold: None,
            consequences: "".into(),
            exam_eligibility: true,
            penalties: vec![],
        };
        let mut p = Policy {
            attendance: a,
            grading: grading(7.0),
        };
        assert!(validate(&p).is_ok());
        p.attendance.semester_threshold = None;
        assert!(validate(&p).is_err());
        p.attendance.scope = "subject".into();
        assert!(validate(&p).is_ok());
        p.attendance.type_thresholds.insert("lab".into(), 101.0);
        assert!(validate(&p).is_err());
    }
    #[test]
    fn semester_and_course_overrides() {
        let mut a = AttendancePolicy {
            scope: "both".into(),
            subject_threshold: Some(82.5),
            semester_threshold: Some(91.0),
            type_thresholds: HashMap::new(),
            excused: "exclude".into(),
            warning_threshold: None,
            consequences: "".into(),
            exam_eligibility: true,
            penalties: vec![],
        };
        assert_eq!(subject_threshold(&a, None), Some(82.5));
        assert_eq!(subject_threshold(&a, Some(96.0)), Some(96.0));
        a.scope = "semester".into();
        assert_eq!(subject_threshold(&a, None), None);
        assert_eq!(a.semester_threshold, Some(91.0));
    }
}
