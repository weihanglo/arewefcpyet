//! How FCPs went: by team, and by year.

use askama::Template;
use fcp_model::analysis::Outcome;
use fcp_model::{Disposition, Fcp};
use jiff::{SignedDuration, Timestamp};

use super::charts::{Flow, Heat, Tide, Waiting, Years};
use super::{Ctx, Layout, team_path};
use crate::fmt::{date, days};

#[derive(Template)]
#[template(path = "process.html")]
pub(crate) struct ProcessPage {
    pub layout: Layout,
    pub since: String,
    pub overall: ProcessRow,
    pub recent: Vec<ProcessRow>,
    pub all_time: Vec<ProcessRow>,
    pub tide: Option<Tide>,
    pub flow: Option<Flow>,
    pub waiting: Waiting,
    pub years: Option<Years>,
    pub heat: Option<Heat>,
}

pub(crate) struct Share {
    pub percent: String,
    pub of: String,
}

impl Share {
    fn new(k: usize, n: usize) -> Self {
        Self {
            percent: percent(k, n),
            of: format!("{k} of {n}"),
        }
    }
}

/// Finished FCPs of one team, or of all of them.
pub(crate) struct ProcessRow {
    pub name: String,
    pub href: String,
    pub label: String,
    pub decided: usize,
    /// Median whole days from the issue's opening to the proposal.
    pub before: String,
    /// Median whole days from proposal to the comment period's first start.
    pub wait: i64,
    /// Median whole days from the comment period's end to the issue closing,
    /// over issues already closed.
    pub after: String,
    pub unanimous: String,
    pub unanimous_of: String,
    pub reverted: String,
    pub reverted_of: String,
    /// Closed or postponed.
    pub rejected: Share,
}

/// What a set of finished FCPs went through.
pub(crate) struct Measures {
    pub decided: usize,
    /// Median whole days from the issue's opening to the proposal.
    pub before: Option<i64>,
    /// Median whole days from proposal to the comment period's first start.
    pub wait: Option<i64>,
    /// Median whole days from the comment period's end to the issue closing,
    /// over issues already closed.
    pub after: Option<i64>,
    pub unanimous: usize,
    pub reverted: usize,
    /// Closed or postponed.
    pub rejected: usize,
}

impl<'a> Ctx<'a> {
    pub(super) fn process_page(&self, root: &'static str) -> ProcessPage {
        let since = self.now - SignedDuration::from_hours(365 * 24);
        let finished = |fcps: &mut dyn Iterator<Item = &'a Fcp>, from: Timestamp| {
            fcps.filter_map(|f| f.outcome().map(|o| (f, o)))
                .filter(|(_, o)| o.finished_at >= from)
                .collect::<Vec<_>>()
        };
        let by_team = |from: Timestamp| {
            let mut rows: Vec<ProcessRow> = self
                .ix
                .data
                .teams
                .iter()
                .filter_map(|t| {
                    let label = t.label.as_str();
                    let fcps = finished(&mut self.ix.fcps_of_team(label), from);
                    (!fcps.is_empty()).then(|| {
                        self.process_row(t.name.clone(), team_path(label), label.to_owned(), &fcps)
                    })
                })
                .collect();
            rows.sort_by(|a, b| {
                (b.decided, a.name.to_lowercase()).cmp(&(a.decided, b.name.to_lowercase()))
            });
            rows
        };
        let overall = finished(&mut self.fcps().iter(), since);
        ProcessPage {
            layout: self.layout(root, "How FCPs go", ""),
            since: date(since),
            overall: self.process_row("All teams".into(), String::new(), String::new(), &overall),
            recent: by_team(since),
            all_time: by_team(Timestamp::MIN),
            tide: self.tide(),
            flow: self.flow(),
            waiting: self.waiting(),
            years: self.years(),
            heat: self.heat(),
        }
    }

    fn process_row(
        &self,
        name: String,
        href: String,
        label: String,
        fcps: &[(&Fcp, Outcome)],
    ) -> ProcessRow {
        let m = self.measures(fcps);
        let n = m.decided;
        ProcessRow {
            name,
            href,
            label,
            decided: n,
            before: m.before.map_or("—".to_owned(), |d| d.to_string()),
            wait: m.wait.unwrap_or_default(),
            after: m.after.map_or("—".to_owned(), |d| d.to_string()),
            unanimous: percent(m.unanimous, n),
            unanimous_of: format!("{} of {n}", m.unanimous),
            reverted: percent(m.reverted, n),
            reverted_of: format!("{} of {n}", m.reverted),
            rejected: Share::new(m.rejected, n),
        }
    }

    fn measures(&self, fcps: &[(&Fcp, Outcome)]) -> Measures {
        let issues = || {
            fcps.iter()
                .filter_map(|(f, o)| Some((f, o, self.ix.issue(&f.issue)?)))
        };
        let before = issues()
            .map(|(f, _, i)| days(i.created_at, f.proposed_at))
            .collect();
        let after = issues()
            .filter_map(|(_, o, i)| {
                i.closed_at
                    .filter(|&c| c >= o.finished_at)
                    .map(|c| days(o.finished_at, c))
            })
            .collect();
        let wait = fcps
            .iter()
            .map(|(f, o)| days(f.proposed_at, o.started_at))
            .collect();
        let unanimous = fcps.iter().filter(|(_, o)| o.unanimous).count();
        let reverted = fcps.iter().filter(|(_, o)| o.reverted).count();
        let rejected = fcps
            .iter()
            .filter(|(f, _)| f.disposition != Disposition::Merge)
            .count();
        Measures {
            decided: fcps.len(),
            before: median(before),
            wait: median(wait),
            after: median(after),
            unanimous,
            reverted,
            rejected,
        }
    }
}

/// The upper median.
fn median(mut xs: Vec<i64>) -> Option<i64> {
    xs.sort_unstable();
    xs.get(xs.len() / 2).copied()
}

fn percent(k: usize, n: usize) -> String {
    match n {
        0 => "—".to_owned(),
        _ => format!("{}%", (k * 100 + n / 2) / n),
    }
}
