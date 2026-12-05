//! `BotTrading_FinishedState` (`BotTrading_FinishedState.cs`, §3.4): the
//! trade is done. Its constructor saves the customer's data and tells them
//! the salvage order (or, when giving items back, that they should have
//! everything); entering it ends the trade. The parent reacts to it.

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode};
use crate::fsm::{Machine, State};
use crate::util;

/// `BotTrading_FinishedState`.
#[derive(Debug)]
pub struct BotTradingFinishedState {
    bundle: BundleRef,
}

impl BotTradingFinishedState {
    /// `new BotTrading_FinishedState(itemBundle)`, with the constructor's
    /// work. A failure is logged, as the original's exception was by the
    /// bot's think.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        match Self::try_new(cx, bundle.clone()) {
            Ok(state) => state,
            Err(e) => {
                cx.exception("BotTrading_FinishedState..ctor", &e);
                Self { bundle }
            }
        }
    }

    /// The constructor, failing where the original threw: more than one
    /// salvage and no target item to name (`Util.GetItemName(null)`).
    ///
    /// # Errors
    /// The salvage order names a target the client does not know.
    pub fn try_new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Result<Self, String> {
        bundle.borrow_mut().save_player_data(cx);
        let (mode, owner, order) = {
            let b = bundle.borrow();
            (b.craft_mode(), b.owner(), b.sorted_salvage_names.clone())
        };
        if mode == CraftMode::GiveBackItems {
            cx.tell(
                &owner,
                "You should have all of your items back.  If you don't think so, try the lostitems command or leave me a message.",
            );
            return Ok(Self { bundle });
        }
        let salvages = bundle.borrow().salvages(cx).len();
        if salvages > 1 {
            let target = bundle.borrow().target_item(cx).ok_or_else(|| {
                "Object reference not set to an instance of an object.".to_owned()
            })?;
            let target = util::item_name(&target);
            if salvages > 6 {
                cx.tell(
                    &owner,
                    &format!("I will apply the salvages to your {target} in the following order:"),
                );
                cx.tell(&owner, &order);
            } else {
                cx.tell(
                    &owner,
                    &format!("I will apply the salvages to your {target} in this order: {order}"),
                );
            }
        }
        Ok(Self { bundle })
    }
}

impl State for BotTradingFinishedState {
    fn name(&self) -> &'static str {
        "BotTrading_FinishedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        cx.game.trade_end();
    }
}
