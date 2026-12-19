//! Every chart, including those still being tried out.

use askama::Template;

use super::charts::{
    Blocking, Dots, Flow, Heat, Journey, Streaks, ThenNow, Tide, Waiting, Week, Years, journey,
    then_now,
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
}

impl Ctx<'_> {
    pub(super) fn lab_page(&self) -> LabPage {
        let teams = self.team_measures();
        LabPage {
            journey: journey(&teams),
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
