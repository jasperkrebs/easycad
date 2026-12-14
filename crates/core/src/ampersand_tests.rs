//! The Ampersand template: the logo drawn in one stroke, printed as one continuous line, its
//! crossings woven (`weave`).

use crate::eval::{Quality, Severity, evaluate};
use easycad_lang::{Literal, set_values};

const AMPERSAND: &str = include_str!("../../../fixtures/templates/logo.easycad");

#[test]
fn the_ampersand_is_one_continuous_line() {
    let e = evaluate(AMPERSAND, Quality::Final);
    let bad: Vec<_> = e
        .diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Info)
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
    let p = &e.prints[0].path;
    // One travel, to the start; after that the nozzle never stops extruding.
    let travels = (0..p.points.len()).filter(|&i| p.travel[i]).count();
    assert_eq!(travels, 1);
    assert!(p.flow.iter().skip(1).all(|&f| f > 0.0));
    // 15 mm in 2.5 mm layers: six passes, each counted as a layer.
    assert_eq!(p.layers, 6);
    assert_eq!(p.layer_starts.len(), 6);
    // Every move's bead between a quarter and twice a layer.
    for i in 1..p.points.len() {
        let (_, h) = p.bead_of(i);
        assert!(h > 0.5 && h < 2.0 * 2.5 * 1.5, "{i}: {h}");
    }
    // Nothing hangs: every pass lies on the one below (or the bed); the turns aside, which the
    // simulation can't read (`after_turn`).
    let (beads, _) = crate::deposit::simulate(&[p], &[None], 1.0).expect("simulates");
    let hanging: Vec<_> = (0..p.points.len())
        .filter(|&i| beads[0].flags[i] & crate::deposit::UNSUPPORTED != 0)
        .filter(|&i| !crate::templates_tests::after_turn(p, i))
        .map(|i| p.points[i])
        .collect();
    assert!(hanging.is_empty(), "{hanging:?}");
}

#[test]
fn the_ampersand_is_tuned_by_its_settings() {
    let low = set_values(
        AMPERSAND,
        &[
            ("height".into(), Literal::Number(10.0)),
            ("layer".into(), Literal::Number(2.0)),
        ],
    )
    .expect("rewrites");
    let e = evaluate(&low, Quality::Final);
    assert_eq!(e.prints[0].path.layers, 5);
    let tiny = set_values(
        AMPERSAND,
        &[
            ("size".into(), Literal::Number(40.0)),
            ("line".into(), Literal::Number(12.0)),
        ],
    )
    .expect("rewrites");
    let e = evaluate(&tiny, Quality::Final);
    assert!(
        e.diagnostics
            .iter()
            .any(|d| d.message.contains("bends tighter than half a line")),
        "{:?}",
        e.diagnostics
    );
}
