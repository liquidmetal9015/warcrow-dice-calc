/// <reference lib="webworker" />
import { runAnalysis, runCombat } from '../services/simulation';
import { simulateDiceRoll, type FacesByColor, type Pool, type RNG, type Aggregate } from '../domain/dice';
import type { SerializedPipelineStep } from '../pipeline';
import { buildPipelineFromSerialized } from '../pipelineSerialization';
import type { RepeatRollConfig, RepeatDiceConfig } from '../types/reroll';

import init, { run_analysis_wasm, run_combat_wasm } from '../../warcrow-wasm/pkg/warcrow_wasm';
// Web Workers sometimes need manual initialization for WebAssembly in Vite config.
await init();


type AnalysisMsg = {
  type: 'analysis';
  pool: Pool;
  facesByColor: FacesByColor;
  simulationCount: number;
  pipeline?: SerializedPipelineStep[];
  repeatRollConfig?: RepeatRollConfig | null;
  repeatDiceConfig?: RepeatDiceConfig | null;
  disarmed?: boolean;
  vulnerable?: boolean;
};
type CombatMsg = {
  type: 'combat';
  attackerPool: Pool;
  defenderPool: Pool;
  facesByColor: FacesByColor;
  simulationCount: number;
  attackerPipeline?: SerializedPipelineStep[];
  defenderPipeline?: SerializedPipelineStep[];
  attackerRepeatRollConfig?: RepeatRollConfig | null;
  attackerRepeatDiceConfig?: RepeatDiceConfig | null;
  defenderRepeatRollConfig?: RepeatRollConfig | null;
  defenderRepeatDiceConfig?: RepeatDiceConfig | null;
  attackerDisarmed?: boolean;
  defenderVulnerable?: boolean;
};
type InMsg = AnalysisMsg | CombatMsg;

const rngFromSeed = (seed: number): RNG => {
  let s = seed >>> 0;
  return () => {
    // xorshift32
    s ^= s << 13; s ^= s >>> 17; s ^= s << 5;
    const out = (s >>> 0) / 0xffffffff;
    return Math.min(0.999999, Math.max(0, out));
  };
};

function unpackAnalysisResults(buffer: Float64Array): any {
  let offset = 0;

  function readDist(): number[] {
    const len = buffer[offset++]!;
    const dist = Array.from(buffer.subarray(offset, offset + len));
    offset += len;
    return dist;
  }

  function readJoint(): number[][] {
    const rows = buffer[offset++]!;
    const cols = buffer[offset++]!;
    const joint: number[][] = [];
    for (let r = 0; r < rows; r++) {
      joint.push(Array.from(buffer.subarray(offset, offset + cols)));
      offset += cols;
    }
    return joint;
  }

  const hits = readDist();
  const blocks = readDist();
  const specials = readDist();
  const hollowHits = readDist();
  const hollowBlocks = readDist();
  const hollowSpecials = readDist();
  const totalHits = readDist();
  const totalBlocks = readDist();
  const totalSpecials = readDist();

  const jointHitsSpecialsFilled = readJoint();
  const jointBlocksSpecialsFilled = readJoint();
  const jointHitsSpecialsHollow = readJoint();
  const jointBlocksSpecialsHollow = readJoint();
  const jointHitsSpecialsTotal = readJoint();
  const jointBlocksSpecialsTotal = readJoint();

  const expected = {
    hits: buffer[offset++],
    blocks: buffer[offset++],
    specials: buffer[offset++],
    hollowHits: buffer[offset++],
    hollowBlocks: buffer[offset++],
    hollowSpecials: buffer[offset++]
  };

  const std = {
    hits: buffer[offset++],
    blocks: buffer[offset++],
    specials: buffer[offset++]
  };

  let rerollStats = undefined;
  if (buffer[offset++] === 1.0) {
    rerollStats = {
      fullRerollsOccurred: buffer[offset++],
      diceRerolledCount: buffer[offset++],
      totalRolls: buffer[offset++]
    };
  }

  return {
    hits, blocks, specials, hollowHits, hollowBlocks, hollowSpecials,
    totalHits, totalBlocks, totalSpecials,
    jointHitsSpecialsFilled, jointBlocksSpecialsFilled, jointHitsSpecialsHollow, jointBlocksSpecialsHollow, jointHitsSpecialsTotal, jointBlocksSpecialsTotal,
    expected, std,
    rerollStats,
    timestamp: new Date().toLocaleTimeString()
  };
}

function unpackCombatResults(buffer: Float64Array): any {
  let offset = 0;
  function readDist(): number[] {
    const len = buffer[offset++] || 0;
    const dist = Array.from(buffer.subarray(offset, offset + len));
    offset += len;
    return dist;
  }

  const woundsAttacker = readDist();
  const woundsDefender = readDist();
  const attackerSpecialsDist = readDist();
  const defenderSpecialsDist = readDist();

  const expected = {
    attackerHits: buffer[offset++],
    attackerSpecials: buffer[offset++],
    attackerBlocks: buffer[offset++],
    defenderHits: buffer[offset++],
    defenderSpecials: buffer[offset++],
    defenderBlocks: buffer[offset++],
    woundsAttacker: buffer[offset++],
    woundsDefender: buffer[offset++]
  };

  const attackerWinRate = buffer[offset++];
  const attackerTieRate = buffer[offset++];
  const attackerLossRate = buffer[offset++];

  return {
    woundsAttacker, woundsDefender, attackerSpecialsDist, defenderSpecialsDist,
    expected, attackerWinRate, attackerTieRate, attackerLossRate,
    timestamp: new Date().toLocaleTimeString()
  };
}

self.onmessage = async (e: MessageEvent<InMsg & { requestId: string; seed?: number }>) => {
  const msg = e.data;
  const requestId = (msg as any).requestId;
  const seed = (msg as any).seed ?? Math.floor(Math.random() * 1e9);
  const rng = rngFromSeed(seed);
  try {
    if (msg.type === 'analysis') {
      const pipeline = Array.isArray(msg.pipeline) && msg.pipeline.length ? buildPipelineFromSerialized(msg.pipeline) : null;
      let res;
      if (!pipeline) {
        const start = performance.now();
        const rawBuffer = run_analysis_wasm(
          msg.pool,
          msg.facesByColor,
          msg.simulationCount,
          msg.repeatRollConfig || null,
          msg.repeatDiceConfig || null,
          !!msg.disarmed,
          !!msg.vulnerable
        ) as Float64Array;
        res = unpackAnalysisResults(rawBuffer);
        const end = performance.now();
        console.log(`[Wasm Profiler] Analysis completed ${msg.simulationCount} iterations in ${(end - start).toFixed(2)}ms`);
      } else {
        res = await runAnalysis({
          pool: msg.pool,
          facesByColor: msg.facesByColor,
          simulationCount: msg.simulationCount,
          rng,
          roll: simulateDiceRoll,
          transformAggregate: (pre) => {
            const state = { dice: [], rollDetails: [], aggregate: { ...pre } } as any;
            pipeline.applyPost(state);
            return state.aggregate as Aggregate;
          },
          repeatRollConfig: msg.repeatRollConfig || null,
          repeatDiceConfig: msg.repeatDiceConfig || null,
          disarmed: !!msg.disarmed,
          vulnerable: !!msg.vulnerable
        });
      }
      (self as any).postMessage({ requestId, ok: true, data: res });
      return;
    }
    if (msg.type === 'combat') {
      const attackerPipeline = Array.isArray(msg.attackerPipeline) && msg.attackerPipeline.length ? buildPipelineFromSerialized(msg.attackerPipeline) : null;
      const defenderPipeline = Array.isArray(msg.defenderPipeline) && msg.defenderPipeline.length ? buildPipelineFromSerialized(msg.defenderPipeline) : null;
      let res;
      if (!attackerPipeline && !defenderPipeline) {
        const start = performance.now();
        const rawBuffer = run_combat_wasm(
          msg.attackerPool,
          msg.defenderPool,
          msg.facesByColor,
          msg.simulationCount,
          msg.attackerRepeatRollConfig || null,
          msg.attackerRepeatDiceConfig || null,
          !!msg.attackerDisarmed,
          msg.defenderRepeatRollConfig || null,
          msg.defenderRepeatDiceConfig || null,
          !!msg.defenderVulnerable
        ) as Float64Array;
        res = unpackCombatResults(rawBuffer);
        const end = performance.now();
        console.log(`[Wasm Profiler] Combat completed ${msg.simulationCount} iterations in ${(end - start).toFixed(2)}ms`);
      } else {
        res = await runCombat({
          attackerPool: msg.attackerPool,
          defenderPool: msg.defenderPool,
          facesByColor: msg.facesByColor,
          simulationCount: msg.simulationCount,
          rng,
          roll: simulateDiceRoll,
          transforms: {
            attacker: attackerPipeline ? {
              transformAggregate: (pre) => {
                const state = { dice: [], rollDetails: [], aggregate: { ...pre } } as any;
                attackerPipeline.applyPost(state);
                return state.aggregate as Aggregate;
              },
              applyCombat: (self, opp) => attackerPipeline.applyCombat(self, opp, 'attacker')
            } : undefined,
            defender: defenderPipeline ? {
              transformAggregate: (pre) => {
                const state = { dice: [], rollDetails: [], aggregate: { ...pre } } as any;
                defenderPipeline.applyPost(state);
                return state.aggregate as Aggregate;
              },
              applyCombat: (self, opp) => defenderPipeline.applyCombat(self, opp, 'defender')
            } : undefined
          },
          attackerRepeatRollConfig: msg.attackerRepeatRollConfig || null,
          attackerRepeatDiceConfig: msg.attackerRepeatDiceConfig || null,
          defenderRepeatRollConfig: msg.defenderRepeatRollConfig || null,
          defenderRepeatDiceConfig: msg.defenderRepeatDiceConfig || null,
          attackerDisarmed: !!msg.attackerDisarmed,
          defenderVulnerable: !!msg.defenderVulnerable
        });
      }
      (self as any).postMessage({ requestId, ok: true, data: res });
      return;
    }
  } catch (err) {
    (self as any).postMessage({ requestId, ok: false, error: String(err) });
  }
};


