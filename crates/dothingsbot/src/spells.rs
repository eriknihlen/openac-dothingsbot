//! Slice B1: spell families, spell choice, refresh checks, mana and
//! stamina recovery, the rare timer (`Spells.cs`, §4.1.1, §4.1.3, §4.1.4).
//!
//! Stub: the signatures slice A calls; the bodies are B1's.

use crate::bot::Ctx;
use crate::game::GameObject;

/// A spell family (`SpellClass`): the spell table's family number.
pub type Family = i32;

/// `Spells.DoesAnySpellNeedRefresh(List<SpellClass>)`: any family's best
/// known self spell needs refreshing (families with no castable spell are
/// ignored).
pub fn does_any_spell_need_refresh(cx: &mut Ctx<'_>, families: &[Family]) -> bool {
    let _ = (cx, families);
    false
}

/// `Spells.CanUseRare`: no Prodigal spell cast in the last 180 s.
pub fn can_use_rare(cx: &mut Ctx<'_>) -> bool {
    let _ = cx;
    true
}

/// `Spells.GetTimeUntilCanUseRareAgain`, seconds.
pub fn time_until_can_use_rare_again(cx: &mut Ctx<'_>) -> u64 {
    let _ = cx;
    0
}

/// `Spells.HasItemEnchantmentsAlready`: one of the item's spells is active
/// on the character.
pub fn has_item_enchantments_already(cx: &mut Ctx<'_>, object: &GameObject) -> bool {
    let _ = (cx, object);
    false
}

/// `Spells.EnsureEnoughStamina(readyToCast)`: true when stamina is at or
/// above `BuffBot/GetStaminaAt` percent; otherwise (when ready) casts the
/// best stamina recovery spell and answers false (§4.1.4). Slice B3's
/// portal state calls it.
pub fn ensure_enough_stamina(cx: &mut Ctx<'_>, ready_to_cast: bool) -> bool {
    let _ = (cx, ready_to_cast);
    true
}

/// `Spells.EnsureEnoughMana(readyToCast)`: as
/// [`ensure_enough_stamina`] for mana and `BuffBot/GetManaAt`.
pub fn ensure_enough_mana(cx: &mut Ctx<'_>, ready_to_cast: bool) -> bool {
    let _ = (cx, ready_to_cast);
    true
}
