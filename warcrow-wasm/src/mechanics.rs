use crate::types::*;
use fastrand::Rng;
use std::collections::HashMap;

pub fn normalize_color(color: &str) -> String {
    color.to_uppercase()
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
    for (color, &count) in pool {
        if count == 0 { continue; }
        if let Some(faces) = faces_by_color.map.get(&normalize_color(color)) {
            if faces.is_empty() { continue; }
            let mut color_total = 0.0;
            for face in faces {
                color_total += get_agg_val(&face.0, symbol) as f32;
            }
            total += (color_total / 8.0) * (count as f32);
        }
    }
    total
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

pub fn score_symbols(sym: &Aggregate, weights: &RerollValueWeights) -> f32 {
    (sym.hits as f32) * weights.hits +
    (sym.blocks as f32) * weights.blocks +
    (sym.specials as f32) * weights.specials +
    (sym.hollow_hits as f32) * weights.hollow_hits +
    (sym.hollow_blocks as f32) * weights.hollow_blocks +
    (sym.hollow_specials as f32) * weights.hollow_specials
}


pub struct CompiledDieGroup<'a> {
    pub color: &'a String,
    pub faces: &'a Vec<Face>,
    pub count: u8,
}

pub struct CompiledPool<'a> {
    pub groups: Vec<CompiledDieGroup<'a>>,
}

impl<'a> CompiledPool<'a> {
    pub fn new(pool: &Pool, faces_by_color: &'a FacesByColor) -> Self {
        let mut groups = Vec::new();
        for (color, &count) in pool {
            if count == 0 { continue; }
            let norm = normalize_color(color);
            if let Some((color_key, faces)) = faces_by_color.map.get_key_value(&norm) {
                if !faces.is_empty() {
                    groups.push(CompiledDieGroup {
                        color: color_key,
                        faces,
                        count,
                    });
                }
            }
        }
        Self { groups }
    }
}

pub struct CompiledContext<'a> {
    pub pool: CompiledPool<'a>,
    pub repeat_roll: Option<&'a RepeatRollConfig>,
    pub repeat_dice: Option<&'a RepeatDiceConfig>,
    pub disarmed: bool,
    pub vulnerable: bool,
    
    // Precomputed
    pub expected_roll_value: f32,
    pub repeat_dice_weights: Option<RerollValueWeights>,
    pub repeat_dice_color_exp: HashMap<&'a String, f32>,
    pub needs_detailed: bool,
}

impl<'a> CompiledContext<'a> {
    pub fn new(
        pool: &Pool,
        faces_by_color: &'a FacesByColor,
        repeat_roll: Option<&'a RepeatRollConfig>,
        repeat_dice: Option<&'a RepeatDiceConfig>,
        disarmed: bool,
        vulnerable: bool,
    ) -> Self {
        let mut expected_roll_value = 0.0;
        if let Some(rr) = repeat_roll {
            if rr.enabled && rr.condition.r#type == "BelowExpected" {
                expected_roll_value = compute_pool_expected_value(pool, faces_by_color, &rr.condition.symbol);
            }
        }
        
        let mut repeat_dice_weights = None;
        let mut repeat_dice_color_exp = HashMap::new();
        if let Some(cfg) = repeat_dice {
            if cfg.enabled {
                let weights = get_weights_for_priority_mode(&cfg.priority_mode, cfg.count_hollow_as_filled);
                for (color, faces) in &faces_by_color.map {
                    let mut total_val = 0.0;
                    for face in faces {
                        total_val += score_symbols(&face.0, &weights);
                    }
                    repeat_dice_color_exp.insert(color, total_val / 8.0);
                }
                repeat_dice_weights = Some(weights);
            }
        }
        
        let needs_detailed = repeat_dice.map_or(false, |r| r.enabled) || disarmed || vulnerable;

        Self {
            pool: CompiledPool::new(pool, faces_by_color),
            repeat_roll,
            repeat_dice,
            disarmed,
            vulnerable,
            expected_roll_value,
            repeat_dice_weights,
            repeat_dice_color_exp,
            needs_detailed,
        }
    }
}

pub struct DieRoll<'a> {
    pub color: &'a String,
    pub faces: &'a Vec<Face>,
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

pub fn simulate_dice_roll(ctx: &CompiledContext, rng: &mut Rng) -> Aggregate {
    let mut agg = Aggregate::default();
    for g in &ctx.pool.groups {
        for _ in 0..g.count {
            let idx = rng.usize(..8);
            let face_symbols = &g.faces[idx].0;
            agg.hits += face_symbols.hits;
            agg.blocks += face_symbols.blocks;
            agg.specials += face_symbols.specials;
            agg.hollow_hits += face_symbols.hollow_hits;
            agg.hollow_blocks += face_symbols.hollow_blocks;
            agg.hollow_specials += face_symbols.hollow_specials;
        }
    }
    agg
}

pub fn simulate_dice_roll_detailed<'a>(ctx: &'a CompiledContext, rng: &mut Rng) -> (Vec<DieRoll<'a>>, Aggregate) {
    let mut dice = Vec::new();
    let mut agg = Aggregate::default();
    
    for g in &ctx.pool.groups {
        for _ in 0..g.count {
            let idx = rng.usize(..8);
            let face_symbols = g.faces[idx].0;
            
            dice.push(DieRoll {
                color: g.color,
                faces: g.faces,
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
    
    (dice, agg)
}

pub fn should_reroll_aggregate(agg: &Aggregate, ctx: &CompiledContext) -> bool {
    let rr = match ctx.repeat_roll {
        Some(c) if c.enabled => c,
        _ => return false,
    };
    
    let actual = get_agg_val(agg, &rr.condition.symbol);
    
    match rr.condition.r#type.as_str() {
        "BelowExpected" => (actual as f32) < ctx.expected_roll_value,
        "MinSymbol" => actual < rr.condition.threshold.unwrap_or(0),
        "NoSymbol" => actual == 0,
        _ => false,
    }
}

pub fn select_dice_to_reroll(dice: &[DieRoll], ctx: &CompiledContext) -> Vec<usize> {
    let cfg = match ctx.repeat_dice {
        Some(c) if c.enabled => c,
        _ => return Vec::new(),
    };
    
    let weights = ctx.repeat_dice_weights.as_ref().unwrap();
    
    #[derive(Debug)]
    struct ScoredDie {
        idx: usize,
        score: f32,
    }
    
    let mut underperforming: Vec<ScoredDie> = Vec::new();
    for (idx, die) in dice.iter().enumerate() {
        let exp = *ctx.repeat_dice_color_exp.get(die.color).unwrap_or(&0.0);
        let score = score_symbols(&die.symbols, weights) - exp;
        if score < 0.0 {
            underperforming.push(ScoredDie { idx, score });
        }
    }
    
    underperforming.sort_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal));
    
    let take_count = (cfg.max_dice_to_reroll as usize).min(underperforming.len());
    underperforming.into_iter().take(take_count).map(|s| s.idx).collect()
}

pub fn apply_disarmed_to_roll(dice: &mut Vec<DieRoll>, agg: &mut Aggregate) {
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

pub fn execute_compiled_roll<'a>(
    ctx: &'a CompiledContext<'a>,
    rng: &mut Rng,
) -> (Aggregate, u32, u32) {
    let mut full_rerolls = 0;
    let mut dice_rerolled = 0;
    
    let (mut dice_opt, mut agg) = if ctx.needs_detailed {
        let (d, a) = simulate_dice_roll_detailed(ctx, rng);
        (Some(d), a)
    } else {
        (None, simulate_dice_roll(ctx, rng))
    };
    
    if ctx.repeat_roll.is_some() && should_reroll_aggregate(&agg, ctx) {
        if ctx.needs_detailed {
            let (d, a) = simulate_dice_roll_detailed(ctx, rng);
            dice_opt = Some(d);
            agg = a;
        } else {
            agg = simulate_dice_roll(ctx, rng);
        }
        full_rerolls = 1;
    }
    
    if ctx.repeat_dice.is_some() {
        if let Some(ref mut dice) = dice_opt {
            let to_reroll = select_dice_to_reroll(dice, ctx);
            dice_rerolled = to_reroll.len() as u32;
            
            for idx in to_reroll {
                let die = &mut dice[idx];
                let new_idx = rng.usize(..8);
                let new_face = &die.faces[new_idx].0;
                die.face_index = new_idx;
                die.symbols = *new_face;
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
    
    if ctx.disarmed {
        if let Some(ref mut dice) = dice_opt {
            apply_disarmed_to_roll(dice, &mut agg);
        }
    }
    
    if ctx.vulnerable {
        if let Some(ref mut dice) = dice_opt {
            apply_vulnerable_to_roll(dice, &mut agg);
        }
    }
    
    (agg, full_rerolls, dice_rerolled)
}
