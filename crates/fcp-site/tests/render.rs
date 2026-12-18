use std::collections::BTreeSet;
use std::path::Path;

use fcp_ingest::snapshot::IssueSnapshot;
use fcp_model::{ConcernState, Dataset, Person, Team, Transition, TransitionKind};
use snapbox::{Data, assert_data_eq, str};

/// The ingest fixtures, assembled as the site build does.
fn dataset() -> (Dataset, Vec<String>) {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fcp-ingest/tests");
    let read = |p: &Path| std::fs::read(p).unwrap();
    let teams: Vec<Team> = serde_json::from_slice(&read(&tests.join("teams.json"))).unwrap();
    let mut paths: Vec<_> = std::fs::read_dir(tests.join("fixtures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    let snapshots: Vec<IssueSnapshot> = paths
        .iter()
        .map(|p| serde_json::from_slice(&read(p)).unwrap())
        .collect();
    let (data, warnings) = fcp_ingest::build(&snapshots, teams, Vec::new());
    (data, warnings.iter().map(ToString::to_string).collect())
}

fn render() -> Vec<fcp_site::Page> {
    let (data, warnings) = dataset();
    render_with(&data, &warnings)
}

fn render_with(data: &Dataset, warnings: &[String]) -> Vec<fcp_site::Page> {
    let base_url = "https://example.org/fcp/";
    fcp_site::render(
        data,
        warnings,
        base_url,
        "2026-12-15T00:00:00Z".parse().unwrap(),
    )
    .unwrap()
}

fn page(name: &str) -> String {
    page_from(render(), name)
}

fn page_from(pages: Vec<fcp_site::Page>, name: &str) -> String {
    let page = pages
        .into_iter()
        .find(|p| p.path == name)
        .unwrap_or_else(|| panic!("no page {name}"));
    String::from_utf8(page.content).unwrap()
}

fn expected(name: &str) -> Data {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name.replace('/', "-"));
    Data::read_from(&path, None).raw()
}

#[test]
fn page_list() {
    let paths: Vec<String> = render().into_iter().map(|p| p.path).collect();
    assert_data_eq!(
        paths.join("\n"),
        str![[r#"
index.html
concerns/index.html
followup/index.html
process/index.html
process.html
about/index.html
teams/index.html
people/index.html
search.json
teams/T-cargo/index.html
teams/T-compiler/index.html
teams/T-lang/index.html
teams/T-libs/index.html
teams/T-libs-api/index.html
teams/T-rustdoc/index.html
people/0xpoe/index.html
people/alexcrichton/index.html
people/amanieu/index.html
people/arlosi/index.html
people/aturon/index.html
people/burntsushi/index.html
people/camelid/index.html
people/chrisdenton/index.html
people/craftspider/index.html
people/cramertj/index.html
people/davidtwco/index.html
people/dtolnay/index.html
people/eddyb/index.html
people/eh2406/index.html
people/ehuss/index.html
people/epage/index.html
people/estebank/index.html
people/fmease/index.html
people/guillaumegomez/index.html
people/jdonszelmann/index.html
people/jieyouxu/index.html
people/joshtriplett/index.html
people/jsha/index.html
people/jyn514/index.html
people/kimundi/index.html
people/kodraus/index.html
people/lolbinarycat/index.html
people/m-ou-se/index.html
people/manishearth/index.html
people/mark-simulacrum/index.html
people/muscraft/index.html
people/nemo157/index.html
people/nia-e/index.html
people/nikomatsakis/index.html
people/nnethercote/index.html
people/notriddle/index.html
people/nrc/index.html
people/oli-obk/index.html
people/ollie27/index.html
people/petrochenkov/index.html
people/pnkfelix/index.html
people/ranger-ross/index.html
people/scottmcm/index.html
people/sfackler/index.html
people/simonsapin/index.html
people/spastorino/index.html
people/tako8ki/index.html
people/the8472/index.html
people/thomcc/index.html
people/tmandry/index.html
people/traviscross/index.html
people/urgau/index.html
people/weihanglo/index.html
people/wesleywiser/index.html
people/withoutboats/index.html
people/yotamofek/index.html
fcp/rust-lang/cargo/13313/index.html
fcp/rust-lang/cargo/17858/index.html
fcp/rust-lang/rfcs/1892/index.html
fcp/rust-lang/rust/35428/index.html
fcp/rust-lang/rust/40062/index.html
fcp/rust-lang/rust/72688/index.html
fcp/rust-lang/rust/91759/index.html
fcp/rust-lang/rust/136306/index.html
fcp/rust-lang/rust/146939/index.html
fcp/rust-lang/rust/156999/index.html
fcp/rust-lang/rust/157734/index.html
fcp/rust-lang/rust/165256/index.html
feed.xml
teams/T-cargo.xml
teams/T-compiler.xml
teams/T-lang.xml
teams/T-libs.xml
teams/T-libs-api.xml
teams/T-rustdoc.xml
people/0xpoe.xml
people/alexcrichton.xml
people/amanieu.xml
people/arlosi.xml
people/aturon.xml
people/burntsushi.xml
people/camelid.xml
people/chrisdenton.xml
people/craftspider.xml
people/cramertj.xml
people/davidtwco.xml
people/dtolnay.xml
people/eddyb.xml
people/eh2406.xml
people/ehuss.xml
people/epage.xml
people/estebank.xml
people/fmease.xml
people/guillaumegomez.xml
people/jdonszelmann.xml
people/jieyouxu.xml
people/joshtriplett.xml
people/jsha.xml
people/jyn514.xml
people/kimundi.xml
people/kodraus.xml
people/lolbinarycat.xml
people/m-ou-se.xml
people/manishearth.xml
people/mark-simulacrum.xml
people/muscraft.xml
people/nemo157.xml
people/nia-e.xml
people/nikomatsakis.xml
people/nnethercote.xml
people/notriddle.xml
people/nrc.xml
people/oli-obk.xml
people/ollie27.xml
people/petrochenkov.xml
people/pnkfelix.xml
people/ranger-ross.xml
people/scottmcm.xml
people/sfackler.xml
people/simonsapin.xml
people/spastorino.xml
people/tako8ki.xml
people/the8472.xml
people/thomcc.xml
people/tmandry.xml
people/traviscross.xml
people/urgau.xml
people/weihanglo.xml
people/wesleywiser.xml
people/withoutboats.xml
people/yotamofek.xml
dataset.json
warnings.txt
style.css
site.js
favicon.svg
ferris.svg
fonts/AlfaSlabOne-Regular.latin.woff2
fonts/AlfaSlabOne-Regular.latin-ext.woff2
fonts/FiraMono-Regular.woff2
fonts/FiraSans-Regular.latin.woff2
fonts/FiraSans-Regular.latin-ext.woff2
fonts/FiraSans-SemiBold.latin.woff2
fonts/FiraSans-SemiBold.latin-ext.woff2
fonts/OFL.txt
"#]]
    );
}

#[test]
fn pages() {
    for name in [
        "index.html",
        "concerns/index.html",
        "process/index.html",
        "teams/T-cargo/index.html",
        "people/epage/index.html",
        "fcp/rust-lang/rust/91759/index.html",
        "teams/T-cargo.xml",
        "people/epage.xml",
    ] {
        let snapshot = name.replace("/index.html", ".html");
        assert_data_eq!(page(name), expected(&snapshot));
    }
}

#[test]
fn team_filters_include_teams_without_live_proposals() {
    for path in ["concerns/index.html", "people/index.html"] {
        assert!(
            page(path).contains(r#"<option value="T-compiler">Compiler</option>"#),
            "missing Compiler filter on {path}"
        );
    }
}

#[test]
fn search_index() {
    let index: serde_json::Value = serde_json::from_str(&page("search.json")).unwrap();
    let mut out = String::new();
    for (key, rows) in index.as_object().unwrap() {
        for item in rows.as_array().unwrap() {
            assert!(item["href"].as_str().unwrap().ends_with('/'));
        }
        out.push_str(&format!("{key}: {}\n", rows.as_array().unwrap().len()));
    }
    for f in index["fcps"].as_array().unwrap() {
        let field = |k: &str| f[k].as_str().unwrap().to_owned();
        out.push_str(&format!(
            "{} | {} | {} | {}\n",
            field("short"),
            field("status"),
            field("teams"),
            field("title"),
        ));
    }
    assert_data_eq!(
        out,
        str![[r#"
fcps: 12
people: 56
teams: 6
rust#165256 | in FCP | Language | Fix where clause parsing of type aliases & const items
cargo#17858 | in FCP | Cargo | min-publish-age: 1 yanked crate stales all unrelated crates
cargo#13313 | proposed | Cargo | Delegate `Cargo.toml` style guide to style team?
rust#91759 | proposed | Rustdoc | rustdoc: "Namespace" user-written Markdown headings
rust#156999 | cancelled | libs-api | Implement FusedIterator trait on StepBy if the underlying iterator is fused
rust#157734 | cancelled | libs-api | Stabilize `local_key_cell_update`
rust#136306 | finished | Library | Tracking Issue for NEON fp16 intrinsics
rust#146939 | finished | Library | Tracking Issue (take 2) for `more_float_constants`
rust#72688 | finished | libs-api | added .collect() into String from Box<str>
rust#40062 | finished | libs-api | Tracking issue for Vec::remove_item
rfcs#1892 | finished | Language, libs-api | Deprecate uninitialized in favor of a new MaybeUninit type
rust#35428 | finished | Library | Add `is_empty` function to `ExactSizeIterator`

"#]]
    );
}

/// Relative links that point at no rendered page.
#[test]
fn relative_links_resolve() {
    let pages = render();
    let paths: BTreeSet<&str> = pages.iter().map(|p| p.path.as_str()).collect();
    let mut broken = BTreeSet::new();
    for page in &pages {
        let Ok(content) = std::str::from_utf8(&page.content) else {
            continue;
        };
        let mut dir: Vec<&str> = page.path.split('/').collect();
        dir.pop();
        for attr in ["href=\"", "src=\"", "url(\""] {
            for (i, _) in content.match_indices(attr) {
                let rest = &content[i + attr.len()..];
                let link = &rest[..rest.find('"').unwrap()];
                if link.contains("://") || link.starts_with('#') {
                    continue;
                }
                let mut parts = dir.clone();
                let mut escaped = false;
                let path = link.split(['#', '?']).next().unwrap();
                assert!(!path.ends_with(".html"), "old URL on {}: {link}", page.path);
                for seg in path.split('/') {
                    match seg {
                        ".." => escaped |= parts.pop().is_none(),
                        "." | "" => {}
                        s => parts.push(s),
                    }
                }
                if path.ends_with('/') {
                    parts.push("index.html");
                }
                if escaped || !paths.contains(parts.join("/").as_str()) {
                    broken.insert(format!("{} -> {link}", page.path));
                }
            }
        }
    }
    let broken: Vec<_> = broken.into_iter().collect();
    assert_data_eq!(broken.join("\n"), str![]);
}

/// A team page's issues awaiting follow-up, with when each FCP finished.
#[test]
fn followup_order() {
    let page = page("teams/T-libs/index.html");
    let section = page
        .split(r#"<h2 id="followup">"#)
        .nth(1)
        .and_then(|s| s.split("</section>").next())
        .expect("a follow-up section");
    let rows: Vec<String> = section
        .split("<tr>")
        .skip(2)
        .map(|row| {
            let issue = row
                .split("</a>")
                .next()
                .unwrap()
                .rsplit('>')
                .next()
                .unwrap();
            let when = row
                .rsplit("<td ")
                .next()
                .unwrap()
                .split_once('>')
                .unwrap()
                .1;
            format!("{issue}  {}", when.split('<').next().unwrap())
        })
        .collect();
    assert_data_eq!(
        rows.join("\n"),
        str![[r#"
rust#35428  2016-11-22
rust#146939  2025-10-24
rust#136306  2025-10-25
"#]]
    );
}

#[test]
fn directories_sort_by_display_name() {
    let (mut data, warnings) = dataset();
    data.people.push(Person {
        login: "epage".into(),
        name: Some("Aaron Example".into()),
    });
    let pages = render_with(&data, &warnings);
    for path in ["teams/index.html", "people/index.html"] {
        let directory = pages.iter().find(|p| p.path == path).unwrap();
        let html = std::str::from_utf8(&directory.content).unwrap();
        let rows: Vec<_> = html.split("data-name=\"").skip(1).collect();
        let name = |s: &&str| s.split('"').next().unwrap().to_lowercase();
        // People come busiest first, so only those without pending work tie on name.
        let idle: Vec<_> = rows
            .iter()
            .filter(|s| {
                path == "teams/index.html"
                    || s.contains(r#"<span class="muted">No pending actions</span>"#)
            })
            .map(name)
            .collect();
        assert!(!idle.is_empty() && idle.is_sorted());
        if path == "people/index.html" {
            assert!(rows.iter().map(name).any(|n| n == "aaron example"));
        }
    }
}

#[test]
fn unresolved_concerns_stay_in_history_after_cancellation() {
    let (mut data, warnings) = dataset();
    let proposal = data
        .fcps
        .iter_mut()
        .find(|f| f.issue.number == 13313)
        .unwrap();
    proposal.transitions.push(Transition {
        at: data.as_of,
        kind: TransitionKind::IssueClosed,
    });
    let html = page_from(
        render_with(&data, &warnings),
        "fcp/rust-lang/cargo/13313/index.html",
    );
    assert!(!html.contains("<h2>Open concerns"));
    assert!(html.contains(">verify</span>"));
    assert!(html.contains(
        r#"raised <span class="chip c-concern">verify</span></div><div class="note">Never resolved.</div>"#
    ));
}

#[test]
fn concerns_with_missing_comments_stay_in_history() {
    let (mut data, warnings) = dataset();
    let proposal = data
        .fcps
        .iter_mut()
        .find(|f| f.issue.number == 91759)
        .unwrap();
    for c in &mut proposal.concerns {
        match c.name.as_str() {
            "impls" => c.raised = None,
            "breakage" => c.state = ConcernState::Resolved { resolution: None },
            _ => {}
        }
    }
    let html = page_from(
        render_with(&data, &warnings),
        "fcp/rust-lang/rust/91759/index.html",
    );
    assert!(html.contains(
        r#"resolved <span class="chip c-sign">impls</span></div><div class="note">Raised in a comment that is gone.</div>"#
    ));
    assert!(html.contains(
        r#"raised <span class="chip c-concern">breakage</span></div><div class="note">Resolved later, in a comment that is gone.</div>"#
    ));
}

#[test]
fn queue_orders_same_day_deadlines_by_time() {
    let (mut data, warnings) = dataset();
    for (number, start) in [
        (13313, "2026-12-08T20:00:00Z"),
        (17858, "2026-12-08T17:00:00Z"),
    ] {
        let fcp = data
            .fcps
            .iter_mut()
            .find(|f| f.issue.number == number)
            .unwrap();
        fcp.concerns.clear();
        fcp.transitions = vec![Transition {
            at: start.parse().unwrap(),
            kind: TransitionKind::Started,
        }];
    }
    let html = page_from(render_with(&data, &warnings), "teams/T-cargo/index.html");
    assert!(html.find("cargo#17858").unwrap() < html.find("cargo#13313").unwrap());
    assert_eq!(html.matches("Ends <time>2026-12-18</time>").count(), 2);
    let keys: Vec<_> = html
        .split("data-ends=\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap().parse::<i64>().unwrap())
        .collect();
    assert_eq!(keys[1] - keys[0], 3 * 60 * 60);
}

#[test]
fn review_queue_excludes_departed_and_unneeded_signoffs() {
    let html = page("people/index.html");
    let row = |login: &str| {
        html.split(&format!("href=\"../people/{login}/\""))
            .nth(1)
            .unwrap()
            .split("</tr>")
            .next()
            .unwrap()
    };
    assert!(row("epage").contains("data-kind=\"review\""));
    assert!(row("epage").contains("Raised verify"));
    assert!(!row("ehuss").contains("data-kind=\"review\""));
    assert!(!row("jsha").contains("data-kind=\"review\""));
    assert!(row("jsha").contains("Raised simplify"));
}

#[test]
fn concerns_with_no_comments_left_stay_in_history() {
    let (mut data, warnings) = dataset();
    let proposal = data
        .fcps
        .iter_mut()
        .find(|f| f.issue.number == 91759)
        .unwrap();
    let concern = proposal
        .concerns
        .iter_mut()
        .find(|c| c.name == "anchor formatting")
        .unwrap();
    concern.raised = None;
    concern.state = ConcernState::Resolved { resolution: None };
    let html = page_from(
        render_with(&data, &warnings),
        "fcp/rust-lang/rust/91759/index.html",
    );
    assert!(html.contains(
        r#"Also raised, in comments that are gone: <span class="chip">anchor formatting</span>.</p>"#
    ));
}
