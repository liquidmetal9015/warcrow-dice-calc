import { runAnalysis } from './src/services/simulation.ts';
import fs from 'fs';

// Mock the fastrand rng interface
const mockRng = {
    integer: (opts) => Math.floor(Math.random() * (opts.max - opts.min + 1)) + opts.min,
    pick: (arr) => arr[Math.floor(Math.random() * arr.length)],
};

const DUMMY_POOL = { "RED": 3, "BLUE": 2 };
const FACES_BY_COLOR = JSON.parse(fs.readFileSync('./src/data/facesByColor.json', 'utf8'));

// DUMMY Roll function
const simulateDiceRoll = (pool, faces) => {
    let agg = { hits: 0, blocks: 0, specials: 0, hollowHits: 0, hollowBlocks: 0, hollowSpecials: 0 };
    for (const [color, count] of Object.entries(pool)) {
        for (let i = 0; i < count; i++) {
            agg.hits += 1; // dummy fast logic
        }
    }
    return agg;
};

async function runJsBench(simCount) {
    const start = performance.now();
    await runAnalysis({
        pool: DUMMY_POOL,
        facesByColor: FACES_BY_COLOR,
        simulationCount: simCount,
        rng: mockRng,
        roll: simulateDiceRoll,
        disarmed: false,
        vulnerable: false
    });
    const end = performance.now();
    console.log(`JS: ${simCount} iterations in ${(end - start).toFixed(2)}ms`);
}

async function run() {
    console.log("--- NodeJS Javascript Benchmark ---");
    await runJsBench(10000);
    await runJsBench(100000);
    await runJsBench(1000000);
}

run();
