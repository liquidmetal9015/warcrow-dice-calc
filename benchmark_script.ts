import fs from 'fs';
import { performance } from 'perf_hooks';
import init, { run_analysis_wasm, run_analysis_benchmark } from './warcrow-wasm/pkg/warcrow_wasm.js';

function simulateDiceRoll(pool, facesByColor) {
    let agg = { hits: 0, blocks: 0, specials: 0, hollowHits: 0, hollowBlocks: 0, hollowSpecials: 0 };
    for (const [color, count] of Object.entries(pool)) {
        if (!count) continue;
        const facesStr = color.toUpperCase();
        const faces = facesByColor[facesStr];
        if (!faces || !faces.length) continue;

        for (let i = 0; i < count; i++) {
            const faceIdx = Math.floor(Math.random() * faces.length);
            const face = faces[faceIdx];
            for (const sym of face) {
                if (sym === 'HIT') agg.hits++;
                if (sym === 'BLOCK') agg.blocks++;
                if (sym === 'SPECIAL') agg.specials++;
                if (sym === 'HOLLOW_HIT') agg.hollowHits++;
                if (sym === 'HOLLOW_BLOCK') agg.hollowBlocks++;
                if (sym === 'HOLLOW_SPECIAL') agg.hollowSpecials++;
            }
        }
    }
    return [null, agg];
}

function runAnalysisJS(pool, facesByColor, simCount) {
    let hitsExpected = 0;
    for (let s = 0; s < simCount; s++) {
        const [_, agg] = simulateDiceRoll(pool, facesByColor);
        hitsExpected += agg.hits;
    }
    return hitsExpected;
}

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

async function runBenchmarks() {
    console.log("Loading Hardcoded Test Faces...");
    const facesByColor = {
        "RED": [
            ["HIT"], ["HIT"], ["HIT", "HIT"], ["HIT", "SPECIAL"],
            ["HIT", "BLOCK"], ["BLOCK"], ["SPECIAL"], ["BLANK"]
        ],
        "BLUE": [
            ["BLOCK"], ["BLOCK"], ["BLOCK", "BLOCK"], ["BLOCK", "SPECIAL"],
            ["BLOCK", "HIT"], ["HIT"], ["SPECIAL"], ["BLANK"]
        ]
    };

    console.log("Instantiating WebAssembly Module...");
    const wasmBuffer = fs.readFileSync('./warcrow-wasm/pkg/warcrow_wasm_bg.wasm');
    await init(wasmBuffer);

    const testPool = { "RED": 3, "BLUE": 2 };
    const sizes = [10_000, 100_000, 1_000_000, 5_000_000];

    console.log("=========================================");
    console.log("       VECTORIZED SIMULATION BENCHMARK      ");
    console.log("=========================================\n");

    for (const count of sizes) {
        console.log(`--- Running ${count.toLocaleString()} iterations ---`);

        // 1. JavaScript Execution
        const jsStart = performance.now();
        runAnalysisJS(testPool, facesByColor, count);
        const jsEnd = performance.now();
        console.log(`JS Engine Time:   ${(jsEnd - jsStart).toFixed(2)}ms`);

        // 2. WebAssembly Execution (Full Payload Serialization - Vectors)
        const wasmStart = performance.now();
        const rawBuffer = run_analysis_wasm(testPool, facesByColor, count, null, null, false, false) as Float64Array;
        const res = unpackAnalysisResults(rawBuffer);
        const wasmEnd = performance.now();
        console.log(`Wasm Engine Time (Vector Unpack): ${(wasmEnd - wasmStart).toFixed(2)}ms`);

        // 3. WebAssembly Execution (Pure Math Eval)
        const wasmMathStart = performance.now();
        run_analysis_benchmark(testPool, facesByColor, count);
        const wasmMathEnd = performance.now();
        console.log(`Wasm Engine Time (Pure Computation): ${(wasmMathEnd - wasmMathStart).toFixed(2)}ms`);

        console.log("\n");
    }
}

runBenchmarks().catch(console.error);
