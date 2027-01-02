//! Starter trader prices and trade rules for the first town. The trader uses
//! real coins (`common.items.utility.coins`) and overworld junk, tools and food.

/// Distance to the first-town trader where the trade page opens.
pub const RANGE: f32 = crate::world_mode::TRADER_RANGE;

pub const COIN_ITEM: &str = "common.items.utility.coins";
pub const TOOL_ITEM: &str = "common.items.tool.pickaxe_steel";
pub const TOOL_NAME: &str = "Steel pickaxe";
pub const FOOD_ITEM: &str = "common.items.food.meat.fish_cooked";
pub const FOOD_NAME: &str = "Cooked fish";

/// Price to buy the starter tool.
pub const TOOL_PRICE: u32 = 18;
/// Price to buy one cooked food.
pub const FOOD_PRICE: u32 = 4;
/// Flat price to repair one worn tool fully.
pub const REPAIR_PRICE: u32 = 6;

/// Junk the trader buys, with the coin price for each item.
pub const JUNK: &[(&str, &str, u32)] = &[
    ("common.items.crafting_ing.twigs", "Twigs", 1),
    ("common.items.crafting_ing.stones", "Stones", 1),
    ("common.items.crafting_ing.rock", "Rock", 1),
    ("common.items.crafting_ing.hide.animal_hide", "Animal hide", 3),
    ("common.items.crafting_ing.leather.leather_strips", "Leather strips", 4),
];

/// Price for one junk item id. Unknown items cannot be sold.
pub fn junk_price(item_def_id: &str) -> Option<u32> {
    JUNK
        .iter()
        .find(|(id, _, _)| *id == item_def_id)
        .map(|(_, _, price)| *price)
}

/// Clear line when the player does not have enough coins.
pub fn cannot_afford_line(cost: u32, have: u32) -> String {
    format!("You need {cost} coins for that, but you have {have}.")
}

/// Price list shown in the trade page and by `/trader prices`.
pub fn price_lines() -> Vec<String> {
    let mut lines = vec![format!("Starter trader ({TOOL_PRICE} coins for a {TOOL_NAME}, {FOOD_PRICE} coins for {FOOD_NAME}, {REPAIR_PRICE} coins to repair a worn tool).")];
    let mut junk = String::from("Buying junk: ");
    for (index, (_, name, price)) in JUNK.iter().enumerate() {
        if index > 0 {
            junk.push_str(", ");
        }
        junk.push_str(&format!("{name} {price}"));
    }
    lines.push(junk + " coins each.");
    lines
}

/// The starter trader's entity config asset.
pub const TRADER_ENTITY_CONFIG: &str = "common.entity.village.merchant";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_prices_are_sane() {
        assert_eq!(junk_price("common.items.crafting_ing.twigs"), Some(1));
        assert_eq!(junk_price("common.items.tool.pickaxe_steel"), None);
        assert!(TOOL_PRICE > REPAIR_PRICE);
    }

    #[test]
    fn cannot_afford_line_is_clear() {
        assert_eq!(
            cannot_afford_line(18, 3),
            "You need 18 coins for that, but you have 3."
        );
    }
}
