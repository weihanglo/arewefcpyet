//! How FCPs went: by team, and by year.

use std::collections::BTreeMap;

use askama::Template;
use fcp_model::analysis::Outcome;
use fcp_model::{Disposition, Fcp, Team};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::charts::{Flow, Tide, Waiting};
use super::{Ctx, Layout, team_path};
use crate::fmt::{date, days};

/// Fewer FCPs in a year than this make its share too noisy to chart.
const CHARTED_FROM: usize = 10;
/// Teams with fewer finished FCPs get no chart of their own.
const TREND_FROM: usize = 100;

#[derive(Template)]
#[template(path = "process.html")]
pub(crate) struct ProcessPage {
    pub layout: Layout,
    pub since: String,
    pub overall: ProcessRow,
    pub recent: Vec<ProcessRow>,
    pub all_time: Vec<ProcessRow>,
    pub years: Vec<YearRow>,
    /// Large teams, on a shared scale.
    pub trends: Vec<TeamTrend>,
    pub tide: Option<Tide>,
    pub flow: Option<Flow>,
    pub waiting: Waiting,
}

pub(crate) struct TeamTrend {
    pub name: String,
    pub href: String,
    /// `36% in 2017 → 1% in 2026`, from the first and last charted years.
    pub summary: String,
    pub years: Vec<YearRow>,
}

/// FCPs whose comment period ended in one year, by disposition.
pub(crate) struct YearRow {
    pub year: i16,
    pub decided: usize,
    pub merge: Share,
    pub close: Share,
    pub postpone: Share,
    /// Closed or postponed.
    pub rejected: Share,
    pub charted: bool,
    /// Bar height, in percent of the chart, so the tallest bar leaves room for its label.
    pub height: u8,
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
        let counts = year_counts(&finished(&mut self.fcps().iter(), Timestamp::MIN));
        let span: Vec<i16> = match (counts.keys().next(), counts.keys().next_back()) {
            (Some(&first), Some(&last)) => (first..=last).collect(),
            _ => Vec::new(),
        };
        let years = year_rows(&counts, &span, max_share(counts.values()));
        let mut large: Vec<(&Team, BTreeMap<i16, Counts>, usize)> = self
            .ix
            .data
            .teams
            .iter()
            .filter_map(|t| {
                let fcps = finished(&mut self.ix.fcps_of_team(t.label.as_str()), Timestamp::MIN);
                (fcps.len() >= TREND_FROM).then(|| (t, year_counts(&fcps), fcps.len()))
            })
            .collect();
        large.sort_by_key(|(_, _, n)| std::cmp::Reverse(*n));
        let shared = max_share(large.iter().flat_map(|(_, c, _)| c.values()));
        let trends = large
            .into_iter()
            .map(|(t, c, _)| {
                let years = year_rows(&c, &span, shared);
                let point = |y: &YearRow| format!("{} in {}", y.rejected.percent, y.year);
                let mut charted = years.iter().filter(|y| y.charted);
                let summary = match (charted.next(), charted.next_back()) {
                    (Some(a), Some(b)) => format!("{} → {}", point(a), point(b)),
                    (Some(a), None) => point(a),
                    _ => String::new(),
                };
                TeamTrend {
                    name: t.name.clone(),
                    href: team_path(t.label.as_str()),
                    summary,
                    years,
                }
            })
            .collect();
        ProcessPage {
            layout: self.layout(root, "How FCPs go", ""),
            since: date(since),
            overall: self.process_row("All teams".into(), String::new(), String::new(), &overall),
            recent: by_team(since),
            all_time: by_team(Timestamp::MIN),
            years,
            trends,
            tide: self.tide(),
            flow: self.flow(),
            waiting: self.waiting(),
        }
    }

    fn process_row(
        &self,
        name: String,
        href: String,
        label: String,
        fcps: &[(&Fcp, Outcome)],
    ) -> ProcessRow {
        let n = fcps.len();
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
        ProcessRow {
            name,
            href,
            label,
            decided: n,
            before: median(before).map_or("—".to_owned(), |d| d.to_string()),
            wait: median(wait).unwrap_or_default(),
            after: median(after).map_or("—".to_owned(), |d| d.to_string()),
            unanimous: percent(unanimous, n),
            unanimous_of: format!("{unanimous} of {n}"),
            reverted: percent(reverted, n),
            reverted_of: format!("{reverted} of {n}"),
            rejected: Share::new(rejected, n),
        }
    }
}

/// The upper median.
fn median(mut xs: Vec<i64>) -> Option<i64> {
    xs.sort_unstable();
    xs.get(xs.len() / 2).copied()
}

/// Merged, closed and postponed.
type Counts = [usize; 3];

fn year_counts(fcps: &[(&Fcp, Outcome)]) -> BTreeMap<i16, Counts> {
    let mut years: BTreeMap<i16, Counts> = BTreeMap::new();
    for (f, o) in fcps {
        let year = TimeZone::UTC.to_datetime(o.finished_at).year();
        let i = match f.disposition {
            Disposition::Merge => 0,
            Disposition::Close => 1,
            Disposition::Postpone => 2,
        };
        years.entry(year).or_default()[i] += 1;
    }
    years
}

fn rejected([merge, close, postpone]: Counts) -> f64 {
    match merge + close + postpone {
        0 => 0.0,
        n => (close + postpone) as f64 / n as f64,
    }
}

fn charted(counts: Counts) -> bool {
    counts.iter().sum::<usize>() >= CHARTED_FROM
}

/// The largest charted share, which the tallest bar shows.
fn max_share<'c>(counts: impl Iterator<Item = &'c Counts>) -> f64 {
    counts
        .copied()
        .filter(|&c| charted(c))
        .map(rejected)
        .fold(0.0, f64::max)
}

/// One row for every year in `span`, so charts sharing it line up.
fn year_rows(counts: &BTreeMap<i16, Counts>, span: &[i16], max: f64) -> Vec<YearRow> {
    span.iter()
        .map(|&year| {
            let counts @ [merge, close, postpone] = counts.get(&year).copied().unwrap_or_default();
            let n = merge + close + postpone;
            YearRow {
                year,
                decided: n,
                merge: Share::new(merge, n),
                close: Share::new(close, n),
                postpone: Share::new(postpone, n),
                rejected: Share::new(close + postpone, n),
                charted: charted(counts),
                height: if max > 0.0 {
                    (rejected(counts) / max * 85.0).round() as u8
                } else {
                    0
                },
            }
        })
        .collect()
}

fn percent(k: usize, n: usize) -> String {
    match n {
        0 => "—".to_owned(),
        _ => format!("{}%", (k * 100 + n / 2) / n),
    }
}
