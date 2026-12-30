//! Exercise two prepared no-copy drops with a lock between them.

use super::*;

#[test]
fn no_copy_consent_ends_with_the_drop_even_when_rlva_blocks_it() {
    use super::super::folderstorm_left_in_world::{Guard, Land};
    use crate::folderstorm::left_in_world::Answer;
    let mut world = World::new(Arc::new(AvatarLibrary::load()));
    for event in crate::demo::events().into_iter().chain(crate::demo::action_events()) {
        world.apply(event);
    }
    crate::world::inventory::demo::seed(&mut world.inventory, world.agent_id);
    let first = Uuid::from_u128(8109);
    let second = Uuid::from_u128(77123);
    let mut other = world.inventory.items[&first].clone();
    other.id = second;
    world.inventory.items.insert(second, other);
    world.rlva.configure(true);
    let mut guard = Guard::default();
    let point = Vec3::new(140.0, 130.0, 32.0);
    let start = Instant::now();
    for id in [first, second] {
        let drop = prepare(&world, id, point + Vec3::Z * 4.0, (point, None), false, false, true).unwrap();
        assert_eq!(drop.consume, Some(id));
        let BuildCmd::RezInventory(rez) = &drop.command else {
            panic!("expected rez")
        };
        let rez = rez.clone();
        guard.hold(drop, rez);
    }
    assert!(
        guard
            .poll(&world, Land::Unknown, start, |_, _| panic!("wait for the parcel"))
            .is_none()
    );
    let later = Instant::now() + Duration::from_secs(2);
    let mut asked = false;
    assert!(
        guard
            .poll(&world, Land::Unknown, later, |minutes, never| {
                asked = true;
                assert_eq!(minutes, None);
                *never = true;
                None
            })
            .is_none()
    );
    assert!(asked, "silence is not consent");
    let rule = |world: &mut World, message: &str| {
        assert!(world.rlva.receive(&aurora_net::ChatMessage {
            from_name: "Restraint".into(),
            source_id: Uuid::from_u128(42),
            owner_id: world.agent_id,
            source_type: aurora_net::ChatSourceType::Object,
            chat_type: aurora_net::ChatType::OwnerSay,
            region: None,
            position: Vec3::ZERO,
            message: message.into(),
        }));
    };
    rule(&mut world, "@rez=n");
    asked = false;
    assert!(
        guard
            .poll(&world, Land::Keeps, later, |_, never| {
                asked = true;
                assert!(*never);
                Some(Answer::RezAlways)
            })
            .is_none()
    );
    assert!(asked, "a late reply must not bypass the prompt");
    rule(&mut world, "@rez=y");
    asked = false;
    let (drop, _, never) = guard
        .poll(&world, Land::Returns(10), later, |minutes, never| {
            asked = true;
            assert_eq!(minutes, Some(10));
            assert!(!*never);
            Some(Answer::Rez)
        })
        .expect("the second drop has its own approval");
    assert!(asked, "the next item needs fresh consent");
    assert_eq!(drop.consume, Some(second));
    assert!(!never);
}
