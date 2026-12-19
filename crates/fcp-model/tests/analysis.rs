use fcp_model::analysis::{
    Index, Outcome, Status, Wait, WaitingOn, approvals_needed, still_waiting,
};
use fcp_model::{
    Action, CommentId, Concern, ConcernState, Dataset, Disposition, Fcp, Issue, IssueKind,
    IssueRef, IssueState, Login, Person, Review, Team, TeamsSource, Transition, TransitionKind,
};
use jiff::{SignedDuration, Timestamp};
use snapbox::{assert_data_eq, str};

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn review(login: &str, approved: bool) -> Review {
    Review {
        reviewer: login.into(),
        approved,
    }
}

fn concern(name: &str, by: &str, state: ConcernState) -> Concern {
    Concern {
        name: name.into(),
        raised: Some(Action {
            by: by.into(),
            at: ts("2026-01-02T00:00:00Z"),
            comment: CommentId(2),
        }),
        state,
    }
}

fn transition(at: &str, kind: TransitionKind) -> Transition {
    Transition { at: ts(at), kind }
}

fn fcp(reviews: Vec<Review>, concerns: Vec<Concern>, transitions: Vec<Transition>) -> Fcp {
    Fcp {
        status_comment: CommentId(1),
        issue: IssueRef {
            repo: "rust-lang/cargo".into(),
            number: 1,
        },
        disposition: Disposition::Merge,
        initiator: "alice".into(),
        initiating_comment: None,
        proposed_at: ts("2026-01-01T00:00:00Z"),
        teams: vec!["T-cargo".into()],
        teams_source: TeamsSource::Command,
        reviews,
        concerns,
        transitions,
    }
}

#[test]
fn approvals_needed_matches_rfcbot_rule() {
    let mut table = String::from("approved x pending 0 1 2 3 4 5 6\n");
    for approved in 0..=6 {
        table.push_str(&format!("{approved:>17}"));
        for pending in 0..=6 {
            table.push_str(&format!(" {}", approvals_needed(approved, pending)));
        }
        table.push('\n');
    }
    assert_data_eq!(
        table,
        str![[r#"
approved x pending 0 1 2 3 4 5 6
                0 0 1 2 2 3 3 4
                1 0 1 1 2 2 3 4
                2 0 0 1 1 2 3 4
                3 0 0 0 1 2 3 4
                4 0 0 0 1 2 3 4
                5 0 0 0 1 2 3 4
                6 0 0 0 1 2 3 4

"#]]
    );
}

#[test]
fn status_follows_last_transition() {
    use TransitionKind::*;
    let at = |s| ts(s);
    let cases = [
        (vec![], Status::Proposed),
        (
            vec![transition("2026-01-05T00:00:00Z", Started)],
            Status::InFcp {
                started_at: at("2026-01-05T00:00:00Z"),
                ends_at: at("2026-01-15T00:00:00Z"),
            },
        ),
        (
            vec![
                transition("2026-01-05T00:00:00Z", Started),
                transition(
                    "2026-01-06T00:00:00Z",
                    Reverted {
                        concern: "x".into(),
                    },
                ),
            ],
            Status::Proposed,
        ),
        (
            vec![
                transition("2026-01-05T00:00:00Z", Started),
                transition("2026-01-15T01:00:00Z", Finished),
            ],
            Status::Finished {
                at: at("2026-01-15T01:00:00Z"),
            },
        ),
        (
            vec![transition("2026-01-03T00:00:00Z", IssueClosed)],
            Status::Cancelled {
                at: at("2026-01-03T00:00:00Z"),
            },
        ),
        (
            vec![
                transition("2026-01-05T00:00:00Z", Started),
                transition("2026-01-08T00:00:00Z", IssueClosed),
            ],
            Status::ClosedEarly {
                at: at("2026-01-08T00:00:00Z"),
            },
        ),
    ];
    for (transitions, expected) in cases {
        assert_eq!(
            fcp(vec![], vec![], transitions.clone()).status(),
            expected,
            "{transitions:?}"
        );
    }
}

#[test]
fn status_at_replays_transitions_up_to_then() {
    use TransitionKind::*;
    let f = fcp(
        vec![],
        vec![],
        vec![
            transition("2026-01-05T00:00:00Z", Started),
            transition(
                "2026-01-07T00:00:00Z",
                Reverted {
                    concern: "x".into(),
                },
            ),
            transition("2026-01-09T00:00:00Z", Started),
            transition("2026-01-19T01:00:00Z", Finished),
        ],
    );
    let at = |s| f.status_at(ts(s));
    assert_eq!(at("2025-12-31T00:00:00Z"), None);
    assert_eq!(at("2026-01-01T00:00:00Z"), Some(Status::Proposed));
    assert_eq!(
        at("2026-01-06T00:00:00Z"),
        Some(Status::InFcp {
            started_at: ts("2026-01-05T00:00:00Z"),
            ends_at: ts("2026-01-15T00:00:00Z"),
        })
    );
    assert_eq!(at("2026-01-08T00:00:00Z"), Some(Status::Proposed));
    assert_eq!(
        at("2026-01-20T00:00:00Z"),
        Some(Status::Finished {
            at: ts("2026-01-19T01:00:00Z"),
        })
    );
    assert_eq!(f.started_at(), Some(ts("2026-01-05T00:00:00Z")));
}

#[test]
fn wait_ends_at_start_or_whatever_ended_it() {
    use TransitionKind::*;
    let now = ts("2026-02-01T00:00:00Z");
    let wait = |transitions| fcp(vec![], vec![], transitions).wait(now);
    let days = |d: i64| SignedDuration::from_hours(d * 24);
    assert_eq!(
        wait(vec![
            transition("2026-01-05T00:00:00Z", Started),
            transition(
                "2026-01-07T00:00:00Z",
                Reverted {
                    concern: "x".into()
                }
            ),
            transition("2026-01-09T00:00:00Z", Started),
        ]),
        Wait {
            waited: days(4),
            started: true
        }
    );
    assert_eq!(
        wait(vec![transition("2026-01-03T00:00:00Z", IssueClosed)]),
        Wait {
            waited: days(2),
            started: false
        }
    );
    assert_eq!(
        wait(vec![]),
        Wait {
            waited: days(31),
            started: false
        }
    );
}

#[test]
fn still_waiting_counts_unstarted_waits_until_they_end() {
    let days = |d: i64| SignedDuration::from_hours(d * 24);
    let w = |d, started| Wait {
        waited: days(d),
        started,
    };
    let waits = [w(3, true), w(1, true), w(2, false), w(4, true)];
    let after: Vec<_> = (0..=4).map(days).collect();
    assert_eq!(still_waiting(&waits, &after), [1.0, 0.75, 0.75, 0.375, 0.0]);
    assert_eq!(still_waiting(&[], &after), [1.0; 5]);
}

#[test]
fn outcome_only_for_finished_fcps() {
    use TransitionKind::*;
    let unfinished = [
        vec![],
        vec![transition("2026-01-05T00:00:00Z", Started)],
        vec![transition("2026-01-03T00:00:00Z", IssueClosed)],
    ];
    for transitions in unfinished {
        let f = fcp(vec![review("alice", true)], vec![], transitions.clone());
        assert_eq!(f.outcome(), None, "{transitions:?}");
    }

    let smooth = fcp(
        vec![review("alice", true), review("bob", true)],
        vec![],
        vec![
            transition("2026-01-05T00:00:00Z", Started),
            transition("2026-01-15T01:00:00Z", Finished),
        ],
    );
    assert_eq!(
        smooth.outcome(),
        Some(Outcome {
            started_at: ts("2026-01-05T00:00:00Z"),
            finished_at: ts("2026-01-15T01:00:00Z"),
            unanimous: true,
            reverted: false,
        })
    );

    let bumpy = fcp(
        vec![review("alice", true), review("bob", false)],
        vec![],
        vec![
            transition("2026-01-05T00:00:00Z", Started),
            transition(
                "2026-01-06T00:00:00Z",
                Reverted {
                    concern: "x".into(),
                },
            ),
            transition("2026-01-08T00:00:00Z", Started),
            transition("2026-01-18T01:00:00Z", Finished),
        ],
    );
    assert_eq!(
        bumpy.outcome(),
        Some(Outcome {
            started_at: ts("2026-01-05T00:00:00Z"),
            finished_at: ts("2026-01-18T01:00:00Z"),
            unanimous: false,
            reverted: true,
        })
    );
}

#[test]
fn waiting_on_reports_concerns_and_sign_offs_together() {
    let f = fcp(
        vec![
            review("alice", true),
            review("bob", false),
            review("carol", false),
            review("dave", false),
        ],
        vec![
            concern("naming", "bob", ConcernState::Active),
            concern("old", "carol", ConcernState::Resolved { resolution: None }),
        ],
        vec![],
    );
    let bob = Login::new("bob");
    let carol = Login::new("carol");
    let dave = Login::new("dave");
    assert_eq!(
        f.waiting_on(IssueState::Open),
        vec![
            WaitingOn::Concerns(vec![&f.concerns[0]]),
            WaitingOn::SignOffs {
                needed: 2,
                candidates: vec![&bob, &carol, &dave],
            },
        ]
    );
}

#[test]
fn waiting_on_after_finish_depends_on_issue_state() {
    let f = fcp(
        vec![review("alice", true)],
        vec![],
        vec![
            transition("2026-01-05T00:00:00Z", TransitionKind::Started),
            transition("2026-01-15T00:00:00Z", TransitionKind::Finished),
        ],
    );
    assert_eq!(f.waiting_on(IssueState::Open), vec![WaitingOn::Followup]);
    assert_eq!(f.waiting_on(IssueState::Merged), vec![]);
}

#[test]
fn index_queue_and_departed_reviewers() {
    let proposed = fcp(
        vec![
            review("alice", true),
            review("bob", false),
            review("eve", false),
        ],
        vec![concern("naming", "bob", ConcernState::Active)],
        vec![],
    );
    let in_fcp = Fcp {
        status_comment: CommentId(9),
        reviews: vec![review("alice", true), review("bob", false)],
        transitions: vec![transition("2026-01-05T00:00:00Z", TransitionKind::Started)],
        ..proposed.clone()
    };
    let data = Dataset {
        schema_version: fcp_model::SCHEMA_VERSION,
        as_of: ts("2026-01-06T00:00:00Z"),
        issues: vec![],
        fcps: vec![proposed, in_fcp],
        teams: vec![Team {
            label: "T-cargo".into(),
            name: "Cargo".into(),
            ping: "rust-lang/cargo".into(),
            members: vec!["alice".into(), "bob".into()],
            unlisted: false,
        }],
        people: vec![],
    };
    let index = Index::new(&data);

    let bob = index.queue("bob");
    assert_eq!(bob.to_review.len(), 1, "boxes stop mattering once in FCP");
    assert_eq!(bob.concerns.len(), 1);
    assert!(bob.proposed.is_empty());
    assert_eq!(index.queue("alice").proposed.len(), 2);

    let eve = Login::new("eve");
    assert_eq!(index.departed_reviewers(&data.fcps[0]), vec![&eve]);
}

/// The team API and rfcbot can spell one login differently.
#[test]
fn logins_differing_in_case() {
    let proposed = fcp(
        vec![review("alice", true), review("MarcoIeni", false)],
        vec![concern("naming", "MarcoIeni", ConcernState::Active)],
        vec![],
    );
    let data = Dataset {
        schema_version: fcp_model::SCHEMA_VERSION,
        as_of: ts("2026-01-06T00:00:00Z"),
        issues: vec![],
        fcps: vec![proposed],
        teams: vec![Team {
            label: "T-cargo".into(),
            name: "Cargo".into(),
            ping: "rust-lang/cargo".into(),
            members: vec!["alice".into(), "marcoieni".into()],
            unlisted: false,
        }],
        people: vec![Person {
            login: "marcoieni".into(),
            name: Some("Marco Ieni".into()),
        }],
    };
    let index = Index::new(&data);

    let queue = index.queue("marcoieni");
    assert_eq!(queue.to_review.len(), 1);
    assert_eq!(queue.concerns.len(), 1);
    assert_eq!(index.teams_of("MarcoIeni").count(), 1);
    assert_eq!(
        index.person("MarcoIeni").and_then(|p| p.name.as_deref()),
        Some("Marco Ieni")
    );
    assert!(index.departed_reviewers(&data.fcps[0]).is_empty());
}

/// A second FCP on the same issue, as when a team re-decides.
#[test]
fn followup_with_a_later_fcp_on_the_issue() {
    let finished = vec![
        transition("2026-01-05T00:00:00Z", TransitionKind::Started),
        transition("2026-01-15T00:00:00Z", TransitionKind::Finished),
    ];
    let first = fcp(vec![review("alice", true)], vec![], finished.clone());
    let second = Fcp {
        status_comment: CommentId(9),
        ..first.clone()
    };
    let data = Dataset {
        schema_version: fcp_model::SCHEMA_VERSION,
        as_of: ts("2026-01-16T00:00:00Z"),
        issues: vec![Issue {
            id: first.issue.clone(),
            title: "t".into(),
            kind: IssueKind::Issue,
            state: IssueState::Open,
            author: "alice".into(),
            labels: vec![],
            created_at: ts("2026-01-01T00:00:00Z"),
            closed_at: None,
        }],
        fcps: vec![first, second],
        teams: vec![],
        people: vec![],
    };
    let index = Index::new(&data);
    assert_eq!(index.waiting_on(&data.fcps[0]), vec![]);
    assert_eq!(index.waiting_on(&data.fcps[1]), vec![WaitingOn::Followup]);
}
