//! Scoring an attempt: did you sing the line with the right melody?
//!
//! 1. Track pitch (YIN) on the reference segment and on your recording.
//! 2. For each moment the song has a pitch, look at yours within a quarter of
//!    a second: full marks up to 0.6 semitones away, none past 1.8, in any
//!    octave. This is how Karaoke marks a take as well.
//! 3. Where that moment is in your recording is taken from the clock, or, if
//!    that fits better, from where you began and ended: for who sings after
//!    the song, or slower.
//! 4. Singing on and on costs points.
//!
//! The reference is the *vocal guide* (mid channel, high-passed), or a user-
//! supplied vocal stem. On a full mix YIN is noisy, so nobody hits all of it
//! and 90% is full marks. An average of all distances, as used at first, let
//! even random notes pass; `examples/tune_check.rs` measures who does now.

use crate::dsp::yin::{yin, YinConfig};
use crate::practice::coach::Timing;

#[derive(Debug, Clone, Default)]
pub struct AttemptScore {
    /// 0..100
    pub total: f32,
    pub pitch: f32,
    pub coverage: f32,
    pub octave_shift: i32,
    pub hop_secs: f32,
    /// Reference pitch per frame (MIDI semitones) for plotting.
    pub ref_curve: Vec<Option<f32>>,
    /// Your pitch per frame, octave-shifted onto the reference.
    pub user_curve: Vec<Option<f32>>,
    pub message: String,
    /// Word by word, for the Timing exercise.
    pub timing: Option<Timing>,
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Semitones apart, ignoring octaves.
fn apart(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(12.0);
    d.min(12.0 - d)
}

/// Seconds a note may be early or late.
const SLACK: f32 = 0.25;

/// The share of the song's voiced moments that were hit. `at` tells where in
/// `user` a moment of `song` is, both counted in frames.
fn hits(song: &[Option<f32>], user: &[Option<f32>], slack: f32, at: impl Fn(f32) -> f32) -> f32 {
    let (mut all, mut hit) = (0, 0.0);
    for (i, s) in song.iter().enumerate() {
        let Some(s) = s else { continue };
        all += 1;
        let c = at(i as f32);
        let from = ((c - slack).max(0.0) as usize).min(user.len());
        let to = ((c + slack).max(0.0) as usize + 1).clamp(from, user.len());
        let off = user[from..to].iter().flatten().map(|u| apart(*s, *u));
        hit += ((1.8 - off.fold(f32::MAX, f32::min)) / 1.2).clamp(0.0, 1.0);
    }
    hit / all.max(1) as f32
}

/// The first and last frame with a voice in it.
fn ends(curve: &[Option<f32>]) -> (f32, f32) {
    let first = curve.iter().position(|x| x.is_some()).unwrap_or(0);
    let last = curve.iter().rposition(|x| x.is_some()).unwrap_or(0);
    (first as f32, last as f32)
}

/// Snap octave jumps in a pitch curve onto the median octave. Trackers often
/// flip an octave on dense mixes; scoring already ignores octaves, and this
/// keeps the plotted contour readable.
fn fold_octaves(curve: &mut [Option<f32>]) {
    let mut v: Vec<f32> = curve.iter().flatten().copied().collect();
    if v.is_empty() {
        return;
    }
    let m = median(&mut v);
    for x in curve.iter_mut().flatten() {
        *x -= ((*x - m) / 12.0).round() * 12.0;
    }
}

pub fn score_attempt(reference: &[f32], ref_sr: u32, user: &[f32], user_sr: u32) -> AttemptScore {
    score_attempt_at(reference, ref_sr, user, user_sr, 0.0, 1.0, 0.0)
}

/// As `score_attempt`, for a song played `semitones` higher and at `speed`:
/// the reference moves too, and all of a slow line takes longer to sing. The
/// recording begins `early` seconds before the line.
pub fn score_attempt_at(
    reference: &[f32],
    ref_sr: u32,
    user: &[f32],
    user_sr: u32,
    semitones: f32,
    speed: f32,
    early: f32,
) -> AttemptScore {
    // A full mix is far less periodic than a solo voice, so YIN needs a looser
    // aperiodicity threshold on the reference to find the sung melody at all.
    let ref_cfg = YinConfig {
        threshold: 0.3,
        ..YinConfig::default()
    };
    let rt = yin(reference, ref_sr, ref_cfg);
    let ut = yin(user, user_sr, YinConfig::default());
    let mut ref_curve = rt.semitones();
    for v in ref_curve.iter_mut().flatten() {
        *v += semitones;
    }
    fold_octaves(&mut ref_curve);
    let mut user_curve = ut.semitones();
    let r: Vec<f32> = ref_curve.iter().flatten().copied().collect();
    let u: Vec<f32> = user_curve.iter().flatten().copied().collect();

    let mut out = AttemptScore {
        hop_secs: rt.hop_secs,
        ref_curve,
        user_curve: user_curve.clone(),
        ..Default::default()
    };

    // In seconds of the song.
    let (rv, uv) = (rt.voiced_secs(), ut.voiced_secs() * speed);
    if ut.voiced_secs() < 0.25 {
        out.message = "No voice heard".into();
        return out;
    }
    let line_secs = reference.len() as f32 / ref_sr as f32;
    // Coverage: did you sing (about) as much as the line contains? Singing
    // slower or a bit faster is fine, leaving most of it out or rambling far
    // past it is not.
    let ratio = uv / rv.max(1e-3);
    out.coverage = if ratio < 0.7 {
        ratio / 0.7
    } else if ratio > 1.8 {
        1.8 / ratio
    } else {
        1.0
    }
    .clamp(0.0, 1.0)
        * 100.0;

    if rv < 0.25 || r.len() < 5 {
        // Spoken word / rap / the tracker lost the vocal under the band. There
        // is no melody to compare, so judge only whether you sang through
        // most of the line (about half its length voiced is typical).
        let ratio = uv / (0.5 * line_secs).max(0.25);
        out.coverage = (if ratio > 1.8 {
            1.8 / ratio
        } else {
            ratio.min(1.0)
        }) * 100.0;
        out.total = out.coverage;
        out.message = "No melody in this line, so only length was scored".into();
        return out;
    }

    let shift = ((median(&mut r.clone()) - median(&mut u.clone())) / 12.0).round() as i32;
    out.octave_shift = shift;
    let shift_st = shift as f32 * 12.0;
    for v in user_curve.iter_mut().flatten() {
        *v += shift_st;
    }
    out.user_curve = user_curve;

    let hop = ut.hop_secs;
    let per = rt.hop_secs / speed / hop;
    let by_clock = |i: f32| i * per + early / hop;
    let ((a, b), (c, d)) = (ends(&out.ref_curve), ends(&out.user_curve));
    let by_ends = |i: f32| c + (i - a) * (d - c) / (b - a).max(1.0);
    let hit = |at: &dyn Fn(f32) -> f32| hits(&out.ref_curve, &out.user_curve, SLACK / hop, at);
    out.pitch = (hit(&by_clock).max(hit(&by_ends)) / 0.9).min(1.0) * 100.0;
    // What was left out has cost points already.
    out.total = out.pitch * (1.8 / ratio).min(1.0);
    out.message = match out.total {
        t if t >= 85.0 => "On the melody".into(),
        t if t >= 65.0 => "Passed".into(),
        t if t >= 45.0 => "Off the melody in places".into(),
        _ => "Off the melody".into(),
    };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn melody(notes: &[(f32, f32)], sr: u32) -> Vec<f32> {
        let mut out = Vec::new();
        let mut phase = 0.0f32;
        for &(hz, secs) in notes {
            for _ in 0..(secs * sr as f32) as usize {
                phase += 2.0 * std::f32::consts::PI * hz / sr as f32;
                out.push(0.4 * phase.sin() + 0.15 * (2.0 * phase).sin());
            }
        }
        out
    }

    #[test]
    fn same_melody_slower_and_octave_down_scores_high() {
        let sr = 44100;
        let reference = melody(&[(440.0, 0.4), (494.0, 0.4), (554.0, 0.4)], sr);
        // Sung an octave lower and 1.5x slower.
        let user = melody(&[(220.0, 0.6), (247.0, 0.6), (277.0, 0.6)], 16000);
        let s = score_attempt(&reference, sr, &user, 16000);
        assert_eq!(s.octave_shift, 1);
        assert!(s.pitch > 90.0, "pitch {}", s.pitch);
        assert!(s.total > 75.0, "total {}", s.total);
    }

    #[test]
    fn a_slow_line_is_judged_by_its_own_length() {
        let sr = 44100;
        let notes = [(440.0, 0.4), (494.0, 0.4), (554.0, 0.4)];
        let reference = melody(&notes, sr);
        for speed in crate::practice::session::SPEEDS.map(|s| s as f32) {
            let slow = notes.map(|(hz, secs)| (hz, secs / speed));
            let whole = score_attempt_at(&reference, sr, &melody(&slow, sr), sr, 0.0, speed, 0.0);
            assert_eq!(whole.coverage, 100.0, "at {speed}");
            let part =
                score_attempt_at(&reference, sr, &melody(&slow[..1], sr), sr, 0.0, speed, 0.0);
            assert!(part.coverage < 60.0, "{} at {speed}", part.coverage);
        }
    }

    #[test]
    fn wrong_melody_scores_low() {
        let sr = 44100;
        let reference = melody(&[(440.0, 0.4), (494.0, 0.4), (554.0, 0.4)], sr);
        let user = melody(&[(370.0, 0.4), (330.0, 0.4), (311.0, 0.4)], sr);
        let s = score_attempt(&reference, sr, &user, sr);
        assert!(s.pitch < 50.0, "pitch {}", s.pitch);
    }

    #[test]
    fn a_hum_or_two_semitones_off_does_not_pass() {
        let sr = 44100;
        let notes = [262.0, 330.0, 392.0, 440.0, 349.0, 294.0].map(|hz| (hz, 0.5));
        let reference = melody(&notes, sr);
        let of = |user: &[(f32, f32)]| {
            let user = melody(user, sr);
            score_attempt(&reference, sr, &user, sr).total
        };
        assert!(of(&notes) > 95.0);
        for (name, user) in [
            ("hum", vec![(349.0, 3.0)]),
            (
                "off",
                notes
                    .map(|(hz, s)| (hz * 2f32.powf(2.0 / 12.0), s))
                    .to_vec(),
            ),
            ("half", notes[..3].to_vec()),
        ] {
            assert!(of(&user) < 65.0, "{name}: {}", of(&user));
        }
        // Everything sung, and then on and on.
        let more = [&notes[..], &notes[..], &notes[..]].concat();
        assert!(of(&more) < 65.0, "{}", of(&more));
    }

    #[test]
    fn a_recording_may_begin_before_the_line() {
        let sr = 16000;
        let reference = melody(
            &[(262.0, 0.5), (330.0, 0.5), (392.0, 0.5), (294.0, 0.5)],
            sr,
        );
        let mut user = vec![0.0; sr as usize];
        user.extend(&reference);
        // A cough at the start, so that its ends say nothing.
        user[..4000].copy_from_slice(&melody(&[(150.0, 0.25)], sr));
        let s = score_attempt_at(&reference, sr, &user, sr, 0.0, 1.0, 1.0);
        assert!(s.total > 90.0, "{}", s.total);
    }

    #[test]
    fn silence_scores_zero() {
        let reference = melody(&[(440.0, 1.0)], 44100);
        let s = score_attempt(&reference, 44100, &vec![0.0; 44100], 44100);
        assert_eq!(s.total, 0.0);
    }
}
