//! Views computed from the stored facts, never serialized.

use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp};

use crate::{
    CommentId, Concern, ConcernState, Dataset, Fcp, Issue, IssueRef, IssueState, Login, Person,
    Team, Transition, TransitionKind,
};

/// How long the comment period lasts.
///
/// rfcbot checks on a schedule,
/// so its "complete" comment lands somewhat after this elapses.
pub const COMMENT_PERIOD: SignedDuration = SignedDuration::from_hours(10 * 24);

/// The most unticked boxes rfcbot tolerates when starting the comment period.
pub const MAX_OUTSTANDING_REVIEWS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Collecting sign-offs, or blocked on concerns.
    Proposed,
    InFcp {
        started_at: Timestamp,
        ends_at: Timestamp,
    },
    Finished {
        at: Timestamp,
    },
    /// Cancelled by command, or dropped because the issue closed before the comment period.
    Cancelled {
        at: Timestamp,
    },
    /// The issue closed during the comment period, so rfcbot never finished it.
    ClosedEarly {
        at: Timestamp,
    },
}

impl Status {
    /// Whether the FCP can still change state.
    pub fn is_live(self) -> bool {
        matches!(self, Status::Proposed | Status::InFcp { .. })
    }
}

/// How a finished FCP went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// When the comment period first started.
    pub started_at: Timestamp,
    pub finished_at: Timestamp,
    /// Every box was ticked when the comment period started.
    pub unanimous: bool,
    /// A concern raised during the comment period sent it back to review.
    pub reverted: bool,
}

/// What stands between an FCP and its next state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitingOn<'a> {
    /// `needed` more sign-offs, from any of `candidates`.
    SignOffs {
        needed: usize,
        candidates: Vec<&'a Login>,
    },
    Concerns(Vec<&'a Concern>),
    /// The comment period runs until `ends_at`.
    Clock {
        ends_at: Timestamp,
    },
    /// The comment period finished,
    /// and the issue still needs to be merged or closed.
    Followup,
}

/// How long an FCP waited for its comment period to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    pub waited: SignedDuration,
    /// `false` if the wait ended another way: cancelled, issue closed, or still waiting.
    pub started: bool,
}

impl Fcp {
    pub fn status(&self) -> Status {
        status_after(self.transitions.iter())
    }

    /// The status at `at`, or `None` before the proposal.
    pub fn status_at(&self, at: Timestamp) -> Option<Status> {
        (self.proposed_at <= at)
            .then(|| status_after(self.transitions.iter().filter(|t| t.at <= at)))
    }

    /// When the comment period first started.
    pub fn started_at(&self) -> Option<Timestamp> {
        self.transitions
            .iter()
            .find(|t| t.kind == TransitionKind::Started)
            .map(|t| t.at)
    }

    /// `now` ends the wait of an FCP still collecting sign-offs.
    pub fn wait(&self, now: Timestamp) -> Wait {
        let (until, started) = match (self.started_at(), self.status()) {
            (Some(at), _) => (at, true),
            (
                None,
                Status::Finished { at } | Status::Cancelled { at } | Status::ClosedEarly { at },
            ) => (at, false),
            (None, Status::Proposed | Status::InFcp { .. }) => (now, false),
        };
        Wait {
            waited: until.duration_since(self.proposed_at),
            started,
        }
    }

    /// `None` unless the FCP finished its comment period.
    pub fn outcome(&self) -> Option<Outcome> {
        let Status::Finished { at } = self.status() else {
            return None;
        };
        let started_at = self.started_at()?;
        Some(Outcome {
            started_at,
            finished_at: at,
            unanimous: !self.reviews.is_empty() && self.reviews.iter().all(|r| r.approved),
            reverted: self
                .transitions
                .iter()
                .any(|t| matches!(t.kind, TransitionKind::Reverted { .. })),
        })
    }

    pub fn approved_count(&self) -> usize {
        self.reviews.iter().filter(|r| r.approved).count()
    }

    pub fn pending_reviewers(&self) -> impl Iterator<Item = &Login> {
        self.reviews
            .iter()
            .filter(|r| !r.approved)
            .map(|r| &r.reviewer)
    }

    pub fn active_concerns(&self) -> impl Iterator<Item = &Concern> {
        self.concerns
            .iter()
            .filter(|c| c.state == ConcernState::Active)
    }

    /// Sign-offs still needed to start the comment period, concerns aside.
    pub fn approvals_needed(&self) -> usize {
        let approved = self.approved_count();
        approvals_needed(approved, self.reviews.len() - approved)
    }

    /// Everything holding this FCP back, given its issue's state.
    pub fn waiting_on(&self, issue_state: IssueState) -> Vec<WaitingOn<'_>> {
        match self.status() {
            Status::Proposed => {
                let mut waits = Vec::new();
                let concerns: Vec<_> = self.active_concerns().collect();
                if !concerns.is_empty() {
                    waits.push(WaitingOn::Concerns(concerns));
                }
                let needed = self.approvals_needed();
                if needed > 0 {
                    waits.push(WaitingOn::SignOffs {
                        needed,
                        candidates: self.pending_reviewers().collect(),
                    });
                }
                waits
            }
            Status::InFcp { ends_at, .. } => vec![WaitingOn::Clock { ends_at }],
            Status::Finished { .. } if issue_state == IssueState::Open => {
                vec![WaitingOn::Followup]
            }
            Status::Finished { .. } | Status::Cancelled { .. } | Status::ClosedEarly { .. } => {
                Vec::new()
            }
        }
    }
}

/// Sign-offs needed before rfcbot starts the comment period.
///
/// rfcbot starts it once fewer boxes are unticked than ticked
/// and at most [`MAX_OUTSTANDING_REVIEWS`] remain unticked.
/// With no reviewers at all the period can never start,
/// and this returns zero.
pub fn approvals_needed(approved: usize, pending: usize) -> usize {
    (0..=pending)
        .find(|&more| {
            let left = pending - more;
            left < approved + more && left <= MAX_OUTSTANDING_REVIEWS
        })
        .unwrap_or(pending)
}

/// Lookups over a [`Dataset`].
pub struct Index<'a> {
    pub data: &'a Dataset,
    issues: HashMap<&'a IssueRef, &'a Issue>,
    /// Each issue's newest FCP, by status comment.
    latest: HashMap<&'a IssueRef, CommentId>,
    teams: HashMap<&'a str, &'a Team>,
    /// Keyed by lowercased login.
    people: HashMap<String, &'a Person>,
}

/// What one person could act on.
#[derive(Debug, Default)]
pub struct Queue<'a> {
    /// Proposals awaiting their sign-off.
    pub to_review: Vec<&'a Fcp>,
    /// Their unresolved concerns on proposals.
    pub concerns: Vec<(&'a Fcp, &'a Concern)>,
    /// Live FCPs they proposed.
    pub proposed: Vec<&'a Fcp>,
}

impl<'a> Index<'a> {
    pub fn new(data: &'a Dataset) -> Self {
        Self {
            data,
            issues: data.issues.iter().map(|i| (&i.id, i)).collect(),
            latest: data.fcps.iter().fold(HashMap::new(), |mut latest, f| {
                let newest = latest.entry(&f.issue).or_insert(f.status_comment);
                *newest = (*newest).max(f.status_comment);
                latest
            }),
            teams: data.teams.iter().map(|t| (t.label.as_str(), t)).collect(),
            people: data
                .people
                .iter()
                .map(|p| (p.login.as_str().to_ascii_lowercase(), p))
                .collect(),
        }
    }

    pub fn issue(&self, id: &IssueRef) -> Option<&'a Issue> {
        self.issues.get(id).copied()
    }

    /// Like [`Fcp::waiting_on`], except only an issue's newest FCP can need follow-up.
    /// An issue missing from the dataset counts as open.
    pub fn waiting_on(&self, fcp: &'a Fcp) -> Vec<WaitingOn<'a>> {
        let state = self.issue(&fcp.issue).map_or(IssueState::Open, |i| i.state);
        let mut waits = fcp.waiting_on(state);
        if self.latest.get(&fcp.issue) != Some(&fcp.status_comment) {
            waits.retain(|w| *w != WaitingOn::Followup);
        }
        waits
    }

    pub fn team(&self, label: &str) -> Option<&'a Team> {
        self.teams.get(label).copied()
    }

    pub fn person(&self, login: &str) -> Option<&'a Person> {
        self.people.get(&login.to_ascii_lowercase()).copied()
    }

    /// Teams whose current roster includes `login`.
    pub fn teams_of(&self, login: &str) -> impl Iterator<Item = &'a Team> {
        self.data
            .teams
            .iter()
            .filter(move |t| t.members.iter().any(|m| m.matches(login)))
    }

    pub fn fcps_of_team(&self, label: &str) -> impl Iterator<Item = &'a Fcp> {
        self.data
            .fcps
            .iter()
            .filter(move |f| f.teams.iter().any(|t| t.as_str() == label))
    }

    pub fn queue(&self, login: &str) -> Queue<'a> {
        let mut queue = Queue::default();
        for fcp in &self.data.fcps {
            let status = fcp.status();
            if status == Status::Proposed {
                if fcp.pending_reviewers().any(|r| r.matches(login)) {
                    queue.to_review.push(fcp);
                }
                queue.concerns.extend(
                    fcp.active_concerns()
                        .filter(|c| c.raised.as_ref().is_some_and(|a| a.by.matches(login)))
                        .map(|c| (fcp, c)),
                );
            }
            if status.is_live() && fcp.initiator.matches(login) {
                queue.proposed.push(fcp);
            }
        }
        queue
    }

    /// The current rosters of all the FCP's teams,
    /// or `None` if it has no team or any roster is unknown.
    pub fn rosters(&self, fcp: &Fcp) -> Option<Vec<&'a Team>> {
        if fcp.teams.is_empty() {
            return None;
        }
        fcp.teams
            .iter()
            .map(|t| self.team(t.as_str()).filter(|t| !t.unlisted))
            .collect()
    }

    /// Whether `login` has left every one of the FCP's teams.
    /// False when that cannot be known.
    pub fn has_left(&self, fcp: &Fcp, login: &Login) -> bool {
        self.rosters(fcp)
            .is_some_and(|rosters| !rosters.iter().any(|t| t.members.contains(login)))
    }

    /// Pending reviewers no longer on any of the FCP's teams, whose boxes still count.
    /// Empty when any roster is unknown.
    pub fn departed_reviewers(&self, fcp: &'a Fcp) -> Vec<&'a Login> {
        fcp.pending_reviewers()
            .filter(|r| self.has_left(fcp, r))
            .collect()
    }
}

fn status_after<'t>(transitions: impl Iterator<Item = &'t Transition>) -> Status {
    transitions.fold(Status::Proposed, |status, t| match t.kind {
        TransitionKind::Started => Status::InFcp {
            started_at: t.at,
            ends_at: t.at + COMMENT_PERIOD,
        },
        TransitionKind::Reverted { .. } => Status::Proposed,
        TransitionKind::Finished => Status::Finished { at: t.at },
        TransitionKind::Cancelled { .. } => Status::Cancelled { at: t.at },
        TransitionKind::IssueClosed => match status {
            Status::InFcp { .. } => Status::ClosedEarly { at: t.at },
            _ => Status::Cancelled { at: t.at },
        },
    })
}

/// The share of `waits` still waiting after each of `after`, which must ascend.
///
/// A wait that ended without starting counts until it ended
/// (the Kaplan–Meier estimate).
pub fn still_waiting(waits: &[Wait], after: &[SignedDuration]) -> Vec<f64> {
    let mut waits = waits.to_vec();
    waits.sort_by_key(|w| w.waited);
    let mut rest = waits.as_slice();
    let mut share = 1.0;
    after
        .iter()
        .map(|&t| {
            while let Some(first) = rest.first().filter(|w| w.waited <= t) {
                let tied = rest.iter().take_while(|w| w.waited == first.waited).count();
                let started = rest[..tied].iter().filter(|w| w.started).count();
                share *= 1.0 - started as f64 / rest.len() as f64;
                rest = &rest[tied..];
            }
            share
        })
        .collect()
}
