use celforge::{motion::Chain, *};
use serde_json::{json, Value};

fn new() -> Project {
    let mut p = vec![[0; 4]];
    for i in 1..=12 {
        p.push([i, 0, 0, 255]);
    }
    Project::new(State::create("d".into(), 32, 32, p, Default::default()).unwrap())
}
fn edit(p: &mut Project, h: &mut History, ops: Value) -> Result<Value> {
    p.apply(&json!({"doc":"d","base":p.rev,"ops":ops}), h)
}
#[test]
fn mirrored_and_singular() {
    for pole in [-1, 1] {
        let c = Chain {
            lengths: [4., 5.],
            pole,
            reach: [1., 9.],
        };
        let (k, _, e) = c.solve([0., 0.], [0., 7.]);
        assert!(k[0] * pole as f64 > 0. && e < 1e-8);
        for y in [0., 9., 99., 8.99999] {
            let (k, end, e) = c.solve([0., 0.], [0., y]);
            assert!(k[0] * pole as f64 >= 0. && e.is_finite());
            assert!((end[1] - y.clamp(1., 9.)).abs() < 1e-6);
        }
    }
}
#[test]
fn protection() {
    let (mut p, mut h) = (new(), History::default());
    edit(
        &mut p,
        &mut h,
        json!([["biped", "walk", {}], ["bake_motion"]]),
    )
    .unwrap();
    let a = p.state.clone();
    p.history(true, &mut h).unwrap();
    assert_eq!(p.state.frames.len(), 1);
    p.history(false, &mut h).unwrap();
    assert!(a == p.state);
    let path = std::env::temp_dir().join(format!("gait-{}.cel", std::process::id()));
    p.save(&path, None).unwrap();
    let mut p = Project::load(&path).unwrap();
    assert!(a == p.state);
    std::fs::remove_file(path).unwrap();
    edit(
        &mut p,
        &mut h,
        json!([["joint", "hand", 21, 17], ["bake_motion"]]),
    )
    .unwrap();
    assert_ne!(p.state.render("f1"), a.render("f1"));
    assert_eq!(p.state.render("f2"), a.render("f2"));
    edit(
        &mut p,
        &mut h,
        json!([["at", "f3", "satchel"], ["pixel", 0, 0, 9]]),
    )
    .unwrap();
    let b = p.state.clone();
    assert!(edit(&mut p, &mut h, json!([["bake_motion"]]))
        .unwrap_err()
        .contains("manual"));
    assert!(p.state == b);
}
#[test]
fn stance_across_seam_and_unequal_time() {
    let (mut p, mut h) = (new(), History::default());
    edit(&mut p, &mut h, json!([["biped", "walk", {}]])).unwrap();
    let mut keys = p.state.motion_report(&json!({"motion":"rig"})).unwrap()["keys"].take();
    keys.as_array_mut().unwrap().rotate_left(2);
    keys[6]["ms"] = json!(90);
    keys[7]["ms"] = json!(110);
    edit(
        &mut p,
        &mut h,
        json!([["biped","walk",{"keys":keys}],["bake_motion"]]),
    )
    .unwrap();
    let check = |speed| {
        p.state
            .motion_report(&json!({"motion":"check","speed":speed}))
            .unwrap()
    };
    assert!(check(20)["raster"].as_f64().unwrap() <= 1.);
    assert_eq!(check(40)["raster"], 6.0);
    for t in (600..1000).step_by(5) {
        let pose = p
            .state
            .motion_report(&json!({"motion":"pose","ms":t}))
            .unwrap();
        let x = pose["joints"]["sole"][0].as_f64().unwrap();
        assert!((x + (t - 600) as f64 * 0.02 - 20.).abs() < 1e-6, "{t} {x}");
    }
}
#[test]
fn painted_slide_and_invalid_options() {
    let (mut p, mut h) = (new(), History::default());
    for opts in [
        json!({"cadence":0}),
        json!({"legs":[]}),
        json!({"keys":[]}),
        json!({"typo":1}),
    ] {
        assert!(edit(&mut p, &mut h, json!([["biped", "walk", opts]])).is_err());
    }
    edit(
        &mut p,
        &mut h,
        json!([
            ["biped", "walk", {}],
            ["bake_motion"],
            ["at", "f3", "near_leg"],
            ["translate", 3, 0]
        ]),
    )
    .unwrap();
    let audit = p.state.motion_report(&json!({"motion":"check"})).unwrap();
    assert_eq!(audit["raster"], 3.0);
    assert_eq!(audit["solver"], 0.0);
}
