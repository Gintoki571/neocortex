//! Temporal text semantics (lane nc-f3): text-only retraction (TM-10),
//! planned and recurring memories (TM-11), ordering/duration answers (TM-12)
//! and date literals that must never become entities (TM-13).

use neocortex::{
    embed::HashEmbedder,
    engine::{Engine, EntityIn, RecallInput, RelationIn, RememberInput},
    extract, render,
    temporal::{days_from_civil, Clock},
};
use std::sync::Arc;

/// 2026-10-23 12:00 UTC, a Friday.
const NOW: i64 = 1_792_756_800;

fn engine() -> Engine {
    Engine::open_in_memory(Arc::new(HashEmbedder))
        .unwrap()
        .with_clock(Clock {
            now: NOW,
            tz_offset_secs: 0,
        })
}

fn day(y: i64, m: u32, d: u32) -> i64 {
    days_from_civil(y, m, d) * 86_400
}

fn person(name: &str) -> EntityIn {
    EntityIn {
        name: name.into(),
        kind: Some("person".into()),
        ..Default::default()
    }
}

fn org(name: &str) -> EntityIn {
    EntityIn {
        name: name.into(),
        kind: Some("org".into()),
        ..Default::default()
    }
}

fn place(name: &str) -> EntityIn {
    EntityIn {
        name: name.into(),
        kind: Some("place".into()),
        ..Default::default()
    }
}

fn rel(src: &str, predicate: &str, dst: &str, exclusive: bool) -> RelationIn {
    RelationIn {
        source: src.into(),
        predicate: predicate.into(),
        target: dst.into(),
        exclusive: Some(exclusive),
        ..Default::default()
    }
}

fn recall(e: &Engine, query: &str) -> neocortex::engine::RecallOutput {
    e.recall(&RecallInput {
        query: query.into(),
        ..Default::default()
    })
    .unwrap()
}

fn recall_as_of(e: &Engine, query: &str, as_of: &str) -> neocortex::engine::RecallOutput {
    e.recall(&RecallInput {
        query: query.into(),
        as_of: Some(as_of.into()),
        ..Default::default()
    })
    .unwrap()
}

fn text(e: &Engine, out: &neocortex::engine::RecallOutput) -> String {
    render::render_recall(out, &render::clock_fmt(&e.clock()))
}

fn tags(e: &Engine, id: i64) -> String {
    e.db.sql()
        .query_row("SELECT tags FROM memories WHERE id=?1", [id], |r| r.get(0))
        .unwrap()
}

fn valid_from(e: &Engine, id: i64) -> Option<i64> {
    e.db.sql()
        .query_row("SELECT valid_from FROM memories WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
}

fn relation_end(e: &Engine, rid: i64) -> Option<i64> {
    e.db.sql()
        .query_row("SELECT valid_to FROM relations WHERE id=?1", [rid], |r| {
            r.get(0)
        })
        .unwrap()
}

// ---------------------------------------------------------------- TM-10

fn ivan_works_at_acme(e: &Engine) -> i64 {
    let out = e
        .remember(RememberInput {
            content: "Ivan works at Acme.".into(),
            valid_from: Some("2020-01-01".into()),
            entities: vec![person("Ivan"), org("Acme")],
            relations: vec![rel("Ivan", "works at", "Acme", true)],
            ..Default::default()
        })
        .unwrap();
    out.relations[0].id
}

#[test]
fn tm10_text_only_retraction_ends_the_work_relation() {
    let e = engine();
    let rid = ivan_works_at_acme(&e);
    let out = e
        .remember(RememberInput {
            content: "Ivan left Acme; he no longer works there.".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(
        out.invalidated_relations.contains(&rid),
        "retraction was not reported: {out:?}"
    );
    assert_eq!(
        relation_end(&e, rid),
        Some(NOW),
        "relation not ended at now"
    );
    let rendered = render::render_remember(&out);
    assert!(
        rendered.contains(&format!("invalidated: r{rid}")),
        "{rendered}"
    );
    // The old fact is history, not current truth.
    let live: i64 =
        e.db.sql()
            .query_row(
                "SELECT count(*) FROM relations WHERE id=?1 AND expired_at IS NULL
               AND (valid_to IS NULL OR valid_to>?2)",
                rusqlite::params![rid, NOW],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(live, 0);
}

#[test]
fn tm10_residence_and_partner_retractions_use_their_group() {
    let e = engine();
    let live = e
        .remember(RememberInput {
            content: "Alice lives in Austin.".into(),
            valid_from: Some("2020-01-01".into()),
            entities: vec![person("Alice"), place("Austin")],
            relations: vec![rel("Alice", "lives in", "Austin", true)],
            ..Default::default()
        })
        .unwrap();
    let married = e
        .remember(RememberInput {
            content: "Alice is married to Bob.".into(),
            valid_from: Some("2018-01-01".into()),
            entities: vec![person("Alice"), person("Bob")],
            relations: vec![rel("Alice", "married to", "Bob", true)],
            ..Default::default()
        })
        .unwrap();
    let out = e
        .remember(RememberInput {
            content: "Alice moved out of Austin and broke up with Bob.".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(out.invalidated_relations.contains(&live.relations[0].id));
    assert!(out.invalidated_relations.contains(&married.relations[0].id));
}

#[test]
fn tm10_a_retraction_only_ends_its_own_group() {
    let e = engine();
    let work = e
        .remember(RememberInput {
            content: "Ivan works at Acme.".into(),
            valid_from: Some("2020-01-01".into()),
            entities: vec![person("Ivan"), org("Acme")],
            relations: vec![rel("Ivan", "works at", "Acme", true)],
            ..Default::default()
        })
        .unwrap();
    let residence = e
        .remember(RememberInput {
            content: "Ivan lives in Acme.".into(),
            valid_from: Some("2020-01-01".into()),
            entities: vec![person("Ivan"), place("Acme")],
            relations: vec![rel("Ivan", "lives in", "Acme", true)],
            ..Default::default()
        })
        .unwrap();
    let out = e
        .remember(RememberInput {
            content: "Ivan left Acme.".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(out.invalidated_relations.contains(&work.relations[0].id));
    assert!(!out
        .invalidated_relations
        .contains(&residence.relations[0].id));
    assert_eq!(relation_end(&e, residence.relations[0].id), None);
}

#[test]
fn tm10_ambiguous_retraction_reports_conflicts_and_ends_nothing() {
    let e = engine();
    e.remember(RememberInput {
        content: "Ivan works at Acme.".into(),
        valid_from: Some("2020-01-01".into()),
        entities: vec![person("Ivan"), org("Acme")],
        relations: vec![rel("Ivan", "works at", "Acme", true)],
        ..Default::default()
    })
    .unwrap();
    e.remember(RememberInput {
        content: "Ivan lives in Acme.".into(),
        valid_from: Some("2020-01-01".into()),
        entities: vec![person("Ivan"), place("Acme")],
        relations: vec![rel("Ivan", "lives in", "Acme", true)],
        ..Default::default()
    })
    .unwrap();
    // The generic "is no longer" cue applies to any group, so two live
    // relations match the pair: report them, end nothing.
    let out = e
        .remember(RememberInput {
            content: "Ivan is no longer at Acme.".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(out.invalidated_relations.is_empty(), "{out:?}");
    assert_eq!(out.conflicts.len(), 2, "{out:?}");
    let ends: i64 =
        e.db.sql()
            .query_row(
                "SELECT count(*) FROM relations WHERE valid_to IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(ends, 0);
}

#[test]
fn tm10_no_matching_relation_is_a_quiet_no_op() {
    let e = engine();
    let rid = ivan_works_at_acme(&e);
    let out = e
        .remember(RememberInput {
            content: "Ivan left Globex.".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(out.invalidated_relations.is_empty(), "{out:?}");
    assert_eq!(relation_end(&e, rid), None);
}

/// The world the review table runs against: Ivan at Acme, Maria married to
/// Tom, Ivan in Bergen.
struct World {
    work: i64,
    married: i64,
    residence: i64,
}

fn retraction_world() -> (Engine, World) {
    retraction_world_at(Some("2020-01-01"))
}

/// `valid_from` dates every setup relation; `None` records them at ingest
/// time, as a plain `remember` with relations does.
fn retraction_world_at(valid_from: Option<&str>) -> (Engine, World) {
    let e = engine();
    let vf = || valid_from.map(str::to_string);
    let work = e
        .remember(RememberInput {
            content: "Ivan works at Acme.".into(),
            valid_from: vf(),
            entities: vec![person("Ivan"), org("Acme")],
            relations: vec![rel("Ivan", "works at", "Acme", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    let married = e
        .remember(RememberInput {
            content: "Maria is married to Tom.".into(),
            valid_from: vf(),
            entities: vec![person("Maria"), person("Tom")],
            relations: vec![rel("Maria", "married to", "Tom", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    let residence = e
        .remember(RememberInput {
            content: "Ivan lives in Bergen.".into(),
            valid_from: vf(),
            entities: vec![person("Ivan"), place("Bergen")],
            relations: vec![rel("Ivan", "lives in", "Bergen", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    (
        e,
        World {
            work,
            married,
            residence,
        },
    )
}

fn plain(e: &Engine, content: &str) -> neocortex::engine::RememberOutput {
    e.remember(RememberInput {
        content: content.into(),
        ..Default::default()
    })
    .unwrap()
}

/// A wrongly ended fact disappears from current recall, so every "not ended"
/// row also checks the relation is still open.
fn assert_kept(e: &Engine, out: &neocortex::engine::RememberOutput, rid: i64) {
    assert!(
        !out.invalidated_relations.contains(&rid),
        "relation r{rid} was ended: {out:?}"
    );
    assert_eq!(
        relation_end(e, rid),
        None,
        "relation r{rid} got an end date"
    );
}

fn assert_ended(out: &neocortex::engine::RememberOutput, rid: i64) {
    assert!(
        out.invalidated_relations.contains(&rid),
        "relation r{rid} was not ended: {out:?}"
    );
}

#[test]
fn tm10b_a_determiner_in_the_gap_is_not_a_retraction() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan left the Acme office at 5pm to pick up his kids.");
    assert_kept(&e, &out, w.work);
}

#[test]
fn tm10b_a_ditransitive_left_is_not_a_retraction() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan left Acme a voicemail about the invoice.");
    assert_kept(&e, &out, w.work);
}

#[test]
fn tm10b_a_possessive_object_is_not_a_retraction() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan left Acme's parking lot after the meeting.");
    assert_kept(&e, &out, w.work);
}

#[test]
fn tm10b_a_hedged_near_miss_is_a_conflict_candidate() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan almost quit Acme last year but stayed.");
    assert_kept(&e, &out, w.work);
    assert!(
        out.conflicts.iter().any(|c| c.relation_id == w.work),
        "hedged retraction was not reported as a candidate: {out:?}"
    );
}

#[test]
fn tm10b_a_negated_left_is_not_a_retraction() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan did not leave Acme despite the offer from Globex.");
    assert_kept(&e, &out, w.work);
}

#[test]
fn tm10b_a_reported_belief_is_not_a_retraction() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan thinks Bob left Acme.");
    assert_kept(&e, &out, w.work);
}

#[test]
fn tm10b_left_a_person_at_the_station_is_not_a_retraction() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Maria left Tom at the station and went home.");
    assert_kept(&e, &out, w.married);
}

#[test]
fn tm10b_left_a_place_for_a_purpose_is_not_a_retraction() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan left Bergen for a two-day conference in Oslo.");
    assert_kept(&e, &out, w.residence);
}

#[test]
fn tm10b_left_acme_with_a_time_expression_ends() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan left Acme last month and joined Globex.");
    assert_ended(&out, w.work);
}

#[test]
fn tm10b_no_longer_works_at_ends() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan no longer works at Acme.");
    assert_ended(&out, w.work);
}

#[test]
fn tm10b_moved_out_of_ends() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Ivan moved out of Bergen in June.");
    assert_ended(&out, w.residence);
}

#[test]
fn tm10b_divorced_ends_the_marriage() {
    let (e, w) = retraction_world();
    let out = plain(&e, "Maria divorced Tom in 2024.");
    assert_ended(&out, w.married);
}

#[test]
fn tm10b_split_and_separated_end_the_marriage() {
    for content in ["Maria split up with Tom.", "Maria separated from Tom."] {
        let (e, w) = retraction_world();
        let out = plain(&e, content);
        assert_ended(&out, w.married);
    }
}

#[test]
fn tm10c_a_past_dated_retraction_ends_a_fact_recorded_at_ingest() {
    // The nc-f3 review stored the marriage without a date (valid_from = now)
    // and then wrote "divorced ... in 2024"; the inferred date precedes the
    // recorded start, so the row must be retired rather than skipped.
    let (e, w) = retraction_world_at(None);
    let out = plain(&e, "Maria divorced Tom in 2024.");
    assert_ended(&out, w.married);
    let (valid_to, expired): (Option<i64>, Option<i64>) =
        e.db.sql()
            .query_row(
                "SELECT valid_to,expired_at FROM relations WHERE id=?1",
                [w.married],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert!(valid_to.is_some() && expired.is_some(), "row stayed live");
}

#[test]
fn tm10c_an_ended_interval_after_the_retraction_date_is_left_alone() {
    let e = engine();
    let rid = e
        .remember(RememberInput {
            content: "Ivan works at Acme.".into(),
            valid_from: Some("2025-01-01".into()),
            valid_to: Some("2026-01-01".into()),
            entities: vec![person("Ivan"), org("Acme")],
            relations: vec![rel("Ivan", "works at", "Acme", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    // The row starts after 2024 and is already over: no overlap to correct.
    let out = plain(&e, "Ivan left Acme in 2024.");
    assert!(!out.invalidated_relations.contains(&rid), "{out:?}");
    assert_eq!(relation_end(&e, rid), Some(day(2026, 1, 1)));
}

#[test]
fn tm10c_partner_cues_end_a_fact_recorded_at_ingest() {
    for content in [
        "Maria divorced Tom in 2024.",
        "Maria split up with Tom.",
        "Maria separated from Tom.",
    ] {
        let (e, w) = retraction_world_at(None);
        let out = plain(&e, content);
        assert_ended(&out, w.married);
    }
}

/// A single live employment relation for `name`, recorded at ingest time.
fn works_world(name: &str) -> (Engine, i64) {
    let e = engine();
    let rid = e
        .remember(RememberInput {
            content: format!("{name} works at Acme."),
            entities: vec![person(name), org("Acme")],
            relations: vec![rel(name, "works at", "Acme", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    (e, rid)
}

#[test]
fn tm10c_left_a_job_or_position_at_ends_the_work_relation() {
    for (name, content) in [
        ("Ivan", "Ivan left his job at Acme."),
        ("Ivan", "Ivan left his position at Acme."),
        ("Dana", "Dana left her job at Acme."),
        ("Dana", "Dana left her position at Acme last year."),
        ("Dana", "Dana left their job at Acme."),
        ("Dana", "Dana left their position at Acme to join Globex."),
    ] {
        let (e, rid) = works_world(name);
        let out = plain(&e, content);
        assert_ended(&out, rid);
    }
}

#[test]
fn tm10c_left_a_possession_at_a_place_is_not_a_retraction() {
    for content in [
        "Ivan left his bag at Acme.",
        "Ivan left his badge at Acme.",
        "Ivan left her laptop at Acme.",
    ] {
        let (e, rid) = works_world("Ivan");
        let out = plain(&e, content);
        assert_kept(&e, &out, rid);
    }
}

// ---------------------------------------------------------------- nc-fix2

fn project(name: &str) -> EntityIn {
    EntityIn {
        name: name.into(),
        kind: Some("project".into()),
        ..Default::default()
    }
}

fn polarity(e: &Engine, rid: i64) -> i64 {
    e.db.sql()
        .query_row("SELECT polarity FROM relations WHERE id=?1", [rid], |r| {
            r.get(0)
        })
        .unwrap()
}

/// A live marriage between two named people.
fn married(e: &Engine, a: &str, b: &str) -> i64 {
    e.remember(RememberInput {
        content: format!("{a} is married to {b}."),
        valid_from: Some("2019-06-01".into()),
        entities: vec![person(a), person(b)],
        relations: vec![rel(a, "married to", b, true)],
        ..Default::default()
    })
    .unwrap()
    .relations[0]
        .id
}

/// H2-04: "Alice no longer leads X; Bob took over" must not flip the supplied
/// Bob relation to NOT, and the text retraction must still end Alice's fact.
#[test]
fn h2_04_a_cue_about_another_subject_does_not_flip_the_supplied_relation() {
    let e = engine();
    let alice = e
        .remember(RememberInput {
            content: "Alice leads the core team.".into(),
            valid_from: Some("2026-01-01".into()),
            entities: vec![person("Alice"), project("core team")],
            relations: vec![rel("Alice", "leads", "core team", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    let out = e
        .remember(RememberInput {
            content: "Alice no longer leads the core team as of 2026-10-01; Bob took over.".into(),
            valid_from: Some("2026-10-01".into()),
            entities: vec![person("Bob"), project("core team")],
            relations: vec![rel("Bob", "leads", "core team", true)],
            ..Default::default()
        })
        .unwrap();
    let bob = &out.relations[0];
    assert!(
        !bob.fact.contains("NOT"),
        "supplied relation was flipped to a negation: {bob:?}"
    );
    assert_eq!(polarity(&e, bob.id), 1, "Bob's relation must be positive");
    assert_ended(&out, alice);
    assert_eq!(
        relation_end(&e, alice),
        Some(day(2026, 10, 1)),
        "Alice's fact ends where the text says"
    );
}

#[test]
fn h2_04_a_negated_supplied_relation_still_ends_the_positive_fact() {
    let e = engine();
    let alice = e
        .remember(RememberInput {
            content: "Alice leads the core team.".into(),
            valid_from: Some("2026-01-01".into()),
            entities: vec![person("Alice"), project("core team")],
            relations: vec![rel("Alice", "leads", "core team", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    let out = e
        .remember(RememberInput {
            content: "Alice no longer leads the core team as of 2026-10-01.".into(),
            valid_from: Some("2026-10-01".into()),
            entities: vec![person("Alice"), project("core team")],
            relations: vec![rel("Alice", "leads", "core team", true)],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(polarity(&e, out.relations[0].id), 0);
    assert_ended(&out, alice);
    assert_eq!(relation_end(&e, alice), Some(day(2026, 10, 1)));
}

/// H2-05: a first-name retraction resolves through the supplied entities.
#[test]
fn h2_05_first_names_resolve_through_the_supplied_entities() {
    let e = engine();
    let marriage = married(&e, "Maria Duarte", "Tom Duarte");
    let out = e
        .remember(RememberInput {
            content: "Maria divorced Tom in 2024.".into(),
            kind: Some("event".into()),
            valid_from: Some("2024-06-01".into()),
            entities: vec![person("Maria Duarte"), person("Tom Duarte")],
            ..Default::default()
        })
        .unwrap();
    assert_ended(&out, marriage);
    assert_eq!(relation_end(&e, marriage), Some(day(2024, 6, 1)));
}

/// H2-05: two known Marias make the mention ambiguous, so nothing ends and the
/// live fact is offered as a conflict candidate.
#[test]
fn h2_05_two_known_marias_give_a_conflict_not_an_ending() {
    let e = engine();
    let marriage = married(&e, "Maria Duarte", "Tom Duarte");
    e.remember(RememberInput {
        content: "Maria Silva runs the analytics pipeline.".into(),
        entities: vec![person("Maria Silva")],
        ..Default::default()
    })
    .unwrap();
    let out = e
        .remember(RememberInput {
            content: "Maria divorced Tom in 2024.".into(),
            kind: Some("event".into()),
            valid_from: Some("2024-06-01".into()),
            entities: vec![person("Maria Duarte"), person("Tom Duarte")],
            ..Default::default()
        })
        .unwrap();
    assert_kept(&e, &out, marriage);
    assert!(
        out.conflicts.iter().any(|c| c.relation_id == marriage),
        "ambiguous first name must report the live fact: {out:?}"
    );
}

/// H2-06: "A and B are no longer partners" ends the live pair relation.
#[test]
fn h2_06_coordinated_subjects_end_the_partner_fact() {
    let e = engine();
    let partners = e
        .remember(RememberInput {
            content: "Acme Corp and Northwind are partners since 2023.".into(),
            valid_from: Some("2023-02-01".into()),
            entities: vec![org("Acme Corp"), org("Northwind")],
            relations: vec![rel("Acme Corp", "partners with", "Northwind", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    let out = e
        .remember(RememberInput {
            content: "Acme Corp and Northwind are no longer partners as of 2026-10-10.".into(),
            kind: Some("event".into()),
            valid_from: Some("2026-10-10".into()),
            entities: vec![org("Acme Corp"), org("Northwind")],
            ..Default::default()
        })
        .unwrap();
    assert_ended(&out, partners);
    assert_eq!(relation_end(&e, partners), Some(day(2026, 10, 10)));
}

#[test]
fn h2_06_a_hedged_pair_retraction_is_only_a_candidate() {
    let e = engine();
    let partners = e
        .remember(RememberInput {
            content: "Acme Corp and Northwind are partners since 2023.".into(),
            valid_from: Some("2023-02-01".into()),
            entities: vec![org("Acme Corp"), org("Northwind")],
            relations: vec![rel("Acme Corp", "partners with", "Northwind", true)],
            ..Default::default()
        })
        .unwrap()
        .relations[0]
        .id;
    let out = plain(&e, "Acme Corp and Northwind may no longer be partners.");
    assert_kept(&e, &out, partners);
    assert!(
        out.conflicts.iter().any(|c| c.relation_id == partners),
        "hedged pair retraction must report the fact: {out:?}"
    );
}

/// H2-07: a question about a future event's date or state sees the planned row.
#[test]
fn h2_07_future_event_questions_see_planned_rows() {
    let e = engine();
    let freeze = e
        .remember(RememberInput {
            content: "Deploy freeze starts on 2026-12-20 and runs until 2027-01-03.".into(),
            kind: Some("event".into()),
            valid_from: Some("2026-12-20".into()),
            ..Default::default()
        })
        .unwrap()
        .id;
    let shutdown = e
        .remember(RememberInput {
            content: "The Christmas shutdown starts on 2026-12-24.".into(),
            kind: Some("event".into()),
            valid_from: Some("2026-12-24".into()),
            ..Default::default()
        })
        .unwrap()
        .id;
    let deprecated = e
        .remember(RememberInput {
            content: "The v1 API will be deprecated on 2027-03-01; v2 is already live.".into(),
            kind: Some("decision".into()),
            valid_from: Some("2027-03-01".into()),
            ..Default::default()
        })
        .unwrap()
        .id;
    for (query, want) in [
        ("when does the deploy freeze start", freeze),
        ("when does the christmas shutdown start", shutdown),
        ("is the v1 api deprecated", deprecated),
    ] {
        let out = recall(&e, query);
        assert!(
            out.memories.iter().any(|m| m.id == want),
            "{query} missed m{want}: {:?}",
            out.memories
        );
    }
}

#[test]
fn h2_07_ordinary_current_questions_still_hide_plans() {
    let e = engine();
    let plan = e
        .remember(RememberInput {
            content: "We will move the office to Porto in 2027.".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let current = e
        .remember(RememberInput {
            content: "The office is in Lisbon on Rua do Alecrim.".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let out = recall(&e, "where is the office");
    assert!(
        !out.memories.iter().any(|m| m.id == plan),
        "a plan leaked into a current question: {:?}",
        out.memories
    );
    assert!(out.memories.iter().any(|m| m.id == current), "{out:?}");
}

// ---------------------------------------------------------------- TM-11

#[test]
fn tm11_plan_without_a_date_is_tagged_and_not_current() {
    let e = engine();
    let out = e
        .remember(RememberInput {
            content: "We will move to Lisbon next spring.".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(valid_from(&e, out.id), Some(NOW));
    assert!(tags(&e, out.id).contains("planned"), "{}", tags(&e, out.id));

    let current = recall(&e, "Lisbon move");
    assert!(
        current.memories.iter().all(|m| m.id != out.id),
        "a plan without a date counted as current: {:?}",
        current.memories
    );
    let planned = recall(&e, "what are our plans for Lisbon");
    let hit = planned
        .memories
        .iter()
        .find(|m| m.id == out.id)
        .unwrap_or_else(|| panic!("plan not recallable by plan intent: {planned:?}"));
    assert!(
        text(&e, &planned).contains("[planned]"),
        "{}",
        text(&e, &planned)
    );
    assert!(hit.tags.iter().any(|t| t == "planned"));
}

#[test]
fn tm11_plan_with_a_resolvable_date_starts_then() {
    let e = engine();
    let out = e
        .remember(RememberInput {
            content: "We will move to Lisbon in June 2027.".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(valid_from(&e, out.id), Some(day(2027, 6, 1)));
    assert!(tags(&e, out.id).contains("planned"));
    // Not current before it happens.
    let before = recall(&e, "where do we live in Lisbon");
    assert!(before.memories.iter().all(|m| m.id != out.id), "{before:?}");
    // It becomes current knowledge on its date.
    let after = recall_as_of(&e, "where do we live in Lisbon", "2027-07-01");
    assert!(
        after.memories.iter().any(|m| m.id == out.id),
        "future plan missing from as-of view: {after:?}"
    );
}

#[test]
fn tm11_in_n_units_is_a_future_start() {
    let e = engine();
    let out = e
        .remember(RememberInput {
            content: "We will ship the beta in 3 days.".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(valid_from(&e, out.id), Some(day(2026, 10, 26)));
    assert!(tags(&e, out.id).contains("planned"));
}

#[test]
fn tm11_planned_relation_is_not_a_current_fact() {
    let e = engine();
    e.remember(RememberInput {
        content: "Alice will move to Lisbon in June 2027.".into(),
        entities: vec![person("Alice"), place("Lisbon")],
        relations: vec![rel("Alice", "lives in", "Lisbon", true)],
        ..Default::default()
    })
    .unwrap();
    let profile = e.entity("Alice", 20).unwrap();
    assert!(
        profile.current_facts.iter().all(|f| f.target != "Lisbon"),
        "planned fact shown as current: {:?}",
        profile.current_facts
    );
    let out = recall(&e, "where does Alice live");
    assert!(out.facts.iter().all(|f| f.target != "Lisbon"), "{out:?}");
    assert!(out.memories.iter().all(|m| m.id != 1), "{out:?}");
}

#[test]
fn tm11_recurring_rule_is_tagged_and_kept_as_text() {
    let e = engine();
    let out = e
        .remember(RememberInput {
            content: "Team standup every Monday at 09:30.".into(),
            ..Default::default()
        })
        .unwrap();
    let t = tags(&e, out.id);
    assert!(t.contains("recurring"), "{t}");
    assert!(!t.contains("planned"), "{t}");
    assert_eq!(valid_from(&e, out.id), Some(NOW));
    let found = recall(&e, "when is the team standup");
    let hit = found
        .memories
        .iter()
        .find(|m| m.id == out.id)
        .unwrap_or_else(|| panic!("recurring rule not found: {found:?}"));
    assert!(hit.content.contains("every Monday at 09:30"), "{hit:?}");
    assert!(
        text(&e, &found).contains("[recurring]"),
        "{}",
        text(&e, &found)
    );
}

#[test]
fn tm11_weekly_and_monthly_cues_are_recurring() {
    let e = engine();
    for (i, content) in ["Weekly sync on Fridays.", "The report goes out monthly."]
        .iter()
        .enumerate()
    {
        let out = e
            .remember(RememberInput {
                content: (*content).into(),
                ..Default::default()
            })
            .unwrap();
        assert!(
            tags(&e, out.id).contains("recurring"),
            "case {i}: {}",
            tags(&e, out.id)
        );
    }
}

// ---------------------------------------------------------------- TM-12

#[test]
fn tm12_ordering_question_sorts_memories_by_valid_from() {
    let e = engine();
    e.remember(RememberInput {
        content: "Alice moved to Lisbon.".into(),
        valid_from: Some("2020-01-01".into()),
        entities: vec![person("Alice"), place("Lisbon")],
        ..Default::default()
    })
    .unwrap();
    e.remember(RememberInput {
        content: "Alice started a new job at Acme.".into(),
        valid_from: Some("2022-06-01".into()),
        entities: vec![person("Alice"), org("Acme")],
        ..Default::default()
    })
    .unwrap();
    let out = recall(
        &e,
        "what happened first, the move to Lisbon or the new job at Acme?",
    );
    let ids: Vec<i64> = out.memories.iter().map(|m| m.id).collect();
    let first = ids.iter().position(|id| *id == 1);
    let second = ids.iter().position(|id| *id == 2);
    assert!(
        first.is_some() && second.is_some() && first < second,
        "not chronological: {ids:?}"
    );
    let rendered = text(&e, &out);
    assert!(
        rendered.find("[m1]").unwrap() < rendered.find("[m2]").unwrap(),
        "{rendered}"
    );
}

#[test]
fn tm12_duration_is_computed_from_the_relation_interval() {
    let e = engine();
    e.remember(RememberInput {
        content: "Alice worked at Acme.".into(),
        valid_from: Some("2020-01-01".into()),
        valid_to: Some("2023-03-01".into()),
        entities: vec![person("Alice"), org("Acme")],
        relations: vec![rel("Alice", "works at", "Acme", true)],
        ..Default::default()
    })
    .unwrap();
    let out = recall(&e, "how long did Alice work at Acme?");
    let rendered = text(&e, &out);
    assert!(
        rendered.contains("3 years 2 months"),
        "duration missing from\n{rendered}"
    );
    assert!(
        rendered.contains("2020-01-01 → 2023-03-01"),
        "interval missing from\n{rendered}"
    );
}

#[test]
fn tm12_ongoing_duration_says_since_when() {
    let e = engine();
    e.remember(RememberInput {
        content: "Alice works at Acme.".into(),
        valid_from: Some("2023-04-01".into()),
        entities: vec![person("Alice"), org("Acme")],
        relations: vec![rel("Alice", "works at", "Acme", true)],
        ..Default::default()
    })
    .unwrap();
    let out = recall(&e, "since when has Alice worked at Acme?");
    let rendered = text(&e, &out);
    assert!(
        rendered.contains("ongoing since 2023-04-01"),
        "ongoing duration missing from\n{rendered}"
    );
}

#[test]
fn tm12_non_temporal_questions_keep_relevance_order() {
    let e = engine();
    e.remember(RememberInput {
        content: "Alice moved to Lisbon.".into(),
        valid_from: Some("2020-01-01".into()),
        ..Default::default()
    })
    .unwrap();
    e.remember(RememberInput {
        content: "Alice started a new job at Acme.".into(),
        valid_from: Some("2022-06-01".into()),
        ..Default::default()
    })
    .unwrap();
    let out = recall(&e, "Alice");
    let scores: Vec<f64> = out.memories.iter().map(|m| m.score).collect();
    assert!(
        scores.windows(2).all(|w| w[0] >= w[1]),
        "non-temporal query was re-sorted: {scores:?}"
    );
}

// ---------------------------------------------------------------- TM-13

#[test]
fn tm13_date_and_time_literals_never_become_entities() {
    let cases: &[(&str, &[&str])] = &[
        ("on 2025-03-05", &["2025-03-05", "2025"]),
        ("March 2025", &["March", "March 2025"]),
        ("March 5, 2025", &["March", "March 5", "March 5, 2025"]),
        ("Ships Dec 2025", &["Dec", "Dec 2025"]),
        ("Jan 3", &["Jan", "Jan 3"]),
        ("Monday", &["Monday"]),
        ("on Mondays", &["Mondays"]),
        ("Tuesdays at 10:00", &["Tuesdays", "10:00"]),
        ("in 2019", &["2019"]),
        ("Q1 2026", &["Q1", "Q1 2026"]),
        ("3 days ago", &["3 days", "3 days ago"]),
        ("two weeks", &["two weeks"]),
        ("15 minutes", &["15 minutes"]),
        ("last week", &["last week"]),
        ("yesterday", &["yesterday"]),
        ("next month", &["next month"]),
        ("3 years", &["3 years"]),
        ("10:30", &["10:30"]),
        ("every Monday", &["Monday", "every Monday"]),
        ("September 2026", &["September", "September 2026"]),
    ];
    for (input, forbidden) in cases {
        let names: Vec<String> = extract::heuristic_entities(input)
            .into_iter()
            .map(|c| c.name)
            .collect();
        for bad in *forbidden {
            assert!(
                !names.iter().any(|n| n == bad),
                "{bad:?} became an entity in {input:?}: {names:?}"
            );
        }
    }
}

#[test]
fn tm13_real_names_survive_the_date_filter() {
    let names: Vec<String> = extract::heuristic_entities(
        "Alice Johnson deployed Postgres 16 in New York City on 2025-03-05.",
    )
    .into_iter()
    .map(|c| c.name)
    .collect();
    for kept in ["Alice Johnson", "Postgres 16", "New York City"] {
        assert!(
            names.iter().any(|n| n == kept),
            "{kept:?} missing: {names:?}"
        );
    }
    assert!(
        !names.iter().any(|n| n.contains("2025")),
        "date leaked: {names:?}"
    );
}

// ------------------------------------------- H2-08/09/11 (lane nc-dates)

fn stored_interval(e: &Engine, id: i64) -> (i64, Option<i64>) {
    e.db.sql()
        .query_row(
            "SELECT valid_from,valid_to FROM memories WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

#[test]
fn h2_08_relative_phrases_resolve_against_the_write_clock() {
    let e = engine();
    // NOW is 2026-10-23 12:00 UTC, a Friday.
    let standup = e
        .remember(RememberInput {
            content: "Standup was moved to 10:00 UTC last Tuesday after the 09:30 slot \
                      clashed with school runs."
                .into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, standup.id),
        (day(2026, 10, 20), None),
        "last Tuesday"
    );
    assert!(standup
        .when_inferred
        .is_some_and(|t| t.contains("last Tuesday")));

    let fix = e
        .remember(RememberInput {
            content: "The billing fix shipped two weeks ago.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, fix.id),
        (day(2026, 10, 9), None),
        "two weeks ago is that day, not the start of its week"
    );

    let hired = e
        .remember(RememberInput {
            content: "Nia was hired three days ago.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, hired.id), (day(2026, 10, 20), None));

    // Vague phrases still date nothing: a wrong date is worse than none.
    let vague = e
        .remember(RememberInput {
            content: "We met a while back about the rollout.".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(vague.when_inferred.is_none());
    assert_eq!(stored_interval(&e, vague.id), (NOW, None));
}

#[test]
fn h2_09_written_ranges_set_both_ends() {
    let e = engine();
    let migration = e
        .remember(RememberInput {
            content: "The migration project ran for six weeks, from 2026-07-06 to 2026-08-14."
                .into(),
            kind: Some("fact".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, migration.id),
        (day(2026, 7, 6), Some(day(2026, 8, 15))),
        "from X to Y is inclusive of Y"
    );
    assert!(migration
        .when_inferred
        .is_some_and(|t| t.contains("from 2026-07-06")));

    let freeze = e
        .remember(RememberInput {
            content: "We froze the API from 2026-10-01 until 2026-10-15.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, freeze.id),
        (day(2026, 10, 1), Some(day(2026, 10, 16)))
    );

    let contract = e
        .remember(RememberInput {
            content: "The contract with Northwind runs from 2026-01-01 until 2026-12-31.".into(),
            kind: Some("fact".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, contract.id),
        (day(2026, 1, 1), Some(day(2027, 1, 1)))
    );

    // Month names without a year: the most recent occurrence not in the future.
    let months = e
        .remember(RememberInput {
            content: "The migration ran from July 6 to August 14.".into(),
            kind: Some("fact".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, months.id),
        (day(2026, 7, 6), Some(day(2026, 8, 15)))
    );

    // "until Y" states only the end; the start keeps today's rule (now).
    let until = e
        .remember(RememberInput {
            content: "We froze the API until 2026-11-15.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, until.id),
        (NOW, Some(day(2026, 11, 16)))
    );

    // An end that already passed cannot bound a memory recorded now, and it
    // does not get to pretend it dated the write.
    let past = e
        .remember(RememberInput {
            content: "We froze the API until 2026-10-15.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, past.id), (NOW, None));
    assert!(past.when_inferred.is_none());
}

#[test]
fn h2_11_duration_uses_the_stored_range_and_ranks_the_offsite() {
    let e = engine();
    e.remember(RememberInput {
        content: "Priya Raman left the payroll team on 2026-06-30.".into(),
        kind: Some("event".into()),
        valid_from: Some("2026-06-30".into()),
        entities: vec![person("Priya Raman")],
        ..Default::default()
    })
    .unwrap();
    e.remember(RememberInput {
        content: "The outage on 2026-08-14 lasted 47 minutes.".into(),
        kind: Some("event".into()),
        ..Default::default()
    })
    .unwrap();
    let offsite = e
        .remember(RememberInput {
            content: "The team offsite was three days long, 2026-09-07 to 2026-09-09.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    let out = recall(&e, "how long was the team offsite");
    assert_eq!(
        out.memories.first().map(|m| m.id),
        Some(offsite.id),
        "offsite not first: {:?}",
        out.memories
            .iter()
            .map(|m| (m.id, m.duration.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        out.memories[0].duration.as_deref(),
        Some("3 days"),
        "duration must come from the stored range"
    );
}

#[test]
fn h2_08_single_unit_ago_phrases_date_a_memory() {
    // "N days|weeks|months ago" is that exact day for N = 1 too ("1 day ago",
    // "one week ago"), not only for the plural forms.
    let e = engine();
    for (content, start) in [
        ("We shipped 1 day ago after the review.", day(2026, 10, 22)),
        (
            "We shipped one day ago after the review.",
            day(2026, 10, 22),
        ),
        ("We shipped 1 week ago after the review.", day(2026, 10, 16)),
        (
            "We shipped one week ago after the review.",
            day(2026, 10, 16),
        ),
        ("We shipped 1 month ago after the review.", day(2026, 9, 23)),
        (
            "We shipped one month ago after the review.",
            day(2026, 9, 23),
        ),
    ] {
        let out = e
            .remember(RememberInput {
                content: content.into(),
                kind: Some("event".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(stored_interval(&e, out.id), (start, None), "{content:?}");
        let phrase = out.when_inferred.clone().unwrap_or_default();
        assert!(
            phrase.contains("day ago")
                || phrase.contains("week ago")
                || phrase.contains("month ago"),
            "when_inferred for {content:?}: {phrase:?}"
        );
    }
}

#[test]
fn h2_09_bare_four_digit_pairs_are_not_periods() {
    // Page numbers, serials and sample ids are a pair of four-digit numbers,
    // not a year span: dating them marks a current fact [ended].
    let e = engine();
    for content in [
        "The 1990 - 2000 data set was archived in the vault.",
        "Pages 1990 to 2010 of the ledger were torn at the archive.",
        "Serial numbers 2020 to 2030 were recalled by the vendor.",
        "The sample covers 2019 to 2021 data for the survey.",
    ] {
        let out = e
            .remember(RememberInput {
                content: content.into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(stored_interval(&e, out.id), (NOW, None), "{content:?}");
        assert_eq!(out.when_inferred, None, "{content:?}");
    }
    // A period cue, or the phrase's own "from X" / "between X and Y", still
    // makes a year span a range.
    for (content, start, end) in [
        (
            "The survey ran from 1990 to 2000.",
            day(1990, 1, 1),
            day(2001, 1, 1),
        ),
        (
            "The project ran in 2019 to 2021.",
            day(2019, 1, 1),
            day(2022, 1, 1),
        ),
        (
            "The freeze lasted between 2020 and 2022.",
            day(2020, 1, 1),
            day(2023, 1, 1),
        ),
    ] {
        let out = e
            .remember(RememberInput {
                content: content.into(),
                kind: Some("fact".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            stored_interval(&e, out.id),
            (start, Some(end)),
            "{content:?}"
        );
    }
}

#[test]
fn h2_09_a_partitive_last_period_dates_nothing() {
    // "the last week of the sprint" is the final week of it, not last week:
    // dating it moves a current fact into the past.
    let e = engine();
    for content in [
        "The last week of the sprint is for hardening only.",
        "The last month of the lease is paid in advance.",
        "The last year of the contract has a price cap.",
    ] {
        let out = e
            .remember(RememberInput {
                content: content.into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(stored_interval(&e, out.id), (NOW, None), "{content:?}");
        assert_eq!(out.when_inferred, None, "{content:?}");
    }
    // The plain period phrase still dates the memory.
    let plain = e
        .remember(RememberInput {
            content: "The last week was busy with onboarding.".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, plain.id), (day(2026, 10, 12), None));
}

#[test]
fn h2_09_recurring_weekday_pairs_are_schedules() {
    // A weekday-to-weekday span with a recurrence cue is a standing schedule;
    // one finished interval would mark it [ended] within days.
    let e = engine();
    for content in [
        "The clinic is open Tuesday to Thursday every week.",
        "Office hours Monday to Wednesday for the helpdesk team.",
    ] {
        let out = e
            .remember(RememberInput {
                content: content.into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(stored_interval(&e, out.id), (NOW, None), "{content:?}");
        assert_eq!(out.when_inferred, None, "{content:?}");
    }
}

#[test]
fn h2_09_an_inverted_range_dates_nothing() {
    // The end must be a whole date: "to 2026-10" is the cut end of
    // "to 2026-10-10", and the truncated parse would hide that the range is
    // inverted.
    let e = engine();
    let out = e
        .remember(RememberInput {
            content: "Project Fenix ran from 2026-10-20 to 2026-10-10 oddly.".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, out.id), (NOW, None));
    assert_eq!(out.when_inferred, None);
}

#[test]
fn h2_09_caller_dates_win_over_the_text() {
    let e = engine();
    let out = e
        .remember(RememberInput {
            content: "Alice worked at Acme from 2023-03-01 to 2025-08-31.".into(),
            valid_from: Some("2020-05-01".into()),
            valid_to: Some("2021-06-01".into()),
            entities: vec![person("Alice"), org("Acme")],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, out.id),
        (day(2020, 5, 1), Some(day(2021, 6, 1)))
    );
    assert!(out.when_inferred.is_none());

    // A relation-only write with no date in its text keeps the ingest time.
    let rel_only = e
        .remember(RememberInput {
            content: "Maya Lin manages the Atlas project.".into(),
            entities: vec![person("Maya Lin"), org("Atlas")],
            relations: vec![rel("Maya Lin", "manages", "Atlas", false)],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, rel_only.id), (NOW, None));
    assert!(rel_only.when_inferred.is_none());
}

#[test]
fn h2_09_a_prefixed_weekday_schedule_dates_nothing() {
    // "from Monday to Friday" is a standing schedule, not one finished week:
    // dating it hides the memory from every question asked after that week.
    let e = engine();
    let office = e
        .remember(RememberInput {
            content: "The office is open from Monday to Friday.".into(),
            kind: Some("note".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, office.id), (NOW, None));
    assert_eq!(office.when_inferred, None);

    let out = recall_as_of(&e, "when is the office open", "2026-11-05");
    assert!(
        out.memories.iter().any(|m| m.id == office.id),
        "the schedule is hidden after its one finished week: {:?}",
        out.memories.iter().map(|m| m.id).collect::<Vec<_>>()
    );
}

#[test]
fn h2_09_a_future_yearless_range_dates_nothing() {
    // Written on 2026-10-23, "December 24 to January 2" is the upcoming
    // shutdown. Reading both ends as the most recent past occurrence records
    // it as last year's and hides it on the question's own dates.
    let e = engine();
    let shutdown = e
        .remember(RememberInput {
            content: "The holiday shutdown is December 24 to January 2.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, shutdown.id), (NOW, None));
    assert_eq!(shutdown.when_inferred, None);

    let out = recall_as_of(&e, "when is the holiday shutdown", "2026-12-24");
    assert!(
        out.memories.iter().any(|m| m.id == shutdown.id),
        "the upcoming shutdown is hidden on its own dates: {:?}",
        out.memories.iter().map(|m| m.id).collect::<Vec<_>>()
    );

    // A yearless range that has already started still stores both ends.
    let past = e
        .remember(RememberInput {
            content: "The audit ran from July 6 to August 14.".into(),
            kind: Some("fact".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        stored_interval(&e, past.id),
        (day(2026, 7, 6), Some(day(2026, 8, 15)))
    );
}

#[test]
fn h2_09_a_declined_range_does_not_erase_a_single_date() {
    // The "1990 - 2000" decoy must not date the memory, but the independent
    // "on 2026-07-06" must still date it: main stored that date.
    let e = engine();
    let out = e
        .remember(RememberInput {
            content: "We migrated on 2026-07-06; the archive holds 1990 - 2000 data.".into(),
            kind: Some("event".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(stored_interval(&e, out.id), (day(2026, 7, 6), None));
    assert!(out
        .when_inferred
        .as_deref()
        .is_some_and(|t| t.contains("2026-07-06")));

    let migrated = out.id;
    let out = recall_as_of(&e, "when did we migrate the archive", "2026-07-06");
    assert!(
        out.memories.iter().any(|m| m.id == migrated),
        "the memory is hidden on the date it names: {:?}",
        out.memories.iter().map(|m| m.id).collect::<Vec<_>>()
    );
}

fn real_model_engine() -> Option<Engine> {
    let dir = match std::env::var_os("NEOCORTEX_MODEL_DIR") {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            let p = std::path::PathBuf::from(
                "/run/media/bindesh/E/New Folder/rag/UltraBERT-Embed-150M",
            );
            if p.is_dir() {
                p
            } else {
                let home = std::env::var_os("HOME")?;
                std::path::Path::new(&home).join(".neocortex/models/UltraBERT-Embed-150M")
            }
        }
    };
    if !dir.is_dir() {
        return None;
    }
    let emb = neocortex::embed::load(Some(&dir)).ok()?;
    Some(
        Engine::open_in_memory(
            std::sync::Arc::from(emb) as std::sync::Arc<dyn neocortex::embed::Embedder>
        )
        .unwrap()
        .with_clock(Clock {
            now: NOW,
            tz_offset_secs: 0,
        }),
    )
}

#[test]
fn h5_03_time_window_does_not_penalize_overlapping_closed_interval() {
    // 1. With HashEmbedder, verify expired_penalty (0.35x) is NOT applied to the overlapping closed interval.
    let e = engine();
    let m1 = e
        .remember(RememberInput {
            content: "Alex took a vacation to Tokyo from 2025-03-05 to 2025-03-18.".into(),
            valid_from: Some("2025-03-05".into()),
            valid_to: Some("2025-03-18".into()),
            tags: vec!["travel".into()],
            ..Default::default()
        })
        .unwrap();

    let out = recall(&e, "where did Alex go in March 2025");
    let hit = out
        .memories
        .iter()
        .find(|m| m.id == m1.id)
        .expect("m1 in recall");
    assert!(
        hit.score > 0.8,
        "m1 score should not be penalized by expired_penalty (0.35x), got score={}",
        hit.score
    );

    // Also verify that a closed interval OUTSIDE the window DOES receive expired_penalty.
    let out_windowless = recall(&e, "where did Alex go");
    let hit_windowless = out_windowless
        .memories
        .iter()
        .find(|m| m.id == m1.id)
        .expect("m1 in windowless recall");
    assert!(
        hit_windowless.score < 0.5,
        "m1 in windowless query should be penalized by expired_penalty, got score={}",
        hit_windowless.score
    );

    // 2. With real model (if available), vacation outranks lunch as reported in H5-03.
    if let Some(re) = real_model_engine() {
        let rm1 = re
            .remember(RememberInput {
                content: "Alex took a vacation to Tokyo from 2025-03-05 to 2025-03-18.".into(),
                valid_from: Some("2025-03-05".into()),
                valid_to: Some("2025-03-18".into()),
                tags: vec!["travel".into()],
                ..Default::default()
            })
            .unwrap();
        let _rm2 = re
            .remember(RememberInput {
                content: "Alex had lunch in Chicago on 2025-03-10.".into(),
                valid_from: Some("2025-03-10".into()),
                ..Default::default()
            })
            .unwrap();

        let rout = re
            .recall(&RecallInput {
                query: "where did Alex go in March 2025".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            rout.memories.first().map(|m| m.id),
            Some(rm1.id),
            "with real model, vacation to Tokyo must rank #1 over lunch in Chicago, got: {:?}",
            rout.memories
                .iter()
                .map(|m| (m.id, m.score, m.ended, &m.content))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn h5_04_initially_orders_earliest_fact_first() {
    let e = engine();
    e.remember(RememberInput {
        content: "Ticket-101 was assigned to Marcus Vance on 2025-02-02.".into(),
        valid_from: Some("2025-02-02".into()),
        entities: vec![
            EntityIn {
                name: "Ticket-101".into(),
                kind: Some("ticket".into()),
                ..Default::default()
            },
            person("Marcus Vance"),
        ],
        relations: vec![rel("Ticket-101", "assigned to", "Marcus Vance", true)],
        ..Default::default()
    })
    .unwrap();
    e.remember(RememberInput {
        content: "Ticket-101 was reopened and assigned to Elena Gomez on 2025-03-10.".into(),
        valid_from: Some("2025-03-10".into()),
        entities: vec![
            EntityIn {
                name: "Ticket-101".into(),
                kind: Some("ticket".into()),
                ..Default::default()
            },
            person("Elena Gomez"),
        ],
        relations: vec![rel("Ticket-101", "assigned to", "Elena Gomez", true)],
        ..Default::default()
    })
    .unwrap();

    let out = recall(&e, "who was Ticket-101 assigned to initially");
    assert_eq!(
        out.facts.first().map(|f| f.fact.as_str()),
        Some("Ticket-101 assigned to Marcus Vance"),
        "initial fact should be Marcus Vance, got: {:?}",
        out.facts
            .iter()
            .map(|f| (f.id, f.valid_from, &f.fact, f.ended))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        out.memories.first().map(|m| m.id),
        Some(1),
        "initial memory should be Marcus Vance, got: {:?}",
        out.memories
            .iter()
            .map(|m| (m.id, m.valid_from, &m.content))
            .collect::<Vec<_>>()
    );
}
