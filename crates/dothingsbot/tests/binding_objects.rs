//! The binding over the SDK for objects the character does not own: a
//! customer's item in the trade window reads its icon underlay from the
//! object's description, as Decal did, so a rare is told as a rare before
//! it changes hands (`ItemBundle`'s add check refuses one while the rare
//! timer runs).
#![allow(missing_docs)]

use ac_plugin_abi::calls;
use dothingsbot::game::{Game, HostGame, LongKey, to_decal_id};
use dothingsbot::util;
use openac_plugin::testing::FakeHost;
use openac_plugin::world::WorldObject;

/// A customer's item in the trade window with `underlay` (a full dat id).
fn customers_item(underlay: u32) -> WorldObject {
    WorldObject {
        object_id: 0x8000_0B01,
        name: "Ocean's Heart".to_owned(),
        container_id: 0x5000_0B00,
        icon_id: 0x0600_1234,
        icon_underlay_id: underlay,
        ..WorldObject::default()
    }
}

/// The bot's view of the item, through the binding.
fn read(item: WorldObject) -> dothingsbot::game::GameObject {
    let id = to_decal_id(item.object_id);
    let mut host = FakeHost::new("openac.dothingsbot");
    host.set_reply::<calls::WorldObject>(&Some(item));
    host.set_reply::<calls::ItemsProperties>(&None);
    host.set_reply::<calls::ItemsOwned>(&Vec::new());
    host.with_host(|h| HostGame::new(h).object(id))
        .expect("the item")
}

#[test]
fn a_customers_rare_in_the_trade_window_is_a_rare() {
    // A rare's backdrop, 23308 as Decal's short icon id.
    let rare = read(customers_item(0x0600_0000 + 23308));
    assert!(!rare.is_owned);
    assert_eq!(rare.long(LongKey::IconUnderlay, 0), 23308);
    assert!(util::is_rare(Some(&rare)));
}

#[test]
fn a_customers_item_without_an_underlay_is_not_a_rare() {
    let plain = read(customers_item(0));
    assert_eq!(plain.long(LongKey::IconUnderlay, 0), 0);
    assert!(!util::is_rare(Some(&plain)));
}
