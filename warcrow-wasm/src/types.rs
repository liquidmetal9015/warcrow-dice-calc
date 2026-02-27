use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Aggregate {
    pub hits: u8,
    pub blocks: u8,
    pub specials: u8,
    pub hollow_hits: u8,
    pub hollow_blocks: u8,
    pub hollow_specials: u8,
}

impl Aggregate {
    pub fn new() -> Self {
        Self::default()
    }
}

// Represent symbols like HIT, HOLLOW_HIT as strings from JS, but inside Rust
// it's easier to just track their counts directly on faces to avoid string matching in hot loops.
// JS: type SymbolKey = 'HIT' | 'HOLLOW_HIT' | 'BLOCK' | 'HOLLOW_BLOCK' | 'SPECIAL' | 'HOLLOW_SPECIAL';
// In Rust, a single Face can be represented directly as its pre-computed Aggregate.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(transparent)]
pub struct FaceOriginal(pub Vec<String>);

#[derive(Clone, Copy, Debug)]
pub struct Face(pub Aggregate);

impl Face {
    pub fn from_strings(strings: &[String]) -> Self {
        let mut agg = Aggregate::default();
        for sym in strings {
            match sym.as_str() {
                "HIT" => agg.hits += 1,
                "BLOCK" => agg.blocks += 1,
                "SPECIAL" => agg.specials += 1,
                "HOLLOW_HIT" => agg.hollow_hits += 1,
                "HOLLOW_BLOCK" => agg.hollow_blocks += 1,
                "HOLLOW_SPECIAL" => agg.hollow_specials += 1,
                _ => {}
            }
        }
        Self(agg)
    }
}

pub type Pool = HashMap<String, u8>;
pub type FacesByColorOriginal = HashMap<String, Vec<Vec<String>>>;

pub struct FacesByColor {
    pub map: HashMap<String, Vec<Face>>,
}

impl FacesByColor {
    pub fn from_original(orig: &FacesByColorOriginal) -> Self {
        let mut map = HashMap::new();
        for (color, faces) in orig {
            let parsed_faces: Vec<Face> = faces.iter().map(|f| Face::from_strings(f)).collect();
            map.insert(color.clone(), parsed_faces);
        }
        Self { map }
    }
}

// Reroll Types
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RerollCondition {
    pub r#type: String, // "BelowExpected" | "MinSymbol" | "NoSymbol"
    pub symbol: String, // "hits" | "blocks" | "specials" | etc
    pub threshold: Option<u8>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RepeatRollConfig {
    pub enabled: bool,
    pub condition: RerollCondition,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RepeatDiceConfig {
    pub enabled: bool,
    pub max_dice_to_reroll: u8,
    pub priority_mode: String, // "hits" | "blocks" | "specials"
    pub count_hollow_as_filled: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RerollStats {
    pub full_rerolls_occurred: u32,
    pub dice_rerolled_count: u32,
    pub total_rolls: u32,
}

#[derive(Clone, Debug)]
pub struct DieRoll {
    pub color: String,
    pub face_index: usize,
    pub symbols: Aggregate,
}

#[derive(Clone, Debug)]
pub struct RerollValueWeights {
    pub hits: f32,
    pub blocks: f32,
    pub specials: f32,
    pub hollow_hits: f32,
    pub hollow_blocks: f32,
    pub hollow_specials: f32,
}
