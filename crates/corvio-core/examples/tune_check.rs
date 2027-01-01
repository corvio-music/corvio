//! Does the Tune exercise pass the right singers? Made-up singers follow the
//! notes that `take::melody` finds in real songs, and each kind should pass or
//! fail as printed. `cargo run -p corvio-core --example tune_check -- bench/jamendo 24`
//! The notes come from the same recording as the curve they are judged by, so
//! real singers will do worse.
use corvio_core::audio::decode::decode_file;
use corvio_core::dsp::karaoke;
use corvio_core::lyrics::align;
use corvio_core::practice::score::score_attempt;
use corvio_core::practice::take::{self, Note};

const SR: u32 = 16000;
/// What passes, as in `PracticeConfig`.
const PASS: f32 = 65.0;
/// Seconds.
const LINE: f64 = 5.0;

struct Dice(u64);
impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Roughly a bell curve.
    fn bell(&mut self, width: f64) -> f64 {
        ((0..12).map(|_| self.unit()).sum::<f64>() - 6.0) * width
    }
}

/// Each note with a little vibrato, `pitch` giving what is really sung.
fn sing(notes: &[Note], from: f64, late: f64, mut pitch: impl FnMut(&Note) -> f64) -> Vec<f32> {
    let mut x = vec![0.0f32; ((LINE + 0.5) * SR as f64) as usize];
    let mut turn = 0.0f64;
    for n in notes {
        let p = pitch(n);
        let (a, b) = (n.start - from + late, n.end - from + late);
        for i in (a.max(0.0) * SR as f64) as usize..((b * SR as f64) as usize).min(x.len()) {
            let t = i as f64 / SR as f64;
            let p = p + 0.3 * (t * 5.5 * std::f64::consts::TAU).sin();
            turn += std::f64::consts::TAU * 440.0 * 2f64.powf((p - 69.0) / 12.0) / SR as f64;
            let level = ((t - a) / 0.03).min((b - t) / 0.03).clamp(0.0, 1.0);
            x[i] = (level * (0.3 * turn.sin() + 0.12 * (2.0 * turn).sin())) as f32;
        }
    }
    x
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("bench/jamendo");
    let most = args.next().map_or(Ok(24), |n| n.parse())?;
    let mut files: Vec<_> = std::fs::read_dir(format!("{dir}/mp3"))?
        .filter_map(|f| Some(f.ok()?.path()))
        .filter(|f| f.extension().is_some_and(|e| e == "mp3"))
        .collect();
    files.sort();
    let every = files.len().div_ceil(most).max(1);
    let files: Vec<_> = files.into_iter().step_by(every).collect();
    const KINDS: [&str; 8] = [
        "careful, should pass",
        "ordinary, should pass",
        "an octave lower, should pass",
        "a third of a second late, should pass",
        "two semitones off, should fail",
        "one long hum, should fail",
        "another line, should fail",
        "every note a guess, should fail",
    ];
    let one = |f: &std::path::PathBuf| -> anyhow::Result<Vec<[f32; 8]>> {
        let mut dice = Dice(7);
        let (song, _) = decode_file(f)?;
        let (guide, sr) = (karaoke::vocal_guide(&song), song.sample_rate);
        let (notes, off) = take::melody(&guide, sr, &align::vocal_envelope(&song));
        let inside = |from: f64| -> Vec<Note> {
            let near = notes
                .iter()
                .filter(|n| n.start >= from && n.end <= from + LINE);
            near.copied().collect()
        };
        let secs = song.len() as f64 / sr as f64;
        let starts: Vec<f64> = (0..(secs / LINE) as usize)
            .map(|k| k as f64 * LINE)
            .filter(|s| {
                let l = inside(*s);
                // Enough sung, and not all on one note.
                let sung: f64 = l.iter().map(|n| n.end - n.start).sum();
                let (a, b) = (
                    l.iter().map(|n| n.midi).min(),
                    l.iter().map(|n| n.midi).max(),
                );
                l.len() >= 4 && sung > 2.0 && b.unwrap_or(0) - a.unwrap_or(0) >= 3
            })
            .collect();
        let mut out = Vec::new();
        for (k, &from) in starts.iter().enumerate() {
            let line = inside(from);
            let other = starts[(k + starts.len() / 2) % starts.len()];
            let part = &guide[(from * sr as f64) as usize..((from + LINE) * sr as f64) as usize];
            let at = |n: &Note| n.midi as f64 + off as f64;
            let mut heights: Vec<i32> = line.iter().map(|n| n.midi).collect();
            heights.sort();
            let middle = heights[heights.len() / 2] as f64 + off as f64;
            let low = heights[0] as f64;
            let whole = [Note {
                start: from,
                end: from + LINE * 0.8,
                midi: 0,
            }];
            let voices = [
                sing(&line, from, 0.0, |n| at(n) + dice.bell(0.15)),
                sing(&line, from, 0.05, |n| at(n) + dice.bell(0.4)),
                sing(&line, from, 0.0, |n| at(n) - 12.0 + dice.bell(0.25)),
                sing(&line, from, 0.33, |n| at(n) + dice.bell(0.25)),
                sing(&line, from, 0.0, |n| at(n) + 2.0 + dice.bell(0.15)),
                sing(&whole, from, 0.0, |_| middle),
                sing(&inside(other), other, 0.0, at),
                sing(&line, from, 0.0, |_| low + 12.0 * dice.unit()),
            ];
            out.push(voices.map(|v| score_attempt(part, sr, &v, SR).total));
        }
        Ok(out)
    };
    let all: Vec<[f32; 8]> = std::thread::scope(|s| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let parts: Vec<_> = files
            .chunks(files.len().div_ceil(cores).max(1))
            .map(|c| {
                s.spawn(|| {
                    c.iter()
                        .filter_map(|f| one(f).ok())
                        .flatten()
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    println!("{} lines of {} songs", all.len(), files.len());
    for (k, name) in KINDS.iter().enumerate() {
        let mut v: Vec<f32> = all.iter().map(|a| a[k]).collect();
        v.sort_by(f32::total_cmp);
        let passed = v.iter().filter(|x| **x >= PASS).count() * 100 / v.len().max(1);
        let at = |share: f64| v[(v.len() as f64 * share) as usize];
        println!(
            "{name:40} {passed:3}% pass   tenth {:3.0}  middle {:3.0}  ninetieth {:3.0}",
            at(0.1),
            at(0.5),
            at(0.9)
        );
    }
    Ok(())
}
