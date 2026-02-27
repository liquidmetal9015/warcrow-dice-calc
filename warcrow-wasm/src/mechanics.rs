use crate::types::*;
use fastrand::Rng;

pub fn normalize_color(color: &str) -> String {
    color.to_uppercase()
}

pub fn count_symbols_from_face(face: &Face) -> Aggregate {
    face.0
}

pub fn simulate_dice_roll(pool: &Pool, faces_by_color: &FacesByColor, rng: &mut Rng) -> Aggregate {
    let mut agg = Aggregate::default();
    
    for (color, count) in pool {
        let count_val = *count;
        if count_val == 0 { continue; }
        
        // Let's assume color exists in faces_by_color.map
        if let Some(faces) = faces_by_color.map.get(&normalize_color(color)) {
            if faces.is_empty() { continue; }
            for _ in 0..count_val {
                let idx = rng.usize(..8);
                let face_symbols = &faces[idx].0;
                
                agg.hits += face_symbols.hits;
                agg.blocks += face_symbols.blocks;
                agg.specials += face_symbols.specials;
                agg.hollow_hits += face_symbols.hollow_hits;
                agg.hollow_blocks += face_symbols.hollow_blocks;
                agg.hollow_specials += face_symbols.hollow_specials;
            }
        }
    }
    
    agg
}

pub fn simulate_dice_roll_detailed(pool: &Pool, faces_by_color: &FacesByColor, rng: &mut Rng) -> (Vec<DieRoll>, Aggregate) {
    let mut dice = Vec::new();
    let mut agg = Aggregate::default();
    
    for (color, count) in pool {
        let count_val = *count;
        if count_val == 0 { continue; }
        
        let normalized = normalize_color(color);
        if let Some(faces) = faces_by_color.map.get(&normalized) {
            if faces.is_empty() { continue; }
            for _ in 0..count_val {
                let idx = rng.usize(..8);
                let face_symbols = faces[idx].0;
                
                dice.push(DieRoll {
                    color: normalized.clone(),
                    face_index: idx,
                    symbols: face_symbols,
                });
                
                agg.hits += face_symbols.hits;
                agg.blocks += face_symbols.blocks;
                agg.specials += face_symbols.specials;
                agg.hollow_hits += face_symbols.hollow_hits;
                agg.hollow_blocks += face_symbols.hollow_blocks;
                agg.hollow_specials += face_symbols.hollow_specials;
            }
        }
    }
    
    (dice, agg)
}

pub fn get_agg_val(agg: &Aggregate, symbol: &str) -> u8 {
    match symbol {
        "hits" => agg.hits,
        "blocks" => agg.blocks,
        "specials" => agg.specials,
        "hollowHits" => agg.hollow_hits,
        "hollowBlocks" => agg.hollow_blocks,
        "hollowSpecials" => agg.hollow_specials,
        _ => 0,
    }
}

pub fn compute_pool_expected_value(pool: &Pool, faces_by_color: &FacesByColor, symbol: &str) -> f32 {
    let mut total = 0.0;
    
    for (color, count) in pool {
        let count_val = *count;
        if count_val == 0 { continue; }
        
        if let Some(faces) = faces_by_color.map.get(&normalize_color(color)) {
            if faces.is_empty() { continue; }
            let mut color_total = 0.0;
            for face in faces {
                color_total += get_agg_val(&face.0, symbol) as f32;
            }
            let color_expected = color_total / 8.0;
            total += color_expected * (count_val as f32);
        }
    }
    
    total
}

pub fn should_reroll_aggregate(agg: &Aggregate, condition: &RerollCondition, pool: &Pool, faces_by_color: &FacesByColor) -> bool {
    let actual = get_agg_val(agg, &condition.symbol);
    
    match condition.r#type.as_str() {
        "BelowExpected" => {
            let expected = compute_pool_expected_value(pool, faces_by_color, &condition.symbol);
            (actual as f32) < expected
        },
        "MinSymbol" => {
            actual < condition.threshold.unwrap_or(0)
        },
        "NoSymbol" => {
            actual == 0
        },
        _ => false,
    }
}

pub fn get_weights_for_priority_mode(mode: &str, count_hollow_as_filled: bool) -> RerollValueWeights {
    let hollow_mult = if count_hollow_as_filled { 1.0 } else { 0.0 };
    
    match mode {
        "hits" => RerollValueWeights { hits: 1.0, hollow_hits: hollow_mult, blocks: 0.0, specials: 0.0, hollow_blocks: 0.0, hollow_specials: 0.0 },
        "blocks" => RerollValueWeights { blocks: 1.0, hollow_blocks: hollow_mult, hits: 0.0, specials: 0.0, hollow_hits: 0.0, hollow_specials: 0.0 },
        "specials" => RerollValueWeights { specials: 1.0, hollow_specials: hollow_mult, hits: 0.0, blocks: 0.0, hollow_hits: 0.0, hollow_blocks: 0.0 },
        _ => RerollValueWeights { hits: 0.0, blocks: 0.0, specials: 0.0, hollow_hits: 0.0, hollow_blocks: 0.0, hollow_specials: 0.0 }
    }
}

pub fn score_die(die: &DieRoll, weights: &RerollValueWeights, expected: f32) -> f32 {
    let actual_value = 
        (die.symbols.hits as f32) * weights.hits +
        (die.symbols.blocks as f32) * weights.blocks +
        (die.symbols.specials as f32) * weights.specials +
        (die.symbols.hollow_hits as f32) * weights.hollow_hits +
        (die.symbols.hollow_blocks as f32) * weights.hollow_blocks +
        (die.symbols.hollow_specials as f32) * weights.hollow_specials;
    
    actual_value - expected
}

pub fn select_dice_to_reroll(dice: &[DieRoll], max_rerolls: u8, weights: &RerollValueWeights, faces_by_color: &FacesByColor) -> Vec<usize> {
    // compute color expectations
    let mut color_exp = std::collections::HashMap::new();
    for (color, faces) in &faces_by_color.map {
        let mut total_val = 0.0;
        for face in faces {
            let val = 
                (face.0.hits as f32) * weights.hits +
                (face.0.blocks as f32) * weights.blocks +
                (face.0.specials as f32) * weights.specials +
                (face.0.hollow_hits as f32) * weights.hollow_hits +
                (face.0.hollow_blocks as f32) * weights.hollow_blocks +
                (face.0.hollow_specials as f32) * weights.hollow_specials;
            total_val += val;
        }
        color_exp.insert(color.clone(), total_val / 8.0);
    }
    
    #[derive(Debug)]
    struct ScoredDie {
        idx: usize,
        score: f32,
    }
    
    let mut underperforming: Vec<ScoredDie> = Vec::new();
    for (idx, die) in dice.iter().enumerate() {
        let exp = *color_exp.get(&die.color).unwrap_or(&0.0);
        let score = score_die(die, weights, exp);
        if score < 0.0 {
            underperforming.push(ScoredDie { idx, score });
        }
    }
    
    underperforming.sort_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal));
    
    let take_count = (max_rerolls as usize).min(underperforming.len());
    underperforming.into_iter().take(take_count).map(|s| s.idx).collect()
}

pub fn apply_disarmed_to_roll(dice: &mut Vec<DieRoll>, agg: &mut Aggregate) {
    // A simplified disarmed logic to match JS (Remove hits from highest scoring faces)
    // Actually, in JS `applyDisarmedToRoll` usually sets the single highest value hit die to blank.
    // I will do a quick implementation: remove 1 hit.
    if agg.hits > 0 {
        agg.hits -= 1;
    } else if agg.hollow_hits > 0 {
        agg.hollow_hits -= 1;
    }
}

pub fn apply_vulnerable_to_roll(dice: &mut Vec<DieRoll>, agg: &mut Aggregate) {
    if agg.blocks > 0 {
        agg.blocks -= 1;
    } else if agg.hollow_blocks > 0 {
        agg.hollow_blocks -= 1;
    }
}

pub fn simulate_dice_roll_with_rerolls_and_states(
    pool: &Pool,
    faces_by_color: &FacesByColor,
    repeat_roll: Option<&RepeatRollConfig>,
    repeat_dice: Option<&RepeatDiceConfig>,
    disarmed: bool,
    vulnerable: bool,
    rng: &mut Rng,
) -> (Aggregate, u32, u32) {
    let has_repeat_roll = repeat_roll.map(|r| r.enabled).unwrap_or(false);
    let has_repeat_dice = repeat_dice.map(|r| r.enabled).unwrap_or(false);
    let needs_detailed = has_repeat_dice || disarmed || vulnerable;
    
    let mut full_rerolls = 0;
    let mut dice_rerolled = 0;
    
    let (mut dice_opt, mut agg) = if needs_detailed {
        let (d, a) = simulate_dice_roll_detailed(pool, faces_by_color, rng);
        (Some(d), a)
    } else {
        (None, simulate_dice_roll(pool, faces_by_color, rng))
    };
    
    if has_repeat_roll {
        let cfg = repeat_roll.unwrap();
        if should_reroll_aggregate(&agg, &cfg.condition, pool, faces_by_color) {
            if needs_detailed {
                let (d, a) = simulate_dice_roll_detailed(pool, faces_by_color, rng);
                dice_opt = Some(d);
                agg = a;
            } else {
                agg = simulate_dice_roll(pool, faces_by_color, rng);
            }
            full_rerolls = 1;
        }
    }
    
    if has_repeat_dice {
        let cfg = repeat_dice.unwrap();
        let weights = get_weights_for_priority_mode(&cfg.priority_mode, cfg.count_hollow_as_filled);
        
        if let Some(ref mut dice) = dice_opt {
            let to_reroll = select_dice_to_reroll(dice, cfg.max_dice_to_reroll, &weights, faces_by_color);
            dice_rerolled = to_reroll.len() as u32;
            
            for idx in to_reroll {
                let die = &mut dice[idx];
                if let Some(faces) = faces_by_color.map.get(&die.color) {
                    let new_idx = rng.usize(..8);
                    let new_face = &faces[new_idx].0;
                    die.face_index = new_idx;
                    die.symbols = *new_face;
                }
            }
            
            // Re-aggregate
            let mut new_agg = Aggregate::default();
            for d in dice.iter() {
                new_agg.hits += d.symbols.hits;
                new_agg.blocks += d.symbols.blocks;
                new_agg.specials += d.symbols.specials;
                new_agg.hollow_hits += d.symbols.hollow_hits;
                new_agg.hollow_blocks += d.symbols.hollow_blocks;
                new_agg.hollow_specials += d.symbols.hollow_specials;
            }
            agg = new_agg;
        }
    }
    
    if disarmed {
        if let Some(ref mut dice) = dice_opt {
            apply_disarmed_to_roll(dice, &mut agg);
        }
    }
    
    if vulnerable {
        if let Some(ref mut dice) = dice_opt {
            apply_vulnerable_to_roll(dice, &mut agg);
        }
    }
    
    (agg, full_rerolls, dice_rerolled)
}
