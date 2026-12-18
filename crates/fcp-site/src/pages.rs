//! One template struct per page, and the view rows they show.
//!
//! Everything a template prints is formatted here,
//! so templates only arrange it.

use std::collections::{BTreeMap, BTreeSet};

use askama::Template;
use fcp_model::analysis::{COMMENT_PERIOD, Index, Outcome, Status, WaitingOn};
use fcp_model::{
    Concern, ConcernState, Dataset, Disposition, Fcp, Issue, IssueRef, IssueState, Login, Team,
    TeamsSource, TransitionKind,
};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::Page;
use crate::fmt::{date, date_time, days, esc, plural, short_issue, thousands, title_html};

const RECENT_DECISIONS: usize = 10;
/// Fewer FCPs in a year than this make its share too noisy to chart.
const CHARTED_FROM: usize = 10;
/// Teams with fewer finished FCPs get no chart of their own.
const TREND_FROM: usize = 100;

pub(crate) struct Layout {
    /// Prefix that leads from this page back to the site root.
    pub root: &'static str,
    pub title: String,
    pub nav: &'static str,
    pub as_of: String,
    /// Build time, in Unix seconds.
    pub built: i64,
    pub concerns: usize,
}

pub(crate) struct Chip {
    pub class: &'static str,
    pub text: String,
}

impl Chip {
    fn new(class: &'static str, text: impl Into<String>) -> Self {
        Self {
            class,
            text: text.into(),
        }
    }
}

struct FcpRow {
    href: String,
    issue: String,
    title: String,
    teams: Vec<Link>,
    team_labels: String,
    disposition: &'static str,
    age: String,
    approved: usize,
    signoffs: Vec<Signoff>,
    needed: usize,
    concerns: Vec<OpenConcern>,
    initiator: Link,
    proposed_at: i64,
    deadline: Option<Deadline>,
}

struct Deadline {
    at: Timestamp,
    date: String,
    /// Whole days left, rounded up; 0 once rfcbot is late to close it.
    left: i64,
    /// Days of the comment period gone, out of 10.
    elapsed: i64,
}

struct OpenConcern {
    name: String,
    by: Option<Link>,
    url: String,
    raised: String,
}

struct ConcernRow {
    concern: OpenConcern,
    by_left: bool,
    fcp: FcpRow,
    blocks: String,
    remaining: usize,
}

struct TeamRow {
    href: String,
    name: String,
    label: String,
    members: usize,
    unlisted: bool,
    proposed: usize,
    in_fcp: usize,
    concerns: usize,
    close: Vec<FcpRow>,
}

struct Task {
    issue: String,
    title: String,
    href: String,
    teams: String,
    action: String,
    kind: &'static str,
}

struct PersonRow {
    href: String,
    name: String,
    login: String,
    teams: Vec<Link>,
    labels: String,
    involved: String,
    active: bool,
    tasks: Vec<Task>,
    reviews: usize,
    concerns: usize,
    proposed: usize,
}

struct ReviewGroup {
    name: &'static str,
    rows: Vec<FcpRow>,
}

struct ReviewQueue {
    groups: Vec<ReviewGroup>,
}

pub(crate) struct DecisionRow {
    pub href: String,
    pub issue: String,
    pub title: String,
    pub disposition: &'static str,
    pub at: String,
    /// `at` in Unix seconds, for sorting.
    pub at_key: i64,
}

pub(crate) struct Link {
    pub href: String,
    pub text: String,
}

#[derive(Template)]
#[template(path = "index.html")]
struct Overview {
    layout: Layout,
    rows: Vec<FcpRow>,
    followup: usize,
}

#[derive(Template)]
#[template(path = "teams.html")]
pub(crate) struct TeamsPage {
    pub layout: Layout,
    teams: Vec<TeamRow>,
}

#[derive(Template)]
#[template(path = "team.html")]
pub(crate) struct TeamPage {
    pub layout: Layout,
    pub name: String,
    pub label: String,
    pub ping: String,
    pub members: usize,
    pub unlisted: bool,
    queue: ReviewQueue,
    followup: Vec<DecisionRow>,
    pub decisions: Vec<DecisionRow>,
    pub decision_count: usize,
}

#[derive(Template)]
#[template(path = "decisions.html")]
pub(crate) struct DecisionsPage {
    pub layout: Layout,
    pub name: String,

    pub decisions: Vec<DecisionRow>,
}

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

#[derive(Template)]
#[template(path = "about.html")]
pub(crate) struct AboutPage {
    pub layout: Layout,
}

#[derive(Template)]
#[template(path = "followup.html")]
pub(crate) struct FollowupPage {
    pub layout: Layout,
    pub rows: Vec<DecisionRow>,
}

#[derive(Template)]
#[template(path = "concerns.html")]
pub(crate) struct ConcernsPage {
    pub layout: Layout,
    filters: Vec<Filter>,
    rows: Vec<ConcernRow>,
}

struct Filter {
    label: String,
    name: String,
}

#[derive(Template)]
#[template(path = "people.html")]
pub(crate) struct PeoplePage {
    pub layout: Layout,
    people: Vec<PersonRow>,
    teams: Vec<Filter>,
}

#[derive(Template)]
#[template(path = "person.html")]
pub(crate) struct PersonPage {
    pub layout: Layout,
    pub name: String,
    pub login: String,
    /// The person's feed, relative to the profile.
    pub feed: String,
    pub teams: Vec<Link>,
    queue: ReviewQueue,
    reviews: usize,
    concerns: usize,
    pub decided: usize,
}

#[derive(Template)]
#[template(path = "fcp.html")]
pub(crate) struct FcpPage {
    pub layout: Layout,
    pub issue: String,
    pub full_id: String,
    pub url: String,
    pub title: String,
    pub state: &'static str,
    pub fcps: Vec<FcpDetail>,
}

pub(crate) struct FcpDetail {
    pub anchor: String,
    status: &'static str,
    disposition: &'static str,
    reverted: bool,
    inferred_teams: bool,
    pub team_links: Vec<Link>,
    pub initiator: Link,
    pub proposed: String,
    pub timeline: Vec<Event>,
    /// Concerns with no comment left to date them.
    pub undated_concerns: Vec<String>,
    waiting: String,
    open: Option<Vec<OpenConcern>>,
    needed: usize,
    pub signoffs: Vec<Signoff>,
    pub approved: usize,
    pub status_url: String,
    pub frozen_note: bool,
}

pub(crate) struct Event {
    pub when: String,
    pub url: Option<String>,
    /// Pre-escaped HTML.
    pub html: String,
    pub note: Option<&'static str>,
    pub kind: EventKind,
    /// The stage a live proposal is in now.
    pub current: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EventKind {
    Stage,
    Raised,
    Resolved,
    /// Still going on, or yet to happen.
    Pending,
}

impl EventKind {
    pub fn class(self) -> &'static str {
        match self {
            EventKind::Stage => "stage",
            EventKind::Raised => "raised",
            EventKind::Resolved => "resolved",
            EventKind::Pending => "pending",
        }
    }
}

pub(crate) struct Signoff {
    pub href: String,
    pub login: String,
    pub approved: bool,
    pub proposer: bool,
    pub left: bool,
}

struct Ctx<'a> {
    ix: Index<'a>,
    now: Timestamp,
    as_of: String,
    live: Vec<&'a Fcp>,
    concerns: usize,
}

pub(crate) fn render(data: &Dataset, now: Timestamp) -> anyhow::Result<Vec<Page>> {
    let mut live: Vec<_> = data.fcps.iter().filter(|f| f.status().is_live()).collect();
    live.sort_by_key(|f| f.proposed_at);
    let concerns = live
        .iter()
        .filter(|f| f.status() == Status::Proposed)
        .map(|f| f.active_concerns().count())
        .sum();
    let ctx = Ctx {
        live,
        concerns,
        ix: Index::new(data),
        now,
        as_of: date_time(data.as_of),
    };
    let mut pages = vec![
        page("", ctx.overview())?,
        page("concerns/", ctx.concerns_page())?,
        page("followup/", ctx.followup_page())?,
        page("process/", ctx.process_page("../"))?,
        // Keep the previously shared URL working without adding it to navigation.
        Page {
            path: "process.html".into(),
            content: ctx.process_page("./").render()?.into_bytes(),
        },
        page(
            "about/",
            AboutPage {
                layout: ctx.layout("../", "About", ""),
            },
        )?,
        page("teams/", ctx.teams_page())?,
        page("people/", ctx.people_page())?,
        Page {
            path: "search.json".to_owned(),
            content: ctx.search_index().into_bytes(),
        },
    ];
    for team in &data.teams {
        let label = team.label.as_str();
        pages.push(page(&team_path(label), ctx.team_page(team))?);
        if ctx.decided(ctx.ix.fcps_of_team(label)).len() > RECENT_DECISIONS {
            pages.push(page(&history_path(label), ctx.decisions_page(team))?);
        }
    }
    for login in people(data) {
        pages.push(page(
            &person_path(login.as_str()),
            ctx.person_page(login.as_str()),
        )?);
    }
    let issues: BTreeSet<&IssueRef> = data.fcps.iter().map(|f| &f.issue).collect();
    for id in issues {
        pages.push(page(&fcp_path(id), ctx.fcp_page(id))?);
    }
    Ok(pages)
}

fn page(path: &str, template: impl Template) -> anyhow::Result<Page> {
    Ok(Page {
        path: format!("{path}index.html"),
        content: template.render()?.into_bytes(),
    })
}

pub(crate) fn fcp_path(id: &IssueRef) -> String {
    format!("fcp/{}/{}/", id.repo, id.number)
}

pub(crate) fn team_path(label: &str) -> String {
    format!("teams/{label}/")
}

fn history_path(label: &str) -> String {
    format!("teams/{label}/decisions/")
}

/// Everyone with a page: anyone named on an FCP, and team members,
/// spelled as on GitHub when rfcbot saw them.
pub(crate) fn people(data: &Dataset) -> BTreeSet<&Login> {
    let mut people = BTreeSet::new();
    for f in &data.fcps {
        people.insert(&f.initiator);
        people.extend(f.reviews.iter().map(|r| &r.reviewer));
        for c in &f.concerns {
            people.extend(c.raised.as_ref().map(|a| &a.by));
            if let ConcernState::Resolved {
                resolution: Some(a),
            } = &c.state
            {
                people.insert(&a.by);
            }
        }
        for t in &f.transitions {
            if let TransitionKind::Cancelled { by } = &t.kind {
                people.insert(by);
            }
        }
    }
    people.extend(data.teams.iter().flat_map(|t| &t.members));
    people
}

/// Lowercased, since logins are case-insensitive but paths are not.
pub(crate) fn person_path(login: &str) -> String {
    format!("people/{}/", login.to_ascii_lowercase())
}

fn person(login: &Login) -> Link {
    Link {
        href: person_path(login.as_str()),
        text: login.to_string(),
    }
}

fn labels(fcp: &Fcp) -> String {
    fcp.teams
        .iter()
        .map(|t| t.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn participants(fcp: &Fcp) -> impl Iterator<Item = &Login> {
    std::iter::once(&fcp.initiator)
        .chain(fcp.reviews.iter().map(|r| &r.reviewer))
        .chain(
            fcp.active_concerns()
                .filter_map(|c| c.raised.as_ref().map(|a| &a.by)),
        )
}

fn open_concern(fcp: &Fcp, c: &Concern) -> OpenConcern {
    OpenConcern {
        name: c.name.clone(),
        by: c.raised.as_ref().map(|a| person(&a.by)),
        url: fcp
            .issue
            .comment_url(c.raised.as_ref().map_or(fcp.status_comment, |a| a.comment)),
        raised: c
            .raised
            .as_ref()
            .map_or_else(|| "Unknown".into(), |a| date(a.at)),
    }
}

impl<'a> Ctx<'a> {
    fn layout(&self, root: &'static str, title: impl Into<String>, nav: &'static str) -> Layout {
        Layout {
            root,
            title: title.into(),
            nav,
            as_of: self.as_of.clone(),
            built: self.now.as_second(),
            concerns: self.concerns,
        }
    }

    fn fcps(&self) -> &'a [Fcp] {
        &self.ix.data.fcps
    }

    fn issue(&self, id: &IssueRef) -> Option<&'a Issue> {
        self.ix.issue(id)
    }

    fn name(&self, login: &str) -> String {
        self.ix
            .person(login)
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| login.to_owned())
    }

    fn team_name(&self, label: &str) -> String {
        self.ix
            .team(label)
            .map_or_else(|| label.to_owned(), |t| t.name.clone())
    }

    fn team_link(&self, label: &str) -> Link {
        Link {
            href: team_path(label),
            text: self.team_name(label),
        }
    }

    // A team link must still select that team after its last proposal closes.
    fn team_filters(&self) -> Vec<Filter> {
        let mut teams: Vec<_> = self
            .ix
            .data
            .teams
            .iter()
            .map(|t| Filter {
                label: t.label.to_string(),
                name: t.name.clone(),
            })
            .collect();
        teams.sort_by_key(|t| t.name.to_lowercase());
        teams
    }

    fn is_reverted(fcp: &Fcp) -> bool {
        fcp.status() == Status::Proposed
            && fcp
                .transitions
                .iter()
                .any(|t| matches!(t.kind, TransitionKind::Reverted { .. }))
    }

    fn status_chip(status: Status) -> Chip {
        match status {
            Status::Proposed => Chip::new("c-prop", "proposed"),
            Status::InFcp { .. } => Chip::new("c-fcp", "in FCP"),
            Status::Finished { .. } => Chip::new("c-done", "finished"),
            Status::Cancelled { .. } => Chip::new("c-sign", "cancelled"),
        }
    }

    fn signoffs(&self, fcp: &Fcp) -> Vec<Signoff> {
        fcp.reviews
            .iter()
            .map(|r| Signoff {
                href: person_path(r.reviewer.as_str()),
                login: r.reviewer.to_string(),
                approved: r.approved,
                proposer: r.reviewer == fcp.initiator,
                left: !r.approved && self.ix.has_left(fcp, &r.reviewer),
            })
            .collect()
    }

    fn row(&self, fcp: &Fcp) -> FcpRow {
        let age = days(fcp.proposed_at, self.now);
        FcpRow {
            href: fcp_path(&fcp.issue),
            issue: short_issue(&fcp.issue),
            title: self
                .issue(&fcp.issue)
                .map_or_else(String::new, |i| title_html(&i.title)),
            teams: fcp
                .teams
                .iter()
                .map(|t| self.team_link(t.as_str()))
                .collect(),
            team_labels: labels(fcp),
            disposition: fcp.disposition.as_str(),
            age: format!("{} day{}", thousands(age), if age == 1 { "" } else { "s" }),
            approved: fcp.approved_count(),
            signoffs: self.signoffs(fcp),
            needed: if fcp.status() == Status::Proposed {
                fcp.approvals_needed()
            } else {
                0
            },
            concerns: fcp
                .active_concerns()
                .map(|c| open_concern(fcp, c))
                .collect(),
            initiator: person(&fcp.initiator),
            proposed_at: fcp.proposed_at.as_second(),
            deadline: match fcp.status() {
                Status::InFcp { ends_at, .. } => {
                    let day = SignedDuration::from_hours(24).as_secs();
                    let secs = ends_at.duration_since(self.now).as_secs().max(0);
                    let left = (secs + day - 1) / day;
                    Some(Deadline {
                        at: ends_at,
                        date: date(ends_at),
                        left,
                        elapsed: (COMMENT_PERIOD.as_secs() / day - left).max(0),
                    })
                }
                _ => None,
            },
        }
    }

    fn concern_row(&self, fcp: &Fcp, c: &Concern) -> ConcernRow {
        let others = fcp.active_concerns().count() - 1;
        let needed = fcp.approvals_needed();
        let mut blocks = Vec::new();
        if others > 0 {
            blocks.push(plural(others, "concern", "concerns"));
        }
        if needed > 0 {
            blocks.push(plural(needed, "sign-off", "sign-offs"));
        }
        ConcernRow {
            concern: open_concern(fcp, c),
            by_left: c
                .raised
                .as_ref()
                .is_some_and(|a| self.ix.has_left(fcp, &a.by)),
            fcp: self.row(fcp),
            blocks: blocks.join(" and "),
            remaining: others + needed,
        }
    }

    /// Active concerns on proposals, newest first.
    fn open_concerns(&self) -> Vec<(&'a Fcp, &'a Concern)> {
        let mut out: Vec<_> = self
            .fcps()
            .iter()
            .filter(|f| f.status() == Status::Proposed)
            .flat_map(|f| f.active_concerns().map(move |c| (f, c)))
            .collect();
        out.sort_by_key(|(f, c)| {
            std::cmp::Reverse(c.raised.as_ref().map_or(f.proposed_at, |a| a.at))
        });
        out
    }

    fn team_row(&self, team: &Team) -> TeamRow {
        let live: Vec<_> = self
            .live
            .iter()
            .filter(|f| f.teams.contains(&team.label))
            .collect();
        let proposals: Vec<_> = live
            .iter()
            .filter(|f| f.status() == Status::Proposed)
            .collect();
        TeamRow {
            href: team_path(team.label.as_str()),
            name: team.name.clone(),
            label: team.label.to_string(),
            members: team.members.len(),
            unlisted: team.unlisted,
            proposed: proposals.len(),
            in_fcp: live.len() - proposals.len(),
            concerns: proposals.iter().map(|f| f.active_concerns().count()).sum(),
            close: proposals
                .iter()
                .filter(|f| f.approvals_needed() + f.active_concerns().count() == 1)
                .map(|f| self.row(f))
                .collect(),
        }
    }

    fn overview(&self) -> Overview {
        let mut rows: Vec<_> = self.live.iter().map(|f| self.row(f)).collect();
        // Ending soonest, then proposals newest first.
        rows.sort_by_key(|r| {
            (
                r.deadline.is_none(),
                r.deadline.as_ref().map(|d| d.at),
                std::cmp::Reverse(r.proposed_at),
            )
        });
        Overview {
            layout: self.layout("./", "Final comment periods", "overview"),
            rows,
            followup: self.followup(&self.decided(self.fcps().iter())).len(),
        }
    }

    fn teams_page(&self) -> TeamsPage {
        let mut teams: Vec<_> = self
            .ix
            .data
            .teams
            .iter()
            .map(|t| self.team_row(t))
            .collect();
        teams.sort_by_key(|t| t.name.to_lowercase());
        TeamsPage {
            layout: self.layout("../", "Teams", "teams"),
            teams,
        }
    }

    fn review_queue(&self, fcps: &[&Fcp]) -> ReviewQueue {
        let mut groups = [
            "Concerns and sign-offs",
            "Concerns only",
            "Sign-offs only",
            "Ready for FCP",
            "In FCP",
        ]
        .map(|name| ReviewGroup {
            name,
            rows: Vec::new(),
        });
        for f in fcps {
            let row = self.row(f);
            let index = match (
                row.deadline.is_some(),
                !row.concerns.is_empty(),
                row.needed > 0,
            ) {
                (true, _, _) => 4,
                (_, true, true) => 0,
                (_, true, false) => 1,
                (_, false, true) => 2,
                (_, false, false) => 3,
            };
            groups[index].rows.push(row);
        }
        for group in &mut groups[..4] {
            group.rows.sort_by_key(|r| std::cmp::Reverse(r.proposed_at));
        }
        groups[4]
            .rows
            .sort_by_key(|r| r.deadline.as_ref().map(|d| d.at));
        ReviewQueue {
            groups: groups.into_iter().filter(|g| !g.rows.is_empty()).collect(),
        }
    }

    fn team_page(&self, team: &'a Team) -> TeamPage {
        let label = team.label.as_str();
        let live: Vec<_> = self
            .live
            .iter()
            .copied()
            .filter(|f| f.teams.contains(&team.label))
            .collect();
        let decided = self.decided(self.ix.fcps_of_team(label));
        TeamPage {
            layout: self.layout("../../", team.name.clone(), "teams"),
            name: team.name.clone(),
            label: label.to_owned(),
            ping: team.ping.clone(),
            members: team.members.len(),
            unlisted: team.unlisted,
            queue: self.review_queue(&live),
            followup: self.followup(&decided),
            decisions: self.decision_rows(&decided[..decided.len().min(RECENT_DECISIONS)]),
            decision_count: decided.len(),
        }
    }

    fn decisions_page(&self, team: &'a Team) -> DecisionsPage {
        DecisionsPage {
            layout: self.layout("../../../", format!("{} decisions", team.name), "teams"),
            name: team.name.clone(),
            decisions: self.decision_rows(&self.decided(self.ix.fcps_of_team(team.label.as_str()))),
        }
    }

    fn process_page(&self, root: &'static str) -> ProcessPage {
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

    fn followup_page(&self) -> FollowupPage {
        let decided = self.decided(self.fcps().iter());
        FollowupPage {
            layout: self.layout("../", "Finished, issue still open", "overview"),
            rows: self.followup(&decided),
        }
    }

    /// The finished ones among `fcps`, newest first.
    fn decided(&self, fcps: impl Iterator<Item = &'a Fcp>) -> Vec<(Timestamp, &'a Fcp)> {
        let mut decided: Vec<(Timestamp, &Fcp)> = fcps
            .filter_map(|f| match f.status() {
                Status::Finished { at } => Some((at, f)),
                _ => None,
            })
            .collect();
        decided.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        decided
    }

    /// Those of `decided` still awaiting follow-up, oldest first.
    fn followup(&self, decided: &[(Timestamp, &'a Fcp)]) -> Vec<DecisionRow> {
        let pending: Vec<_> = decided
            .iter()
            .rev()
            .copied()
            .filter(|(_, f)| self.ix.waiting_on(f).contains(&WaitingOn::Followup))
            .collect();
        self.decision_rows(&pending)
    }

    fn decision_rows(&self, decided: &[(Timestamp, &Fcp)]) -> Vec<DecisionRow> {
        decided
            .iter()
            .map(|(at, f)| DecisionRow {
                href: fcp_path(&f.issue),
                issue: short_issue(&f.issue),
                title: self
                    .issue(&f.issue)
                    .map_or_else(String::new, |i| title_html(&i.title)),
                disposition: f.disposition.as_str(),
                at: date(*at),
                at_key: at.as_second(),
            })
            .collect()
    }

    fn concerns_page(&self) -> ConcernsPage {
        let concerns = self.open_concerns();
        ConcernsPage {
            layout: self.layout("../", "Open concerns", "concerns"),
            filters: self.team_filters(),
            rows: concerns
                .into_iter()
                .map(|(f, c)| self.concern_row(f, c))
                .collect(),
        }
    }

    /// What the header search offers, as JSON.
    ///
    /// FCPs are one per issue, by its latest proposal: live ones first, then most recently active.
    fn search_index(&self) -> String {
        let mut latest: BTreeMap<&IssueRef, &Fcp> = BTreeMap::new();
        for f in self.fcps() {
            let entry = latest.entry(&f.issue).or_insert(f);
            if f.proposed_at > entry.proposed_at {
                *entry = f;
            }
        }
        let mut fcps: Vec<&Fcp> = latest.into_values().collect();
        let active = |f: &Fcp| f.transitions.last().map_or(f.proposed_at, |t| t.at);
        fcps.sort_by_key(|f| (!f.status().is_live(), std::cmp::Reverse(active(f))));
        let mut teams: Vec<&Team> = self.ix.data.teams.iter().collect();
        teams.sort_by_key(|t| t.name.to_lowercase());
        let index = serde_json::json!({
            "teams": teams.iter().map(|t| serde_json::json!({
                "name": t.name,
                "href": team_path(t.label.as_str()),
            })).collect::<Vec<_>>(),
            "people": people(self.ix.data).into_iter().map(|l| serde_json::json!({
                "login": l.as_str(),
                "name": self.name(l.as_str()),
                "href": person_path(l.as_str()),
            })).collect::<Vec<_>>(),
            "fcps": fcps.iter().map(|f| {
                let chip = Self::status_chip(f.status());
                serde_json::json!({
                    "ref": f.issue.to_string(),
                    "short": short_issue(&f.issue),
                    "title": self.ix.issue(&f.issue).map_or("", |i| i.title.as_str()),
                    "href": fcp_path(&f.issue),
                    "teams": f.teams.iter().map(|t| self.team_name(t.as_str())).collect::<Vec<_>>().join(", "),
                    "status": chip.text,
                    "chip": chip.class,
                })
            }).collect::<Vec<_>>(),
        });
        let mut json = serde_json::to_string(&index).expect("JSON values serialize");
        json.push('\n');
        json
    }

    fn person_row(&self, login: &Login, active: &BTreeSet<&str>) -> PersonRow {
        let id = login.as_str();
        let memberships: Vec<_> = self.ix.teams_of(id).collect();
        let mut tasks = Vec::new();
        let mut involved = BTreeSet::new();
        let (mut reviews, mut concerns, mut proposed) = (0, 0, 0);
        for &f in &self.live {
            if !participants(f).any(|l| l == login) {
                continue;
            }
            involved.extend(f.teams.iter().map(|t| t.as_str()));
            let mut task = |kind, action| {
                tasks.push(Task {
                    issue: short_issue(&f.issue),
                    title: self
                        .issue(&f.issue)
                        .map_or_else(String::new, |i| title_html(&i.title)),
                    href: fcp_path(&f.issue),
                    teams: labels(f),
                    kind,
                    action,
                })
            };
            if f.status() == Status::Proposed {
                if self.can_review(f, id) {
                    reviews += 1;
                    task("review", "Can sign off".into());
                }
                for c in f
                    .active_concerns()
                    .filter(|c| c.raised.as_ref().is_some_and(|a| a.by == *login))
                {
                    concerns += 1;
                    task("owns", format!("Raised {}", c.name));
                }
            }
            if f.initiator == *login {
                proposed += 1;
                task("author", "Proposed".into());
            }
        }
        PersonRow {
            href: person_path(id),
            name: self.name(id),
            login: login.to_string(),
            teams: memberships
                .iter()
                .map(|t| self.team_link(t.label.as_str()))
                .collect(),
            labels: memberships
                .iter()
                .map(|t| t.label.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            active: !involved.is_empty()
                || memberships
                    .iter()
                    .any(|t| active.contains(t.label.as_str())),
            involved: involved.into_iter().collect::<Vec<_>>().join(" "),
            tasks,
            reviews,
            concerns,
            proposed,
        }
    }

    // A pending box still counts when the reviewer has left the team or quorum is met.
    fn can_review(&self, f: &Fcp, id: &str) -> bool {
        f.approvals_needed() > 0
            && f.pending_reviewers()
                .any(|r| r.matches(id) && !self.ix.has_left(f, r))
    }

    fn people_page(&self) -> PeoplePage {
        let active = self
            .live
            .iter()
            .flat_map(|f| f.teams.iter().map(|t| t.as_str()))
            .collect();
        let mut people: Vec<_> = people(self.ix.data)
            .into_iter()
            .map(|l| self.person_row(l, &active))
            .filter(|p| p.active || !p.teams.is_empty())
            .collect();
        // Matches the "Review work first" order in site.js.
        people.sort_by_key(|p| {
            (
                std::cmp::Reverse(p.reviews + p.concerns),
                p.name.to_lowercase(),
            )
        });
        PeoplePage {
            layout: self.layout("../", "People", "people"),
            people,
            teams: self.team_filters(),
        }
    }

    fn person_page(&self, login: &str) -> PersonPage {
        let name = self.name(login);
        let live: Vec<_> = self
            .live
            .iter()
            .copied()
            .filter(|f| participants(f).any(|l| l.matches(login)))
            .collect();
        let work = self.ix.queue(login);
        let queue = self.review_queue(&live);
        PersonPage {
            layout: self.layout("../../", name.clone(), "people"),
            login: login.to_owned(),
            feed: format!("../{}.xml", login.to_ascii_lowercase()),
            teams: self
                .ix
                .teams_of(login)
                .map(|t| self.team_link(t.label.as_str()))
                .collect(),
            queue,
            reviews: work
                .to_review
                .iter()
                .filter(|f| self.can_review(f, login))
                .count(),
            concerns: work.concerns.len(),
            decided: self
                .fcps()
                .iter()
                .filter(|f| {
                    f.initiator.matches(login) && matches!(f.status(), Status::Finished { .. })
                })
                .count(),
            name,
        }
    }

    fn fcp_page(&self, id: &IssueRef) -> FcpPage {
        let issue = self.issue(id);
        let mut fcps: Vec<&Fcp> = self.fcps().iter().filter(|f| &f.issue == id).collect();
        fcps.sort_by_key(|f| std::cmp::Reverse(f.status_comment));
        let title = issue.map_or("", |i| i.title.as_str());
        FcpPage {
            layout: self.layout("../../../../", format!("{} {title}", short_issue(id)), ""),
            issue: short_issue(id),
            full_id: id.to_string(),
            url: id.url(),
            title: title_html(title),
            state: match issue.map(|i| (i.kind, i.state)) {
                Some((_, IssueState::Merged)) => "merged",
                Some((_, IssueState::Closed)) => "closed",
                _ => "open",
            },
            fcps: fcps.into_iter().map(|f| self.fcp_detail(f)).collect(),
        }
    }

    fn person_link(login: &Login) -> String {
        format!(
            r#"<a href="../../../../{}">{}</a>"#,
            person_path(login.as_str()),
            esc(login.as_str())
        )
    }

    fn fcp_detail(&self, fcp: &'a Fcp) -> FcpDetail {
        let status = fcp.status();
        let departed = self.ix.departed_reviewers(fcp);
        let chip =
            |class: &str, text: &str| format!(r#"<span class="chip {class}">{}</span>"#, esc(text));
        // Concern names lead to the comment that raised them, if it is still there.
        let concern = |class: &str, c: &Concern| match &c.raised {
            Some(a) => format!(
                r#"<a class="chip {class}" href="{}">{}</a>"#,
                esc(&fcp.issue.comment_url(a.comment)),
                esc(&c.name)
            ),
            None => chip(class, &c.name),
        };
        let mut timeline = vec![(
            fcp.proposed_at,
            Event {
                when: date(fcp.proposed_at),
                url: fcp.initiating_comment.map(|c| fcp.issue.comment_url(c)),
                html: format!(
                    "<strong>Proposed</strong> by {}, to {}",
                    Self::person_link(&fcp.initiator),
                    fcp.disposition.as_str()
                ),
                note: None,
                kind: EventKind::Stage,
                current: false,
            },
        )];
        for c in &fcp.concerns {
            if let Some(a) = &c.raised {
                let note = match c.state {
                    ConcernState::Resolved { resolution: None } => {
                        Some("Resolved later, in a comment that is gone.")
                    }
                    ConcernState::Active if status != Status::Proposed => Some("Never resolved."),
                    _ => None,
                };
                timeline.push((
                    a.at,
                    Event {
                        when: date(a.at),
                        url: Some(fcp.issue.comment_url(a.comment)),
                        html: format!(
                            "{} raised {}",
                            Self::person_link(&a.by),
                            concern("c-concern", c)
                        ),
                        note,
                        kind: EventKind::Raised,
                        current: false,
                    },
                ));
            }
            if let ConcernState::Resolved {
                resolution: Some(a),
            } = &c.state
            {
                timeline.push((
                    a.at,
                    Event {
                        when: date(a.at),
                        url: Some(fcp.issue.comment_url(a.comment)),
                        html: format!(
                            "{} resolved {}",
                            Self::person_link(&a.by),
                            concern("c-sign", c)
                        ),
                        note: c
                            .raised
                            .is_none()
                            .then_some("Raised in a comment that is gone."),
                        kind: EventKind::Resolved,
                        current: false,
                    },
                ));
            }
        }
        for t in &fcp.transitions {
            let (html, note) = match &t.kind {
                TransitionKind::Started => ("<strong>Entered FCP</strong>".to_owned(), None),
                TransitionKind::Reverted { concern: name } => (
                    format!(
                        "<strong>Back to review</strong> over {}",
                        fcp.concerns
                            .iter()
                            .find(|c| c.name == *name)
                            .map_or_else(|| chip("c-concern", name), |c| concern("c-concern", c))
                    ),
                    Some("Inferred: rfcbot posts no comment when this happens."),
                ),
                TransitionKind::Finished => ("<strong>FCP finished</strong>".to_owned(), None),
                TransitionKind::Cancelled { by } => (
                    format!("<strong>Cancelled</strong> by {}", Self::person_link(by)),
                    None,
                ),
                TransitionKind::IssueClosed => (
                    "<strong>Dropped</strong>: the issue was closed".to_owned(),
                    Some("Inferred: rfcbot cancels silently when an issue closes."),
                ),
            };
            timeline.push((
                t.at,
                Event {
                    when: date(t.at),
                    url: None,
                    html,
                    note,
                    kind: EventKind::Stage,
                    current: false,
                },
            ));
        }
        timeline.sort_by_key(|(at, _)| *at);
        let mut timeline: Vec<Event> = timeline.into_iter().map(|(_, e)| e).collect();
        if matches!(status, Status::Proposed | Status::InFcp { .. })
            && let Some(e) = timeline.iter_mut().rfind(|e| e.kind == EventKind::Stage)
        {
            e.current = true;
        }
        match status {
            Status::Proposed => timeline.push(Event {
                when: "now".to_owned(),
                url: None,
                html: format!(
                    "Still waiting, {} days after the proposal",
                    thousands(days(fcp.proposed_at, self.now))
                ),
                note: None,
                kind: EventKind::Pending,
                current: false,
            }),
            Status::InFcp { ends_at, .. } => timeline.push(Event {
                when: date(ends_at),
                url: None,
                html: "The comment period ends".to_owned(),
                note: None,
                kind: EventKind::Pending,
                current: false,
            }),
            Status::Finished { .. } | Status::Cancelled { .. } => {}
        }

        let mut waiting = Vec::new();
        for wait in self.ix.waiting_on(fcp) {
            waiting.push(match wait {
                WaitingOn::Concerns(cs) => {
                    plural(cs.len(), "concern to resolve", "concerns to resolve")
                }
                WaitingOn::SignOffs { needed, .. } => {
                    plural(needed, "more sign-off", "more sign-offs")
                }
                WaitingOn::Clock { ends_at } => {
                    format!("Comment period ends {} UTC", date(ends_at))
                }
                WaitingOn::Followup => "The issue still needs to be merged or closed.".into(),
            });
        }
        if waiting.is_empty() {
            waiting.push(
                match status {
                    Status::Proposed => "Waiting for rfcbot to start the comment period.",
                    Status::Finished { .. } => "The comment period has finished.",
                    Status::Cancelled { .. } => "This FCP was cancelled.",
                    Status::InFcp { .. } => unreachable!(),
                }
                .into(),
            );
        }

        FcpDetail {
            anchor: format!("fcp-{}", fcp.status_comment.0),
            status: match status {
                Status::Proposed => "Waiting on",
                Status::InFcp { .. } => "In FCP",
                Status::Finished { .. } => "Finished",
                Status::Cancelled { .. } => "Cancelled",
            },
            disposition: fcp.disposition.as_str(),
            reverted: Self::is_reverted(fcp),
            inferred_teams: fcp.teams_source == TeamsSource::IssueLabels,
            team_links: fcp
                .teams
                .iter()
                .map(|t| self.team_link(t.as_str()))
                .collect(),
            initiator: person(&fcp.initiator),
            proposed: date(fcp.proposed_at),
            timeline,
            undated_concerns: fcp
                .concerns
                .iter()
                .filter(|c| {
                    c.raised.is_none()
                        && !matches!(
                            c.state,
                            ConcernState::Resolved {
                                resolution: Some(_)
                            }
                        )
                })
                .map(|c| c.name.clone())
                .collect(),
            waiting: waiting.join(" and "),
            open: (status == Status::Proposed).then(|| {
                fcp.active_concerns()
                    .map(|c| open_concern(fcp, c))
                    .collect()
            }),
            needed: if status == Status::Proposed {
                fcp.approvals_needed()
            } else {
                0
            },
            signoffs: self.signoffs(fcp),
            approved: fcp.approved_count(),
            status_url: fcp.issue.comment_url(fcp.status_comment),
            frozen_note: !departed.is_empty(),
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
