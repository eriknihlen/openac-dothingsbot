//! `BotStickyState` (§4.8): walks back to the sticky spot.
//!
//! The distance is the original's (kept with its defects: the landblock
//! difference counts 192 twice and uses the X difference for Y, so it is
//! right only inside one landblock). The walk is the client's navigation
//! (`go_to_place`) where the original held movement keys; the client's
//! walk turns toward the spot itself, so the original's turn-then-move
//! step is the walk's.

use crate::bot::Ctx;
use crate::fsm::{Machine, State};
use crate::game::Position;
use crate::states::idle::BotIdleState;

/// `GetLandblockFromCoordinates(EW, NS)`: the landcell the coordinates fall
/// in.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn landblock_from_coordinates(ew: f64, ns: f64) -> u32 {
    let ns = (ns - 0.5) * 10.0;
    let ew = (ew - 0.5) * 10.0;
    let base_x = (ew + f64::from(0x400)) as i64 as u32;
    let base_y = (ns + f64::from(0x400)) as i64 as u32;
    let block_x = (base_x >> 3) & 0xFF;
    let block_y = (base_y >> 3) & 0xFF;
    let cell_x = base_x & 7;
    let cell_y = base_y & 7;
    let block = (block_x << 8) | block_y;
    let cell = (cell_x << 3) | cell_y;
    (block << 16) | (cell + 1)
}

/// `EWToLandblock` / `NSToLandblock`: the offset in metres inside the
/// landblock (`(coord × 10 − l + 1019.5) × 24` in the original's float and
/// double arithmetic).
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn to_landblock(l: u32, coord: f32) -> f32 {
    let scaled = coord * 10.0 - l as f32;
    ((f64::from(scaled) + 1019.5) * 24.0) as f32
}

/// `GetDistanceToStickySpot` (§4.8), metres.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
pub fn distance_to_sticky_spot(cx: &mut Ctx<'_>) -> f32 {
    let ew = *cx.bot.config.v.bot.sticky_spot_ew.get();
    let ns = *cx.bot.config.v.bot.sticky_spot_ns.get();
    let (mut current_lb, mut offset) = cx
        .game
        .position()
        .map_or((0, (0.0f32, 0.0f32)), |p| (p.cell_id, p.local));
    let target_lb = landblock_from_coordinates(ew, ns);
    let target_cell = landblock_from_coordinates(f64::from(ew as f32), f64::from(ns as f32));
    let target_x = to_landblock((target_cell & 0xFF00_0000) / 0x0020_0000, ew as f32);
    let target_y = to_landblock((target_cell & 0x00FF_0000) / 0x2000, ns as f32);
    while offset.1 < 0.0 {
        offset.1 += 192.0;
        current_lb = current_lb.wrapping_add(0x0001_0000);
    }
    while offset.0 < 0.0 {
        offset.0 += 192.0;
        current_lb = current_lb.wrapping_add(0x0100_0000);
    }
    let lb_dx = ((target_lb >> 24).wrapping_sub(current_lb >> 24) as i32).wrapping_mul(192);
    let block = lb_dx.wrapping_mul(192) as f32;
    let x_diff = block + (target_x - offset.0);
    let y_diff = block + (target_y - offset.1);
    (f64::from(x_diff).powi(2) + f64::from(y_diff).powi(2)).sqrt() as f32
}

/// The sticky state.
#[derive(Debug, Default)]
pub struct BotStickyState {
    walking: bool,
    needs_key_reset: bool,
    last_distance: f32,
}

impl BotStickyState {
    /// `new BotStickyState()`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>) -> Self {
        let _ = cx;
        Self::default()
    }

    /// `StopMovement`: the walk stopped (unless the chat input has focus).
    fn stop_movement(&mut self, cx: &mut Ctx<'_>) {
        if cx.game.chat_input_active() {
            return;
        }
        if self.walking {
            cx.game.stop_go_to();
        }
        cx.game.stop_moving();
        self.needs_key_reset = false;
        self.walking = false;
    }

    /// `ChangeMovement`: walk toward the spot, or stop.
    fn change_movement(&mut self, cx: &mut Ctx<'_>, should_move: bool) {
        if cx.game.chat_input_active() {
            return;
        }
        if self.needs_key_reset {
            self.stop_movement(cx);
        }
        if should_move {
            if !self.walking {
                let ew = *cx.bot.config.v.bot.sticky_spot_ew.get();
                let ns = *cx.bot.config.v.bot.sticky_spot_ns.get();
                let elevation = cx.game.position().map_or(0.0, |p| p.elevation);
                let place = Position {
                    cell_id: landblock_from_coordinates(ew, ns),
                    north_south: ns,
                    east_west: ew,
                    elevation,
                    heading: 0.0,
                    local: (0.0, 0.0),
                };
                #[allow(clippy::cast_possible_truncation)]
                let arrival = *cx.bot.config.v.bot.sticky_spot_max_distance.get() as f32;
                self.walking = cx.game.go_to_place(place, arrival);
            }
        } else {
            self.stop_movement(cx);
        }
    }

    /// `CheckDistance`: true when within the maximum distance.
    fn check_distance(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) -> bool {
        let distance = distance_to_sticky_spot(cx);
        #[allow(clippy::float_cmp)]
        if self.last_distance == distance {
            self.needs_key_reset = true;
        }
        self.last_distance = distance;
        if f64::from(distance) > *cx.bot.config.v.bot.sticky_spot_max_distance.get() {
            if distance > 100.0 {
                self.stop_movement(cx);
                let next = BotIdleState::new(cx);
                machine.change_state(cx, Box::new(next));
                return false;
            }
            self.change_movement(cx, true);
            return false;
        }
        self.change_movement(cx, false);
        true
    }
}

impl State for BotStickyState {
    fn name(&self) -> &'static str {
        "BotStickyState"
    }

    fn exit(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.stop_movement(cx);
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.game.chat_input_active() {
            cx.echo("Chat window is open and has focus, unable to move to sticky position!");
            let next = BotIdleState::new(cx);
            machine.change_state(cx, Box::new(next));
            return;
        }
        if !*cx.bot.config.v.bot.enable_sticky_spot.get() {
            let next = BotIdleState::new(cx);
            machine.change_state(cx, Box::new(next));
            return;
        }
        if !self.check_distance(machine, cx) {
            return;
        }
        let next = BotIdleState::new(cx);
        machine.change_state(cx, Box::new(next));
    }
}
