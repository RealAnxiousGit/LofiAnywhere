use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChordSpec {
    pub roman: String,
    pub symbol: String,
    pub bass_root: u8,
    pub bass_fifth: u8,
    pub voicing: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct MoodPreset {
    pub id: String,
    pub label: String,
    pub progressions: Vec<(String, String, Vec<&'static str>)>,
}

pub fn midi_to_freq(midi: u8) -> f32 {
    440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
}

pub fn parse_root_pc(root: &str) -> u8 {
    match root.trim().to_ascii_uppercase().as_str() {
        "C" => 0,
        "C#" | "DB" => 1,
        "D" => 2,
        "D#" | "EB" => 3,
        "E" => 4,
        "F" => 5,
        "F#" | "GB" => 6,
        "G" => 7,
        "G#" | "AB" => 8,
        "A" => 9,
        "A#" | "BB" => 10,
        "B" => 11,
        _ => 2, // Default D
    }
}

pub fn pc_name(pc: u8) -> &'static str {
    NOTE_NAMES[(pc % 12) as usize]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChordQuality {
    Maj9,
    Maj7,
    Min9,
    Min11,
    Dom13,
    Dom7b9,
    Dom7Sharp9,
    HalfDim7,
}

fn parse_roman_token(token: &str, key_mode: &str) -> (i8, ChordQuality, &'static str) {
    let clean = token.trim();
    let lower = clean.to_ascii_lowercase();
    let minor_key = key_mode.eq_ignore_ascii_case("minor") || key_mode.eq_ignore_ascii_case("dorian");

    let (deg_str, rest) = if let Some(stripped) = clean.strip_prefix("bVII") {
        ("bVII", stripped)
    } else if let Some(stripped) = clean.strip_prefix("bvii") {
        ("bvii", stripped)
    } else if let Some(stripped) = clean.strip_prefix("bVI") {
        ("bVI", stripped)
    } else if let Some(stripped) = clean.strip_prefix("bvi") {
        ("bvi", stripped)
    } else if let Some(stripped) = clean.strip_prefix("bIII") {
        ("bIII", stripped)
    } else if let Some(stripped) = clean.strip_prefix("bII") {
        ("bII", stripped)
    } else if let Some(stripped) = clean.strip_prefix("VII") {
        ("VII", stripped)
    } else if let Some(stripped) = clean.strip_prefix("vii") {
        ("vii", stripped)
    } else if let Some(stripped) = clean.strip_prefix("III") {
        ("III", stripped)
    } else if let Some(stripped) = clean.strip_prefix("iii") {
        ("iii", stripped)
    } else if let Some(stripped) = clean.strip_prefix("VI") {
        ("VI", stripped)
    } else if let Some(stripped) = clean.strip_prefix("vi") {
        ("vi", stripped)
    } else if let Some(stripped) = clean.strip_prefix("IV") {
        ("IV", stripped)
    } else if let Some(stripped) = clean.strip_prefix("iv") {
        ("iv", stripped)
    } else if let Some(stripped) = clean.strip_prefix("II") {
        ("II", stripped)
    } else if let Some(stripped) = clean.strip_prefix("ii") {
        ("ii", stripped)
    } else if let Some(stripped) = clean.strip_prefix("V") {
        ("V", stripped)
    } else if let Some(stripped) = clean.strip_prefix("v") {
        ("v", stripped)
    } else if let Some(stripped) = clean.strip_prefix("I") {
        ("I", stripped)
    } else if let Some(stripped) = clean.strip_prefix("i") {
        ("i", stripped)
    } else {
        ("ii", "9")
    };

    let offset: i8 = match deg_str.to_ascii_lowercase().as_str() {
        "i" => 0,
        "bii" => 1,
        "ii" => 2,
        "biii" => 3,
        "iii" => {
            if minor_key {
                3
            } else {
                4
            }
        }
        "iv" => 5,
        "v" => 7,
        "bvi" => 8,
        "vi" => {
            if minor_key {
                8
            } else {
                9
            }
        }
        "bvii" => 10,
        "vii" => 11,
        _ => 2,
    };

    let rest_l = rest.to_ascii_lowercase();
    let is_upper_deg = deg_str.chars().any(|c| c.is_ascii_uppercase());

    let (quality, suffix) = if rest_l.contains("m7b5") || rest_l.contains("ø") {
        (ChordQuality::HalfDim7, "m7b5")
    } else if rest_l.contains("7#9") {
        (ChordQuality::Dom7Sharp9, "7#9")
    } else if rest_l.contains("7b9") {
        (ChordQuality::Dom7b9, "7b9")
    } else if rest_l.contains("13") {
        (ChordQuality::Dom13, "13")
    } else if rest_l.contains("maj9") {
        (ChordQuality::Maj9, "maj9")
    } else if rest_l.contains("maj7") {
        (ChordQuality::Maj7, "maj7")
    } else if rest_l.contains("11") {
        (ChordQuality::Min11, "m11")
    } else if rest_l.contains("9") {
        if is_upper_deg && deg_str != "I" && deg_str != "IV" && deg_str != "bVI" && deg_str != "bIII" {
            (ChordQuality::Dom13, "13")
        } else if is_upper_deg {
            (ChordQuality::Maj9, "maj9")
        } else {
            (ChordQuality::Min9, "m9")
        }
    } else if rest_l.contains('7') {
        if deg_str == "V" || deg_str == "bVII" || deg_str == "bVI" && lower.contains("bvi7") {
            (ChordQuality::Dom13, "13")
        } else if is_upper_deg {
            (ChordQuality::Maj9, "maj9")
        } else {
            (ChordQuality::Min9, "m9")
        }
    } else if is_upper_deg {
        (ChordQuality::Maj9, "maj9")
    } else {
        (ChordQuality::Min9, "m9")
    };

    (offset, quality, suffix)
}

/// Generates rootless/shell jazz pitch classes (never a 3-note 1-3-5 triad).
fn shell_intervals(quality: ChordQuality) -> [u8; 4] {
    match quality {
        // 3rd, 5th, 7th, 9th
        ChordQuality::Maj9 => [4, 7, 11, 14],
        // 3rd, 6th(13th), 7th, 9th for lush rootless major 7th
        ChordQuality::Maj7 => [4, 9, 11, 14],
        // b3rd, 5th, b7th, 9th
        ChordQuality::Min9 => [3, 7, 10, 14],
        // b3rd, 11th, b7th, 9th
        ChordQuality::Min11 => [3, 5, 10, 14],
        // 3rd, 13th, b7th, 9th (classic Bill Evans / Rhodes 13 shell)
        ChordQuality::Dom13 => [4, 9, 10, 14],
        // 3rd, b9th, b7th, 13th
        ChordQuality::Dom7b9 => [4, 13, 10, 21],
        // 3rd, #9th, b7th, 5th
        ChordQuality::Dom7Sharp9 => [4, 15, 10, 7],
        // b3rd, b5th, b7th, 11th
        ChordQuality::HalfDim7 => [3, 6, 10, 17],
    }
}

fn build_candidate_voicings(chord_root_pc: u8, intervals: [u8; 4]) -> Vec<Vec<u8>> {
    // Generate closed and drop-2 inversions transposed into warm mid register (MIDI 50..=76)
    let pcs: Vec<u8> = intervals.iter().map(|i| (chord_root_pc + i) % 12).collect();
    let mut candidates = Vec::new();

    for inv in 0..4 {
        let mut base_notes = Vec::with_capacity(4);
        let mut prev_pitch = 48 + pcs[inv] as i32;
        base_notes.push(prev_pitch);
        for step in 1..4 {
            let pc = pcs[(inv + step) % 4] as i32;
            let mut n = (prev_pitch / 12) * 12 + pc;
            while n <= prev_pitch {
                n += 12;
            }
            base_notes.push(n);
            prev_pitch = n;
        }

        // Shift across octaves so all notes remain inside warm mid register [50, 76]
        for oct in [-12i32, 0, 12] {
            let shifted: Vec<i32> = base_notes.iter().map(|n| n + oct).collect();
            if shifted.iter().all(|&n| (50..=76).contains(&n)) {
                candidates.push(shifted.into_iter().map(|n| n as u8).collect());
            }
        }
    }

    if candidates.is_empty() {
        candidates.push(
            intervals
                .iter()
                .map(|i| 52 + ((chord_root_pc + i) % 12))
                .collect(),
        );
    }
    candidates
}

/// Evaluates voice-leading cost between sorted pitch voicings, rewarding stationary common tones.
pub fn voice_leading_cost(prev: &[u8], next: &[u8]) -> i32 {
    if prev.is_empty() || next.is_empty() {
        return 0;
    }
    let len = prev.len().min(next.len());
    let mut cost = 0;
    for i in 0..len {
        let diff = (prev[i] as i32 - next[i] as i32).abs();
        cost += if diff == 0 { 0 } else { diff };
    }
    // Slight preference for mid-register warmth around MIDI 63 (Eb4)
    let avg: i32 = next.iter().map(|&n| n as i32).sum::<i32>() / next.len() as i32;
    cost + (avg - 63).abs() / 3
}

pub fn voice_lead_chord(
    prev_voicing: Option<&[u8]>,
    key_root_pc: u8,
    key_mode: &str,
    roman: &str,
) -> ChordSpec {
    let (offset, quality, suffix) = parse_roman_token(roman, key_mode);
    let chord_root_pc = ((key_root_pc as i8 + offset).rem_euclid(12)) as u8;
    let intervals = shell_intervals(quality);
    let candidates = build_candidate_voicings(chord_root_pc, intervals);

    let chosen = if let Some(prev) = prev_voicing {
        candidates
            .into_iter()
            .min_by_key(|cand| voice_leading_cost(prev, cand))
            .unwrap_or_else(|| vec![55, 59, 62, 66])
    } else {
        candidates
            .into_iter()
            .min_by_key(|cand| {
                let avg = cand.iter().map(|&n| n as i32).sum::<i32>() / cand.len() as i32;
                (avg - 62).abs()
            })
            .unwrap_or_else(|| vec![55, 59, 62, 66])
    };

    // Place bass root in warm sub-bass range MIDI 36..=47
    let mut bass_root = 36 + chord_root_pc;
    if bass_root < 36 {
        bass_root += 12;
    }
    let bass_fifth = bass_root + 7;

    ChordSpec {
        roman: roman.to_string(),
        symbol: format!("{}{}", pc_name(chord_root_pc), suffix),
        bass_root,
        bass_fifth,
        voicing: chosen,
    }
}

pub fn voice_lead_progression(key_root: &str, key_mode: &str, romans: &[String]) -> Vec<ChordSpec> {
    let root_pc = parse_root_pc(key_root);
    let mut out = Vec::with_capacity(romans.len());
    let mut prev: Option<Vec<u8>> = None;

    for r in romans {
        let chord = voice_lead_chord(prev.as_deref(), root_pc, key_mode, r);
        prev = Some(chord.voicing.clone());
        out.push(chord);
    }
    out
}

pub fn mood_progression_bank(mood: &str) -> Vec<(&'static str, &'static str, Vec<&'static str>)> {
    match mood {
        "melancholic" => vec![
            ("F", "minor", vec!["iv9", "bVII13", "Imaj9", "bVImaj7"]),
            ("C", "minor", vec!["i9", "bVImaj7", "iv11", "V7b9"]),
            ("G", "minor", vec!["i9", "iv9", "bVII13", "bIIImaj9"]),
            ("E", "minor", vec!["iv9", "bIII", "ii7b5", "V7#9"]),
            ("A", "minor", vec!["i11", "bVImaj9", "ii7b5", "V7b9"]),
            ("D", "minor", vec!["iv9", "i9", "bIIImaj9", "V7#9"]),
            ("Bb", "minor", vec!["i9", "bIIImaj7", "iv11", "bIImaj9"]),
        ],
        "late_night" => vec![
            ("Eb", "major", vec!["Imaj9", "iii9", "vi9", "ii11"]),
            ("Ab", "major", vec!["IVmaj9", "iii9", "vi9", "V13"]),
            ("D", "dorian", vec!["i9", "IV13", "i9", "bVII13"]),
            ("Bb", "major", vec!["Imaj9", "vi9", "ii9", "V13"]),
            ("Db", "major", vec!["IVmaj9", "V7#9", "iii9", "vi11"]),
            ("F", "dorian", vec!["i11", "bVII13", "IV13", "V7b9"]),
            ("E", "major", vec!["Imaj9", "bVII13", "IVmaj9", "iv9"]),
        ],
        "rainy_study" => vec![
            ("A", "minor", vec!["ii7b5", "V7b9", "i9", "iv11"]),
            ("G", "major", vec!["IVmaj9", "V13", "iii9", "vi9"]),
            ("F", "major", vec!["Imaj9", "V13", "vi9", "IVmaj9"]),
            ("C", "dorian", vec!["i11", "IV13", "bVImaj7", "V7b9"]),
            ("Eb", "major", vec!["ii11", "bIImaj9", "Imaj9", "vi9"]),
            ("D", "minor", vec!["i9", "bVII13", "bVImaj9", "iv11"]),
            ("Ab", "major", vec!["Imaj9", "iv9", "iii9", "bIII"]),
        ],
        _ => vec![
            ("D", "minor", vec!["ii9", "V13", "Imaj9", "vi9"]),
            ("F", "major", vec!["ii9", "V13", "Imaj9", "IVmaj9"]),
            ("Bb", "major", vec!["ii11", "V13", "Imaj9", "V7b9"]),
            ("C", "major", vec!["ii9", "V13", "iii9", "vi9"]),
            ("G", "major", vec!["IVmaj9", "iii9", "ii11", "V13"]),
            ("Eb", "major", vec!["vi9", "ii11", "V13", "Imaj7"]),
            ("A", "minor", vec!["ii9", "bII13", "Imaj9", "vi11"]),
        ],
    }
}

/// Checks whether a MIDI voicing collapses to a basic 3-note major/minor triad (forbidden by lofi-audio-craft).
pub fn is_basic_triad(voicing: &[u8]) -> bool {
    let pcs: BTreeSet<u8> = voicing.iter().map(|n| n % 12).collect();
    if pcs.len() != 3 {
        return false;
    }
    let vec_pcs: Vec<u8> = pcs.into_iter().collect();
    for root in &vec_pcs {
        let third_maj = (root + 4) % 12;
        let third_min = (root + 3) % 12;
        let fifth = (root + 7) % 12;
        if vec_pcs.contains(&fifth) && (vec_pcs.contains(&third_maj) || vec_pcs.contains(&third_min)) {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone)]
pub struct VibeSeed {
    pub key_root: String,
    pub mode: String,
    pub mood: String,
    pub chords: Vec<String>,
    pub bpm: f32,
    pub swing: f32,
    pub eq_preset: String,
    pub seed: u64,
}

pub fn encode_vibe_seed(v: &VibeSeed) -> String {
    let key_tag = if v.mode.eq_ignore_ascii_case("minor") {
        format!("{}m", v.key_root)
    } else {
        v.key_root.clone()
    };
    format!(
        "KEY:{}|MOOD:{}|PROG:{}|BPM:{}|SWING:{}|EQ:{}|SEED:{}",
        key_tag,
        v.mood,
        v.chords.join("-"),
        v.bpm.round() as u32,
        (v.swing * 100.0).round() as u32,
        v.eq_preset,
        v.seed
    )
}

pub fn decode_vibe_seed(input: &str) -> Result<VibeSeed, String> {
    let mut key_root = "D".to_string();
    let mut mode = "minor".to_string();
    let mut mood = "custom".to_string();
    let mut chords = vec!["ii9".into(), "V13".into(), "Imaj9".into(), "vi9".into()];
    let mut bpm = 76.0;
    let mut swing = 0.58;
    let mut eq_preset = "flat".to_string();
    let mut seed = 104729_u64;
    let mut saw_any = false;

    for part in input.trim().split('|') {
        let Some((k, v)) = part.split_once(':') else {
            continue;
        };
        let val = v.trim();
        match k.trim().to_ascii_uppercase().as_str() {
            "KEY" => {
                saw_any = true;
                if val.ends_with('m') && val.len() >= 2 && !val.eq_ignore_ascii_case("maj") {
                    mode = "minor".to_string();
                    key_root = val[..val.len() - 1].to_string();
                } else {
                    mode = "major".to_string();
                    key_root = val.to_string();
                }
            }
            "MOOD" => {
                saw_any = true;
                mood = val.to_ascii_lowercase();
            }
            "PROG" => {
                saw_any = true;
                let parsed: Vec<String> = val
                    .split('-')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .take(8)
                    .collect();
                if !parsed.is_empty() {
                    chords = parsed;
                }
            }
            "BPM" => {
                if let Ok(b) = val.parse::<f32>() {
                    bpm = b.clamp(58.0, 96.0);
                    saw_any = true;
                }
            }
            "SWING" => {
                if let Ok(sw) = val.parse::<f32>() {
                    swing = (sw / 100.0).clamp(0.50, 0.65);
                    saw_any = true;
                }
            }
            "EQ" => {
                eq_preset = val.to_ascii_lowercase();
            }
            "SEED" => {
                if let Ok(s) = val.parse::<u64>() {
                    seed = s;
                    saw_any = true;
                }
            }
            _ => {}
        }
    }

    if !saw_any {
        return Err("Invalid vibe seed format. Expected KEY:...|PROG:...".to_string());
    }
    Ok(VibeSeed {
        key_root,
        mode,
        mood,
        chords,
        bpm,
        swing,
        eq_preset,
        seed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_basic_triads_generated_for_any_mood() {
        for mood in ["jazzy", "melancholic", "late_night", "rainy_study"] {
            for (root, mode, prog) in mood_progression_bank(mood) {
                let romans: Vec<String> = prog.into_iter().map(String::from).collect();
                let chords = voice_lead_progression(root, mode, &romans);
                for c in chords {
                    assert!(
                        c.voicing.len() >= 4,
                        "Expected 4+ note shell voicing for {}, got {:?}",
                        c.symbol,
                        c.voicing
                    );
                    assert!(
                        !is_basic_triad(&c.voicing),
                        "Basic triad detected for {}: {:?}",
                        c.symbol,
                        c.voicing
                    );
                }
            }
        }
    }

    #[test]
    fn voice_leading_minimizes_semitone_distance() {
        let romans = vec!["ii9".into(), "V13".into(), "Imaj9".into(), "vi9".into()];
        let chords = voice_lead_progression("F", "major", &romans);
        for pair in chords.windows(2) {
            let cost: i32 = pair[0]
                .voicing
                .iter()
                .zip(pair[1].voicing.iter())
                .map(|(a, b)| (*a as i32 - *b as i32).abs())
                .sum();
            assert!(
                cost <= 14,
                "Voice leading jump too large between {} ({:?}) and {} ({:?}): {}",
                pair[0].symbol,
                pair[0].voicing,
                pair[1].symbol,
                pair[1].voicing,
                cost
            );
        }
    }

    #[test]
    fn vibe_seed_round_trip() {
        let seed = VibeSeed {
            key_root: "D".into(),
            mode: "minor".into(),
            mood: "jazzy".into(),
            chords: vec!["ii9".into(), "V13".into(), "Imaj9".into(), "vi9".into()],
            bpm: 76.0,
            swing: 0.58,
            eq_preset: "background_focus".into(),
            seed: 424242,
        };
        let text = encode_vibe_seed(&seed);
        let decoded = decode_vibe_seed(&text).expect("Should decode valid seed");
        assert_eq!(decoded.key_root, "D");
        assert_eq!(decoded.mode, "minor");
        assert_eq!(decoded.chords, seed.chords);
        assert_eq!(decoded.seed, 424242);
    }
}
