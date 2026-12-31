//! The budgets (`bench/budgets.json`) and the verdict on a run: every number is "lower is better", a run that is more than 10 % over a
//! budget fails, between the budget and that margin it passes with a warning, and a budget for a number that is not measured (a
//! typo, or a number removed from the suite) fails too, so a budget can not quietly stop meaning anything.

use std::collections::BTreeMap;

/// How far over a budget a run may be before it fails: 10 %.
pub const MARGIN: f64 = 1.10;

/// One number the suite measured (lower is better).
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// The name in the budget file: `list_p95_ms`, `idle_rss_mb`.
    pub id: String,
    pub label: String,
    pub unit: &'static str,
    pub value: f64,
}

/// What a budget says about a number.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// At or under the budget.
    Within,
    /// Over the budget, but not by more than the margin: a warning.
    Close(f64),
    /// More than the margin over: the run fails. The percentage over.
    Over(f64),
    /// The number has no budget: reported, not judged.
    Free,
    /// The budget names a number the run did not measure (a budget that means nothing, or a part of the suite that was skipped).
    NotMeasured,
}

/// One row of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub id: String,
    pub label: String,
    pub unit: &'static str,
    pub value: Option<f64>,
    pub budget: Option<f64>,
    pub verdict: Verdict,
}

/// The budgets of a file: `{"budgets": {"idle_rss_mb": 150, ...}}`, each a positive number.
pub fn parse(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("the budgets are not JSON: {e}"))?;
    let map = v["budgets"]
        .as_object()
        .ok_or("the budgets file has no \"budgets\" object")?;
    let mut out = BTreeMap::new();
    for (id, n) in map {
        if id.ends_with("_rps") {
            return Err(format!(
                "\"{id}\": throughput is reported, not budgeted (every budget is a ceiling, and more is better here)"
            ));
        }
        match n.as_f64().filter(|n| *n > 0.0 && n.is_finite()) {
            Some(n) => out.insert(id.clone(), n),
            None => return Err(format!("the budget \"{id}\" is not a positive number")),
        };
    }
    if out.is_empty() {
        return Err("the budgets file has no budget".into());
    }
    Ok(out)
}

/// The verdict on one number against its budget.
fn verdict_of(value: f64, budget: f64) -> Verdict {
    if value <= budget {
        Verdict::Within
    } else if value <= budget * MARGIN {
        Verdict::Close((value / budget - 1.0) * 100.0)
    } else {
        Verdict::Over((value / budget - 1.0) * 100.0)
    }
}

/// The table: a row for every number measured, then a row for every budget that names a number that was not.
pub fn judge(budgets: &BTreeMap<String, f64>, measured: &[Measured]) -> Vec<Line> {
    let mut lines: Vec<Line> = measured
        .iter()
        .map(|m| {
            let budget = budgets.get(&m.id).copied();
            Line {
                id: m.id.clone(),
                label: m.label.clone(),
                unit: m.unit,
                value: Some(m.value),
                budget,
                verdict: budget.map_or(Verdict::Free, |b| verdict_of(m.value, b)),
            }
        })
        .collect();
    for (id, budget) in budgets {
        if !measured.iter().any(|m| &m.id == id) {
            lines.push(Line {
                id: id.clone(),
                label: id.clone(),
                unit: "",
                value: None,
                budget: Some(*budget),
                verdict: Verdict::NotMeasured,
            });
        }
    }
    lines
}

/// Does the run fail: a number more than the margin over its budget, or a budget without a number.
pub fn failed(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|l| matches!(l.verdict, Verdict::Over(_) | Verdict::NotMeasured))
}

#[cfg(test)]
#[path = "budget_tests.rs"]
mod tests;
