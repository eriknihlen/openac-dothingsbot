//! `Lib/Recipes/IngredientList.cs`, a multiset of ingredient names
//! (§4.3.2): name → count, zero counts removed, counts may go negative.
//!
//! The original kept it in a .NET `Dictionary<string, int>`, whose
//! enumeration order the summaries show: insertion order, except that a
//! removed entry's slot is reused by the next new name (the most recently
//! freed slot first). [`IngredientList`] keeps the same slots so its order
//! is the original's. `Clone` is the original's `Clone()`: a fresh list
//! with the entries re-added in order (no free slots).

/// Ingredient name → count.
#[derive(Debug, Default)]
pub struct IngredientList {
    /// The dictionary's entry slots; `None` for a freed one.
    slots: Vec<Option<(String, i32)>>,
    /// Freed slots, the most recently freed last.
    free: Vec<usize>,
}

impl Clone for IngredientList {
    /// `Clone()`.
    fn clone(&self) -> Self {
        let mut clone = Self::default();
        for (name, count) in self.entries() {
            clone.add(name, count);
        }
        clone
    }
}

impl PartialEq for IngredientList {
    fn eq(&self, other: &Self) -> bool {
        self.entries().eq(other.entries())
    }
}

impl IngredientList {
    /// The entries in the dictionary's enumeration order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, i32)> {
        self.slots
            .iter()
            .filter_map(|s| s.as_ref().map(|(n, c)| (n.as_str(), *c)))
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|(n, _)| n == name))
    }

    fn insert_new(&mut self, name: &str, count: i32) -> usize {
        let entry = Some((name.to_owned(), count));
        if let Some(at) = self.free.pop() {
            self.slots[at] = entry;
            at
        } else {
            self.slots.push(entry);
            self.slots.len() - 1
        }
    }

    fn remove_slot(&mut self, at: usize) {
        self.slots[at] = None;
        self.free.push(at);
    }

    fn change(&mut self, name: &str, delta: i32) {
        let at = match self.position(name) {
            Some(at) => {
                if let Some((_, c)) = self.slots[at].as_mut() {
                    *c = c.wrapping_add(delta);
                }
                at
            }
            None => self.insert_new(name, delta),
        };
        if self.slots[at].as_ref().is_some_and(|(_, c)| *c == 0) {
            self.remove_slot(at);
        }
    }

    /// `Add(ingredient, count)`.
    pub fn add(&mut self, ingredient: &str, count: i32) {
        self.change(ingredient, count);
    }

    /// `Remove(ingredient, count)`: may leave a negative count.
    pub fn remove(&mut self, ingredient: &str, count: i32) {
        self.change(ingredient, count.wrapping_neg());
    }

    /// `Contains`: present with a count above zero.
    #[must_use]
    pub fn contains(&self, ingredient: &str) -> bool {
        self.count_of(ingredient) > 0
    }

    /// `Count()`: the sum of the counts (not the number of names).
    #[must_use]
    pub fn count(&self) -> i32 {
        self.entries().fold(0i32, |n, (_, c)| n.wrapping_add(c))
    }

    /// `Count(ingredient)`: its count, 0 when absent.
    #[must_use]
    pub fn count_of(&self, ingredient: &str) -> i32 {
        self.position(ingredient)
            .and_then(|at| self.slots[at].as_ref().map(|(_, c)| *c))
            .unwrap_or(0)
    }

    /// `ingredients.Keys.Count`: the number of distinct names.
    #[must_use]
    pub fn key_count(&self) -> usize {
        self.entries().count()
    }

    /// `ContainsAllOf(list)`: at least as many of every name `list` holds.
    #[must_use]
    pub fn contains_all_of(&self, list: &IngredientList) -> bool {
        list.entries()
            .all(|(name, count)| self.count_of(name) >= count)
    }

    /// The names, in order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.entries().map(|(n, _)| n.to_owned()).collect()
    }

    /// `RemoveAll(key)`.
    pub fn remove_all(&mut self, key: &str) {
        let count = self.count_of(key);
        self.remove(key, count);
    }

    /// `Summary()`: `Name` or `Name x{n}` joined `, `.
    #[must_use]
    pub fn summary(&self) -> String {
        self.entries()
            .filter(|(_, c)| *c != 0)
            .map(|(n, c)| {
                if c == 1 {
                    n.to_owned()
                } else {
                    format!("{n} x{c}")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freed_slot_is_reused_by_the_next_new_name() {
        let mut list = IngredientList::default();
        list.add("A", 1);
        list.add("B", 2);
        list.add("C", 1);
        list.remove("A", 1);
        list.add("D", 3);
        assert_eq!(list.names(), ["D", "B", "C"]);
        assert_eq!(list.summary(), "D x3, B x2, C");
        // Clone compacts.
        let mut clone = list.clone();
        clone.remove("B", 2);
        clone.remove("C", 1);
        clone.add("E", 1);
        clone.add("F", 1);
        // The most recently freed slot (C's) first.
        assert_eq!(clone.names(), ["D", "F", "E"]);
    }

    #[test]
    fn count_is_the_sum_and_removing_an_absent_name_goes_negative() {
        let mut list = IngredientList::default();
        list.add("A", 2);
        list.remove("B", 3);
        assert_eq!(list.count(), -1);
        assert_eq!(list.key_count(), 2);
        assert!(!list.contains("B"));
        // Adding 0 of a new name leaves a freed slot behind.
        list.add("Z", 0);
        list.add("Q", 1);
        assert_eq!(list.names(), ["A", "B", "Q"]);
    }
}
