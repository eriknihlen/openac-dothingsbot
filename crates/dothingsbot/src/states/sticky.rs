//! `BotStickyState` (§4.8): walks back to the sticky spot.
//!
//! The distance is the original's (kept with its defects: the landblock
//! difference counts 192 twice and uses the X difference for Y, so it is
//! right only inside one landblock). The bot turns toward the spot first,
//! as the original; the walk is then the client's navigation
//! (`go_to_place`, watched through its report) where the original held the
//! forward key.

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

/// How long a walk that ended without reaching the spot waits before the
/// next one, ms (the client's walk ends where the original kept holding
/// the forward key against whatever stopped it).
const RETRY_MS: i64 = 1000;

/// Decal's `CoordsObject.AngleToCoords`: the bearing from the character to
/// the spot, `atan2(ΔEW, ΔNS)` in degrees 0 to 360, clockwise
/// from north (as `FaceHeading` takes them).
fn bearing_to_spot(here: &Position, ew: f64, ns: f64) -> f64 {
    (ew - here.east_west)
        .atan2(ns - here.north_south)
        .to_degrees()
        .rem_euclid(360.0)
}

/// The distance the client's walk is asked to arrive within: half the
/// bot's maximum, so the walk ends well inside the bot's own distance check
/// (which ignores height and rounds through `f32`), between 0.1 and 50 m
/// (the walk's limits).
#[allow(clippy::cast_possible_truncation)]
fn arrival_meters(max_distance: f64) -> f32 {
    ((max_distance / 2.0) as f32).clamp(0.1, 50.0)
}

/// The sticky state.
///
/// The original turned toward the spot, then held the forward key until it
/// was within the maximum distance, releasing and pressing it again when
/// the distance did not change between ticks. The port turns toward the
/// spot the same way (`FaceHeading`, waiting `|difference| × 15` ms, until
/// within 1°), then starts one client walk to the spot and watches it:
/// within the maximum distance it stops the walk and goes idle, as the
/// original released the key; a walk that ends short of the spot is
/// started again (after the turn) a second later.
#[derive(Debug, Default)]
pub struct BotStickyState {
    /// `headingChangeFinishTime`.
    heading_change_finish: i64,
    /// The walk under way: its report sequence.
    walk: Option<i64>,
    /// No walk before this time (a walk ended short).
    retry_at: i64,
    /// A turn or walk was started since the last stop.
    moving: bool,
}

impl BotStickyState {
    /// `new BotStickyState()`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>) -> Self {
        let _ = cx;
        Self::default()
    }

    /// `StopMovement`: the walk ended and the character stopped, once per
    /// movement started (unless the chat input has focus).
    fn stop_movement(&mut self, cx: &mut Ctx<'_>) {
        if cx.game.chat_input_active() {
            return;
        }
        if self.walk.take().is_some() {
            cx.game.stop_go_to();
        }
        if self.moving {
            cx.game.stop_moving();
            self.moving = false;
        }
    }

    /// `CheckHeading`: true when facing the spot within 1°; else starts a
    /// turn (or waits for the one under way).
    fn check_heading(&mut self, cx: &mut Ctx<'_>) -> bool {
        let Some(here) = cx.game.position() else {
            return false;
        };
        let ew = *cx.bot.config.v.bot.sticky_spot_ew.get();
        let ns = *cx.bot.config.v.bot.sticky_spot_ns.get();
        let wanted = bearing_to_spot(&here, ew, ns);
        let diff = ((wanted + 1000.0) - (here.heading + 1000.0)).abs();
        if diff < 1.0 {
            return true;
        }
        if cx.now < self.heading_change_finish {
            return false;
        }
        #[allow(clippy::cast_possible_truncation)]
        let turn_ms = (diff * 15.0) as i64;
        self.heading_change_finish = cx.now + turn_ms;
        cx.game.face_heading(wanted);
        self.moving = true;
        false
    }

    /// Starts the client's walk to the spot.
    fn start_walk(&mut self, cx: &mut Ctx<'_>) {
        if cx.game.chat_input_active() {
            return;
        }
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
        let arrival = arrival_meters(*cx.bot.config.v.bot.sticky_spot_max_distance.get());
        if cx.game.go_to_place(place, arrival) {
            self.walk = Some(cx.game.go_to_report().sequence);
            self.moving = true;
        } else {
            self.retry_at = cx.now + RETRY_MS;
        }
    }

    /// `CheckDistance`: true when within the maximum distance.
    fn check_distance(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) -> bool {
        let distance = distance_to_sticky_spot(cx);
        if f64::from(distance) > *cx.bot.config.v.bot.sticky_spot_max_distance.get() {
            if distance > 100.0 {
                self.stop_movement(cx);
                let next = BotIdleState::new(cx);
                machine.change_state(cx, Box::new(next));
                return false;
            }
            if self.walk.is_none() && cx.now >= self.retry_at {
                self.start_walk(cx);
            }
            return false;
        }
        self.stop_movement(cx);
        true
    }

    /// Forgets a walk that ended short of the spot, so the next one starts
    /// (after the turn) a second later.
    fn watch_walk(&mut self, cx: &mut Ctx<'_>) {
        let Some(sequence) = self.walk else {
            return;
        };
        let report = cx.game.go_to_report();
        if report.sequence == sequence && report.under_way() {
            return;
        }
        self.walk = None;
        self.retry_at = cx.now + RETRY_MS;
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
        self.watch_walk(cx);
        // The client's walk steers itself; the turn comes before each walk.
        if self.walk.is_none() && !self.check_heading(cx) {
            return;
        }
        if !self.check_distance(machine, cx) {
            return;
        }
        let next = BotIdleState::new(cx);
        machine.change_state(cx, Box::new(next));
    }
}
