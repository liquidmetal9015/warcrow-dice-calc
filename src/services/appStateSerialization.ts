import type { AnalysisStateData } from '../tabs/analysis/AnalysisState';
import type { CombatStateData } from '../tabs/combat/CombatState';
import { serializePipeline, buildPipelineFromSerialized } from '../pipelineSerialization';

export type SerializedAnalysisState = Omit<AnalysisStateData, 'pipeline' | 'isSimulating' | 'lastResults' | 'resultsOutdated'> & {
    pipeline: ReturnType<typeof serializePipeline>;
};

export type SerializedCombatState = Omit<CombatStateData, 'attackerPipeline' | 'defenderPipeline' | 'isSimulating' | 'lastResults' | 'resultsOutdated'> & {
    attackerPipeline: ReturnType<typeof serializePipeline>;
    defenderPipeline: ReturnType<typeof serializePipeline>;
};

export function serializeAnalysisState(state: AnalysisStateData): SerializedAnalysisState {
    return {
        pool: { ...state.pool },
        pipeline: serializePipeline(state.pipeline),
        repeatRollConfig: { ...state.repeatRollConfig },
        repeatDiceConfig: { ...state.repeatDiceConfig },
        disarmed: state.disarmed,
        vulnerable: state.vulnerable
    };
}

export function deserializeAnalysisState(data: SerializedAnalysisState): Partial<AnalysisStateData> {
    return {
        pool: data.pool,
        pipeline: data.pipeline ? buildPipelineFromSerialized(data.pipeline) : undefined,
        repeatRollConfig: data.repeatRollConfig,
        repeatDiceConfig: data.repeatDiceConfig,
        disarmed: data.disarmed,
        vulnerable: data.vulnerable
    };
}

export function serializeCombatState(state: CombatStateData): SerializedCombatState {
    return {
        attackerPool: { ...state.attackerPool },
        defenderPool: { ...state.defenderPool },
        attackerPipeline: serializePipeline(state.attackerPipeline),
        defenderPipeline: serializePipeline(state.defenderPipeline),
        attackerDisarmed: state.attackerDisarmed,
        defenderVulnerable: state.defenderVulnerable,
        attackerRepeatRollConfig: { ...state.attackerRepeatRollConfig },
        attackerRepeatDiceConfig: { ...state.attackerRepeatDiceConfig },
        defenderRepeatRollConfig: { ...state.defenderRepeatRollConfig },
        defenderRepeatDiceConfig: { ...state.defenderRepeatDiceConfig }
    };
}

export function deserializeCombatState(data: SerializedCombatState): Partial<CombatStateData> {
    return {
        attackerPool: data.attackerPool,
        defenderPool: data.defenderPool,
        attackerPipeline: data.attackerPipeline ? buildPipelineFromSerialized(data.attackerPipeline) : undefined,
        defenderPipeline: data.defenderPipeline ? buildPipelineFromSerialized(data.defenderPipeline) : undefined,
        attackerDisarmed: data.attackerDisarmed,
        defenderVulnerable: data.defenderVulnerable,
        attackerRepeatRollConfig: data.attackerRepeatRollConfig,
        attackerRepeatDiceConfig: data.attackerRepeatDiceConfig,
        defenderRepeatRollConfig: data.defenderRepeatRollConfig,
        defenderRepeatDiceConfig: data.defenderRepeatDiceConfig
    };
}
