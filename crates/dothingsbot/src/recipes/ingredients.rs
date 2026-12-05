//! Slice B2: `Lib/Recipes/IngredientList.cs`, a multiset of ingredient
//! names (§4.3.2).
//!
//! Stub: the signatures slice A calls; the bodies are B2's.

/// Ingredient name → count.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IngredientList {
    /// The entries (the original's `Dictionary`, whose enumeration order
    /// matters for the summaries).
    pub ingredients: Vec<(String, i32)>,
}

impl IngredientList {
    /// `Add(ingredient, count)`.
    pub fn add(&mut self, ingredient: &str, count: i32) {
        let _ = (ingredient, count);
    }

    /// `Contains`.
    #[must_use]
    pub fn contains(&self, ingredient: &str) -> bool {
        let _ = ingredient;
        false
    }

    /// `Count()`: the number of distinct names.
    #[must_use]
    pub fn count(&self) -> usize {
        self.ingredients.len()
    }

    /// The names, in order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.ingredients.iter().map(|(n, _)| n.clone()).collect()
    }

    /// `RemoveAll(key)`.
    pub fn remove_all(&mut self, key: &str) {
        let _ = key;
    }

    /// `Summary()`: `Name` or `Name x{n}` joined `, `.
    #[must_use]
    pub fn summary(&self) -> String {
        String::new()
    }
}
