//! Round 8 player home. One claim per player. A claim block starts the claim.
//! Build and break rights apply inside the claim only. A chest in the claim
//! opens for the owner and friends only. The owner sets a name sign.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Horizontal half size of a home claim around the claim block.
pub const HOME_CLAIM_RADIUS: i32 = 16;
/// Vertical half height of a home claim around the claim block.
pub const HOME_CLAIM_HEIGHT: i32 = 16;
/// Claim block craft cost in existing world items.
pub const CLAIM_BLOCK_COST: [(&str, u32); 2] = [
    ("common.items.blocks.stone", 8),
    ("common.items.blocks.wood", 4),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NameSign {
    pub text: String,
    pub pos: [i32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HomeChest {
    pub pos: [i32; 3],
    pub items: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HomeClaim {
    pub owner: String,
    pub name: String,
    pub center: [i32; 3],
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub friends: HashSet<String>,
    pub chests: Vec<HomeChest>,
    pub sign: NameSign,
    pub claim_block: [i32; 3],
}

impl HomeClaim {
    pub fn contains(&self, pos: [i32; 3]) -> bool {
        (0..3).all(|axis| pos[axis] >= self.min[axis] && pos[axis] <= self.max[axis])
    }

    pub fn is_owner(&self, actor: &str) -> bool {
        self.owner == actor
    }

    pub fn is_friend(&self, actor: &str) -> bool {
        self.friends.contains(actor)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeError {
    AlreadyOwnsHome,
    NoHome,
    OutsideClaim,
    NotAllowed,
    NotEnoughItems,
    ClaimBlockInUse,
    ChestNotFound,
    ChestAlreadyHere,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PlayerHomeManager {
    claims: HashMap<String, HomeClaim>,
    claim_blocks: HashMap<[i32; 3], String>,
}

impl PlayerHomeManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn claim_count(&self) -> usize {
        self.claims.len()
    }

    pub fn claim_of(&self, player: &str) -> Option<&HomeClaim> {
        self.claims.get(player)
    }

    pub fn claim_at(&self, pos: [i32; 3]) -> Option<&HomeClaim> {
        self.claims
            .values()
            .find(|claim| claim.contains(pos))
    }

    /// Put down a claim block. A player can have one claim only. The claim
    /// area is a box around the claim block.
    pub fn place_claim_block(
        &mut self,
        owner: &str,
        name: &str,
        pos: [i32; 3],
        stock: &mut BTreeMap<String, u32>,
    ) -> Result<&HomeClaim, HomeError> {
        if self.claims.contains_key(owner) {
            return Err(HomeError::AlreadyOwnsHome);
        }
        if self.claim_blocks.contains_key(&pos) {
            return Err(HomeError::ClaimBlockInUse);
        }
        for (item, amount) in CLAIM_BLOCK_COST {
            if stock.get(item).copied().unwrap_or(0) < amount {
                return Err(HomeError::NotEnoughItems);
            }
        }
        for (item, amount) in CLAIM_BLOCK_COST {
            let left = stock.get(item).copied().unwrap_or(0) - amount;
            if left == 0 {
                stock.remove(item);
            } else {
                stock.insert(item.to_owned(), left);
            }
        }
        let min = [
            pos[0] - HOME_CLAIM_RADIUS,
            pos[1] - HOME_CLAIM_RADIUS,
            pos[2] - HOME_CLAIM_HEIGHT,
        ];
        let max = [
            pos[0] + HOME_CLAIM_RADIUS,
            pos[1] + HOME_CLAIM_RADIUS,
            pos[2] + HOME_CLAIM_HEIGHT,
        ];
        let claim = HomeClaim {
            owner: owner.to_owned(),
            name: name.to_owned(),
            center: pos,
            min,
            max,
            friends: HashSet::new(),
            chests: Vec::new(),
            sign: NameSign {
                text: name.to_owned(),
                pos: [pos[0], pos[1], pos[2] + 1],
            },
            claim_block: pos,
        };
        self.claim_blocks.insert(pos, owner.to_owned());
        self.claims.insert(owner.to_owned(), claim);
        Ok(self.claims.get(owner).expect("just inserted"))
    }

    /// Build and break rights apply inside the owner's claim only. The owner
    /// and the owner's friends may change blocks inside the claim. Nothing can
    /// be changed outside the claim, and strangers cannot change it inside.
    pub fn can_build_or_break(&self, actor: &str, pos: [i32; 3]) -> bool {
        let Some(claim) = self.claim_at(pos) else {
            return false;
        };
        (claim.is_owner(actor) || claim.is_friend(actor)) && claim.contains(pos)
    }

    pub fn add_friend(&mut self, owner: &str, friend: &str) -> Result<(), HomeError> {
        let claim = self.claims.get_mut(owner).ok_or(HomeError::NoHome)?;
        claim.friends.insert(friend.to_owned());
        Ok(())
    }

    pub fn remove_friend(&mut self, owner: &str, friend: &str) -> Result<(), HomeError> {
        let claim = self.claims.get_mut(owner).ok_or(HomeError::NoHome)?;
        claim.friends.remove(friend);
        Ok(())
    }

    /// Place a chest inside the claim. Only the owner or a friend may do it.
    pub fn place_chest(
        &mut self,
        actor: &str,
        pos: [i32; 3],
    ) -> Result<(), HomeError> {
        let owner = self
            .claim_at(pos)
            .map(|claim| claim.owner.clone())
            .ok_or(HomeError::OutsideClaim)?;
        if !self.can_build_or_break(actor, pos) && actor != owner {
            return Err(HomeError::NotAllowed);
        }
        let claim = self.claims.get_mut(&owner).ok_or(HomeError::NoHome)?;
        if claim.chests.iter().any(|chest| chest.pos == pos) {
            return Err(HomeError::ChestAlreadyHere);
        }
        claim.chests.push(HomeChest {
            pos,
            items: BTreeMap::new(),
        });
        Ok(())
    }

    /// A chest inside a claim opens for the owner and the owner's friends only.
    pub fn chest(&self, actor: &str, pos: [i32; 3]) -> Result<&HomeChest, HomeError> {
        let claim = self.claim_at(pos).ok_or(HomeError::ChestNotFound)?;
        if !(claim.is_owner(actor) || claim.is_friend(actor)) {
            return Err(HomeError::NotAllowed);
        }
        claim
            .chests
            .iter()
            .find(|chest| chest.pos == pos)
            .ok_or(HomeError::ChestNotFound)
    }

    /// Put an item in a home chest. Same access rule as opening it.
    pub fn store_in_chest(
        &mut self,
        actor: &str,
        pos: [i32; 3],
        item: &str,
        amount: u32,
    ) -> Result<(), HomeError> {
        let owner = self
            .claim_at(pos)
            .map(|claim| claim.owner.clone())
            .ok_or(HomeError::ChestNotFound)?;
        let claim = self.claims.get_mut(&owner).ok_or(HomeError::NoHome)?;
        if !(claim.is_owner(actor) || claim.is_friend(actor)) {
            return Err(HomeError::NotAllowed);
        }
        let chest = claim
            .chests
            .iter_mut()
            .find(|chest| chest.pos == pos)
            .ok_or(HomeError::ChestNotFound)?;
        *chest.items.entry(item.to_owned()).or_insert(0) += amount;
        Ok(())
    }

    /// Set the text on the home name sign. Only the owner can change it.
    pub fn set_sign(&mut self, actor: &str, text: &str) -> Result<NameSign, HomeError> {
        let claim = self.claims.get_mut(actor).ok_or(HomeError::NotAllowed)?;
        if !claim.is_owner(actor) {
            return Err(HomeError::NotAllowed);
        }
        claim.sign.text = text.to_owned();
        Ok(claim.sign.clone())
    }

    /// Break the claim block. Only the owner can do this, and it frees the
    /// player to place a new claim later.
    pub fn break_claim_block(&mut self, actor: &str, pos: [i32; 3]) -> Result<(), HomeError> {
        let owner = self
            .claim_blocks
            .get(&pos)
            .cloned()
            .ok_or(HomeError::NoHome)?;
        if owner != actor {
            return Err(HomeError::NotAllowed);
        }
        self.claim_blocks.remove(&pos);
        self.claims.remove(actor);
        Ok(())
    }
}
