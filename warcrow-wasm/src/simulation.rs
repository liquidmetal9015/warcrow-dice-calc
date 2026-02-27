use crate::types::*;
use crate::mechanics::*;
use fastrand::Rng;
use serde::{Deserialize, Serialize};
use serde_wasm_bindgen;
use js_sys;
use std::collections::{BTreeMap, HashMap};
use wasm_bindgen::prelude::*;

// We use Vec instead of BTreeMap to securely pass flat arrays cross-boundary to eliminate Wasm serialization latency.
// An exported Rust Vec<f64> natively maps to JS Arrays containing floats, satisfying `Record<number, number>`.
pub type Distribution = Vec<f64>;
// Map of hit count -> map of special count -> percent
pub type JointDistribution = Vec<Vec<f64>>;

type DistTracker = HashMap<u8, u32>;
type JointTracker = HashMap<u8, HashMap<u8, u32>>;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisExpected {
    pub hits: f64,
    pub blocks: f64,
    pub specials: f64,
    pub hollow_hits: f64,
    pub hollow_blocks: f64,
    pub hollow_specials: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisStd {
    pub hits: f64,
    pub blocks: f64,
    pub specials: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct MonteCarloResults {
    pub hits: Distribution,
    pub blocks: Distribution,
    pub specials: Distribution,
    pub hollow_hits: Distribution,
    pub hollow_blocks: Distribution,
    pub hollow_specials: Distribution,
    pub total_hits: Distribution,
    pub total_blocks: Distribution,
    pub total_specials: Distribution,
    
    pub joint_hits_specials_filled: JointDistribution,
    pub joint_blocks_specials_filled: JointDistribution,
    pub joint_hits_specials_hollow: JointDistribution,
    pub joint_blocks_specials_hollow: JointDistribution,
    pub joint_hits_specials_total: JointDistribution,
    pub joint_blocks_specials_total: JointDistribution,
    
    pub expected: AnalysisExpected,
    pub std: AnalysisStd,
    pub timestamp: String,
    
    pub reroll_stats: Option<RerollStats>,
}

fn inc_dist(dist: &mut DistTracker, key: u8) {
    *dist.entry(key).or_insert(0) += 1;
}

fn inc_joint(joint: &mut JointTracker, k1: u8, k2: u8) {
    let inner = joint.entry(k1).or_insert_with(HashMap::new);
    *inner.entry(k2).or_insert(0) += 1;
}

fn finalize_dist(tracker: &DistTracker, total: f64) -> Distribution {
    let max_k = tracker.keys().max().copied().unwrap_or(0) as usize;
    let mut dist = vec![0.0; max_k + 1];
    for (&k, &v) in tracker {
        dist[k as usize] = (v as f64 / total) * 100.0;
    }
    dist
}

fn finalize_joint(tracker: &JointTracker, total: f64) -> JointDistribution {
    let max_k1 = tracker.keys().max().copied().unwrap_or(0) as usize;
    let mut max_k2 = 0;
    for inner in tracker.values() {
        if let Some(&m) = inner.keys().max() {
            if (m as usize) > max_k2 { max_k2 = m as usize; }
        }
    }
    
    let mut joint = vec![vec![0.0; max_k2 + 1]; max_k1 + 1];
    for (&k1, inner) in tracker {
        for (&k2, &v) in inner {
            joint[k1 as usize][k2 as usize] = (v as f64 / total) * 100.0;
        }
    }
    joint
}

#[derive(Default)]
struct AnalysisTrackers {
    hits: DistTracker,
    blocks: DistTracker,
    specials: DistTracker,
    hollow_hits: DistTracker,
    hollow_blocks: DistTracker,
    hollow_specials: DistTracker,
    total_hits: DistTracker,
    total_blocks: DistTracker,
    total_specials: DistTracker,
    
    joint_hits_specials_filled: JointTracker,
    joint_blocks_specials_filled: JointTracker,
    joint_hits_specials_hollow: JointTracker,
    joint_blocks_specials_hollow: JointTracker,
    joint_hits_specials_total: JointTracker,
    joint_blocks_specials_total: JointTracker,
}

#[wasm_bindgen]
pub fn run_analysis_wasm(
    pool_val: JsValue,
    faces_by_color_val: JsValue,
    sim_count: u32,
    repeat_roll_val: JsValue,
    repeat_dice_val: JsValue,
    disarmed: bool,
    vulnerable: bool,
) -> Result<JsValue, JsValue> {
    
    let pool: Pool = serde_wasm_bindgen::from_value(pool_val)?;
    let faces_orig: FacesByColorOriginal = serde_wasm_bindgen::from_value(faces_by_color_val)?;
    let faces = FacesByColor::from_original(&faces_orig);
    
    let repeat_roll: Option<RepeatRollConfig> = if repeat_roll_val.is_null() || repeat_roll_val.is_undefined() { None } else { serde_wasm_bindgen::from_value(repeat_roll_val).ok() };
    let repeat_dice: Option<RepeatDiceConfig> = if repeat_dice_val.is_null() || repeat_dice_val.is_undefined() { None } else { serde_wasm_bindgen::from_value(repeat_dice_val).ok() };
    
    let mut results = MonteCarloResults::default();
    results.reroll_stats = Some(RerollStats::default());
    
    let has_rerolls = repeat_roll.as_ref().map_or(false, |r| r.enabled) || repeat_dice.as_ref().map_or(false, |r| r.enabled);
    
    let mut rng = Rng::new();
    let ctx = CompiledContext::new(&pool, &faces, repeat_roll.as_ref(), repeat_dice.as_ref(), disarmed, vulnerable);
    
    let mut tr = AnalysisTrackers::default();
    
    let mut sum_sq_h = 0.0;
    let mut sum_sq_b = 0.0;
    let mut sum_sq_s = 0.0;
    
    for _ in 0..sim_count {
        let (agg, full_r, dice_r) = execute_compiled_roll(&ctx, &mut rng);
        
        if has_rerolls {
            if let Some(ref mut st) = results.reroll_stats {
                st.full_rerolls_occurred += full_r;
                st.dice_rerolled_count += dice_r;
                st.total_rolls += 1;
            }
        }
        
        inc_dist(&mut tr.hits, agg.hits);
        inc_dist(&mut tr.blocks, agg.blocks);
        inc_dist(&mut tr.specials, agg.specials);
        inc_dist(&mut tr.hollow_hits, agg.hollow_hits);
        inc_dist(&mut tr.hollow_blocks, agg.hollow_blocks);
        inc_dist(&mut tr.hollow_specials, agg.hollow_specials);
        
        let tot_h = agg.hits + agg.hollow_hits;
        let tot_b = agg.blocks + agg.hollow_blocks;
        let tot_s = agg.specials + agg.hollow_specials;
        
        inc_dist(&mut tr.total_hits, tot_h);
        inc_dist(&mut tr.total_blocks, tot_b);
        inc_dist(&mut tr.total_specials, tot_s);
        
        inc_joint(&mut tr.joint_hits_specials_filled, agg.hits, agg.specials);
        inc_joint(&mut tr.joint_blocks_specials_filled, agg.blocks, agg.specials);
        inc_joint(&mut tr.joint_hits_specials_hollow, agg.hollow_hits, agg.hollow_specials);
        inc_joint(&mut tr.joint_blocks_specials_hollow, agg.hollow_blocks, agg.hollow_specials);
        inc_joint(&mut tr.joint_hits_specials_total, tot_h, tot_s);
        inc_joint(&mut tr.joint_blocks_specials_total, tot_b, tot_s);
        
        results.expected.hits += agg.hits as f64;
        results.expected.blocks += agg.blocks as f64;
        results.expected.specials += agg.specials as f64;
        results.expected.hollow_hits += agg.hollow_hits as f64;
        results.expected.hollow_blocks += agg.hollow_blocks as f64;
        results.expected.hollow_specials += agg.hollow_specials as f64;
        
        sum_sq_h += (agg.hits as f64) * (agg.hits as f64);
        sum_sq_b += (agg.blocks as f64) * (agg.blocks as f64);
        sum_sq_s += (agg.specials as f64) * (agg.specials as f64);
    }
    
    let total = sim_count as f64;
    
    results.hits = finalize_dist(&tr.hits, total);
    results.blocks = finalize_dist(&tr.blocks, total);
    results.specials = finalize_dist(&tr.specials, total);
    results.hollow_hits = finalize_dist(&tr.hollow_hits, total);
    results.hollow_blocks = finalize_dist(&tr.hollow_blocks, total);
    results.hollow_specials = finalize_dist(&tr.hollow_specials, total);
    results.total_hits = finalize_dist(&tr.total_hits, total);
    results.total_blocks = finalize_dist(&tr.total_blocks, total);
    results.total_specials = finalize_dist(&tr.total_specials, total);
    
    results.joint_hits_specials_filled = finalize_joint(&tr.joint_hits_specials_filled, total);
    results.joint_blocks_specials_filled = finalize_joint(&tr.joint_blocks_specials_filled, total);
    results.joint_hits_specials_hollow = finalize_joint(&tr.joint_hits_specials_hollow, total);
    results.joint_blocks_specials_hollow = finalize_joint(&tr.joint_blocks_specials_hollow, total);
    results.joint_hits_specials_total = finalize_joint(&tr.joint_hits_specials_total, total);
    results.joint_blocks_specials_total = finalize_joint(&tr.joint_blocks_specials_total, total);
    
    results.expected.hits /= total;
    results.expected.blocks /= total;
    results.expected.specials /= total;
    results.expected.hollow_hits /= total;
    results.expected.hollow_blocks /= total;
    results.expected.hollow_specials /= total;
    
    let mean_h = results.expected.hits;
    let mean_b = results.expected.blocks;
    let mean_s = results.expected.specials;
    
    let var_h = (sum_sq_h / total) - (mean_h * mean_h);
    let var_b = (sum_sq_b / total) - (mean_b * mean_b);
    let var_s = (sum_sq_s / total) - (mean_s * mean_s);
    
    results.std.hits = if var_h > 0.0 { var_h.sqrt() } else { 0.0 };
    results.std.blocks = if var_b > 0.0 { var_b.sqrt() } else { 0.0 };
    results.std.specials = if var_s > 0.0 { var_s.sqrt() } else { 0.0 };
    results.timestamp = match js_sys::Date::new_0().to_time_string().as_string() {
        Some(s) => s,
        None => "".to_string(),
    };
    
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
    let js_res = results.serialize(&serializer)?;
    Ok(js_res)
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CombatExpected {
    pub attacker_hits: f64,
    pub attacker_specials: f64,
    pub attacker_blocks: f64,
    pub defender_hits: f64,
    pub defender_specials: f64,
    pub defender_blocks: f64,
    pub wounds_attacker: f64,
    pub wounds_defender: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CombatResults {
    pub wounds_attacker: Distribution,
    pub wounds_defender: Distribution,
    pub attacker_specials_dist: Distribution,
    pub defender_specials_dist: Distribution,
    
    pub expected: CombatExpected,
    pub attacker_win_rate: f64,
    pub attacker_tie_rate: f64,
    pub attacker_loss_rate: f64,
    
    pub timestamp: String,
}

#[derive(Default)]
struct CombatTrackers {
    wounds_attacker: DistTracker,
    wounds_defender: DistTracker,
    attacker_specials_dist: DistTracker,
    defender_specials_dist: DistTracker,
}

#[wasm_bindgen]
pub fn run_combat_wasm(
    attacker_pool_val: JsValue,
    defender_pool_val: JsValue,
    faces_val: JsValue,
    sim_count: u32,
    a_rp_val: JsValue, a_rd_val: JsValue, a_dis: bool,
    d_rp_val: JsValue, d_rd_val: JsValue, d_vuln: bool
) -> Result<JsValue, JsValue> {
    
    let a_pool: Pool = serde_wasm_bindgen::from_value(attacker_pool_val)?;
    let d_pool: Pool = serde_wasm_bindgen::from_value(defender_pool_val)?;
    let faces_orig: FacesByColorOriginal = serde_wasm_bindgen::from_value(faces_val)?;
    let faces = FacesByColor::from_original(&faces_orig);
    
    let a_rp: Option<RepeatRollConfig> = serde_wasm_bindgen::from_value(a_rp_val).ok();
    let a_rd: Option<RepeatDiceConfig> = serde_wasm_bindgen::from_value(a_rd_val).ok();
    let d_rp: Option<RepeatRollConfig> = serde_wasm_bindgen::from_value(d_rp_val).ok();
    let d_rd: Option<RepeatDiceConfig> = serde_wasm_bindgen::from_value(d_rd_val).ok();
    
    let mut results = CombatResults::default();
    let mut a_wins = 0.0;
    let mut a_ties = 0.0;
    let mut a_losses = 0.0;
    
    let mut rng = Rng::new();
    
    let a_ctx = CompiledContext::new(&a_pool, &faces, a_rp.as_ref(), a_rd.as_ref(), a_dis, false);
    let d_ctx = CompiledContext::new(&d_pool, &faces, d_rp.as_ref(), d_rd.as_ref(), false, d_vuln);
    
    let mut tr = CombatTrackers::default();
    
    for _ in 0..sim_count {
        let (a_agg, _, _) = execute_compiled_roll(&a_ctx, &mut rng);
        let (d_agg, _, _) = execute_compiled_roll(&d_ctx, &mut rng);
        
        let wounds_a = if a_agg.hits > d_agg.blocks { a_agg.hits - d_agg.blocks } else { 0 };
        let wounds_d = if d_agg.hits > a_agg.blocks { d_agg.hits - a_agg.blocks } else { 0 };
        
        inc_dist(&mut tr.wounds_attacker, wounds_a);
        inc_dist(&mut tr.wounds_defender, wounds_d);
        inc_dist(&mut tr.attacker_specials_dist, a_agg.specials);
        inc_dist(&mut tr.defender_specials_dist, d_agg.specials);
        
        if wounds_a > wounds_d { a_wins += 1.0; }
        else if wounds_a == wounds_d { a_ties += 1.0; }
        else { a_losses += 1.0; }
        
        results.expected.attacker_hits += a_agg.hits as f64;
        results.expected.attacker_specials += a_agg.specials as f64;
        results.expected.attacker_blocks += a_agg.blocks as f64;
        results.expected.defender_hits += d_agg.hits as f64;
        results.expected.defender_blocks += d_agg.blocks as f64;
        results.expected.defender_specials += d_agg.specials as f64;
        results.expected.wounds_attacker += wounds_a as f64;
        results.expected.wounds_defender += wounds_d as f64;
    }
    
    let total = sim_count as f64;
    
    results.wounds_attacker = finalize_dist(&tr.wounds_attacker, total);
    results.wounds_defender = finalize_dist(&tr.wounds_defender, total);
    results.attacker_specials_dist = finalize_dist(&tr.attacker_specials_dist, total);
    results.defender_specials_dist = finalize_dist(&tr.defender_specials_dist, total);
    
    results.expected.attacker_hits /= total;
    results.expected.attacker_specials /= total;
    results.expected.attacker_blocks /= total;
    results.expected.defender_hits /= total;
    results.expected.defender_blocks /= total;
    results.expected.defender_specials /= total;
    results.expected.wounds_attacker /= total;
    results.expected.wounds_defender /= total;
    
    results.attacker_win_rate = (a_wins / total) * 100.0;
    results.attacker_tie_rate = (a_ties / total) * 100.0;
    results.attacker_loss_rate = (a_losses / total) * 100.0;
    
    results.timestamp = match js_sys::Date::new_0().to_time_string().as_string() {
        Some(s) => s,
        None => "".to_string(),
    };
    
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
    let js_res = results.serialize(&serializer)?;
    Ok(js_res)
}

#[wasm_bindgen]
pub fn run_analysis_benchmark(
    pool_val: JsValue,
    faces_by_color_val: JsValue,
    sim_count: u32,
) -> Result<String, JsValue> {
    let pool: Pool = serde_wasm_bindgen::from_value(pool_val)?;
    let faces_orig: FacesByColorOriginal = serde_wasm_bindgen::from_value(faces_by_color_val)?;
    let faces = FacesByColor::from_original(&faces_orig);
    
    let mut rng = Rng::new();
    let ctx = CompiledContext::new(&pool, &faces, None, None, false, false);
    
    let mut total_hits = 0;
    for _ in 0..sim_count {
        let (agg, _, _) = execute_compiled_roll(&ctx, &mut rng);
        total_hits += agg.hits as u32;
    }
    
    Ok(format!("{} hits", total_hits))
}
