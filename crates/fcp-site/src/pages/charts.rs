//! Charts shared by the process page and the lab.

use std::collections::BTreeMap;

use fcp_model::analysis::{Status, Wait, still_waiting};
use fcp_model::{ConcernState, Disposition, Fcp, IssueState, Team, TransitionKind};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::process::Measures;
use super::{Ctx, fcp_path, person_path, team_path};
use crate::chart::{Scale, Tick, points, px, round_up};
use crate::fmt::{date, thousands};

/// The plot area inside a chart's viewBox.
pub(crate) struct Frame {
    pub width: u32,
    pub height: u32,
    pub left: String,
    pub right: String,
    pub top: String,
    pub bottom: String,
    pub plot_height: String,
    /// Where x-axis labels sit.
    pub below: String,
    /// Where y-axis labels end.
    pub beside: String,
    edges: [f64; 4],
}

impl Frame {
    fn new(width: u32, height: u32, [top, right, bottom, left]: [f64; 4]) -> Self {
        let (w, h) = (f64::from(width), f64::from(height));
        Self {
            width,
            height,
            left: px(left),
            right: px(w - right),
            top: px(top),
            bottom: px(h - bottom),
            plot_height: px(h - top - bottom),
            below: px(h - bottom + 18.0),
            beside: px(left - 6.0),
            edges: [left, w - right, top, h - bottom],
        }
    }

    /// Left to right across the plot.
    fn x(&self, domain: (f64, f64)) -> Scale {
        Scale::linear(domain, (self.edges[0], self.edges[1]))
    }

    /// Bottom to top up the plot.
    fn y(&self, domain: (f64, f64)) -> Scale {
        Scale::linear(domain, (self.edges[3], self.edges[2]))
    }

    fn log_x(&self, domain: (f64, f64)) -> Scale {
        Scale::log(domain, (self.edges[0], self.edges[1]))
    }

    fn plot_width(&self) -> f64 {
        self.edges[1] - self.edges[0]
    }
}

/// Live FCPs, counted every week.
pub(crate) struct Tide {
    pub frame: Frame,
    pub label: String,
    pub y_ticks: Vec<Tick>,
    pub x_ticks: Vec<Tick>,
    pub waiting: String,
    pub in_fcp: String,
    pub outline: String,
    pub marks: Vec<Mark>,
    pub weeks: Vec<Hit>,
}

/// A labelled point.
pub(crate) struct Mark {
    pub x: String,
    pub y: String,
    pub label: String,
}

/// A hover target spanning the plot's height, with the y of each series at `cx`.
pub(crate) struct Hit {
    pub x: String,
    pub width: String,
    pub cx: String,
    pub ys: String,
    pub title: String,
}

/// Every FCP from proposal to outcome, as bands between stages.
pub(crate) struct Flow {
    pub width: u32,
    pub height: u32,
    pub label: String,
    pub reverted: usize,
    pub bands: Vec<Band>,
    pub nodes: Vec<Node>,
}

pub(crate) struct Band {
    pub d: String,
    pub class: &'static str,
    pub title: String,
}

pub(crate) struct Node {
    pub x: String,
    pub y: String,
    pub height: String,
    pub class: &'static str,
    pub name: &'static str,
    pub count: String,
    pub label_x: String,
    pub label_y: String,
}

/// The share of proposals still collecting sign-offs, by time since proposal.
pub(crate) struct Waiting {
    pub frame: Frame,
    pub y_ticks: Vec<Tick>,
    pub x_ticks: Vec<Tick>,
    pub all: Curve,
    pub teams: Vec<Curve>,
    /// Shows the picked team's curve without JavaScript.
    pub switch_css: String,
}

pub(crate) struct Curve {
    pub id: String,
    pub name: String,
    pub points: String,
    /// When half had started, if they have.
    pub half: Option<String>,
    pub note: Mark,
    pub hits: Vec<Hit>,
}

/// Every FCP as a dot: when it was proposed, and how long it waited for the clock.
pub(crate) struct Dots {
    pub frame: Frame,
    pub label: String,
    pub y_ticks: Vec<Tick>,
    pub x_ticks: Vec<Tick>,
    /// Where each year starts.
    pub year_lines: Vec<String>,
    pub dots: Vec<Dot>,
    /// Each year's median, as steps.
    pub median: String,
    pub median_marks: Vec<Mark>,
    pub teams: Vec<SwitchTeam>,
    pub switch_css: String,
}

pub(crate) struct Dot {
    pub href: String,
    pub class: String,
    pub cx: String,
    pub cy: String,
    pub title: String,
}

pub(crate) struct SwitchTeam {
    pub id: String,
    pub name: String,
    pub fcps: usize,
}

/// rfcbot moments by weekday and hour, in UTC.
pub(crate) struct Week {
    pub width: u32,
    pub height: u32,
    /// Where the grid starts, and each cell's size, for the time zone script.
    pub left: u32,
    pub top: u32,
    pub cell: u32,
    pub hours: Vec<Tick>,
    pub days: Vec<Tick>,
    pub kinds: Vec<WeekKind>,
}

pub(crate) struct WeekKind {
    pub id: &'static str,
    pub name: &'static str,
    /// Lowercase, for running text.
    pub what: &'static str,
    pub count: String,
    pub cells: Vec<WeekCell>,
    pub note: String,
}

pub(crate) struct WeekCell {
    pub x: u32,
    pub y: u32,
    pub day: usize,
    pub hour: usize,
    pub count: usize,
    pub class: &'static str,
    pub title: String,
}

/// How long concerns took to resolve, and how long open ones have waited.
pub(crate) struct Blocking {
    pub raised: String,
    pub open: usize,
    /// When half had been resolved.
    pub half: Option<String>,
    pub rows: Vec<BlockRow>,
    /// The most repeated names, and how often.
    pub names: Vec<(String, usize)>,
}

pub(crate) struct BlockRow {
    pub span: &'static str,
    pub resolved: usize,
    pub resolved_width: String,
    pub open: usize,
    pub open_width: String,
}

/// Every FCP proposed in the last 12 months, one row each.
pub(crate) struct Streaks {
    pub width: u32,
    pub height: u32,
    pub top: String,
    pub bottom: String,
    pub months: Vec<Tick>,
    pub today: String,
    pub rows: Vec<Streak>,
}

pub(crate) struct Streak {
    pub href: String,
    pub y: String,
    pub lines: Vec<StreakLine>,
    pub hit_x: String,
    pub hit_y: String,
    pub hit_width: String,
    pub title: String,
}

pub(crate) struct StreakLine {
    pub x1: String,
    pub x2: String,
    pub class: &'static str,
}

/// A typical proposal's life by team, medians of each stage end to end.
pub(crate) struct Journey {
    pub rows: Vec<JourneyRow>,
}

pub(crate) struct JourneyRow {
    pub label: String,
    pub name: String,
    pub href: String,
    pub few: bool,
    pub decided: usize,
    pub total: i64,
    pub stages: Vec<Stretch>,
}

pub(crate) struct Stretch {
    pub class: &'static str,
    pub width: String,
    pub title: String,
}

/// The team table for the last 12 months, with a bar in every cell.
pub(crate) struct BarTable {
    pub heads: Vec<&'static str>,
    pub rows: Vec<BarRow>,
}

pub(crate) struct BarRow {
    pub label: String,
    pub name: String,
    pub href: String,
    pub few: bool,
    pub cells: Vec<BarCell>,
}

pub(crate) struct BarCell {
    pub text: String,
    pub width: String,
    /// Where the all-time value sits, and what it is.
    pub then: Option<(String, String)>,
}

/// Teams by how fast they start against how often every box is ticked.
pub(crate) struct Quad {
    pub frame: Frame,
    pub x_ticks: Vec<Tick>,
    pub y_ticks: Vec<Tick>,
    pub bubbles: Vec<Bubble>,
}

pub(crate) struct Bubble {
    pub label: String,
    pub name: String,
    pub href: String,
    pub few: bool,
    pub cx: String,
    pub cy: String,
    pub r: String,
    pub text_x: String,
    pub text_y: String,
    pub title: String,
}

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// What each year decided, stacked by outcome.
pub(crate) struct Years {
    pub frame: Frame,
    pub label: String,
    pub y_ticks: Vec<Tick>,
    pub columns: Vec<YearColumn>,
}

pub(crate) struct YearColumn {
    pub year: i16,
    pub mid: String,
    /// Too few to read a share from.
    pub few: bool,
    pub segments: Vec<Segment>,
    /// The share closed or postponed, above the column.
    pub share: Option<Mark>,
}

pub(crate) struct Segment {
    pub x: String,
    pub y: String,
    pub width: String,
    pub height: String,
    pub class: &'static str,
    pub title: String,
}

/// Each year's outcome mix, in columns as wide as the year was busy.
pub(crate) struct Mekko {
    pub frame: Frame,
    pub label: String,
    pub y_ticks: Vec<Tick>,
    pub columns: Vec<MekkoColumn>,
}

pub(crate) struct MekkoColumn {
    pub few: bool,
    pub segments: Vec<Segment>,
    /// The share closed or postponed, above the column.
    pub share: Option<Mark>,
    /// Shortened, or left out, where the column is narrow.
    pub year: Option<Mark>,
}

/// FCPs by day of Rust's six-week release cycle, one clock face per moment.
pub(crate) struct Train {
    pub width: u32,
    pub height: u32,
    pub clocks: Vec<Clock>,
}

pub(crate) struct Clock {
    pub name: &'static str,
    pub total: String,
    pub cx: String,
    pub cy: String,
    /// Where the total sits under the name.
    pub total_y: String,
    pub wedges: Vec<Wedge>,
    /// The radius of an even spread.
    pub even: String,
    pub weeks: Vec<Spoke>,
}

pub(crate) struct Wedge {
    pub path: String,
    pub class: &'static str,
    pub title: String,
}

/// A line out from the centre, with a label past its end.
pub(crate) struct Spoke {
    pub x1: String,
    pub y1: String,
    pub x2: String,
    pub y2: String,
    pub x: String,
    pub y: String,
    pub anchor: &'static str,
    pub name: String,
    pub value: String,
}

/// Waiting curves for proposals that met a concern before the clock, and those that did not.
pub(crate) struct ConcernCost {
    pub frame: Frame,
    pub y_ticks: Vec<Tick>,
    pub x_ticks: Vec<Tick>,
    pub curves: Vec<CostCurve>,
    pub hits: Vec<Hit>,
}

pub(crate) struct CostCurve {
    pub class: &'static str,
    pub name: &'static str,
    pub count: String,
    pub points: String,
    pub half: Option<String>,
    pub note: Option<Mark>,
}

/// How long proposals took to start, spread out year by year.
pub(crate) struct Ridges {
    pub frame: Frame,
    pub x_ticks: Vec<Tick>,
    pub rows: Vec<Ridge>,
}

pub(crate) struct Ridge {
    pub year: i16,
    pub base: String,
    pub area: String,
    pub median: Option<String>,
    /// Where the median tick ends above the baseline.
    pub tick_top: String,
    pub note: String,
    pub title: String,
}

/// Proposals week by week along a spiral, one turn a year.
pub(crate) struct Spiral {
    pub width: u32,
    pub height: u32,
    pub weeks: Vec<SpiralWeek>,
    pub months: Vec<Mark>,
    pub years: Vec<Mark>,
    /// Sample strokes for the key.
    pub key: Vec<(String, String)>,
    /// The busiest weeks, busiest first.
    pub busiest: Vec<String>,
}

pub(crate) struct SpiralWeek {
    pub points: String,
    pub width: String,
    pub title: String,
}

/// Who did the most of each part of the work in the last 12 months.
pub(crate) struct Ranks {
    pub since: String,
    pub lists: Vec<RankList>,
}

pub(crate) struct RankList {
    pub name: &'static str,
    pub rows: Vec<RankRow>,
}

pub(crate) struct RankRow {
    pub login: String,
    pub href: String,
    pub count: usize,
    pub width: String,
    pub title: String,
}

/// How an FCP ended, bottom to top in a stack.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Decided {
    Merged,
    ClosedEarly,
    Postponed,
    Closed,
}

impl Decided {
    const ALL: [Decided; 4] = [
        Decided::Merged,
        Decided::ClosedEarly,
        Decided::Postponed,
        Decided::Closed,
    ];

    /// The year it was decided in, and how; `None` if it decided nothing yet.
    fn of(f: &Fcp) -> Option<(i16, Decided)> {
        let (at, decided) = match f.status() {
            Status::Finished { at } => (
                at,
                match f.disposition {
                    Disposition::Merge => Decided::Merged,
                    Disposition::Postpone => Decided::Postponed,
                    Disposition::Close => Decided::Closed,
                },
            ),
            Status::ClosedEarly { at } => (at, Decided::ClosedEarly),
            Status::Proposed | Status::InFcp { .. } | Status::Cancelled { .. } => return None,
        };
        Some((TimeZone::UTC.to_datetime(at).year(), decided))
    }

    fn name(self) -> &'static str {
        match self {
            Decided::Merged => "merged",
            Decided::ClosedEarly => "closed early",
            Decided::Postponed => "postponed",
            Decided::Closed => "closed",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Decided::Merged => "n-merge",
            Decided::ClosedEarly => "n-early",
            Decided::Postponed => "n-postpone",
            Decided::Closed => "n-close",
        }
    }

    fn rejected(self) -> bool {
        matches!(self, Decided::Postponed | Decided::Closed)
    }
}

/// The share closed or postponed, for every team and year.
pub(crate) struct Heat {
    /// Two-digit years.
    pub years: Vec<String>,
    pub rows: Vec<HeatRow>,
}

pub(crate) struct HeatRow {
    /// `None` for all teams.
    pub team: Option<String>,
    pub href: String,
    pub name: String,
    pub decided: usize,
    pub few: bool,
    pub cells: Vec<Option<HeatCell>>,
    /// Across all years.
    pub share: String,
}

pub(crate) struct HeatCell {
    pub class: &'static str,
    pub share: String,
    pub title: String,
}

/// Each team on six measures, the last 12 months against all time.
pub(crate) struct ThenNow {
    pub width: u32,
    pub height: u32,
    pub grid_top: String,
    pub grid_bottom: String,
    pub panels: Vec<Panel>,
    pub rows: Vec<TeamRow>,
}

pub(crate) struct Panel {
    pub x: String,
    pub title: &'static str,
    pub ticks: Vec<Tick>,
}

pub(crate) struct TeamRow {
    pub label: String,
    pub name: String,
    pub href: String,
    pub decided: usize,
    pub few: bool,
    pub band: String,
    pub y: String,
    pub text_y: String,
    pub pairs: Vec<Pair>,
}

pub(crate) struct Pair {
    pub now: Option<String>,
    pub then: Option<String>,
    pub hit_x: String,
    pub title: String,
}

/// One team's measures, as `then_now` charts them.
pub(crate) struct TeamMeasures<'a> {
    pub label: &'a str,
    pub name: &'a str,
    pub now: Measures,
    pub then: Measures,
}

/// Fewer decided in a year than this make its share too noisy to show.
const SHARE_FROM: usize = 10;

/// Teams with fewer FCPs get no switch or curve of their own.
const SWITCH_FROM: usize = 10;

const WEEK: SignedDuration = SignedDuration::from_hours(7 * 24);
const DAY: f64 = 86_400.0;

/// Stages of the flow, column by column.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Proposed,
    Started,
    ClosedBefore,
    CancelledBefore,
    Waiting,
    Merged,
    Closed,
    Postponed,
    ClosedEarly,
    CancelledAfter,
    InFcp,
    SentBack,
    IssueClosed,
    IssueOpen,
}

impl Stage {
    const COLUMNS: [&'static [Stage]; 4] = [
        &[Stage::Proposed],
        &[
            Stage::Started,
            Stage::ClosedBefore,
            Stage::CancelledBefore,
            Stage::Waiting,
        ],
        &[
            Stage::Merged,
            Stage::Closed,
            Stage::Postponed,
            Stage::ClosedEarly,
            Stage::CancelledAfter,
            Stage::InFcp,
            Stage::SentBack,
        ],
        &[Stage::IssueClosed, Stage::IssueOpen],
    ];

    fn name(self) -> &'static str {
        match self {
            Stage::Proposed => "Proposed",
            Stage::Started => "Clock started",
            Stage::ClosedBefore => "Issue closed before starting",
            Stage::CancelledBefore => "Cancelled before starting",
            Stage::Waiting => "Still collecting sign-offs",
            Stage::Merged => "Merged",
            Stage::Closed => "Closed",
            Stage::Postponed => "Postponed",
            Stage::ClosedEarly => "Issue closed during the clock",
            Stage::CancelledAfter => "Cancelled after starting",
            Stage::InFcp => "In the clock now",
            Stage::SentBack => "Sent back, waiting again",
            Stage::IssueClosed => "Issue closed",
            Stage::IssueOpen => "Decided, issue still open",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Stage::Proposed | Stage::Started | Stage::IssueClosed => "n-all",
            Stage::ClosedBefore | Stage::CancelledBefore | Stage::CancelledAfter => "n-gone",
            Stage::Waiting | Stage::InFcp | Stage::SentBack => "n-live",
            Stage::Merged => "n-merge",
            Stage::Closed => "n-close",
            Stage::Postponed => "n-postpone",
            Stage::ClosedEarly => "n-early",
            Stage::IssueOpen => "n-follow",
        }
    }
}

impl Ctx<'_> {
    pub(super) fn tide(&self) -> Option<Tide> {
        let first = self.fcps().iter().map(|f| f.proposed_at).min()?;
        let mut samples = Vec::new();
        let mut t = monday(first);
        while t < self.now {
            samples.push(t);
            t += WEEK;
        }
        samples.push(self.now);
        let counts: Vec<[usize; 2]> = samples
            .iter()
            .map(|&t| {
                let mut c = [0; 2];
                for f in self.fcps() {
                    match f.status_at(t) {
                        Some(Status::Proposed) => c[0] += 1,
                        Some(Status::InFcp { .. }) => c[1] += 1,
                        _ => {}
                    }
                }
                c
            })
            .collect();
        let total = |c: &[usize; 2]| c[0] + c[1];
        let top = round_up(counts.iter().map(total).max().unwrap_or(0), 20);

        let frame = Frame::new(1000, 300, [14.0, 16.0, 26.0, 40.0]);
        let x = frame.x((samples[0].as_second() as f64, self.now.as_second() as f64));
        let y = frame.y((0.0, top as f64));
        let at = |t: Timestamp| x.at(t.as_second() as f64);
        let y_ticks = (0..=top)
            .step_by(20)
            .map(|v| Tick::new(y.at(v as f64), v.to_string()))
            .collect();
        let years = TimeZone::UTC.to_datetime(samples[0]).year()
            ..=TimeZone::UTC.to_datetime(self.now).year();
        let x_ticks = years
            .filter_map(|year| {
                let mid = TimeZone::UTC
                    .to_timestamp(jiff::civil::date(year, 7, 1).at(0, 0, 0, 0))
                    .ok()?;
                (samples[0] <= mid && mid <= self.now).then(|| Tick::new(at(mid), year.to_string()))
            })
            .collect();

        let tops: Vec<(f64, f64)> = samples
            .iter()
            .zip(&counts)
            .map(|(&t, c)| (at(t), y.at(total(c) as f64)))
            .collect();
        let fcp_line: Vec<(f64, f64)> = samples
            .iter()
            .zip(&counts)
            .map(|(&t, c)| (at(t), y.at(c[1] as f64)))
            .collect();
        let base = [(at(self.now), y.at(0.0)), (at(samples[0]), y.at(0.0))];
        let waiting = points(tops.iter().copied().chain(fcp_line.iter().rev().copied()));
        let in_fcp = points(fcp_line.iter().copied().chain(base));

        let width = frame.plot_width() / samples.len() as f64;
        let weeks = samples
            .iter()
            .zip(&counts)
            .enumerate()
            .map(|(i, (&t, c))| {
                let when = if i + 1 == samples.len() {
                    "Now".to_owned()
                } else {
                    format!("Week of {}", date(t))
                };
                Hit {
                    x: px(at(t) - width / 2.0),
                    width: px(width),
                    cx: px(at(t)),
                    ys: format!("{} {}", px(tops[i].1), px(fcp_line[i].1)),
                    title: format!(
                        "{when}: {} collecting sign-offs, {} in the 10-day clock",
                        c[0], c[1]
                    ),
                }
            })
            .collect();

        let peak = (0..samples.len()).max_by_key(|&i| (total(&counts[i]), i))?;
        let last = samples.len() - 1;
        let mark = |i: usize, label: String| Mark {
            x: px(tops[i].0),
            y: px(tops[i].1),
            label,
        };
        let mut marks = vec![mark(last, format!("now {}", total(&counts[last])))];
        if peak != last {
            let when = TimeZone::UTC.to_datetime(samples[peak]).strftime("%b %Y");
            marks.push(mark(peak, format!("peak {}, {when}", total(&counts[peak]))));
        }
        Some(Tide {
            label: format!(
                "Live FCPs each week since {}: {} now, at most {}",
                TimeZone::UTC.to_datetime(samples[0]).year(),
                total(&counts[last]),
                total(&counts[peak]),
            ),
            frame,
            y_ticks,
            x_ticks,
            waiting,
            in_fcp,
            outline: points(tops),
            marks,
            weeks,
        })
    }
}

impl Ctx<'_> {
    pub(super) fn flow(&self) -> Option<Flow> {
        let mut paths: Vec<Vec<Stage>> = Vec::new();
        for f in self.fcps() {
            let mut path = vec![Stage::Proposed];
            let status = f.status();
            let closed_issue =
                f.transitions.last().map(|t| &t.kind) == Some(&TransitionKind::IssueClosed);
            // A few FCPs finished without rfcbot's start comment.
            let started = f.started_at().is_some() || matches!(status, Status::Finished { .. });
            if !started {
                path.push(match status {
                    Status::Cancelled { .. } if closed_issue => Stage::ClosedBefore,
                    Status::Cancelled { .. } => Stage::CancelledBefore,
                    _ => Stage::Waiting,
                });
            } else {
                path.push(Stage::Started);
                path.push(match status {
                    Status::Finished { .. } => match f.disposition {
                        Disposition::Merge => Stage::Merged,
                        Disposition::Close => Stage::Closed,
                        Disposition::Postpone => Stage::Postponed,
                    },
                    Status::ClosedEarly { .. } => Stage::ClosedEarly,
                    Status::Cancelled { .. } => Stage::CancelledAfter,
                    Status::InFcp { .. } => Stage::InFcp,
                    Status::Proposed => Stage::SentBack,
                });
                if matches!(status, Status::Finished { .. }) {
                    let open = self
                        .ix
                        .issue(&f.issue)
                        .is_some_and(|i| i.state == IssueState::Open);
                    path.push(if open {
                        Stage::IssueOpen
                    } else {
                        Stage::IssueClosed
                    });
                }
            }
            paths.push(path);
        }
        let total = paths.len();
        if total == 0 {
            return None;
        }
        let mut nodes: BTreeMap<Stage, usize> = Default::default();
        let mut links: BTreeMap<(Stage, Stage), usize> = Default::default();
        for path in &paths {
            for s in path {
                *nodes.entry(*s).or_default() += 1;
            }
            for w in path.windows(2) {
                *links.entry((w[0], w[1])).or_default() += 1;
            }
        }

        let (width, height, top, gap, node_w) = (1000u32, 460.0, 10.0, 18.0, 14.0);
        let columns = [10.0, 280.0, 550.0, 800.0];
        let scale = (height - 2.0 * top - gap * 6.0) / total as f64;
        // Top of each node, and how far its outgoing and incoming bands have stacked.
        let mut place: BTreeMap<Stage, (f64, f64, f64, f64)> = Default::default();
        let mut out_nodes = Vec::new();
        for (col, stages) in Stage::COLUMNS.iter().enumerate() {
            let mut y = top;
            for &stage in *stages {
                let Some(&n) = nodes.get(&stage) else {
                    continue;
                };
                let h = (n as f64 * scale).max(1.5);
                let x = columns[col];
                place.insert(stage, (x, y, 0.0, 0.0));
                out_nodes.push(Node {
                    x: px(x),
                    y: px(y),
                    height: px(h),
                    class: stage.class(),
                    name: stage.name(),
                    count: thousands(n as i64),
                    label_x: px(x + node_w + 6.0),
                    label_y: px(y + (h / 2.0).min(12.0) + 4.0),
                });
                y += h + gap;
            }
        }
        let mut bands = Vec::new();
        for (&(a, b), &n) in &links {
            let h = (n as f64 * scale).max(1.0);
            let (xa, ya) = {
                let p = place.get_mut(&a)?;
                let at = (p.0 + node_w, p.1 + p.2);
                p.2 += h;
                at
            };
            let (xb, yb) = {
                let p = place.get_mut(&b)?;
                let at = (p.0, p.1 + p.3);
                p.3 += h;
                at
            };
            let xm = (xa + xb) / 2.0;
            let from = nodes[&a];
            bands.push(Band {
                d: format!(
                    "M{},{} C{},{} {},{} {},{} L{},{} C{},{} {},{} {},{} Z",
                    px(xa),
                    px(ya),
                    px(xm),
                    px(ya),
                    px(xm),
                    px(yb),
                    px(xb),
                    px(yb),
                    px(xb),
                    px(yb + h),
                    px(xm),
                    px(yb + h),
                    px(xm),
                    px(ya + h),
                    px(xa),
                    px(ya + h),
                ),
                class: b.class(),
                title: format!(
                    "{} → {}: {} ({}% of {})",
                    a.name(),
                    b.name(),
                    thousands(n as i64),
                    (n * 100 + from / 2) / from,
                    thousands(from as i64),
                ),
            });
        }
        let reverted = self
            .fcps()
            .iter()
            .filter(|f| {
                f.transitions
                    .iter()
                    .any(|t| matches!(t.kind, TransitionKind::Reverted { .. }))
            })
            .count();
        Some(Flow {
            width,
            height: height as u32,
            label: format!(
                "Where all {} FCPs ended up: {} merged, {} still live",
                thousands(total as i64),
                thousands(nodes.get(&Stage::Merged).copied().unwrap_or(0) as i64),
                [Stage::Waiting, Stage::InFcp, Stage::SentBack]
                    .iter()
                    .filter_map(|s| nodes.get(s))
                    .sum::<usize>(),
            ),
            reverted,
            bands,
            nodes: out_nodes,
        })
    }
}

impl<'a> Ctx<'a> {
    /// Teams a chart can switch to, busiest first.
    fn switch_teams(&self) -> Vec<&'a Team> {
        let mut teams: Vec<(usize, &Team)> = self
            .ix
            .data
            .teams
            .iter()
            .map(|t| (self.ix.fcps_of_team(t.label.as_str()).count(), t))
            .filter(|(n, _)| *n >= SWITCH_FROM)
            .collect();
        teams.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        teams.into_iter().map(|(_, t)| t).collect()
    }

    pub(super) fn waiting(&self) -> Waiting {
        let (grid, hover, edges) = (wait_grid(), WAIT_HOVER, wait_hover_edges());
        let frame = Frame::new(1000, 320, [14.0, 20.0, 28.0, 44.0]);
        let x = frame.log_x((grid[0], 3650.0));
        let y = frame.y((0.0, 1.0));
        let (grid_after, hover_after) = (after(&grid), after(&hover.map(|(d, _)| d)));
        let all_waits: Vec<Wait> = self.fcps().iter().map(|f| f.wait(self.now)).collect();
        let all_hover = still_waiting(&all_waits, &hover_after);
        let curve = |id: &str, name: &str, waits: &[Wait]| {
            let shares = still_waiting(waits, &grid_after);
            let on_hover = still_waiting(waits, &hover_after);
            let half = grid
                .iter()
                .zip(&shares)
                .find(|(_, s)| **s <= 0.5)
                .map(|(d, _)| *d);
            let six_months = 182.0;
            let at_six = still_waiting(waits, &after(&[six_months]))[0];
            // Teams are told apart by how many still wait at six months, all teams by its median.
            let note = match half {
                Some(d) if id.is_empty() => Mark {
                    x: px(x.at(d) + 6.0),
                    y: px(y.at(0.5) - 6.0),
                    label: format!("all teams: half start within {}", span(d)),
                },
                _ => Mark {
                    x: px(x.at(six_months) + 6.0),
                    y: px(y.at(at_six) - 8.0),
                    label: format!("{} still waiting after 6 months", percent(at_six)),
                },
            };
            let hits = hover
                .iter()
                .zip(&on_hover)
                .zip(&all_hover)
                .zip(edges.windows(2))
                .map(|((((days, label), share), all), edge)| {
                    let compare = if id.is_empty() {
                        String::new()
                    } else {
                        format!(" (all teams {})", percent(*all))
                    };
                    Hit {
                        x: px(x.at(edge[0])),
                        width: px(x.at(edge[1]) - x.at(edge[0])),
                        cx: px(x.at(*days)),
                        ys: px(y.at(*share)),
                        title: format!(
                            "{name}: {} still waiting after {label}{compare}",
                            percent(*share)
                        ),
                    }
                })
                .collect();
            Curve {
                id: id.to_owned(),
                name: name.to_owned(),
                points: points(grid.iter().zip(&shares).map(|(d, s)| (x.at(*d), y.at(*s)))),
                half: half.map(span),
                note,
                hits,
            }
        };
        let all = curve("", "All teams", &all_waits);
        let teams: Vec<Curve> = self
            .switch_teams()
            .into_iter()
            .map(|t| {
                let label = t.label.as_str();
                let waits: Vec<Wait> = self
                    .ix
                    .fcps_of_team(label)
                    .map(|f| f.wait(self.now))
                    .collect();
                curve(label, &t.name, &waits)
            })
            .collect();
        let switch_css = teams
            .iter()
            .map(|c| {
                format!(
                    "#wait:has(#wait-{0}:checked) .t-{0}{{display:inline}}",
                    c.id
                )
            })
            .collect();
        Waiting {
            y_ticks: [0.0, 0.25, 0.5, 0.75, 1.0]
                .into_iter()
                .map(|s| Tick::new(y.at(s), percent(s)))
                .collect(),
            x_ticks: wait_ticks(&x),
            frame,
            all,
            teams,
            switch_css,
        }
    }
}

impl Ctx<'_> {
    pub(super) fn concern_cost(&self) -> ConcernCost {
        let (grid, edges) = (wait_grid(), wait_hover_edges());
        let frame = Frame::new(1000, 320, [14.0, 20.0, 28.0, 44.0]);
        let x = frame.log_x((grid[0], 3650.0));
        let y = frame.y((0.0, 1.0));
        let (grid_after, hover_after) = (after(&grid), after(&WAIT_HOVER.map(|(d, _)| d)));
        let (mut met, mut clear) = (Vec::new(), Vec::new());
        for f in self.fcps() {
            let wait = f.wait(self.now);
            let ended = f.proposed_at + wait.waited;
            // Untimed concerns cannot be placed before or after the clock.
            let blocked = f
                .concerns
                .iter()
                .any(|c| c.raised.as_ref().is_some_and(|r| r.at <= ended));
            if blocked { &mut met } else { &mut clear }.push(wait);
        }
        let groups = [
            ("met", "with a concern", &met),
            ("clear", "without", &clear),
        ];
        let curves = groups
            .iter()
            .map(|(class, name, waits)| {
                let shares = still_waiting(waits, &grid_after);
                let half = grid
                    .iter()
                    .zip(&shares)
                    .find(|(_, s)| **s <= 0.5)
                    .map(|(d, _)| *d);
                CostCurve {
                    class,
                    name,
                    count: thousands(waits.len() as i64),
                    points: points(grid.iter().zip(&shares).map(|(d, s)| (x.at(*d), y.at(*s)))),
                    half: half.map(span),
                    note: half.map(|d| Mark {
                        x: px(x.at(d) + 6.0),
                        y: px(y.at(0.5) - 6.0),
                        label: format!("{name}: half start within {}", span(d)),
                    }),
                }
            })
            .collect();
        let on_hover: Vec<Vec<f64>> = groups
            .iter()
            .map(|(_, _, w)| still_waiting(w, &hover_after))
            .collect();
        let hits = WAIT_HOVER
            .iter()
            .enumerate()
            .zip(edges.windows(2))
            .map(|((i, (days, label)), edge)| Hit {
                x: px(x.at(edge[0])),
                width: px(x.at(edge[1]) - x.at(edge[0])),
                cx: px(x.at(*days)),
                ys: on_hover
                    .iter()
                    .map(|s| px(y.at(s[i])))
                    .collect::<Vec<_>>()
                    .join(" "),
                title: format!(
                    "Still waiting after {label}:\n{} with a concern\n{} without",
                    percent(on_hover[0][i]),
                    percent(on_hover[1][i])
                ),
            })
            .collect();
        ConcernCost {
            y_ticks: [0.0, 0.25, 0.5, 0.75, 1.0]
                .into_iter()
                .map(|s| Tick::new(y.at(s), percent(s)))
                .collect(),
            x_ticks: wait_ticks(&x),
            frame,
            curves,
            hits,
        }
    }
}

/// The value of a sampled curve at `days`, from the nearest sample.
fn curve_at(at: &[f64], curve: &[f64], days: f64) -> f64 {
    let i = at.partition_point(|a| *a < days).min(curve.len() - 1);
    curve[i]
}

impl Ctx<'_> {
    pub(super) fn ridges(&self) -> Option<Ridges> {
        const SAMPLES: usize = 160;
        // Fast starts run from seconds to hours, so the scale starts at a minute.
        let (low, high) = (1.0 / 1440.0_f64, 3650.0_f64);
        // Kernel width in decades: narrow enough to keep a week apart from a month.
        let width = 0.15;
        // Per proposal year: days to start of those that started, and how many never did.
        let mut years: BTreeMap<i16, (Vec<f64>, usize)> = BTreeMap::new();
        for f in self.fcps() {
            let year = TimeZone::UTC.to_datetime(f.proposed_at).year();
            let wait = f.wait(self.now);
            let entry = years.entry(year).or_default();
            if wait.started {
                entry.0.push(wait.waited.as_secs_f64() / DAY);
            } else {
                entry.1 += 1;
            }
        }
        let at: Vec<f64> = (0..SAMPLES)
            .map(|i| low * (high / low).powf(i as f64 / (SAMPLES - 1) as f64))
            .collect();
        let density = |days: &[f64]| -> Vec<f64> {
            let logs: Vec<f64> = days.iter().map(|d| d.clamp(low, high).log10()).collect();
            let norm = (logs.len().max(1) as f64) * width * std::f64::consts::TAU.sqrt();
            at.iter()
                .map(|x| {
                    let x = x.log10();
                    logs.iter()
                        .map(|l| (-0.5 * ((x - l) / width).powi(2)).exp())
                        .sum::<f64>()
                        / norm
                })
                .collect()
        };
        let curves: Vec<(i16, Vec<f64>)> = years
            .iter()
            .map(|(&y, (days, _))| (y, density(days)))
            .collect();
        // Small years would set a spiky scale; theirs is capped instead.
        let top = curves
            .iter()
            .filter(|(year, _)| years[year].0.len() >= 100)
            .flat_map(|(_, c)| c.iter().copied())
            .fold(0.0, f64::max)
            .max(f64::EPSILON);
        let (pitch, reach) = (34.0, 46.0);
        let frame = Frame::new(
            1000,
            (reach + pitch * curves.len() as f64 + 30.0) as u32,
            [reach, 170.0, 28.0, 56.0],
        );
        let x = frame.log_x((low, high));
        let rows = curves
            .iter()
            .enumerate()
            .map(|(i, (year, curve))| {
                let base = reach + pitch * (i as f64 + 1.0);
                let lift = |v: f64| base - (v / top).min(1.15) * reach;
                let (days, never) = &years[year];
                let mut sorted = days.clone();
                sorted.sort_by(f64::total_cmp);
                let median = sorted.get(sorted.len() / 2).copied();
                let total = days.len() + never;
                Ridge {
                    year: *year,
                    base: px(base),
                    area: points(
                        std::iter::once((x.at(low), base))
                            .chain(at.iter().zip(curve).map(|(d, v)| (x.at(*d), lift(*v))))
                            .chain([(x.at(high), base)]),
                    ),
                    median: median.map(|d| px(x.at(d))),
                    // The tick rises to the ridge, so the year below hides only its foot.
                    tick_top: px(median.map_or(base, |d| lift(curve_at(&at, curve, d)))),
                    note: format!(
                        "{} · {} never started",
                        thousands(total as i64),
                        percent(*never as f64 / total.max(1) as f64)
                    ),
                    title: format!(
                        "{year}: {} proposed, {} started{}",
                        total,
                        days.len(),
                        median.map_or(String::new(), |d| format!(", half within {}", span(d)))
                    ),
                }
            })
            .collect::<Vec<_>>();
        (!rows.is_empty()).then(|| Ridges {
            x_ticks: [
                (1.0 / 1440.0, "1 minute"),
                (1.0 / 24.0, "1 hour"),
                (1.0, "1 day"),
                (7.0, "1 week"),
                (30.0, "1 month"),
                (365.0, "1 year"),
            ]
            .into_iter()
            .map(|(d, label)| Tick::new(x.at(d), label))
            .collect(),
            frame,
            rows,
        })
    }
}

impl Ctx<'_> {
    pub(super) fn spiral(&self) -> Option<Spiral> {
        let mut counts: BTreeMap<Timestamp, usize> = BTreeMap::new();
        for f in self.fcps() {
            *counts.entry(monday(f.proposed_at)).or_default() += 1;
        }
        let (&first, &last) = (counts.keys().next()?, counts.keys().next_back()?);
        let first_year = TimeZone::UTC.to_datetime(first).year();
        let origin = TimeZone::UTC
            .to_timestamp(jiff::civil::date(first_year, 1, 1).at(0, 0, 0, 0))
            .ok()?;
        let busiest = counts.values().copied().max()?;
        let (cx, cy, r0, pitch, widest) = (380.0, 380.0, 40.0, 26.0, 20.0);
        let year = 365.2425 * DAY;
        let point = |t: Timestamp| {
            let turns = t.duration_since(origin).as_secs_f64() / year;
            let (a, r) = (turns * std::f64::consts::TAU, r0 + pitch * turns);
            (cx + r * a.sin(), cy - r * a.cos())
        };
        let stroke = |n: usize| 0.8 + n as f64 / busiest as f64 * (widest - 0.8);
        let weeks = std::iter::successors(Some(first), |w| {
            Some(*w + SignedDuration::from_hours(7 * 24))
        })
        .take_while(|w| *w <= last)
        .map(|week| {
            let n = counts.get(&week).copied().unwrap_or(0);
            SpiralWeek {
                points: points((0..=4).map(|i| {
                    point(week + SignedDuration::from_secs_f64(f64::from(i) * 7.0 * DAY / 4.0))
                })),
                width: px(stroke(n)),
                title: format!("Week of {}: {n} proposed", date(week)),
            }
        })
        .collect();
        let turns = last.duration_since(origin).as_secs_f64() / year;
        let outer = r0 + pitch * turns + widest / 2.0 + 14.0;
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
        .iter()
        .enumerate()
        .map(|(m, name)| {
            let a = (m as f64 + 0.5) / 12.0 * std::f64::consts::TAU;
            Mark {
                x: px(cx + outer * a.sin()),
                y: px(cy - outer * a.cos() + 4.0),
                label: (*name).to_owned(),
            }
        })
        .collect();
        let last_year = TimeZone::UTC.to_datetime(last).year();
        let years = (first_year..=last_year)
            .map(|y| {
                let r = r0 + pitch * f64::from(y - first_year);
                Mark {
                    x: px(cx - 4.0),
                    y: px(cy - r + 4.0),
                    label: y.to_string(),
                }
            })
            .collect();
        let mut ranked: Vec<(&Timestamp, &usize)> = counts.iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        Some(Spiral {
            width: 1000,
            height: 760,
            weeks,
            months,
            years,
            key: [1, busiest / 2, busiest]
                .into_iter()
                .map(|n| (n.to_string(), px(stroke(n))))
                .collect(),
            busiest: ranked
                .iter()
                .take(5)
                .map(|(w, n)| format!("{}: {n}", date(**w)))
                .collect(),
        })
    }
}

impl Ctx<'_> {
    pub(super) fn ranks(&self) -> Ranks {
        const TOP: usize = 10;
        let since = self.now - SignedDuration::from_hours(365 * 24);
        let mut tallies: [(&'static str, &'static str, BTreeMap<&str, usize>); 4] = [
            ("FCPs proposed", "proposed", BTreeMap::new()),
            ("Boxes ticked", "ticked a box on", BTreeMap::new()),
            ("Concerns raised", "raised", BTreeMap::new()),
            ("Concerns resolved", "resolved", BTreeMap::new()),
        ];
        for f in self.fcps() {
            if f.proposed_at >= since {
                *tallies[0].2.entry(f.initiator.as_str()).or_default() += 1;
                for r in f.reviews.iter().filter(|r| r.approved) {
                    *tallies[1].2.entry(r.reviewer.as_str()).or_default() += 1;
                }
            }
            for c in &f.concerns {
                if let Some(r) = c.raised.as_ref().filter(|r| r.at >= since) {
                    *tallies[2].2.entry(r.by.as_str()).or_default() += 1;
                }
                if let ConcernState::Resolved {
                    resolution: Some(a),
                } = &c.state
                    && a.at >= since
                {
                    *tallies[3].2.entry(a.by.as_str()).or_default() += 1;
                }
            }
        }
        let lists = tallies
            .into_iter()
            .map(|(name, verb, tally)| {
                let mut ranked: Vec<(&str, usize)> = tally.into_iter().collect();
                ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
                ranked.truncate(TOP);
                let most = ranked.first().map_or(1, |r| r.1).max(1);
                RankList {
                    name,
                    rows: ranked
                        .into_iter()
                        .map(|(login, count)| RankRow {
                            login: login.to_owned(),
                            href: person_path(login),
                            count,
                            width: format!("{:.1}%", count as f64 / most as f64 * 100.0),
                            title: format!(
                                "{login} {verb} {count} {}",
                                match (verb, count) {
                                    ("ticked a box on", 1) => "FCP",
                                    ("ticked a box on", _) => "FCPs",
                                    ("proposed", 1) => "FCP",
                                    ("proposed", _) => "FCPs",
                                    (_, 1) => "concern",
                                    _ => "concerns",
                                }
                            ),
                        })
                        .collect(),
                }
            })
            .collect();
        Ranks {
            since: date(since),
            lists,
        }
    }
}

/// Days a waiting curve is sampled at: every 15% from six hours, smooth enough for a curve.
fn wait_grid() -> Vec<f64> {
    std::iter::successors(Some(0.25), |d| Some(d * 1.15))
        .take_while(|&d| d <= 3650.0)
        .collect()
}

/// Days a waiting curve can be read at on hover.
const WAIT_HOVER: [(f64, &str); 12] = [
    (1.0, "1 day"),
    (3.0, "3 days"),
    (7.0, "1 week"),
    (14.0, "2 weeks"),
    (30.0, "1 month"),
    (61.0, "2 months"),
    (91.0, "3 months"),
    (182.0, "6 months"),
    (365.0, "1 year"),
    (730.0, "2 years"),
    (1095.0, "3 years"),
    (1826.0, "5 years"),
];

/// Where hover targets meet: halfway, in log terms, between neighbours.
fn wait_hover_edges() -> Vec<f64> {
    std::iter::once(0.25)
        .chain(WAIT_HOVER.windows(2).map(|w| (w[0].0 * w[1].0).sqrt()))
        .chain([3650.0])
        .collect()
}

fn wait_ticks(x: &Scale) -> Vec<Tick> {
    [
        (1.0, "1 day"),
        (7.0, "1 week"),
        (30.0, "1 month"),
        (182.0, "6 months"),
        (365.0, "1 year"),
        (1095.0, "3 years"),
    ]
    .into_iter()
    .map(|(d, label)| Tick::new(x.at(d), label))
    .collect()
}

fn after(days: &[f64]) -> Vec<SignedDuration> {
    days.iter()
        .map(|d| SignedDuration::from_secs_f64(d * DAY))
        .collect()
}

type Tally = [usize; 4];

fn by_year<'a>(fcps: impl Iterator<Item = &'a Fcp>) -> BTreeMap<i16, Tally> {
    let mut counts: BTreeMap<i16, Tally> = BTreeMap::new();
    for (year, decided) in fcps.filter_map(Decided::of) {
        counts.entry(year).or_default()[decided as usize] += 1;
    }
    counts
}

fn rejected(c: &Tally) -> usize {
    Decided::ALL
        .iter()
        .zip(c)
        .filter(|(d, _)| d.rejected())
        .map(|(_, k)| k)
        .sum()
}

impl Ctx<'_> {
    pub(super) fn heat(&self) -> Option<Heat> {
        let all = by_year(self.fcps().iter());
        let (&first, &last) = (all.keys().next()?, all.keys().next_back()?);
        let row = |team: Option<(&str, &str)>, counts: BTreeMap<i16, Tally>| {
            let name = team.map_or("All teams", |(_, name)| name);
            let total = counts.values().fold(Tally::default(), |mut t, c| {
                t.iter_mut().zip(c).for_each(|(t, c)| *t += c);
                t
            });
            let decided: usize = total.iter().sum();
            let cells = (first..=last)
                .map(|year| {
                    let c = counts.get(&year)?;
                    let n: usize = c.iter().sum();
                    let k = rejected(c);
                    let share = k as f64 / n as f64;
                    Some(HeatCell {
                        class: if n < SHARE_FROM {
                            "few"
                        } else {
                            heat_class(share)
                        },
                        share: if n < SHARE_FROM {
                            format!("{k} of {n}")
                        } else {
                            percent(share)
                        },
                        title: format!(
                            "{name}, {year}: {k} of {n} closed or postponed ({})",
                            percent(share)
                        ),
                    })
                })
                .collect();
            HeatRow {
                team: team.map(|(label, _)| label.to_owned()),
                href: team.map(|(label, _)| team_path(label)).unwrap_or_default(),
                name: name.to_owned(),
                decided,
                few: decided < SHARE_FROM,
                cells,
                share: if decided < SHARE_FROM {
                    "–".to_owned()
                } else {
                    percent(rejected(&total) as f64 / decided as f64)
                },
            }
        };
        let mut teams: Vec<HeatRow> = self
            .ix
            .data
            .teams
            .iter()
            .map(|t| {
                let label = t.label.as_str();
                row(Some((label, &t.name)), by_year(self.ix.fcps_of_team(label)))
            })
            .filter(|r| r.decided > 0)
            .collect();
        teams.sort_by(|a, b| b.decided.cmp(&a.decided).then_with(|| a.name.cmp(&b.name)));
        Some(Heat {
            years: (first..=last).map(|y| format!("{:02}", y % 100)).collect(),
            rows: std::iter::once(row(None, all)).chain(teams).collect(),
        })
    }

    pub(super) fn years(&self) -> Option<Years> {
        let counts = by_year(self.fcps().iter());
        let (&first, &last) = (counts.keys().next()?, counts.keys().next_back()?);
        let top = round_up(counts.values().map(|c| c.iter().sum()).max()?, 100);
        let frame = Frame::new(1000, 310, [20.0, 10.0, 28.0, 44.0]);
        let y = frame.y((0.0, top as f64));
        let slot = frame.plot_width() / f64::from(last - first + 1);
        let width = slot * 0.62;
        let columns = (first..=last)
            .map(|year| {
                let c = counts.get(&year).copied().unwrap_or_default();
                let n: usize = c.iter().sum();
                let mid = frame.edges[0] + slot * (f64::from(year - first) + 0.5);
                let mut below = 0;
                let segments = Decided::ALL
                    .iter()
                    .zip(c)
                    .filter(|(_, k)| *k > 0)
                    .map(|(d, k)| {
                        let (y0, y1) = (y.at(below as f64), y.at((below + k) as f64));
                        below += k;
                        Segment {
                            x: px(mid - width / 2.0),
                            y: px(y1),
                            width: px(width),
                            // A hairline of background between segments.
                            height: px((y0 - y1 - 1.5).max(0.8)),
                            class: d.class(),
                            title: format!(
                                "{year}: {k} {} of {n} ({})",
                                d.name(),
                                percent(k as f64 / n as f64)
                            ),
                        }
                    })
                    .collect();
                let few = n < SHARE_FROM;
                YearColumn {
                    year,
                    mid: px(mid),
                    few,
                    segments,
                    share: (!few).then(|| Mark {
                        x: px(mid),
                        y: px(y.at(n as f64) - 8.0),
                        label: percent(rejected(&c) as f64 / n as f64),
                    }),
                }
            })
            .collect::<Vec<_>>();
        Some(Years {
            label: format!(
                "FCPs decided each year by outcome, {first} to {last}; the share closed or postponed: {}",
                columns
                    .iter()
                    .filter_map(|c| Some(format!("{} {}", c.year, c.share.as_ref()?.label)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            y_ticks: (0..=top)
                .step_by(100)
                .map(|v| Tick::new(y.at(v as f64), v.to_string()))
                .collect(),
            frame,
            columns,
        })
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Days,
    Share,
}

/// What the team charts compare, in the order `values` gives them.
const MEASURES: [(&str, Unit); 6] = [
    ("Days open before", Unit::Days),
    ("Days to start", Unit::Days),
    ("Days to close after", Unit::Days),
    ("Every box ticked", Unit::Share),
    ("Sent back", Unit::Share),
    ("Closed or postponed", Unit::Share),
];

type Values = [Option<f64>; MEASURES.len()];

fn values(m: &Measures) -> Values {
    let share = |k: usize| (m.decided > 0).then(|| k as f64 / m.decided as f64);
    let days = |d: Option<i64>| d.map(|d| d as f64);
    [
        days(m.before),
        days(m.wait),
        days(m.after),
        share(m.unanimous),
        share(m.reverted),
        share(m.rejected),
    ]
}

impl Ctx<'_> {
    pub(super) fn mekko(&self) -> Option<Mekko> {
        let counts = by_year(self.fcps().iter());
        let (&first, &last) = (counts.keys().next()?, counts.keys().next_back()?);
        let total: usize = counts.values().flatten().sum();
        let frame = Frame::new(1000, 300, [24.0, 10.0, 28.0, 44.0]);
        let y = frame.y((0.0, 1.0));
        let gap = 3.0;
        let usable = frame.plot_width() - gap * (counts.len() - 1) as f64;
        let mut x = frame.edges[0];
        let columns: Vec<MekkoColumn> = counts
            .iter()
            .map(|(&year, c)| {
                let n: usize = c.iter().sum();
                let width = n as f64 / total as f64 * usable;
                let mid = x + width / 2.0;
                let mut below = 0;
                let segments = Decided::ALL
                    .iter()
                    .zip(c)
                    .filter(|(_, k)| **k > 0)
                    .map(|(d, &k)| {
                        let share = |k: usize| k as f64 / n as f64;
                        let (y0, y1) = (y.at(share(below)), y.at(share(below + k)));
                        below += k;
                        Segment {
                            x: px(x),
                            y: px(y1),
                            width: px(width),
                            height: px((y0 - y1 - 1.5).max(0.8)),
                            class: d.class(),
                            title: format!(
                                "{year}: {k} {} of {n} ({})",
                                d.name(),
                                percent(share(k))
                            ),
                        }
                    })
                    .collect();
                let few = n < SHARE_FROM;
                let column = MekkoColumn {
                    few,
                    segments,
                    share: (!few && width > 30.0).then(|| Mark {
                        x: px(mid),
                        y: px(y.at(1.0) - 8.0),
                        label: percent(rejected(c) as f64 / n as f64),
                    }),
                    year: (width > 24.0).then(|| Mark {
                        x: px(mid),
                        y: frame.below.clone(),
                        label: if width > 40.0 {
                            year.to_string()
                        } else {
                            format!("’{:02}", year % 100)
                        },
                    }),
                };
                x += width + gap;
                column
            })
            .collect();
        Some(Mekko {
            label: format!(
                "The outcome mix of FCPs decided each year, {first} to {last}, in columns as wide as the number decided: {}",
                counts
                    .iter()
                    .map(|(year, c)| format!(
                        "{year} {} decided, {} closed or postponed",
                        c.iter().sum::<usize>(),
                        rejected(c)
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            y_ticks: (0..=4)
                .map(|i| {
                    let s = f64::from(i) / 4.0;
                    Tick::new(y.at(s), percent(s))
                })
                .collect(),
            frame,
            columns,
        })
    }
}

/// Stable releases have shipped every six weeks, on the dot, since 1.3.
const RELEASE_CYCLE: i64 = 42;

/// The day of the release cycle `at` falls on, 0 being release day.
fn cycle_day(at: Timestamp) -> usize {
    // 1.87.0, ten years to the day after 1.0.
    let release = Timestamp::constant(1_747_267_200, 0);
    at.duration_since(release)
        .as_secs()
        .div_euclid(86_400)
        .rem_euclid(RELEASE_CYCLE) as usize
}

fn by_cycle_day(at: impl Iterator<Item = Timestamp>) -> [usize; RELEASE_CYCLE as usize] {
    let mut days = [0; RELEASE_CYCLE as usize];
    for t in at {
        days[cycle_day(t)] += 1;
    }
    days
}

impl Ctx<'_> {
    pub(super) fn train(&self) -> Train {
        let proposed = self.fcps().iter().map(|f| f.proposed_at);
        // Finishing is rfcbot's ten days later, so the last box ticked is the human moment.
        let started = self.fcps().iter().filter_map(|f| f.started_at());
        let moments = [
            ("Proposed", "proposed", by_cycle_day(proposed)),
            ("Clock started", "started", by_cycle_day(started)),
        ];
        let (width, height, r0, r1) = (1000.0, 440.0, 50.0, 150.0);
        // Each clock against its own even spread, so the dashed rings line up.
        let ratio = |days: &[usize], d: usize| {
            let total: usize = days.iter().sum();
            days[d] as f64 * days.len() as f64 / total.max(1) as f64
        };
        let top = moments
            .iter()
            .flat_map(|(_, _, days)| (0..days.len()).map(move |d| ratio(days, d)))
            .fold(1.0, f64::max);
        let radius = |r: f64| r0 + r / top * (r1 - r0);
        let turn = |d: f64| d / RELEASE_CYCLE as f64 * std::f64::consts::TAU;
        let clocks = moments
            .iter()
            .enumerate()
            .map(|(i, (name, verb, days))| {
                let (cx, cy) = (width / 4.0 * (1 + 2 * i) as f64, height / 2.0 + 8.0);
                let at = |a: f64, r: f64| (cx + r * a.sin(), cy - r * a.cos());
                let total: usize = days.iter().sum();
                let wedges = days
                    .iter()
                    .enumerate()
                    .map(|(d, &n)| {
                        let (a0, a1) = (turn(d as f64) + 0.006, turn(d as f64 + 1.0) - 0.006);
                        let r = radius(ratio(days, d));
                        let (p0, p1, p2, p3) = (at(a0, r0), at(a0, r), at(a1, r), at(a1, r0));
                        // Release day is a Thursday.
                        let weekday = WEEKDAYS[(3 + d) % 7];
                        let when = if d == 0 {
                            format!("Release day ({weekday})")
                        } else {
                            format!("Day {d} after a release ({weekday})")
                        };
                        Wedge {
                            path: format!(
                                "M{} {}L{} {}A{r:.1} {r:.1} 0 0 1 {} {}L{} {}A{r0} {r0} 0 0 0 {} {}Z",
                                px(p0.0),
                                px(p0.1),
                                px(p1.0),
                                px(p1.1),
                                px(p2.0),
                                px(p2.1),
                                px(p3.0),
                                px(p3.1),
                                px(p0.0),
                                px(p0.1)
                            ),
                            class: if matches!(weekday, "Sat" | "Sun") { "weekend" } else { "" },
                            title: format!("{when}: {n} {verb} ({:.1}%)", n as f64 / total.max(1) as f64 * 100.0),
                        }
                    })
                    .collect();
                let weeks = (0..6)
                    .map(|w| {
                        let (inner, outer) = (at(turn(7.0 * w as f64), r0 - 4.0), at(turn(7.0 * w as f64), r1 + 6.0));
                        let mid = turn(7.0 * w as f64 + 3.5);
                        let (lx, ly) = at(mid, r1 + 16.0);
                        let share: usize = days[7 * w..7 * w + 7].iter().sum();
                        Spoke {
                            x1: px(inner.0),
                            y1: px(inner.1),
                            x2: px(outer.0),
                            y2: px(outer.1),
                            x: px(lx),
                            y: px(ly - 2.0),
                            anchor: if mid < std::f64::consts::PI { "start" } else { "end" },
                            name: format!("week {}", w + 1),
                            value: format!("{:.1}%", share as f64 / total.max(1) as f64 * 100.0),
                        }
                    })
                    .collect();
                Clock {
                    name,
                    total: thousands(total as i64),
                    cx: px(cx),
                    cy: px(cy),
                    total_y: px(cy + 16.0),
                    wedges,
                    even: px(radius(1.0)),
                    weeks,
                }
            })
            .collect();
        Train {
            width: width as u32,
            height: height as u32,
            clocks,
        }
    }
}

/// Lays out teams that decided an FCP in the last 12 months, busiest first.
pub(super) fn then_now(mut teams: Vec<TeamMeasures<'_>>) -> ThenNow {
    teams.retain(|t| t.now.decided > 0);
    teams.sort_by(|a, b| {
        b.now
            .decided
            .cmp(&a.now.decided)
            .then_with(|| a.name.cmp(b.name))
    });

    let (label_w, panel_w, gap, row_h, top) = (170.0, 120.0, 30.0, 24.0, 40.0);
    let width = label_w + MEASURES.len() as f64 * (panel_w + gap);
    let height = top + teams.len() as f64 * row_h + 10.0;
    let few = |t: &TeamMeasures<'_>| t.now.decided < SHARE_FROM;
    let rows_values: Vec<(Values, Values)> = teams
        .iter()
        .map(|t| (values(&t.now), values(&t.then)))
        .collect();
    let scales: Vec<(f64, Scale)> = MEASURES
        .iter()
        .enumerate()
        .map(|(j, (_, unit))| {
            let x0 = label_w + j as f64 * (panel_w + gap);
            // Faded teams would stretch the scale; they sit at its edge instead.
            let hi = teams
                .iter()
                .zip(&rows_values)
                .filter(|(t, _)| !few(t))
                .flat_map(|(_, (now, then))| [now[j], then[j]])
                .flatten()
                .fold(0.0, f64::max);
            let scale = match unit {
                Unit::Days => Scale::symlog((0.0, hi.max(1.0)), (x0, x0 + panel_w)),
                Unit::Share => Scale::linear((0.0, hi.max(0.1)), (x0, x0 + panel_w)),
            };
            (hi, scale)
        })
        .collect();
    let panels = MEASURES
        .iter()
        .zip(&scales)
        .enumerate()
        .map(|(j, ((title, unit), (hi, scale)))| {
            let x0 = label_w + j as f64 * (panel_w + gap);
            let marks: Vec<(f64, String)> = match unit {
                Unit::Days => [
                    (0.0, "0"),
                    (1.0, "1d"),
                    (7.0, "1w"),
                    (30.0, "1m"),
                    (180.0, "6m"),
                    (720.0, "2y"),
                ]
                .into_iter()
                .filter(|(d, _)| *d <= *hi)
                .map(|(d, l)| (d, l.to_owned()))
                .collect(),
                Unit::Share => {
                    let hi = hi.max(0.1);
                    [0.0, hi / 2.0, hi]
                        .into_iter()
                        .map(|s| (s, percent(s)))
                        .collect()
                }
            };
            let ticks = marks
                .into_iter()
                .map(|(v, label)| {
                    let x = scale.at(v);
                    let mut tick = Tick::new(x, label);
                    tick.anchor = if x < x0 + 6.0 {
                        "start"
                    } else if x > x0 + panel_w - 14.0 {
                        "end"
                    } else {
                        "middle"
                    };
                    tick
                })
                .collect();
            Panel {
                x: px(x0),
                title,
                ticks,
            }
        })
        .collect();
    let rows = teams
        .iter()
        .zip(&rows_values)
        .enumerate()
        .map(|(i, (t, (now, then)))| {
            let y = top + i as f64 * row_h + row_h / 2.0;
            let pairs = MEASURES
                .iter()
                .zip(&scales)
                .enumerate()
                .map(|(j, ((title, unit), (_, scale)))| {
                    let show = |v: Option<f64>| {
                        v.map_or("n/a".to_owned(), |v| match unit {
                            Unit::Days => day_count(v as i64),
                            Unit::Share => percent(v),
                        })
                    };
                    Pair {
                        now: now[j].map(|v| px(scale.at(v))),
                        then: then[j].map(|v| px(scale.at(v))),
                        hit_x: px(label_w + j as f64 * (panel_w + gap) - 4.0),
                        title: format!(
                            "{}, {}: {} in the last 12 months, {} all time",
                            t.name,
                            title.to_lowercase(),
                            show(now[j]),
                            show(then[j])
                        ),
                    }
                })
                .collect();
            TeamRow {
                label: t.label.to_owned(),
                name: t.name.to_owned(),
                href: team_path(t.label),
                decided: t.now.decided,
                few: few(t),
                band: px(y - row_h / 2.0),
                y: px(y),
                text_y: px(y + 4.0),
                pairs,
            }
        })
        .collect();
    ThenNow {
        width: width as u32,
        height: height as u32,
        grid_top: px(top - 4.0),
        grid_bottom: px(height - 8.0),
        panels,
        rows,
    }
}

/// Teams that decided an FCP in the last 12 months, longest journey first, faded teams last.
pub(super) fn journey(teams: &[TeamMeasures<'_>]) -> Journey {
    const STAGES: [(&str, &str); 4] = [
        ("st-before", "open before the proposal"),
        ("st-start", "collecting sign-offs"),
        ("st-clock", "the 10-day clock"),
        ("st-after", "to merge or close"),
    ];
    let mut rows: Vec<(&TeamMeasures<'_>, [i64; 4])> = teams
        .iter()
        .filter_map(|t| {
            let m = &t.now;
            Some((t, [m.before?, m.wait?, 10, m.after.unwrap_or(0)]))
        })
        .collect();
    let total = |d: &[i64; 4]| d.iter().sum::<i64>();
    let few = |t: &TeamMeasures<'_>| t.now.decided < SHARE_FROM;
    rows.sort_by(|a, b| (few(a.0), total(&b.1), a.0.name).cmp(&(few(b.0), total(&a.1), b.0.name)));
    // Faded teams would stretch the scale; theirs run off the edge instead.
    let top = rows
        .iter()
        .filter(|(t, _)| !few(t))
        .map(|(_, d)| total(d))
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    Journey {
        rows: rows
            .into_iter()
            .map(|(t, d)| JourneyRow {
                label: t.label.to_owned(),
                name: t.name.to_owned(),
                href: team_path(t.label),
                few: few(t),
                decided: t.now.decided,
                total: total(&d),
                stages: STAGES
                    .iter()
                    .zip(d)
                    .map(|((class, what), days)| Stretch {
                        class,
                        width: format!("{:.2}%", days as f64 / top * 100.0),
                        title: format!("{}: {} {what}", t.name, day_count(days)),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// Teams that decided an FCP in the last 12 months, busiest first.
pub(super) fn bar_table(teams: &[TeamMeasures<'_>]) -> BarTable {
    let mut rows: Vec<&TeamMeasures<'_>> = teams.iter().filter(|t| t.now.decided > 0).collect();
    rows.sort_by(|a, b| (b.now.decided, a.name).cmp(&(a.now.decided, b.name)));
    let few = |t: &TeamMeasures<'_>| t.now.decided < SHARE_FROM;
    // Faded teams would stretch the scales; theirs stop at the edge instead.
    let big = || rows.iter().filter(|t| !few(t));
    let most_decided = big().map(|t| t.now.decided).max().unwrap_or(1).max(1) as f64;
    let tops: Vec<f64> = (0..MEASURES.len())
        .map(|j| {
            big()
                .flat_map(|t| [values(&t.now)[j], values(&t.then)[j]])
                .flatten()
                .fold(0.0, f64::max)
        })
        .collect();
    let width = |v: f64, top: f64| {
        format!(
            "{:.1}%",
            if top > 0.0 {
                (v / top).min(1.0) * 100.0
            } else {
                0.0
            }
        )
    };
    BarTable {
        heads: std::iter::once("Decided")
            .chain(MEASURES.iter().map(|(name, _)| *name))
            .collect(),
        rows: rows
            .iter()
            .map(|t| {
                let (now, then) = (values(&t.now), values(&t.then));
                let show = |v: f64, unit: Unit| match unit {
                    Unit::Days => format!("{v:.0}"),
                    Unit::Share => percent(v),
                };
                let decided = BarCell {
                    text: t.now.decided.to_string(),
                    width: width(t.now.decided as f64, most_decided),
                    then: None,
                };
                let cells = MEASURES.iter().enumerate().map(|(j, (_, unit))| BarCell {
                    text: now[j].map_or("–".to_owned(), |v| show(v, *unit)),
                    width: width(now[j].unwrap_or(0.0), tops[j]),
                    then: then[j]
                        .map(|v| (width(v, tops[j]), format!("all time {}", show(v, *unit)))),
                });
                BarRow {
                    label: t.label.to_owned(),
                    name: t.name.to_owned(),
                    href: team_path(t.label),
                    few: few(t),
                    cells: std::iter::once(decided).chain(cells).collect(),
                }
            })
            .collect(),
    }
}

/// Teams that decided an FCP in the last 12 months, the busiest drawn first.
pub(super) fn quad(teams: &[TeamMeasures<'_>]) -> Quad {
    let few = |t: &TeamMeasures<'_>| t.now.decided < SHARE_FROM;
    let mut rows: Vec<(&TeamMeasures<'_>, f64, f64)> = teams
        .iter()
        .filter(|t| t.now.decided > 0)
        .filter_map(|t| {
            let v = values(&t.now);
            Some((t, v[1]?, v[3]?))
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.0.now.decided));
    // Faded teams would stretch the scales; theirs sit at the edge instead.
    let big = || rows.iter().filter(|(t, _, _)| !few(t));
    let slowest = big().map(|r| r.1).fold(1.0, f64::max);
    let top = ((big().map(|r| r.2).fold(0.0, f64::max) + 0.06) * 10.0).ceil() / 10.0;
    let frame = Frame::new(1000, 440, [40.0, 150.0, 36.0, 56.0]);
    // Inset, so bubbles at zero clear the axis labels.
    let x = Scale::symlog((0.0, slowest), (frame.edges[0] + 16.0, frame.edges[1]));
    let y = frame.y((0.0, top));
    Quad {
        x_ticks: [
            (0.0, "same day"),
            (1.0, "1 day"),
            (7.0, "1 week"),
            (30.0, "1 month"),
        ]
        .into_iter()
        .filter(|(d, _)| *d <= slowest)
        .map(|(d, l)| Tick::new(x.at(d), l))
        .collect(),
        y_ticks: (0..=(top * 10.0).round() as u32)
            .map(|i| {
                let s = f64::from(i) / 10.0;
                Tick::new(y.at(s), percent(s))
            })
            .collect(),
        bubbles: rows
            .into_iter()
            .map(|(t, start, ticked)| {
                let r = 4.0 + (t.now.decided as f64).sqrt() * 1.2;
                let (cx, cy) = (x.at(start), y.at(ticked));
                Bubble {
                    label: t.label.to_owned(),
                    name: t.name.to_owned(),
                    href: team_path(t.label),
                    few: few(t),
                    cx: px(cx),
                    cy: px(cy),
                    r: px(r),
                    text_x: px(cx + r + 4.0),
                    text_y: px(cy + 4.0),
                    title: format!(
                        "{}: {} to start, {} with every box ticked, {} decided",
                        t.name,
                        day_count(start as i64),
                        percent(ticked),
                        t.now.decided
                    ),
                }
            })
            .collect(),
        frame,
    }
}

fn day_count(d: i64) -> String {
    format!("{d} day{}", if d == 1 { "" } else { "s" })
}

/// Steps of the share closed or postponed, as in the legend.
fn heat_class(share: f64) -> &'static str {
    match share {
        0.0 => "h0",
        s if s < 0.05 => "h1",
        s if s < 0.15 => "h2",
        s if s < 0.30 => "h3",
        _ => "h4",
    }
}

impl Ctx<'_> {
    pub(super) fn dots(&self) -> Option<Dots> {
        let first = self.fcps().iter().map(|f| f.proposed_at).min()?;
        let year_start = |year: i16| {
            TimeZone::UTC
                .to_timestamp(jiff::civil::date(year, 1, 1).at(0, 0, 0, 0))
                .ok()
        };
        let (first_year, last_year) = (
            TimeZone::UTC.to_datetime(first).year(),
            TimeZone::UTC.to_datetime(self.now).year(),
        );
        let start = year_start(first_year)?;
        let end = self.now + SignedDuration::from_hours(18 * 24);
        let frame = Frame::new(1000, 440, [14.0, 16.0, 28.0, 56.0]);
        let x = frame.x((start.as_second() as f64, end.as_second() as f64));
        let at = |t: Timestamp| x.at(t.as_second() as f64);
        let lowest = 0.2;
        let y = Scale::log((lowest, 3000.0), (frame.edges[3], frame.edges[2]));
        let days = |d: SignedDuration| d.as_secs_f64() / DAY;

        let dots = {
            let mut fcps: Vec<&Fcp> = self.fcps().iter().collect();
            fcps.sort_by_key(|f| f.proposed_at);
            fcps.into_iter()
                .map(|f| {
                    let wait = f.wait(self.now);
                    let waited = span(days(wait.waited));
                    let (class, what) = match f.status() {
                        Status::Finished { .. } => (
                            Decided::of(f).map_or("d-gone", |(_, d)| d.class()),
                            match f.disposition {
                                Disposition::Merge => "merged",
                                Disposition::Close => "closed",
                                Disposition::Postpone => "postponed",
                            },
                        ),
                        Status::ClosedEarly { .. } => ("n-early", "closed early"),
                        Status::InFcp { .. } => ("d-live", "comment period running"),
                        Status::Proposed if wait.started => ("d-live", "sent back, waiting again"),
                        Status::Proposed => ("d-live", "still collecting sign-offs"),
                        Status::Cancelled { .. } if wait.started => {
                            ("d-gone", "cancelled after starting")
                        }
                        Status::Cancelled { .. } => ("d-gone", "cancelled before starting"),
                    };
                    let label = if wait.started {
                        format!("{waited} to start")
                    } else if f.status().is_live() {
                        format!("waiting {waited} so far")
                    } else {
                        format!("ended after {waited}")
                    };
                    let teams: Vec<String> =
                        f.teams.iter().map(|t| self.team_name(t.as_str())).collect();
                    let title = self.issue(&f.issue).map_or("", |i| i.title.as_str());
                    Dot {
                        href: format!("{}#fcp-{}", fcp_path(&f.issue), f.status_comment.0),
                        class: std::iter::once(class.to_owned())
                            .chain(f.teams.iter().map(|t| format!("t-{}", t.as_str())))
                            .collect::<Vec<_>>()
                            .join(" "),
                        cx: px(at(f.proposed_at)),
                        cy: px(y.at(days(wait.waited).max(lowest))),
                        title: format!(
                            "{} {title}\n{} · {label} · {what}",
                            f.issue,
                            teams.join(", ")
                        ),
                    }
                })
                .collect()
        };

        let mut by_year: BTreeMap<i16, Vec<f64>> = BTreeMap::new();
        for f in self.fcps() {
            let wait = f.wait(self.now);
            if wait.started {
                let year = TimeZone::UTC.to_datetime(f.proposed_at).year();
                by_year.entry(year).or_default().push(days(wait.waited));
            }
        }
        let medians: Vec<(i16, f64)> = by_year
            .into_iter()
            .map(|(year, mut ds)| {
                ds.sort_by(f64::total_cmp);
                (year, ds[ds.len() / 2])
            })
            .collect();
        let median = medians
            .iter()
            .filter_map(|&(year, m)| {
                let to = year_start(year + 1).map_or(end, |t| t.min(self.now));
                Some(format!(
                    "M{},{}H{}",
                    px(at(year_start(year)?)),
                    px(y.at(m.max(lowest))),
                    px(at(to))
                ))
            })
            .collect();
        let median_marks = [medians.first(), medians.last()]
            .into_iter()
            .flatten()
            .filter_map(|&(year, m)| {
                Some(Mark {
                    x: px(at(year_start(year)?) + 4.0),
                    y: px(y.at(m.max(lowest)) - 6.0),
                    label: format!("median {}", span(m)),
                })
            })
            .collect();

        let teams: Vec<SwitchTeam> = self
            .switch_teams()
            .into_iter()
            .map(|t| SwitchTeam {
                id: t.label.as_str().to_owned(),
                name: t.name.clone(),
                fcps: self.ix.fcps_of_team(t.label.as_str()).count(),
            })
            .collect();
        let switch_css = teams
            .iter()
            .map(|t| {
                format!(
                    "#dots:has(#dots-{0}:checked) .dots a:not(.t-{0}){{opacity:.06}}",
                    t.id
                )
            })
            .collect();
        Some(Dots {
            label: format!(
                "Every one of {} FCPs as a dot: when it was proposed, and how long until its comment period started",
                thousands(self.fcps().len() as i64)
            ),
            y_ticks: [
                (lowest, "at once"),
                (1.0, "1 day"),
                (7.0, "1 week"),
                (30.0, "1 month"),
                (182.0, "6 months"),
                (365.0, "1 year"),
                (1095.0, "3 years"),
            ]
            .into_iter()
            .map(|(d, l)| Tick::new(y.at(d), l))
            .collect(),
            x_ticks: (first_year..=last_year)
                .filter_map(|year| {
                    let mid = at(year_start(year)?)
                        + (at(year_start(year + 1)?) - at(year_start(year)?)) / 2.0;
                    (mid < frame.edges[1]).then(|| Tick::new(mid, year.to_string()))
                })
                .collect(),
            year_lines: (first_year..=last_year)
                .filter_map(|year| Some(px(at(year_start(year)?))))
                .collect(),
            frame,
            dots,
            median,
            median_marks,
            teams,
            switch_css,
        })
    }
}

impl Ctx<'_> {
    pub(super) fn week(&self) -> Week {
        let fcps = self.fcps();
        let started = fcps.iter().flat_map(|f| {
            f.transitions
                .iter()
                .filter(|t| t.kind == TransitionKind::Started)
                .map(|t| t.at)
        });
        let concerns = || fcps.iter().flat_map(|f| &f.concerns);
        let raised = concerns().filter_map(|c| c.raised.as_ref().map(|a| a.at));
        let resolved = concerns().filter_map(|c| match &c.state {
            ConcernState::Resolved { resolution } => resolution.as_ref().map(|a| a.at),
            ConcernState::Active => None,
        });
        let (left, top, cell) = (44, 18, 30);
        let kind = |id, name, what, times: Vec<Timestamp>| {
            let mut grid = [[0usize; 24]; 7];
            for t in &times {
                let dt = TimeZone::UTC.to_datetime(*t);
                grid[dt.weekday().to_monday_zero_offset() as usize][dt.hour() as usize] += 1;
            }
            let mut flat: Vec<usize> = grid.iter().flatten().copied().collect();
            flat.sort_unstable();
            let steps = [0.2, 0.4, 0.6, 0.8].map(|q| flat[(flat.len() as f64 * q) as usize]);
            let mut cells = Vec::new();
            for (day, row) in grid.iter().enumerate() {
                for (hour, &count) in row.iter().enumerate() {
                    cells.push(WeekCell {
                        x: left + hour as u32 * cell + 1,
                        y: top + day as u32 * cell + 1,
                        day,
                        hour,
                        count,
                        class: ["w0", "w1", "w2", "w3", "w4"]
                            [steps.iter().filter(|s| count > **s).count()],
                        title: format!(
                            "{} {hour:02}:00–{hour:02}:59 UTC: {count} {what}",
                            WEEKDAYS[day]
                        ),
                    });
                }
            }
            let busiest = cells.iter().max_by_key(|c| c.count);
            let weekend: usize = grid[5].iter().chain(&grid[6]).sum();
            let note = busiest.map_or_else(String::new, |b| {
                format!(
                    "Busiest: {} {:02}:00 UTC. Weekends: {} of {what}.",
                    WEEKDAYS[b.day],
                    b.hour,
                    percent(weekend as f64 / times.len().max(1) as f64)
                )
            });
            WeekKind {
                id,
                name,
                what,
                count: thousands(times.len() as i64),
                cells,
                note,
            }
        };
        Week {
            width: left + 24 * cell + 4,
            height: top + 7 * cell + 4,
            hours: (0..24)
                .step_by(3)
                .map(|h| Tick::new(f64::from(left + h * cell + cell / 2), format!("{h:02}")))
                .collect(),
            days: WEEKDAYS
                .iter()
                .enumerate()
                .map(|(d, name)| Tick::new(f64::from(top + d as u32 * cell + cell / 2 + 4), *name))
                .collect(),
            kinds: vec![
                kind(
                    "proposed",
                    "Proposals",
                    "proposals",
                    fcps.iter().map(|f| f.proposed_at).collect(),
                ),
                kind(
                    "started",
                    "Last box ticked",
                    "comment periods started",
                    started.collect(),
                ),
                kind(
                    "raised",
                    "Concerns raised",
                    "concerns raised",
                    raised.collect(),
                ),
                kind(
                    "resolved",
                    "Concerns resolved",
                    "concerns resolved",
                    resolved.collect(),
                ),
            ],
            left,
            top,
            cell,
        }
    }
}

impl Ctx<'_> {
    pub(super) fn blocking(&self) -> Blocking {
        const SPANS: [(f64, &str); 7] = [
            (1.0, "under a day"),
            (7.0, "1–7 days"),
            (30.0, "1–4 weeks"),
            (91.0, "1–3 months"),
            (365.0, "3–12 months"),
            (1095.0, "1–3 years"),
            (f64::INFINITY, "3 years or more"),
        ];
        let bucket = |d: f64| {
            SPANS
                .iter()
                .position(|(below, _)| d < *below)
                .unwrap_or(SPANS.len() - 1)
        };
        let days = |from: Timestamp, to: Timestamp| to.duration_since(from).as_secs_f64() / DAY;
        let (mut resolved, mut open) = ([0usize; 7], [0usize; 7]);
        let mut resolved_days = Vec::new();
        let mut raised = 0;
        let mut names: BTreeMap<String, usize> = BTreeMap::new();
        for f in self.fcps() {
            for c in &f.concerns {
                let name = c.name.trim().to_lowercase();
                if !name.is_empty() {
                    *names.entry(name).or_default() += 1;
                }
                let Some(r) = &c.raised else { continue };
                raised += 1;
                match &c.state {
                    ConcernState::Resolved {
                        resolution: Some(a),
                    } => {
                        let d = days(r.at, a.at);
                        resolved_days.push(d);
                        resolved[bucket(d)] += 1;
                    }
                    // Concerns left on an FCP that ended block nothing.
                    ConcernState::Active if f.status().is_live() => {
                        open[bucket(days(r.at, self.now))] += 1
                    }
                    _ => {}
                }
            }
        }
        resolved_days.sort_by(f64::total_cmp);
        let top = resolved
            .iter()
            .chain(&open)
            .copied()
            .max()
            .unwrap_or(0)
            .max(1);
        let width = |n: usize| format!("{:.1}%", n as f64 / top as f64 * 100.0);
        let mut names: Vec<(String, usize)> = names.into_iter().collect();
        names.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        names.truncate(24);
        Blocking {
            raised: thousands(raised as i64),
            open: open.iter().sum(),
            half: resolved_days.get(resolved_days.len() / 2).map(|d| span(*d)),
            rows: SPANS
                .iter()
                .enumerate()
                .map(|(i, (_, span))| BlockRow {
                    span,
                    resolved: resolved[i],
                    resolved_width: width(resolved[i]),
                    open: open[i],
                    open_width: width(open[i]),
                })
                .collect(),
            names,
        }
    }
}

/// Spans an FCP spent collecting sign-offs (`false`) or in the clock (`true`).
fn periods(f: &Fcp, now: Timestamp) -> Vec<(bool, Timestamp, Timestamp)> {
    let mut out = Vec::new();
    let mut open = Some((false, f.proposed_at));
    for t in &f.transitions {
        let next = match t.kind {
            TransitionKind::Started => Some(true),
            TransitionKind::Reverted { .. } => Some(false),
            TransitionKind::Finished
            | TransitionKind::Cancelled { .. }
            | TransitionKind::IssueClosed => None,
        };
        if let Some((clock, from)) = open {
            out.push((clock, from, t.at));
        }
        open = next.map(|clock| (clock, t.at));
    }
    if let Some((clock, from)) = open {
        out.push((clock, from, now));
    }
    out
}

impl Ctx<'_> {
    pub(super) fn streaks(&self) -> Streaks {
        let since = self.now - SignedDuration::from_hours(365 * 24);
        let mut fcps: Vec<&Fcp> = self
            .fcps()
            .iter()
            .filter(|f| f.proposed_at >= since)
            .collect();
        fcps.sort_by_key(|f| f.proposed_at);
        let (width, pitch, top) = (1000.0, 2.2, 22.0);
        let height = top + fcps.len() as f64 * pitch + 10.0;
        let x = Scale::linear(
            (since.as_second() as f64, self.now.as_second() as f64),
            (10.0, width - 10.0),
        );
        let at = |t: Timestamp| x.at(t.as_second() as f64);
        let start = TimeZone::UTC.to_datetime(since).date();
        let months = (1..=12)
            .filter_map(|m| {
                let first = start
                    .first_of_month()
                    .checked_add(jiff::Span::new().months(m))
                    .ok()?;
                let t = TimeZone::UTC.to_timestamp(first.at(0, 0, 0, 0)).ok()?;
                (t <= self.now).then(|| Tick::new(at(t), first.strftime("%b").to_string()))
            })
            .collect();
        let rows = fcps
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let y = top + i as f64 * pitch;
                let status = f.status();
                let settled = match status {
                    Status::Finished { .. } | Status::ClosedEarly { .. } => {
                        Decided::of(f).map_or("s-gone", |(_, d)| d.class())
                    }
                    Status::Cancelled { .. } => "s-gone",
                    Status::Proposed | Status::InFcp { .. } => "s-live",
                };
                let lines = periods(f, self.now)
                    .into_iter()
                    .map(|(clock, from, to)| StreakLine {
                        x1: px(at(from)),
                        x2: px(at(to).max(at(from) + 1.0)),
                        class: if clock { settled } else { "s-wait" },
                    })
                    .collect();
                let wait = f.wait(self.now);
                let waited = span(wait.waited.as_secs_f64() / DAY);
                let state = match status {
                    Status::Proposed => "collecting sign-offs",
                    Status::InFcp { .. } => "in the 10-day clock",
                    Status::Finished { .. } => "finished",
                    Status::ClosedEarly { .. } => "closed early",
                    Status::Cancelled { .. } => "cancelled",
                };
                let teams: Vec<String> =
                    f.teams.iter().map(|t| self.team_name(t.as_str())).collect();
                Streak {
                    href: format!("{}#fcp-{}", fcp_path(&f.issue), f.status_comment.0),
                    y: px(y),
                    lines,
                    hit_x: px(at(f.proposed_at)),
                    hit_y: px(y - pitch / 2.0),
                    hit_width: px(width - 10.0 - at(f.proposed_at)),
                    title: format!(
                        "{} {}\n{} · {waited} {} · {state}",
                        f.issue,
                        self.issue(&f.issue).map_or("", |i| i.title.as_str()),
                        teams.join(", "),
                        if wait.started {
                            "to start"
                        } else {
                            "without starting"
                        },
                    ),
                }
            })
            .collect();
        Streaks {
            width: width as u32,
            height: height as u32,
            top: px(top - 4.0),
            bottom: px(height - 6.0),
            months,
            today: px(at(self.now)),
            rows,
        }
    }
}

fn percent(share: f64) -> String {
    format!("{:.0}%", share * 100.0)
}

/// A wait in days, in the coarsest unit that keeps it readable.
fn span(days: f64) -> String {
    let unit = |n: f64, one: &str| {
        let n = n.round() as i64;
        format!("{n} {one}{}", if n == 1 { "" } else { "s" })
    };
    match days {
        d if d < 1.0 => "under a day".to_owned(),
        d if d < 60.0 => unit(d, "day"),
        d if d < 730.0 => unit(d / 30.44, "month"),
        d => unit(d / 365.25, "year"),
    }
}

/// Midnight UTC on the Monday of `t`'s week.
fn monday(t: Timestamp) -> Timestamp {
    let day = t.as_second().div_euclid(86_400);
    // 1970-01-01 was a Thursday.
    let monday = day - (day + 3).rem_euclid(7);
    Timestamp::from_second(monday * 86_400).unwrap_or(t)
}
