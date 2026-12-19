//! Charts shared by the process page and the lab.

use fcp_model::analysis::Status;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::Ctx;
use crate::chart::{Scale, Tick, points, px, round_up};
use crate::fmt::date;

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

const WEEK: SignedDuration = SignedDuration::from_hours(7 * 24);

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

/// Midnight UTC on the Monday of `t`'s week.
fn monday(t: Timestamp) -> Timestamp {
    let day = t.as_second().div_euclid(86_400);
    // 1970-01-01 was a Thursday.
    let monday = day - (day + 3).rem_euclid(7);
    Timestamp::from_second(monday * 86_400).unwrap_or(t)
}
