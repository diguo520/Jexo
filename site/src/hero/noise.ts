export function random(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

export function noise(seed: number) {
  const next = random(seed)
  const values = Array.from({ length: 512 }, next)
  return (x: number) => {
    const i = Math.floor(x), f = x - i, u = f * f * (3 - 2 * f)
    return values[i & 511] * (1 - u) + values[(i + 1) & 511] * u
  }
}

/** The outline of a ridge: a few octaves of noise around `y`. */
export function skyline(seed: number, y: number, height: number, frequency: number) {
  const n = noise(seed)
  return (x: number) => {
    let sum = 0, amp = 0.5, at = x * frequency
    for (let i = 0; i < 5; i++) {
      sum += amp * n(at + i * 37)
      at *= 2.1
      amp /= 2
    }
    return y - height * (sum * 2 - 0.9)
  }
}
