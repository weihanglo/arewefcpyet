//! Chart geometry in SVG viewBox units, so templates only place marks.

/// Maps a domain onto a range, clamping values outside the domain to its ends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scale {
    log: bool,
    domain: (f64, f64),
    range: (f64, f64),
}

impl Scale {
    pub(crate) fn linear(domain: (f64, f64), range: (f64, f64)) -> Self {
        Self {
            log: false,
            domain,
            range,
        }
    }

    /// The domain must be positive.
    pub(crate) fn log(domain: (f64, f64), range: (f64, f64)) -> Self {
        Self {
            log: true,
            domain,
            range,
        }
    }

    pub(crate) fn at(&self, v: f64) -> f64 {
        let f = |x: f64| if self.log { x.log10() } else { x };
        let (d0, d1) = self.domain;
        let (r0, r1) = self.range;
        let v = v.clamp(d0.min(d1), d0.max(d1));
        let span = f(d1) - f(d0);
        let t = if span == 0.0 {
            0.0
        } else {
            (f(v) - f(d0)) / span
        };
        r0 + t * (r1 - r0)
    }
}

/// One decimal: finer than a pixel at any size the page shows.
pub(crate) fn px(v: f64) -> String {
    format!("{v:.1}")
}

/// SVG `points` for a polyline or polygon.
pub(crate) fn points(pts: impl IntoIterator<Item = (f64, f64)>) -> String {
    pts.into_iter()
        .map(|(x, y)| format!("{},{}", px(x), px(y)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The smallest multiple of `step` at or above `max`, and at least `step`.
pub(crate) fn round_up(max: usize, step: usize) -> usize {
    max.div_ceil(step).max(1) * step
}

/// An axis label at `pos` along its axis.
pub(crate) struct Tick {
    pub pos: String,
    pub label: String,
}

impl Tick {
    pub(crate) fn new(pos: f64, label: impl Into<String>) -> Self {
        Self {
            pos: px(pos),
            label: label.into(),
        }
    }
}
