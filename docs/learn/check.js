// node docs/learn/check.js
const C = require('./algorithms.js'), ok = require('assert');
const sr = 22050, sine = (f, s) => Float32Array.from({ length: sr * s }, (_, i) => Math.sin(2 * Math.PI * f * i / sr));
const rms = x => Math.sqrt(x.reduce((a, b) => a + b * b, 0) / x.length);
ok(Math.abs(C.yin(sine(220, 1), sr).hz - 220) < 1);
ok.equal(C.name(69), 'A4'); ok.equal(C.name(60), 'C4');
for (const s of [0.5, 0.75]) {
  const y = C.stretch(sine(220, 1), sr, s);
  ok(Math.abs(y.length - sr / s) < 2); ok(Math.abs(C.yin(y, sr, { start: 9000 }).hz - 220) < 3);
}
ok(Math.abs(C.yin(C.tape(sine(220, 1), 0.5), sr).hz - 110) < 1);
const voice = sine(440, 1); ok(rms(C.cancel(voice, voice, sr)[0].slice(4000)) < 0.02 * rms(voice));
const long = v => v.flatMap(x => Array(40).fill(x)), tune = long([60, 64, 67, 69, 65, 62]);
ok(C.score(tune, tune).total > 99.9); ok(C.score(tune, tune.map(x => x - 12)).total > 99.9);
for (const bad of [tune.map(x => x + 2), tune.map(() => 64), long([66, 61, 70, 63, 60, 68])]) { const s = C.score(tune, bad); ok(s.total < 65, `${s.total}`); ok(s.old > s.total); }
ok(C.score(tune, [...Array(80).fill(null), ...tune]).total > 99.9);
const ticks = [0, .5, 1, 1.5, 2];
ok(C.timing(ticks, ticks.map(t => t + .2)).score > 99); ok.equal(C.timing(ticks, ticks.map(t => t + .2), { shift: false }).score, 0);
for (const bpm of [70, 96, 128, 150]) {
  const r = Array(3000).fill(0); for (let b = 0; b * 6000 / bpm < 3000; b++) r[Math.round(b * 6000 / bpm)] = 1;
  ok(Math.abs(C.tempo(r).best.bpm - bpm) < 2, `${bpm}: ${C.tempo(r).best.bpm}`);
}
ok.equal(C.keys([1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1])[0][0], 'C major');
let s = { reps: 0, days: 0, ease: 2.5 }; const d = []; for (let i = 0; i < 4; i++) d.push((s = C.review(s, 4)).days); ok.deepEqual(d, [1, 6, 15, 38]);
let p = { pace: 2, misses: 0 }; for (let i = 0; i < 3; i++) p = C.sung(p, 10); ok.deepEqual(p, { pace: 1, misses: 0, hear: true });
const fit = [[1, 0, 0, 0, 0], [0, 3, 0, 0, 0], [0, 3, 0, 0, 0], [0, 0, 0, 3, 0], [0, 0, 0, 3, 0], [0, 0, 0, 0, 2]];
ok.deepEqual(C.place(fit).way, [0, 1, 1, 3, 3, 4]);
console.log('all right');
