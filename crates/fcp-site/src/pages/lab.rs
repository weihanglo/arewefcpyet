//! Every chart, including those still being tried out.

use askama::Template;

use super::charts::{
    BarTable, Blocking, ConcernCost, Dots, Flow, Heat, Journey, Mekko, Quad, Ranks, Ridges, Spiral,
    Streaks, ThenNow, Tide, Train, Waiting, Week, Years, bar_table, journey, quad, then_now,
};
use super::{Ctx, Layout};

#[derive(Template)]
#[template(path = "lab.html")]
pub(crate) struct LabPage {
    pub layout: Layout,
    pub flow: Option<Flow>,
    pub waiting: Waiting,
    pub tide: Option<Tide>,
    pub years: Option<Years>,
    pub heat: Option<Heat>,
    pub teams: ThenNow,
    pub dots: Option<Dots>,
    pub week: Week,
    pub blocking: Blocking,
    pub streaks: Streaks,
    pub journey: Journey,
    pub bar_table: BarTable,
    pub quad: Quad,
    pub mekko: Option<Mekko>,
    pub train: Train,
    pub concern_cost: ConcernCost,
    pub ridges: Option<Ridges>,
    pub spiral: Option<Spiral>,
    pub ranks: Ranks,
}

impl Ctx<'_> {
    pub(super) fn lab_page(&self) -> LabPage {
        let teams = self.team_measures();
        LabPage {
            journey: journey(&teams),
            bar_table: bar_table(&teams),
            quad: quad(&teams),
            mekko: self.mekko(),
            train: self.train(),
            concern_cost: self.concern_cost(),
            ridges: self.ridges(),
            spiral: self.spiral(),
            ranks: self.ranks(),
            layout: self.layout("../", "Chart lab", ""),
            flow: self.flow(),
            waiting: self.waiting(),
            tide: self.tide(),
            years: self.years(),
            heat: self.heat(),
            teams: then_now(teams),
            dots: self.dots(),
            week: self.week(),
            blocking: self.blocking(),
            streaks: self.streaks(),
        }
    }
}
