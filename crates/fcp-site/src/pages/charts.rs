//! Charts shared by the process page and the lab.

use std::collections::BTreeMap;

use fcp_model::analysis::Status;
use fcp_model::{Disposition, IssueState, TransitionKind};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::Ctx;
use crate::chart::{Scale, Tick, points, px, round_up};
use crate::fmt::{date, thousands};

/// The plot area inside a chart's viewBox.
pub(crate) struct Frame {
    pub width: u32,
    pub height: u32,
    pub left: String,
    pub right: String,
    pub top: String,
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

/// A hover target spanning the plot's height, with the y of each series at its x.
pub(crate) struct Hit {
    pub x: String,
    pub width: String,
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

const WEEK: SignedDuration = SignedDuration::from_hours(7 * 24);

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

/// Midnight UTC on the Monday of `t`'s week.
fn monday(t: Timestamp) -> Timestamp {
    let day = t.as_second().div_euclid(86_400);
    // 1970-01-01 was a Thursday.
    let monday = day - (day + 3).rem_euclid(7);
    Timestamp::from_second(monday * 86_400).unwrap_or(t)
}
