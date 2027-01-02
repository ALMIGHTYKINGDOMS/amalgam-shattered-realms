//! Starter trader prices and trade rules for the first town. The trader uses
//! real coins (`common.items.utility.coins`), sells what the overworld quests
//! ask for and buys the drops the player brings back.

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

/// One item the trader sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopItem {
    /// Command key for `/trader buy <key>`.
    pub key: &'static str,
    /// Real item asset id.
    pub item: &'static str,
    /// Display name shown in the shop page and chat.
    pub name: &'static str,
    /// Coin price for one item.
    pub price: u32,
    /// Minimum player level needed to buy this item (0 = no level gate).
    pub level_req: u32,
}

/// Everything the trader sells. Items cover what overworld quests ask for.
/// Exactly one entry is level gated: Cooked meat at level 3.
pub const SHOP: &[ShopItem] = &[
    ShopItem {
        key: "tool",
        item: TOOL_ITEM,
        name: TOOL_NAME,
        price: TOOL_PRICE,
        level_req: 0,
    },
    ShopItem {
        key: "food",
        item: FOOD_ITEM,
        name: FOOD_NAME,
        price: FOOD_PRICE,
        level_req: 0,
    },
    ShopItem {
        key: "apple",
        item: "common.items.food.apple",
        name: "Apple",
        price: 3,
        level_req: 0,
    },
    ShopItem {
        key: "log",
        item: "common.items.log.hardwood",
        name: "Hardwood log",
        price: 3,
        level_req: 0,
    },
    ShopItem {
        key: "twigs",
        item: "common.items.crafting_ing.twigs",
        name: "Twigs",
        price: 2,
        level_req: 0,
    },
    ShopItem {
        key: "stone",
        item: "common.items.crafting_ing.stones",
        name: "Stones",
        price: 2,
        level_req: 0,
    },
    ShopItem {
        key: "cotton",
        item: "common.items.crafting_ing.cotton_boll",
        name: "Cotton boll",
        price: 3,
        level_req: 0,
    },
    ShopItem {
        key: "leather",
        item: "common.items.crafting_ing.leather.leather_strips",
        name: "Leather strips",
        price: 6,
        level_req: 0,
    },
    ShopItem {
        key: "iron_ore",
        item: "common.items.mineral.ore.iron",
        name: "Iron ore",
        price: 5,
        level_req: 0,
    },
    ShopItem {
        key: "iron_ingot",
        item: "common.items.mineral.ingot.iron",
        name: "Iron ingot",
        price: 10,
        level_req: 0,
    },
    ShopItem {
        key: "potion",
        item: "common.items.consumable.potion_minor",
        name: "Minor potion",
        price: 12,
        level_req: 0,
    },
    ShopItem {
        key: "meat",
        item: "common.items.food.meat.beast_small_cooked",
        name: "Cooked meat",
        price: 8,
        level_req: 3,
    },
];

/// Find a shop entry by its command key.
pub fn shop_item(key: &str) -> Option<&'static ShopItem> {
    SHOP.iter().find(|entry| entry.key.eq_ignore_ascii_case(key))
}

/// Find a shop entry by its real item asset id.
pub fn shop_item_by_item(item_def_id: &str) -> Option<&'static ShopItem> {
    SHOP.iter().find(|entry| entry.item == item_def_id)
}

/// Clear line when a shop item is locked by player level.
pub fn level_locked_line(level: u32, name: &str) -> String {
    format!("You need level {level} to buy {name}.")
}

/// Items the trader buys from the player, with the coin price for each item.
/// This includes every drop and quest item the player may want to sell.
pub const JUNK: &[(&str, &str, u32)] = &[
    ("common.items.crafting_ing.twigs", "Twigs", 1),
    ("common.items.crafting_ing.stones", "Stones", 1),
    ("common.items.crafting_ing.rock", "Rock", 1),
    ("common.items.crafting_ing.hide.animal_hide", "Animal hide", 3),
    ("common.items.crafting_ing.leather.leather_strips", "Leather strips", 4),
    ("common.items.log.hardwood", "Hardwood log", 2),
    ("common.items.food.apple", "Apple", 1),
    ("common.items.crafting_ing.cotton_boll", "Cotton boll", 2),
    ("common.items.food.meat.fish_cooked", "Cooked fish", 3),
    ("common.items.food.meat.beast_small_cooked", "Cooked meat", 4),
    ("common.items.mineral.ore.iron", "Iron ore", 3),
    ("common.items.mineral.ingot.iron", "Iron ingot", 6),
    ("common.items.consumable.potion_minor", "Minor potion", 5),
    ("common.items.crafting_ing.animal_misc.crown_of_ash", "Crown of ash", 15),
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
    let mut lines = vec![format!(
        "Starter trader: {TOOL_PRICE} coins for a {TOOL_NAME}, {FOOD_PRICE} coins for {FOOD_NAME}, {REPAIR_PRICE} coins to repair a worn tool."
    )];
    let mut shop = String::from("Selling: ");
    for (index, item) in SHOP.iter().enumerate() {
        if index > 0 {
            shop.push_str(", ");
        }
        shop.push_str(&format!("{} {} coins", item.name, item.price));
        if item.level_req > 0 {
            shop.push_str(&format!(" (level {})", item.level_req));
        }
    }
    lines.push(shop + ".");
    let mut junk = String::from("Buying junk: ");
    for (index, (_, name, price)) in JUNK.iter().enumerate() {
        if index > 0 {
            junk.push_str(", ");
        }
        junk.push_str(&format!("{name} {price}"));
    }
    lines.push(junk + " coins each.");
    lines.push("Usage: /trader <prices|sell|buy <item_key>|repair>.".to_string());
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

    #[test]
    fn shop_keys_and_items_are_unique_and_priced() {
        let mut keys = std::collections::BTreeSet::new();
        let mut items = std::collections::BTreeSet::new();
        for entry in SHOP {
            assert!(keys.insert(entry.key), "duplicate shop key {}", entry.key);
            assert!(items.insert(entry.item), "duplicate shop item {}", entry.item);
            assert!(entry.price > 0);
            assert!(crate::comp::Item::new_from_asset(entry.item).is_ok(), "missing shop item {}", entry.item);
            if let Some(sell) = junk_price(entry.item) {
                assert!(entry.price > sell, "buy price of {} must be above sell price", entry.item);
            }
        }
        assert_eq!(shop_item("tool").map(|item| item.item), Some(TOOL_ITEM));
        assert_eq!(shop_item("food").map(|item| item.item), Some(FOOD_ITEM));
        assert!(shop_item("unknown").is_none());
        assert_eq!(
            level_locked_line(3, "Cooked meat"),
            "You need level 3 to buy Cooked meat."
        );
        assert_eq!(SHOP.iter().filter(|item| item.level_req > 0).count(), 1);
    }
}
