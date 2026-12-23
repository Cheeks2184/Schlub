// Seeded randomness for the benchmark schedule (test-only, never shipped).
//
// mulberry32 is a small, fast, reproducible generator. The schedule's tool order
// and task order are drawn from it, and every derived seed is recorded in the
// manifest, so any block of the run can be re-derived from the master seed.

export function mulberry32(seed) {
  let a = seed >>> 0;
  return function next() {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Fisher-Yates shuffle with a seeded generator. Returns a new array. */
export function shuffle(items, seed) {
  const r = mulberry32(seed);
  const a = items.slice();
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(r() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

/** Stable 32-bit seed derived from a master seed and label parts (FNV-1a). */
export function deriveSeed(master, ...parts) {
  let h = (2166136261 ^ (master >>> 0)) >>> 0;
  for (const ch of parts.join("|")) {
    h ^= ch.charCodeAt(0);
    h = Math.imul(h, 16777619) >>> 0;
  }
  return h >>> 0;
}
