//! 親子付けとトラックマット。

use super::Fixture;
use zexium_actions::{CommandId, MatteMode, PropertyAction};
use zexium_ecs::systems::{ActiveObject, get_active_objects_system};
use zexium_object_api::TEXT_STABLE_ID;

fn link(f: &mut Fixture, id: usize, parent: usize) -> Result<(), String> {
    f.property(PropertyAction::SetParent {
        id,
        parent: Some(parent),
    })
    .map(drop)
}

fn matte(f: &mut Fixture, id: usize, source: usize) -> Result<(), String> {
    f.property(PropertyAction::SetTrackMatte {
        id,
        source: Some(source),
        mode: MatteMode::AlphaInvert,
    })
    .map(drop)
}

/// 同じ時刻に重なる、別レイヤーの2件。
fn pair(f: &mut Fixture) -> [usize; 2] {
    [0, 1].map(|layer| f.add(TEXT_STABLE_ID, 0, layer))
}

fn drawn(f: &Fixture) -> Vec<ActiveObject> {
    get_active_objects_system(f.workspace.active().world()).0
}

fn translation(f: &Fixture, id: usize) -> f32 {
    drawn(f)
        .iter()
        .find(|object| object.clip_instance == id as u64)
        .unwrap()
        .mvp[12]
}

#[test]
fn child_follows_its_parent() {
    let mut f = Fixture::new();
    let [parent, child] = pair(&mut f);
    let alone = translation(&f, child);
    f.property(PropertyAction::SetTransformParam {
        id: parent,
        key: "x".into(),
        value: 100.0,
    })
    .unwrap();
    link(&mut f, child, parent).unwrap();
    assert!((translation(&f, child) - translation(&f, parent)).abs() < 1e-5);
    assert!(translation(&f, child) > alone);
    assert!(link(&mut f, parent, child).is_err());
    assert!(link(&mut f, child, child).is_err());
}

#[test]
fn matte_source_is_hidden_and_clips_the_target() {
    let mut f = Fixture::new();
    let [source, target] = pair(&mut f);
    matte(&mut f, target, source).unwrap();
    let (active, captured) = get_active_objects_system(f.workspace.active().world());
    assert_eq!(active.len(), 1);
    let clip = active.first().unwrap().clip_target.unwrap();
    assert_eq!(
        captured
            .get(&clip.controller)
            .unwrap()
            .first()
            .unwrap()
            .clip_instance,
        source as u64
    );
    assert!(matte(&mut f, source, target).is_err());
}

#[test]
fn links_follow_copies_and_drop_with_their_target() {
    let mut f = Fixture::new();
    let [parent, child] = pair(&mut f);
    link(&mut f, child, parent).unwrap();
    matte(&mut f, child, parent).unwrap();

    f.workspace
        .active_mut()
        .edit(|world| {
            let copies = world.duplicate_objects(&[parent, child], 200, 0);
            assert_eq!(
                world.parent_of(*copies.get(1).unwrap()),
                Some(*copies.first().unwrap())
            );
            assert_eq!(
                world
                    .track_matte_of(*copies.get(1).unwrap())
                    .unwrap()
                    .source,
                (*copies.first().unwrap())
            );
            Ok(())
        })
        .unwrap();

    f.workspace
        .active_mut()
        .edit(|world| {
            world.delete_object(parent);
            assert_eq!(world.parent_of(child), None);
            assert_eq!(world.track_matte_of(child), None);
            Ok(())
        })
        .unwrap();
    f.command(CommandId::Undo);
    assert_eq!(f.workspace.active().world().parent_of(child), Some(parent));
}
