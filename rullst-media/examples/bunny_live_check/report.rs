//! The Markdown report printed to stdout. It holds step names, results,
//! timings, HTTP statuses and typed error names, never keys, URLs, library
//! ids, video ids or response bodies.
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
}

struct Row {
    name: String,
    outcome: Outcome,
    time: Duration,
    detail: String,
}

pub struct Report {
    rows: Vec<Row>,
    pub notes: Vec<String>,
}

impl Report {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// Records a step and echoes it to stderr as it happens.
    pub fn record(
        &mut self,
        name: &str,
        outcome: Outcome,
        started: Instant,
        detail: impl Into<String>,
    ) {
        let row = Row {
            name: name.into(),
            outcome,
            time: started.elapsed(),
            detail: detail.into(),
        };
        eprintln!(
            "{} {} ({}): {}",
            label(row.outcome),
            row.name,
            seconds(row.time),
            row.detail
        );
        self.rows.push(row);
    }

    pub fn failed(&self) -> bool {
        self.rows.iter().any(|row| row.outcome == Outcome::Fail)
    }

    pub fn render(&self, header: &[String]) -> String {
        let mut out = String::from("## Bunny Stream live check\n\n");
        out.push_str(&format!("- Date (UTC): {}\n", today()));
        out.push_str(&format!("- rullst-media: {}\n", env!("CARGO_PKG_VERSION")));
        for line in header {
            out.push_str(&format!("- {line}\n"));
        }
        out.push_str("\n| Step | Result | Time | Detail |\n| --- | --- | --- | --- |\n");
        for row in &self.rows {
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                row.name,
                label(row.outcome),
                seconds(row.time),
                row.detail.replace('|', "/")
            ));
        }
        if !self.notes.is_empty() {
            out.push_str("\nNot exercised:\n\n");
            for note in &self.notes {
                out.push_str(&format!("- {note}\n"));
            }
        }
        out
    }
}

fn label(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Pass => "PASS",
        Outcome::Fail => "FAIL",
        Outcome::Skip => "SKIP",
    }
}

pub fn seconds(time: Duration) -> String {
    format!("{:.1} s", time.as_secs_f64())
}

/// Today's UTC date as `YYYY-MM-DD` (civil-from-days, proleptic Gregorian).
fn today() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
