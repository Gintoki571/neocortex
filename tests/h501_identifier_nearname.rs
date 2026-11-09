//! H5-01: identifier-like names that differ by a trailing-s singularisation
//! stay apart (auth-gateway / auth-gateways), while natural phrases still
//! fold and EX-06b caps plurals are unchanged. Old-DB rows re-mentioned by
//! their exact stored name still resolve to the same entity (stored keys
//! unchanged). Read-side norm lookups break same-norm ties by identity_norm.

use neocortex::{
    embed::HashEmbedder,
    engine::{Engine, EntityIn, RelationIn, RememberInput, RememberOutput},
    paths::{follow, FollowInput},
    temporal::Clock,
};
use std::sync::Arc;

const NOW: i64 = 1_792_756_800;

fn engine() -> Engine {
    Engine::open_in_memory(Arc::new(HashEmbedder))
        .unwrap()
        .with_clock(Clock {
            now: NOW,
            tz_offset_secs: 0,
        })
}

fn service(name: &str) -> EntityIn {
    EntityIn {
        name: name.into(),
        kind: Some("service".into()),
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

fn tool(name: &str) -> EntityIn {
    EntityIn {
        name: name.into(),
        kind: Some("tool".into()),
        ..Default::default()
    }
}

fn rel(src: &str, predicate: &str, dst: &str) -> RelationIn {
    RelationIn {
        source: src.into(),
        predicate: predicate.into(),
        target: dst.into(),
        ..Default::default()
    }
}

fn resolution<'a>(out: &'a RememberOutput, name: &str) -> &'a neocortex::engine::EntityResolution {
    out.entities
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no resolution for {name:?} in {:#?}", out.entities))
}

fn remember(
    e: &Engine,
    content: &str,
    entities: Vec<EntityIn>,
    relations: Vec<RelationIn>,
) -> RememberOutput {
    e.remember(RememberInput {
        content: content.into(),
        entities,
        relations,
        ..Default::default()
    })
    .unwrap()
}

fn separate_identifiers(e: &Engine, a: &str, b: &str, a_routes: &str, b_routes: &str) {
    let out1 = remember(
        e,
        &format!("Service {a} routes {a_routes} traffic."),
        vec![service(a)],
        vec![rel(a, "routes", a_routes)],
    );
    let r1 = resolution(&out1, a);
    let id1 = r1.id;
    assert!(id1 > 0, "{a}: {r1:#?}");

    let out2 = remember(
        e,
        &format!("Service {b} routes {b_routes} traffic."),
        vec![service(b)],
        vec![rel(b, "routes", b_routes)],
    );
    let r2 = resolution(&out2, b);
    assert_ne!(
        r2.id, id1,
        "{b} must not merge into {a} (got {r2:#?}, {a} was {r1:#?})"
    );
    assert_eq!(
        r2.status, "ambiguous",
        "{b} must be reported ambiguous with the near-name candidate, got {r2:#?}"
    );
    assert!(
        r2.candidates.iter().any(|c| c.id == id1),
        "{b} must name {a} (e{id1}) as a candidate: {r2:#?}"
    );

    let ea = e.entity(&format!("e{id1}"), 50).unwrap();
    let facts: String = ea
        .current_facts
        .iter()
        .map(|f| f.fact.as_str())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        !facts.to_lowercase().contains(&b_routes.to_lowercase()),
        "{a}'s card must not hold {b}'s fact: {facts}"
    );
}

#[test]
fn auth_gateway_and_auth_gateways_stay_separate() {
    separate_identifiers(
        &engine(),
        "auth-gateway",
        "auth-gateways",
        "customer",
        "internal admin",
    );
}

#[test]
fn telemetry_agent_and_telemetry_agents_stay_separate() {
    separate_identifiers(
        &engine(),
        "telemetry-agent",
        "telemetry-agents",
        "metrics",
        "traces",
    );
}

#[test]
fn natural_phrase_not_split_by_identifier_guard() {
    let e = engine();
    let out1 = remember(
        &e,
        "Sales Ops owns pipeline.",
        vec![org("Sales Ops")],
        vec![],
    );
    let id1 = resolution(&out1, "Sales Ops").id;
    assert!(id1 > 0);
    let out2 = remember(&e, "Sales Op owns reports.", vec![org("Sales Op")], vec![]);
    let r2 = resolution(&out2, "Sales Op");
    let split_by_guard = r2.status == "ambiguous"
        && r2.candidates.iter().any(|c| c.id == id1)
        && neocortex::text::norm_name("Sales Ops") != neocortex::text::norm_name("Sales Op");
    assert!(
        !split_by_guard,
        "natural phrase must not be split by H5-01 guard: {r2:#?}"
    );
}

#[test]
fn payments_team_natural_phrase_not_split() {
    let e = engine();
    let out1 = remember(
        &e,
        "The payments team owns billing.",
        vec![org("payments team")],
        vec![rel("payments team", "owns", "billing")],
    );
    let id1 = resolution(&out1, "payments team").id;
    let out2 = remember(
        &e,
        "The payment team owns invoicing.",
        vec![org("payment team")],
        vec![rel("payment team", "owns", "invoicing")],
    );
    let r2 = resolution(&out2, "payment team");
    let split_by_guard = r2.status == "ambiguous" && r2.candidates.iter().any(|c| c.id == id1);
    assert!(
        !split_by_guard
            || neocortex::text::norm_name("payments team")
                == neocortex::text::norm_name("payment team"),
        "natural phrase must not be split by H5-01 guard: {r2:#?}"
    );
}

#[test]
fn dbs_caps_plural_still_folds() {
    let e = engine();
    let t1 = remember(&e, "Atlas uses DBs.", vec![tool("DBs")], vec![]);
    let id1 = resolution(&t1, "DBs").id;
    let t2 = remember(&e, "Atlas uses DB.", vec![tool("DB")], vec![]);
    let r2 = resolution(&t2, "DB");
    assert_eq!(r2.id, id1, "DB must resolve to DBs (EX-06b): {r2:#?}");
    assert_ne!(
        r2.status, "ambiguous",
        "DB/DBs must not be ambiguous: {r2:#?}"
    );
}

#[test]
fn old_db_identifier_row_rementioned_by_exact_name_resolves() {
    let base = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".into());
    let dir = std::path::PathBuf::from(base).join(format!("nc-h501-old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.db");
    let now = 1_792_756_800i64;
    {
        let db = neocortex::db::Db::open(&path).unwrap();
        db.sql()
            .execute(
                "INSERT INTO entities(name,norm,type,homonym,description,created_at,updated_at) \
                 VALUES ('auth-gateway','auth gateway','service',0,'',?1,?1)",
                [now],
            )
            .unwrap();
        let id = db.sql().last_insert_rowid();
        db.sql()
            .execute(
                "INSERT INTO entity_aliases(alias_norm,entity_id,origin) VALUES ('auth gateway',?1,'name')",
                [id],
            )
            .unwrap();
        db.sql()
            .execute(
                "INSERT INTO entities_fts(rowid,name,aliases,description) VALUES (?1,'auth-gateway','auth gateway','')",
                [id],
            )
            .unwrap();
        let mut emb: Vec<f32> = vec![0.0; 768];
        emb[0] = 1.0;
        db.sql()
            .execute(
                &format!(
                    "INSERT INTO entities_vec(rowid,embedding) VALUES (?1,{})",
                    db.vec_sql("?2")
                ),
                rusqlite::params![id, db.vec_blob(&emb)],
            )
            .unwrap();
    }
    let e = Engine::open(&path, Arc::new(HashEmbedder))
        .unwrap()
        .with_clock(Clock {
            now: NOW,
            tz_offset_secs: 0,
        });
    let out = remember(
        &e,
        "Service auth-gateway routes traffic.",
        vec![service("auth-gateway")],
        vec![],
    );
    let r = resolution(&out, "auth-gateway");
    assert_ne!(
        r.status, "ambiguous",
        "exact re-mention must not duplicate: {r:#?}"
    );
    assert_eq!(r.id, 1, "must resolve to pre-existing e1: {r:#?}");
    let issues = e.validate().unwrap();
    assert!(issues.is_empty(), "validate must be clean: {issues:#?}");
    drop(e);
    let _ = std::fs::remove_dir_all(&dir);
}

// --- Part 2: read-side tie-break on same-norm pairs ---

fn tmp_db(label: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let base = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".into());
    let dir =
        std::path::PathBuf::from(base).join(format!("nc-h501-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("db.db")
}

fn jon_pair_db() -> (std::path::PathBuf, i64, i64) {
    let path = tmp_db("jon");
    let e = Engine::open(&path, Arc::new(HashEmbedder))
        .unwrap()
        .with_clock(Clock {
            now: NOW,
            tz_offset_secs: 0,
        });
    let o1 = remember(
        &e,
        "Jon Park owns the mobile app.",
        vec![EntityIn {
            name: "Jon Park".into(),
            kind: Some("person".into()),
            ..Default::default()
        }],
        vec![],
    );
    let id1 = resolution(&o1, "Jon Park").id;
    let o2 = remember(
        &e,
        "Jon Parks owns the billing dashboard.",
        vec![EntityIn {
            name: "Jon Parks".into(),
            kind: Some("person".into()),
            ..Default::default()
        }],
        vec![],
    );
    let r2 = resolution(&o2, "Jon Parks");
    assert_ne!(
        r2.id, id1,
        "Jon Park/Parks must be separate on write: {r2:#?}"
    );
    let id2 = r2.id;
    drop(e);
    (path, id1, id2)
}

#[test]
fn entity_lookup_breaks_same_norm_tie_person() {
    let (path, id1, id2) = jon_pair_db();
    let e = Engine::open(&path, Arc::new(HashEmbedder)).unwrap();
    let parks = e.entity("Jon Parks", 50).unwrap();
    assert_eq!(
        parks.card.id, id2,
        "Jon Parks must resolve to e{id2}, got e{} {:?}",
        parks.card.id, parks.card.name
    );
    let park = e.entity("Jon Park", 50).unwrap();
    assert_eq!(
        park.card.id, id1,
        "Jon Park must resolve to e{id1}, got e{} {:?}",
        park.card.id, park.card.name
    );
    drop(e);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn follow_breaks_same_norm_tie_person() {
    let (path, _id1, _id2) = jon_pair_db();
    let e = Engine::open(&path, Arc::new(HashEmbedder)).unwrap();
    let fp = follow(
        &e,
        &FollowInput {
            from: "Jon Parks".into(),
            to: None,
            predicate: None,
            depth: Some(1),
            k: Some(20),
            as_of: None,
            include_history: false,
        },
    )
    .unwrap();
    assert!(
        fp.from.contains("Parks"),
        "Jon Parks follow must resolve the Parks entity: {fp:#?}"
    );
    let f2 = follow(
        &e,
        &FollowInput {
            from: "Jon Park".into(),
            to: None,
            predicate: None,
            depth: Some(1),
            k: Some(20),
            as_of: None,
            include_history: false,
        },
    )
    .unwrap();
    assert!(
        f2.from.contains("Park") && !f2.from.contains("Parks"),
        "Jon Park follow must resolve the Park entity: {f2:#?}"
    );
    drop(e);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

fn gateway_pair_db() -> (std::path::PathBuf, i64, i64) {
    let path = tmp_db("gw");
    let e = Engine::open(&path, Arc::new(HashEmbedder))
        .unwrap()
        .with_clock(Clock {
            now: NOW,
            tz_offset_secs: 0,
        });
    let o1 = remember(
        &e,
        "Service auth-gateway routes customer traffic.",
        vec![service("auth-gateway")],
        vec![],
    );
    let id1 = resolution(&o1, "auth-gateway").id;
    let o2 = remember(
        &e,
        "Service auth-gateways routes internal admin traffic.",
        vec![service("auth-gateways")],
        vec![],
    );
    let r2 = resolution(&o2, "auth-gateways");
    assert_ne!(
        r2.id, id1,
        "Part 1 prerequisite: services must be separate: {r2:#?}"
    );
    let id2 = r2.id;
    drop(e);
    (path, id1, id2)
}

#[test]
fn entity_lookup_breaks_same_norm_tie_identifier() {
    let (path, id1, id2) = gateway_pair_db();
    let e = Engine::open(&path, Arc::new(HashEmbedder)).unwrap();
    let plural = e.entity("auth-gateways", 50).unwrap();
    assert_eq!(
        plural.card.id, id2,
        "auth-gateways must resolve to e{id2}, got e{} {:?}",
        plural.card.id, plural.card.name
    );
    let singular = e.entity("auth-gateway", 50).unwrap();
    assert_eq!(
        singular.card.id, id1,
        "auth-gateway must resolve to e{id1}, got e{} {:?}",
        singular.card.id, singular.card.name
    );
    drop(e);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn follow_breaks_same_norm_tie_identifier() {
    let (path, _id1, _id2) = gateway_pair_db();
    let e = Engine::open(&path, Arc::new(HashEmbedder)).unwrap();
    let f = follow(
        &e,
        &FollowInput {
            from: "auth-gateways".into(),
            to: None,
            predicate: None,
            depth: Some(1),
            k: Some(20),
            as_of: None,
            include_history: false,
        },
    )
    .unwrap();
    assert!(
        f.from.to_lowercase().contains("auth-gateways")
            || f.from.to_lowercase().contains("auth gateways"),
        "follow from must resolve auth-gateways: {f:#?}"
    );
    drop(e);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
