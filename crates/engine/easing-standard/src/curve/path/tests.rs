use super::{CurvePath, Joint, Shape, Side};
use crate::curve::{CurveKind, evaluate_kind};
use std::collections::BTreeSet;

fn same(a: impl Fn(f32) -> f32, b: impl Fn(f32) -> f32) {
    for t in (0..=20u8).map(|i| f32::from(i) / 20.0) {
        assert!((a(t) - b(t)).abs() < 2e-3, "t={t}: {} != {}", a(t), b(t));
    }
}

fn bezier() -> CurveKind {
    CurveKind::Bezier {
        handle_left: [0.7, 0.0],
        handle_right: [0.3, 1.2],
    }
}

#[test]
fn conversion_keeps_the_shape() {
    let kinds = [
        CurveKind::Linear,
        bezier(),
        CurveKind::standard("easeInCubic"),
        CurveKind::Bounce {
            cor: 0.6,
            period: 0.4,
            reversed: false,
        },
    ];
    for kind in kinds {
        let path = CurvePath::from_kind(&kind);
        same(|t| path.evaluate(t), |t| evaluate_kind(&kind, t));
    }
}

#[test]
fn inserting_an_anchor_keeps_a_bezier_segment() {
    let before = CurvePath::from_kind(&bezier());
    let mut after = before.clone();
    assert_eq!(after.insert(0.4), Some(1));
    assert_eq!(after.nodes().len(), 3);
    same(|t| after.evaluate(t), |t| before.evaluate(t));
}

#[test]
fn anchors_stay_between_their_neighbors() {
    let mut path = CurvePath::default();
    path.insert(0.3);
    path.insert(0.6);
    let all: BTreeSet<usize> = (0..4).collect();
    path.translate(&all, [5.0, 0.0]);
    let x: Vec<f32> = path.nodes().iter().map(|node| node.at[0]).collect();
    assert_eq!([(*x.first().unwrap()), (*x.get(3).unwrap())], [0.0, 1.0]);
    assert!((*x.get(1).unwrap()) < (*x.get(2).unwrap()) && (*x.get(2).unwrap()) < 1.0);
    path.remove(&all);
    assert_eq!(path.nodes().len(), 2);
}

#[test]
fn smooth_handles_stay_collinear() {
    let mut path = CurvePath::default();
    path.insert(0.5);
    path.set_shape(&(0..2).collect(), &Shape::Bezier);
    path.set_joint(1, Joint::Smooth);
    path.set_handle(1, Side::Leave, [0.1, 0.2], false);
    let node = path.nodes().get(1).unwrap();
    assert!(
        f32::mul_add(
            node.arrive[1],
            -node.leave[0],
            node.arrive[0] * node.leave[1]
        )
        .abs()
            < 1e-6
    );
    assert!(node.arrive[0] < 0.0);
}

#[test]
fn reversing_reflects_about_the_center() {
    let mut path = CurvePath::from_kind(&bezier());
    path.insert(0.4);
    path.set_shape(
        &[1].into(),
        &Shape::Standard {
            name: "easeInQuad".into(),
        },
    );
    let before = path.clone();
    path.reverse();
    same(|t| path.evaluate(t), |t| 1.0 - before.evaluate(1.0 - t));
}
