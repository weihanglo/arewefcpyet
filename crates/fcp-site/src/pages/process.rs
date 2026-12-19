//! How FCPs went: by team, and by year.

use askama::Template;
use fcp_model::analysis::Outcome;
use fcp_model::{Disposition, Fcp};
use jiff::{SignedDuration, Timestamp};

use super::charts::{Flow, Heat, TeamMeasures, ThenNow, Tide, Waiting, Years, then_now};
use super::{Ctx, Layout};
use crate::fmt::{date, days};

#[derive(Template)]
#[template(path = "process.html")]
pub(crate) struct ProcessPage {
    pub layout: Layout,
    pub since: String,
    pub overall: Overall,
    pub teams: ThenNow,
    pub tide: Option<Tide>,
    pub flow: Option<Flow>,
    pub waiting: Waiting,
    pub years: Option<Years>,
    pub heat: Option<Heat>,
}

/// All teams in the last 12 months, formatted.
pub(crate) struct Overall {
    pub decided: usize,
    /// Median whole days from proposal to the comment period's first start.
    pub wait: i64,
    pub unanimous: String,
    pub unanimous_of: String,
    pub reverted: String,
    pub reverted_of: String,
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
        let since = self.year_ago();
        let overall = self.measures(&finished(self.fcps().iter(), since));
        ProcessPage {
            layout: self.layout(root, "How FCPs go", ""),
            since: date(since),
            overall: Overall {
                decided: overall.decided,
                wait: overall.wait.unwrap_or_default(),
                unanimous: percent(overall.unanimous, overall.decided),
                unanimous_of: format!("{} of {}", overall.unanimous, overall.decided),
                reverted: percent(overall.reverted, overall.decided),
                reverted_of: format!("{} of {}", overall.reverted, overall.decided),
            },
            teams: then_now(self.team_measures()),
            tide: self.tide(),
            flow: self.flow(),
            waiting: self.waiting(),
            years: self.years(),
            heat: self.heat(),
        }
    }

    /// Where the last 12 months start.
    fn year_ago(&self) -> Timestamp {
        self.now - SignedDuration::from_hours(365 * 24)
    }

    /// Every team, in the last 12 months and all time.
    pub(super) fn team_measures(&self) -> Vec<TeamMeasures<'a>> {
        let since = self.year_ago();
        self.ix
            .data
            .teams
            .iter()
            .map(|t| {
                let label = t.label.as_str();
                let all_time = finished(self.ix.fcps_of_team(label), Timestamp::MIN);
                let recent: Vec<_> = all_time
                    .iter()
                    .filter(|(_, o)| o.finished_at >= since)
                    .copied()
                    .collect();
                TeamMeasures {
                    label,
                    name: &t.name,
                    now: self.measures(&recent),
                    then: self.measures(&all_time),
                }
            })
            .collect()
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

/// FCPs whose comment period ran out at `from` or later.
fn finished<'a>(fcps: impl Iterator<Item = &'a Fcp>, from: Timestamp) -> Vec<(&'a Fcp, Outcome)> {
    fcps.filter_map(|f| f.outcome().map(|o| (f, o)))
        .filter(|(_, o)| o.finished_at >= from)
        .collect()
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
