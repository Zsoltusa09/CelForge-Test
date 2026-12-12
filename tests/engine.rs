use celforge::*;
use serde_json::{json, Value};
fn project() -> Project {
    Project::new(
        State::create(
            "d1".into(),
            24,
            24,
            vec![[0; 4], [200, 100, 30, 255], [25, 130, 200, 128]],
            [("brass".into(), 1)].into(),
        )
        .unwrap(),
    )
}
fn apply(p: &mut Project, h: &mut History, f: &str, l: &str, ops: Value) -> Result<Value> {
    p.apply(
        &json!({"doc":"d1","base":p.rev,"target":{"frame":f,"layer":l},"ops":ops}),
        h,
    )
}
#[test]
fn atomic_history_and_keys() {
    let (mut p, mut h) = (project(), History::default());
    let q = json!({"doc":"d1","base":0,"key":"k","ops":[["pixel",1,2,"brass"]]});
    let r = p.apply(&q, &mut h).unwrap();
    assert_eq!(p.apply(&q, &mut h).unwrap(), r);
    let mut bad = q.clone();
    bad["ops"] = json!([]);
    assert!(p.apply(&bad, &mut h).is_err());
    let before = p.state.render("f1");
    let bad = apply(
        &mut p,
        &mut h,
        "f1",
        "base",
        json!([["rect", 0, 0, 20, 20, 2], ["pattern", 0, 0, ["1", "11"]]]),
    )
    .unwrap_err();
    assert!(bad.contains("op 1"));
    assert_eq!(p.rev, 1);
    assert_eq!(p.state.render("f1"), before);
    p.history(true, &mut h).unwrap();
    assert!(p.state.render("f1").iter().all(|b| *b == 0));
    p.history(false, &mut h).unwrap();
    assert_eq!(p.state.render("f1"), before);
    p.history(true, &mut h).unwrap();
    apply(&mut p, &mut h, "f1", "base", json!([["pixel", 0, 0, 1]])).unwrap();
    assert!(p.history(false, &mut h).is_err());
}
#[test]
fn links_palette_motion() {
    let (mut p, mut h) = (project(), History::default());
    apply(
        &mut p,
        &mut h,
        "f1",
        "base",
        json!([
            ["pixel", 0, 0, 1],
            ["linked", "f2", "f1"],
            ["duplicate", "f3", "f1"],
            ["play", "pingpong"]
        ]),
    )
    .unwrap();
    apply(&mut p, &mut h, "f2", "base", json!([["pixel", 3, 3, 2]])).unwrap();
    assert_eq!(p.state.render("f1"), p.state.render("f2"));
    assert_ne!(p.state.render("f1"), p.state.render("f3"));
    let before = p.state.render("f1");
    apply(
        &mut p,
        &mut h,
        "f2",
        "base",
        json!([["detach"], ["pixel", 3, 3, 0], ["palette_order", [0, 2, 1]]]),
    )
    .unwrap();
    assert_eq!(p.state.render("f1"), before);
    assert_eq!(p.state.sequence(), [0, 1, 2, 1]);
    assert_eq!(p.state.seek(399), 1);
    assert_eq!(p.state.seek(400), 0);
    apply(&mut p, &mut h, "f1", "base", json!([["play", "once"]])).unwrap();
    assert_eq!(p.state.seek(99999), 2);
}
#[test]
fn incremental_matches_full_replay() {
    let (mut p, mut h) = (project(), History::default());
    apply(&mut p, &mut h, "f1", "base", json!([["layer", "ink"]])).unwrap();
    let mut canvas = p.state.render("f1");
    let mut seed = 33u32;
    for i in 0..200 {
        let mut coord = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 20) % 36) as i32 - 6
        };
        let (x, y, u, v) = (coord(), coord(), coord(), coord());
        let op = match i % 8 {
            0 => json!(["ellipse", x, y, 9, 13, 2]),
            1 => json!(["rect", x, y, 9, 6, 1]),
            2 => json!(["line", x, y, u, v, 1]),
            3 => json!(["opacity", (i * 17) % 256]),
            4 => json!(["offset", x / 4, y / 4]),
            5 => json!(["visible", i % 3 != 0]),
            6 => json!(["polygon", x, y, u, v, v, u, 2]),
            _ => json!(["fill", x, y, 2]),
        };
        let r = apply(
            &mut p,
            &mut h,
            "f1",
            if i % 3 == 0 { "base" } else { "ink" },
            json!([op]),
        )
        .unwrap();
        if !r["dirty"].is_null() {
            p.state
                .refresh(
                    "f1",
                    &mut canvas,
                    serde_json::from_value(r["dirty"].clone()).unwrap(),
                )
                .unwrap()
        }
        assert_eq!(canvas, p.state.render("f1"), "step {i}");
    }
}
#[test]
fn edges_mask_and_clipping() {
    let (mut p, mut h) = (project(), History::default());
    apply(
        &mut p,
        &mut h,
        "f1",
        "base",
        json!([
            ["polygon", 0, 0, 4, 0, 4, 4, 1],
            ["polygon", 0, 0, 4, 4, 0, 4, 1]
        ]),
    )
    .unwrap();
    assert_eq!(
        p.state
            .render("f1")
            .chunks_exact(4)
            .filter(|p| p[3] != 0)
            .count(),
        16
    );
    apply(
        &mut p,
        &mut h,
        "f1",
        "base",
        json!([
            ["select", 1, 1, 3, 2],
            ["mask", ["1.1", "11."]],
            ["fill", 1, 1, 0]
        ]),
    )
    .unwrap();
    assert_eq!(
        p.state
            .render("f1")
            .chunks_exact(4)
            .filter(|p| p[3] != 0)
            .count(),
        13
    );
}
#[test]
fn concurrent_saves_and_failures() {
    let root = std::env::temp_dir().join(format!("cel-save-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("state.cel");
    let mut a = project();
    a.save(&path, None).unwrap();
    let mut b = Project::load(&path).unwrap();
    let mut h = History::default();
    apply(&mut a, &mut h, "f1", "base", json!([["pixel", 1, 1, 1]])).unwrap();
    a.save(&path, Some(0)).unwrap();
    apply(&mut b, &mut h, "f1", "base", json!([["pixel", 2, 2, 1]])).unwrap();
    assert!(b.save(&path, Some(0)).is_err());
    assert!(b.save(&root.join("missing/state.cel"), None).is_err());
    std::fs::write(root.join("state.cel.interrupted.writing"), b"{").unwrap();
    assert_eq!(
        Project::load(&path).unwrap().state.render("f1"),
        a.state.render("f1")
    );
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn dedup_without_linking_after_restart() {
    let (mut p, mut h) = (project(), History::default());
    apply(
        &mut p,
        &mut h,
        "f1",
        "base",
        json!([
            ["pixel", 0, 0, 1],
            ["duplicate", "f2", "f1"],
            ["linked", "f3", "f1"]
        ]),
    )
    .unwrap();
    let tmp = std::env::temp_dir().join(format!("cel-dedup-{}.cel", std::process::id()));
    p.save(&tmp, None).unwrap();
    let wire: Value = serde_json::from_slice(&std::fs::read(&tmp).unwrap()).unwrap();
    assert_eq!(wire["state"]["data"].as_object().unwrap().len(), 1);
    let mut p = Project::load(&tmp).unwrap();
    apply(
        &mut p,
        &mut h,
        "f1",
        "base",
        json!([["rect", 2, 3, 2, 2, 1]]),
    )
    .unwrap();
    assert_eq!(p.state.render("f1"), p.state.render("f3"));
    assert_ne!(p.state.render("f1"), p.state.render("f2"));
    std::fs::remove_file(tmp).unwrap();
}
#[test]
fn range_flip_does_not_cancel_on_linked_frames() {
    let (mut p, mut h) = (project(), History::default());
    apply(
        &mut p,
        &mut h,
        "f1",
        "base",
        json!([["pixel", 0, 3, 1], ["linked", "f2", "f1"]]),
    )
    .unwrap();
    p.apply(
        &json!({"doc":"d1","base":1,"target":{"range":["f1","f2"]},"ops":[["flip","x"]]}),
        &mut h,
    )
    .unwrap();
    assert_eq!(p.state.render("f1")[(3 * 24 + 23) * 4 + 3], 255);
    assert_eq!(p.state.render("f1"), p.state.render("f2"))
}
