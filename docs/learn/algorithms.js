// Corvio's algorithms again in JavaScript, small enough to read beside the Rust.
// Same steps and same numbers as crates/corvio-core, unless a comment says so.
const Corvio = (() => {
  const midi = hz => 69 + 12 * Math.log2(hz / 440);
  const hz = m => 440 * 2 ** ((m - 69) / 12);
  const NAMES = ['C', 'C#', 'D', 'Eb', 'E', 'F', 'F#', 'G', 'Ab', 'A', 'Bb', 'B'];
  const name = m => NAMES[((Math.round(m) % 12) + 12) % 12] + (Math.floor(Math.round(m) / 12) - 1);

  // dsp/yin.rs, one frame. `curve[tau]` is how unlike the sound is to itself tau samples later.
  function yin(x, sr, { fmin = 70, fmax = 1100, threshold = 0.15, start = 0 } = {}) {
    const lo = Math.max(2, Math.floor(sr / fmax)), hi = Math.ceil(sr / fmin);
    const d = new Float64Array(hi + 1);
    for (let t = 1; t <= hi; t++) {
      let s = 0;
      for (let j = start; j < start + hi; j++) { const e = (x[j] || 0) - (x[j + t] || 0); s += e * e; }
      d[t] = s;
    }
    d[0] = 1;
    let sum = 0;
    for (let t = 1; t <= hi; t++) { sum += d[t]; d[t] = sum > 0 ? d[t] * t / sum : 1; }
    for (let t = lo; t < hi; t++) {
      if (d[t] >= threshold) continue;
      while (t + 1 < hi && d[t + 1] < d[t]) t++;
      const [a, b, c] = [d[t - 1], d[t], d[t + 1]], den = a - 2 * b + c;
      const shift = Math.abs(den) > 1e-9 ? 0.5 * (a - c) / den : 0;
      return { curve: d, tau: t, hz: sr / (t + shift) };
    }
    return { curve: d, tau: null, hz: null };
  }

  // Time warping, which Corvio used for scores until 1 January 2027.
  function dtw(a, b, cost) {
    const n = a.length, m = b.length, acc = new Float64Array(n * m).fill(Infinity), at = (i, j) => i * m + j;
    for (let i = 0; i < n; i++) for (let j = 0; j < m; j++) {
      let p = i || j ? Infinity : 0;
      if (i) p = Math.min(p, acc[at(i - 1, j)]);
      if (j) p = Math.min(p, acc[at(i, j - 1)]);
      if (i && j) p = Math.min(p, acc[at(i - 1, j - 1)]);
      acc[at(i, j)] = cost(a[i], b[j]) + p;
    }
    let i = n - 1, j = m - 1;
    const path = [[i, j]];
    while (i || j) {
      if (!i) j--;
      else if (!j) i--;
      else {
        const g = acc[at(i - 1, j - 1)], u = acc[at(i - 1, j)], l = acc[at(i, j - 1)];
        if (g <= u && g <= l) { i--; j--; } else if (u <= l) i--; else j--;
      }
      path.push([i, j]);
    }
    return { mean: acc[n * m - 1] / path.length, path: path.reverse() };
  }

  // practice/score.rs, for curves of 100 frames a second.
  const apart = (a, b) => { const d = (((a - b) % 12) + 12) % 12; return Math.min(d, 12 - d); };
  const median = v => [...v].sort((a, b) => a - b)[v.length >> 1];
  const ends = c => [c.findIndex(x => x != null), c.findLastIndex(x => x != null)];
  function hits(song, voice, slack, at) {
    let all = 0, hit = 0;
    song.forEach((s, i) => {
      if (s == null) return;
      all++;
      const c = Math.round(at(i)); let off = Infinity;
      for (let j = Math.max(0, c - slack); j <= Math.min(voice.length - 1, c + slack); j++) if (voice[j] != null) off = Math.min(off, apart(s, voice[j]));
      hit += Math.max(0, Math.min(1, (1.8 - off) / 1.2));
    });
    return hit / Math.max(1, all);
  }
  function score(song, voice, slack = 25) {
    const r = song.filter(v => v != null), u = voice.filter(v => v != null);
    if (u.length < 5) return { total: 0, pitch: 0, octaves: 0, old: 0 };
    const ratio = u.length / r.length, [a, b] = ends(song), [c, d] = ends(voice);
    const hit = Math.max(hits(song, voice, slack, i => i), hits(song, voice, slack, i => c + (i - a) * (d - c) / Math.max(1, b - a)));
    const pitch = 100 * Math.min(1, hit / 0.9), octaves = Math.round((median(r) - median(u)) / 12);
    return { total: pitch * Math.min(1, 1.8 / ratio), pitch, octaves, old: first(r, u, octaves, ratio) };
  }
  // The first version: the average distance after warping, and 25 points for singing long enough.
  function first(r, u, octaves, ratio) {
    const err = dtw(r, u.map(x => x + 12 * octaves), (a, b) => Math.min(4, apart(a, b))).mean;
    return 75 * Math.max(0, 1 - err / 4) + 25 * (ratio < 0.7 ? ratio / 0.7 : ratio > 1.8 ? 1.8 / ratio : 1);
  }

  // dsp/karaoke.rs
  function lowpass(sr, cut, q = Math.SQRT1_2) {
    const w = 2 * Math.PI * cut / sr, al = Math.sin(w) / (2 * q), c = Math.cos(w), a0 = 1 + al;
    const b0 = (1 - c) / 2 / a0, b1 = (1 - c) / a0, a1 = -2 * c / a0, a2 = (1 - al) / a0;
    let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
    return x => { const y = b0 * x + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2; x2 = x1; x1 = x; y2 = y1; y1 = y; return y; };
  }
  function cancel(L, R, sr, bass = true) {
    const one = lowpass(sr, 160), two = lowpass(sr, 160), l = new Float32Array(L.length), r = new Float32Array(L.length);
    for (let i = 0; i < L.length; i++) {
      const side = 0.5 * (L[i] - R[i]), low = bass ? two(one(0.5 * (L[i] + R[i]))) : 0;
      l[i] = side + low; r[i] = low - side;
    }
    return [l, r];
  }

  // dsp/wsola.rs. `search` off shows what happens without the one idea in it.
  function stretch(x, sr, speed, search = true) {
    let len = Math.floor(sr * 0.046); len -= len % 8;
    const hop = len / 2, tol = Math.floor(len / 4) & ~3, n = Math.floor(x.length / speed);
    const win = Float32Array.from({ length: len }, (_, i) => 0.5 - 0.5 * Math.cos(2 * Math.PI * i / len));
    const out = new Float32Array(n + len), at = i => x[i] || 0;
    let prev = null;
    for (let k = 0; k * hop < n; k++) {
      const nom = Math.round(k * hop * speed);
      let start = nom;
      if (prev !== null && search) {
        const want = prev + hop;
        const like = s => { let dot = 0, e = 0; for (let i = 0; i < hop; i++) { const b = at(s + i); dot += at(want + i) * b; e += b * b; } return dot / Math.sqrt(e + 1e-6); };
        let best = -Infinity;
        for (let s = nom - tol; s <= nom + tol; s += 4) { const v = like(s); if (v > best) { best = v; start = s; } }
        const mid = start;
        for (let s = mid - 3; s <= mid + 3; s++) { const v = like(s); if (v > best) { best = v; start = s; } }
      }
      for (let i = 0; i < len; i++) out[k * hop + i] += win[i] * at(start + i);
      prev = start;
    }
    return out.slice(0, n);
  }
  function tape(x, speed) {
    return Float32Array.from({ length: Math.floor(x.length / speed) }, (_, i) => {
      const p = i * speed, k = Math.floor(p);
      return (x[k] || 0) * (1 - p + k) + (x[k + 1] || 0) * (p - k);
    });
  }

  // lyrics/words.rs, step 5: the likeliest way through a line. fit[t][s] is how
  // well moment t fits state s. Even states are pauses and may be jumped over.
  function place(fit) {
    const T = fit.length, S = fit[0].length, best = [], from = [];
    for (let t = 0; t < T; t++) {
      best.push(Array(S).fill(-Infinity)); from.push(Array(S).fill(0));
      for (let s = 0; s < S; s++) {
        if (!t) { if (s < 2) best[0][s] = fit[0][s]; continue; }
        for (const p of [s, s - 1, ...(s % 2 ? [s - 2] : [])]) if (p >= 0 && best[t - 1][p] + fit[t][s] > best[t][s]) {
          best[t][s] = best[t - 1][p] + fit[t][s]; from[t][s] = p;
        }
      }
    }
    let s = best[T - 1][S - 1] >= best[T - 1][S - 2] ? S - 1 : S - 2;
    const way = Array(T);
    for (let t = T - 1; t >= 0; t--) { way[t] = s; s = from[t][s]; }
    return { way, best };
  }

  // practice/coach.rs, only the starts of words.
  function timing(ticks, taps, { near = 0.07, far = 0.17, shift = true } = {}) {
    const place = o => {
      let free = 0;
      return ticks.map((t0, i) => {
        const t = t0 + o, next = ticks[i + 1] + o;
        let k = -1;
        for (let j = free; j < taps.length && taps[j] < t + far; j++) {
          if (Math.abs(taps[j] - t) > Math.abs(taps[j] - next)) continue;
          if (k < 0 || Math.abs(taps[j] - t) < Math.abs(taps[k] - t)) k = j;
        }
        if (k < 0) return 0;
        free = k + 1;
        return Math.max(0, Math.min(1, (far - Math.abs(taps[k] - t)) / (far - near)));
      });
    };
    let offset = 0, best = -Infinity;
    if (shift) for (let k = -30; k <= 50; k++) {
      const o = k / 100, c = place(o).reduce((a, b) => a + b, 0) / ticks.length - 0.3 * Math.abs(o);
      if (c > best) { best = c; offset = o; }
    }
    const marks = place(offset), late = Math.max(offset - 0.25, -0.05 - offset, 0);
    const mean = marks.reduce((a, b) => a + b, 0) / ticks.length;
    return { offset, marks, score: 100 * Math.min(1, mean / 0.95) * Math.max(0, 1 - 2 * late) };
  }

  // dsp/tempo.rs, from one list of rises (100 a second) instead of two.
  function tempo(rise, { doubling = true, taste = true } = {}) {
    const n = rise.length, mean = rise.reduce((a, b) => a + b, 0) / n, x = rise.map(v => v - mean);
    const whole = x.reduce((a, b) => a + b * b, 0) / n;
    const all = Array.from({ length: Math.min(1700, Math.floor(n * 2 / 3)) }, (_, lag) => {
      let s = 0; for (let i = 0; i + lag < n; i++) s += x[i] * x[i + lag];
      return s / (n - lag) / whole;
    });
    const scores = [];
    for (let lag = 30; lag <= 100; lag++) {
      let at = lag, times = 1, fits = all[lag];
      while (doubling && times < 16 && 200 * times + times < all.length) {
        at = [2 * at - 1, 2 * at, 2 * at + 1].reduce((a, b) => all[b] > all[a] ? b : a);
        times *= 2; fits += 0.5 * all[at];
      }
      const exact = at / times, bpm = 6000 / exact;
      const likely = fits * (taste ? Math.exp(-0.5 * (Math.log2(bpm / 118) / 1.2) ** 2) : 1);
      scores.push({ lag, bpm, likely });
    }
    return { scores, best: scores.reduce((a, b) => b.likely > a.likely ? b : a) };
  }

  // practice/harmony.rs: Krumhansl and Kessler's profiles.
  const MAJOR = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
  const MINOR = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
  function keys(use) {
    const like = (t, p) => {
      const mu = use.reduce((a, b) => a + b) / 12, mp = p.reduce((a, b) => a + b) / 12;
      let ab = 0, aa = 1e-9, bb = 1e-9;
      for (let i = 0; i < 12; i++) { const a = use[(i + t) % 12] - mu, b = p[i] - mp; ab += a * b; aa += a * a; bb += b * b; }
      return ab / Math.sqrt(aa * bb);
    };
    return NAMES.flatMap((n, t) => [[n + ' major', like(t, MAJOR)], [n + ' minor', like(t, MINOR)]]).sort((a, b) => b[1] - a[1]);
  }

  // learn/srs.rs
  function review(s, q) {
    const reps = q < 3 ? 0 : s.reps + 1;
    const days = q < 3 ? 10 / 1440 : reps === 1 ? 1 : reps === 2 ? 6 : Math.round(Math.max(s.days, 1) * s.ease);
    return { reps, days, ease: Math.max(1.3, s.ease + 0.1 - (5 - q) * (0.08 + (5 - q) * 0.02)) };
  }

  // practice/session.rs, for a singer who stays on one line.
  function sung(s, points) {
    if (points >= 65) return { pace: Math.min(2, s.pace + 1), misses: 0, hear: false };
    if (s.misses + 1 < 3 || !s.pace) return { pace: s.pace, misses: s.misses + 1, hear: false };
    return { pace: s.pace - 1, misses: 0, hear: true };
  }

  return { midi, hz, name, NAMES, yin, dtw, apart, score, cancel, stretch, tape, place, timing, tempo, keys, review, sung };
})();
if (typeof module !== 'undefined') module.exports = Corvio;
