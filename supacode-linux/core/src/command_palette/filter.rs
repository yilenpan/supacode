use super::{CommandPaletteItem, Kind};
use std::collections::HashMap;

/// Filters + ranks palette items for a query.
/// Port of `CommandPaletteFeature.filterItems(items:query:recencyByID:now:)`.
/// `recency` maps item id -> last-used unix timestamp; `now` is the current unix time.
pub fn filter_items(
    items: &[CommandPaletteItem],
    query: &str,
    recency: &HashMap<String, f64>,
    now: f64,
) -> Vec<CommandPaletteItem> {
    let _ = (items, query, recency, now);
    todo!("implement to satisfy the tests below; see CommandPaletteFeature.filterItems")
}
