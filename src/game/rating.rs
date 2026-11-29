//! Quaver QSS difficulty, Quaver rating, and osu!mania performance.
//!
//! Difficulty is a faithful port of Quaver.API `DifficultyProcessorKeys` v0.0.5
//! (<https://github.com/Quaver/Quaver.API>), including upstream behavior that
//! the live rating still uses:
//!
//! - Odd key counts run the whole solver twice. The second pass keeps the
//!   first pass's objects, so chords can merge further and strain accumulates.
//!   The center lane is resolved on the first pass (left hand) and stays there.
//! - Jack manipulation is written into the roll-manipulation multiplier.
//! - Chord clumping does not refresh the group's end time. After a group is
//!   removed, the object that shifts into that index is skipped.
//!
//! Quaver rating is `difficulty * (accuracy / 98)^6`.
//!
//! osu!mania pp is the score-v2 lazer formula with a mod multiplier of 1.
//! Star rating here is only the heuristic `quaver_difficulty / 4.4`.
//!
//! Judgment counts use this mapping. Marvelous and osu 320 are left at zero:
//! Perfect → Quaver Perf / osu 300, Great → Great / 200, Good → Good / 100,
//! Bad → Okay / 50, Miss → Miss.

const LN_END_THRESHOLD_MS: f32 = 42.0;
const CHORD_CLUMP_TOLERANCE_MS: f32 = 8.0;

const S_JACK_LOWER: f32 = 40.0;
const S_JACK_UPPER: f32 = 320.0;
const S_JACK_MAX: f32 = 68.0;
const S_JACK_EXP: f32 = 1.17;
const T_JACK_LOWER: f32 = 40.0;
const T_JACK_UPPER: f32 = 330.0;
const T_JACK_MAX: f32 = 70.0;
const T_JACK_EXP: f32 = 1.14;
const ROLL_LOWER: f32 = 30.0;
const ROLL_UPPER: f32 = 230.0;
const ROLL_MAX: f32 = 55.0;
const ROLL_EXP: f32 = 1.13;
const BRACKET_LOWER: f32 = 30.0;
const BRACKET_UPPER: f32 = 230.0;
const BRACKET_MAX: f32 = 56.0;
const BRACKET_EXP: f32 = 1.13;

const LN_BASE_MULT: f32 = 0.6;
const LN_LAYER_TOLERANCE: f32 = 60.0;
const LN_LAYER_THRESHOLD: f32 = 93.7;
const LN_RELEASE_AFTER: f32 = 1.0;
const LN_RELEASE_BEFORE: f32 = 1.3;
const LN_TAP: f32 = 1.05;

const VIBRO_DURATION: f32 = 88.2;
const VIBRO_TOLERANCE: f32 = 88.2;
const VIBRO_MULT: f32 = 0.75;
const VIBRO_LENGTH_MULT: f32 = 0.3;
const VIBRO_MAX_LENGTH: f32 = 6.0;

const ROLL_RATIO_TOLERANCE: f32 = 2.0;
const ROLL_RATIO_MULT: f32 = 0.25;
const ROLL_LENGTH_MULT: f32 = 0.6;
const ROLL_MAX_LENGTH: f32 = 14.0;

const THUMB: i32 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hand {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    None,
    SimpleJack,
    TechnicalJack,
    Roll,
    Bracket,
}

#[derive(Clone, Copy)]
struct RawNote {
    start: i32,
    /// `0` for a tap. Only an end time `> 0` is a long note.
    end: i32,
    /// 0-based column.
    column: i32,
}

#[derive(Clone, Copy)]
struct QHit {
    finger: i32,
    ln_mult: f32,
}

struct QData {
    hits: Vec<QHit>,
    /// Index of the next same-hand object, or `-1`.
    next: i32,
    start_time: f32,
    end_time: f32,
    coeff: f32,
    /// Roll manipulation, and also jack manipulation (upstream stores both here).
    roll_manip_mult: f32,
    /// Accumulates across passes. Odd key counts rely on that.
    total_strain: f32,
    hand: Hand,
    action: Action,
    action_dur_ms: f32,
    finger_state: i32,
}

struct Qss {
    notes: Vec<RawNote>,
    key_count: i32,
    map_length: i32,
    avg_density: f32,
    data: Vec<QData>,
}

/// Quaver QSS v0.0.5 difficulty for one chart.
///
/// `notes` are `(start_ms, end_ms, column)` with 0-based columns. A long note
/// is `Some(end)` with `end > 0`; `None` and non-positive ends are taps.
/// `rate` is the playback rate (`<= 0` is treated as `1.0`). Charts with fewer
/// than two notes return `0`.
pub fn quaver_difficulty(notes: &[(i32, Option<i32>, u8)], key_count: u8, mut rate: f32) -> f64 {
    if notes.len() < 2 {
        return 0.0;
    }
    if rate <= 0.0 {
        rate = 1.0;
    }

    let mut sorted: Vec<RawNote> = notes
        .iter()
        .map(|&(start, end, column)| RawNote {
            start,
            end: match end {
                Some(end) if end > 0 => end,
                _ => 0,
            },
            column: i32::from(column),
        })
        .collect();
    // Qua files are sorted by start time; match that with a stable sort.
    sorted.sort_by(|a, b| a.start.cmp(&b.start));

    let mut solver = Qss::new(sorted, i32::from(key_count));
    if key_count % 2 == 0 {
        f64::from(solver.compute(rate, Hand::Right))
    } else {
        // Second pass stacks onto the first pass's objects. `a + b` is f32.
        let a = solver.compute(rate, Hand::Left);
        let b = solver.compute(rate, Hand::Right);
        f64::from(a + b) / 2.0
    }
}

/// Quaver accuracy in `0..=100`.
///
/// The arguments are Perf, Great, Good, Okay, and Miss. Marvelous is 0.
/// Weights are Perf 98.25, Great 65, Good 25, Okay -100, Miss -50. The ratio
/// is clamped at 0 before scaling back to a percentage.
pub fn quaver_accuracy(perfect: u32, great: u32, good: u32, bad: u32, miss: u32) -> f64 {
    let n_perf = f64::from(perfect);
    let n_great = f64::from(great);
    let n_good = f64::from(good);
    let n_okay = f64::from(bad);
    let n_miss = f64::from(miss);
    let total = n_perf + n_great + n_good + n_okay + n_miss;
    if total <= 0.0 {
        return 0.0;
    }
    let sum = 98.25 * n_perf + 65.0 * n_great + 25.0 * n_good - 100.0 * n_okay - 50.0 * n_miss;
    (sum / (total * 100.0)).max(0.0) * 100.0
}

/// `difficulty * (accuracy / 98)^6`.
pub fn quaver_rating(difficulty: f64, accuracy: f64) -> f64 {
    difficulty * (accuracy / 98.0).powf(6.0)
}

/// osu!mania pp from the score-v2 lazer formula.
///
/// `n300` / `n200` / `n100` / `n50` / `n_miss` are osu judgments. 320 counts
/// are fixed at 0. No No Fail or Easy multiplier is applied.
pub fn osu_mania_pp(star: f64, n300: u32, n200: u32, n100: u32, n50: u32, n_miss: u32) -> f64 {
    osu_mania_pp_counted(
        star,
        0.0,
        f64::from(n300),
        f64::from(n200),
        f64::from(n100),
        f64::from(n50),
        f64::from(n_miss),
    )
}

/// Rough osu!mania star rating, `quaver_diff / 4.4`.
///
/// This is a linear fit over converted ranked charts, not osu's star algorithm.
/// Individual charts can sit well off the line.
pub fn osu_estimate_star_rating(quaver_diff: f64) -> f64 {
    quaver_diff / 4.4
}

/// Quaver rating and an osu!mania pp estimate for the same score.
///
/// `osu_star` comes from [`osu_estimate_star_rating`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatingEstimate {
    pub quaver_diff: f64,
    pub quaver_acc: f64,
    pub quaver_rating: f64,
    pub osu_star: f64,
    pub osu_pp: f64,
}

/// Estimate both ratings from a precomputed Quaver difficulty and judgment counts.
///
/// Counts are Perfect, Great, Good, Bad, Miss, mapped as in [`quaver_accuracy`]
/// and [`osu_mania_pp`].
pub fn estimate_from_counts(
    quaver_diff: f64,
    perfect: u32,
    great: u32,
    good: u32,
    bad: u32,
    miss: u32,
) -> RatingEstimate {
    let quaver_acc = quaver_accuracy(perfect, great, good, bad, miss);
    let osu_star = osu_estimate_star_rating(quaver_diff);
    RatingEstimate {
        quaver_diff,
        quaver_acc,
        quaver_rating: quaver_rating(quaver_diff, quaver_acc),
        osu_star,
        osu_pp: osu_mania_pp(osu_star, perfect, great, good, bad, miss),
    }
}

fn osu_mania_custom_accuracy(
    n320: f64,
    n300: f64,
    n200: f64,
    n100: f64,
    n50: f64,
    n_miss: f64,
) -> f64 {
    let total = n320 + n300 + n200 + n100 + n50 + n_miss;
    if total <= 0.0 {
        return 0.0;
    }
    (320.0 * n320 + 300.0 * n300 + 200.0 * n200 + 100.0 * n100 + 50.0 * n50) / (total * 320.0)
}

fn osu_mania_pp_counted(
    star: f64,
    n320: f64,
    n300: f64,
    n200: f64,
    n100: f64,
    n50: f64,
    n_miss: f64,
) -> f64 {
    let total_hits = n320 + n300 + n200 + n100 + n50 + n_miss;
    if total_hits <= 0.0 {
        return 0.0;
    }
    let acc = osu_mania_custom_accuracy(n320, n300, n200, n100, n50, n_miss).clamp(0.0, 1.0);
    8.0 * (star - 0.15).max(0.05).powf(2.2)
        * (5.0 * acc - 4.0).max(0.0)
        * (1.0 + 0.1 * (total_hits / 1500.0).min(1.0))
}

fn lane_to_finger(lane: i32, key_count: i32) -> i32 {
    let half = key_count / 2;
    if key_count <= 9 {
        if key_count % 2 == 0 {
            if lane <= half {
                return 1 << (half - lane);
            }
            return 1 << (lane - (half + 1));
        }
        if lane <= half {
            return 1 << (half - lane);
        }
        if lane == half + 1 {
            return THUMB;
        }
        return 1 << (lane - (half + 2));
    }
    THUMB
}

fn lane_to_hand(lane: i32, key_count: i32, assume_hand: Hand) -> Hand {
    let half = key_count / 2;
    if key_count % 2 == 0 {
        return if lane <= half {
            Hand::Left
        } else {
            Hand::Right
        };
    }
    if lane <= half {
        Hand::Left
    } else if lane == half + 1 {
        assume_hand
    } else {
        Hand::Right
    }
}

fn coefficient(
    avg_density: f32,
    duration: f32,
    x_min: f32,
    x_max: f32,
    strain_max: f32,
    exp: f32,
) -> f32 {
    const LOWEST_DIFFICULTY: f32 = 1.0;
    const DENSITY_MULTIPLIER: f32 = 0.266;
    const DENSITY_DIFFICULTY_MIN: f32 = 0.4;
    let ratio = (1.0 - (duration - x_min) / (x_max - x_min)).max(0.0);
    if ratio == 0.0 && avg_density < 4.0 {
        if avg_density < 1.0 {
            return DENSITY_DIFFICULTY_MIN;
        }
        return avg_density * DENSITY_MULTIPLIER + 0.134;
    }
    LOWEST_DIFFICULTY + (strain_max - LOWEST_DIFFICULTY) * ratio.powf(exp)
}

impl Qss {
    fn new(notes: Vec<RawNote>, key_count: i32) -> Self {
        let mut map_length = 0i32;
        for note in &notes {
            map_length = map_length.max(note.start.max(note.end));
        }
        Self {
            notes,
            key_count,
            map_length,
            avg_density: 0.0,
            data: Vec::new(),
        }
    }

    fn compute(&mut self, rate: f32, assume_hand: Hand) -> f32 {
        self.compute_note_density(rate);
        if self.data.is_empty() {
            self.compute_base_strain_states(rate, assume_hand);
        } else {
            // Later passes keep the hand chosen on the first pass. Scratch
            // fields reset; `total_strain` is intentionally left in place.
            for group in &mut self.data {
                group.next = -1;
                group.action_dur_ms = 0.0;
                group.coeff = 1.0;
                group.action = Action::None;
                group.roll_manip_mult = 1.0;
            }
        }
        self.compute_for_chords();
        self.compute_for_finger_actions();
        self.compute_for_roll_manipulation();
        self.compute_for_jack_manipulation();
        self.compute_for_ln_multiplier();
        self.calculate_overall_difficulty()
    }

    fn compute_note_density(&mut self, rate: f32) {
        if self.map_length <= 0 {
            self.avg_density = 0.0;
            return;
        }
        let notes = self.notes.len() as f32;
        let length = self.map_length as f32;
        self.avg_density = 1000.0 * notes / (length * (-0.5 * rate + 1.5));
    }

    fn compute_base_strain_states(&mut self, rate: f32, assume_hand: Hand) {
        for note in &self.notes {
            let start = note.start as f32 / rate;
            let end = note.end as f32 / rate;
            let lane = note.column + 1;
            self.data.push(QData {
                hits: vec![QHit {
                    finger: lane_to_finger(lane, self.key_count),
                    ln_mult: 1.0,
                }],
                next: -1,
                start_time: start,
                end_time: end,
                coeff: 1.0,
                roll_manip_mult: 1.0,
                total_strain: 0.0,
                hand: lane_to_hand(lane, self.key_count, assume_hand),
                action: Action::None,
                action_dur_ms: 0.0,
                finger_state: 0,
            });
        }
    }

    fn compute_for_chords(&mut self) {
        let mut i = 0;
        while i + 1 < self.data.len() {
            let mut j = i + 1;
            while j < self.data.len() {
                let ms_diff = self.data[j].start_time - self.data[i].start_time;
                if ms_diff > CHORD_CLUMP_TOLERANCE_MS {
                    break;
                }
                if ms_diff.abs() <= CHORD_CLUMP_TOLERANCE_MS
                    && self.data[i].hand == self.data[j].hand
                {
                    let incoming = self.data[j].hits.clone();
                    for hit in incoming {
                        let duplicate = self.data[i]
                            .hits
                            .iter()
                            .any(|have| have.finger == hit.finger);
                        if !duplicate {
                            self.data[i].hits.push(hit);
                        }
                    }
                    // Do not update end_time. Incrementing `j` after the
                    // removal skips the object that just shifted down.
                    self.data.remove(j);
                }
                j += 1;
            }
            i += 1;
        }
        for group in &mut self.data {
            group.finger_state = 0;
            for hit in &group.hits {
                group.finger_state |= hit.finger;
            }
        }
    }

    fn compute_for_finger_actions(&mut self) {
        let len = self.data.len();
        if len < 2 {
            return;
        }
        let avg_density = self.avg_density;
        for i in 0..len - 1 {
            for j in i + 1..len {
                if self.data[i].hand != self.data[j].hand
                    || self.data[j].start_time <= self.data[i].start_time
                {
                    continue;
                }
                let finger_state = self.data[i].finger_state;
                let next_state = self.data[j].finger_state;
                let action_jack_found = (finger_state & next_state) != 0;
                let action_chord_found = self.data[i].hits.len() > 1 || self.data[j].hits.len() > 1;
                let action_same_state = finger_state == next_state;
                let action_duration = self.data[j].start_time - self.data[i].start_time;
                let (action, coeff) = if !action_chord_found && !action_same_state {
                    (
                        Action::Roll,
                        coefficient(
                            avg_density,
                            action_duration,
                            ROLL_LOWER,
                            ROLL_UPPER,
                            ROLL_MAX,
                            ROLL_EXP,
                        ),
                    )
                } else if action_same_state {
                    (
                        Action::SimpleJack,
                        coefficient(
                            avg_density,
                            action_duration,
                            S_JACK_LOWER,
                            S_JACK_UPPER,
                            S_JACK_MAX,
                            S_JACK_EXP,
                        ),
                    )
                } else if action_jack_found {
                    (
                        Action::TechnicalJack,
                        coefficient(
                            avg_density,
                            action_duration,
                            T_JACK_LOWER,
                            T_JACK_UPPER,
                            T_JACK_MAX,
                            T_JACK_EXP,
                        ),
                    )
                } else {
                    (
                        Action::Bracket,
                        coefficient(
                            avg_density,
                            action_duration,
                            BRACKET_LOWER,
                            BRACKET_UPPER,
                            BRACKET_MAX,
                            BRACKET_EXP,
                        ),
                    )
                };
                let group = &mut self.data[i];
                group.next = j as i32;
                group.action_dur_ms = action_duration;
                group.action = action;
                group.coeff = coeff;
                break;
            }
        }
    }

    fn compute_for_roll_manipulation(&mut self) {
        let mut manipulation_index = 0.0f32;
        for i in 0..self.data.len() {
            let mut manipulation_found = false;
            let next = self.data[i].next;
            if next >= 0 {
                let middle = next as usize;
                let middle_next = self.data[middle].next;
                if middle_next >= 0 {
                    let last = middle_next as usize;
                    if self.data[i].action == Action::Roll
                        && self.data[middle].action == Action::Roll
                        && self.data[i].finger_state == self.data[last].finger_state
                    {
                        let duration = self.data[i].action_dur_ms;
                        let middle_duration = self.data[middle].action_dur_ms;
                        let duration_ratio =
                            (duration / middle_duration).max(middle_duration / duration);
                        if duration_ratio >= ROLL_RATIO_TOLERANCE {
                            let duration_multiplier =
                                1.0 / (1.0 + (duration_ratio - 1.0) * ROLL_RATIO_MULT);
                            let found_ratio = 1.0
                                - manipulation_index / ROLL_MAX_LENGTH * (1.0 - ROLL_LENGTH_MULT);
                            self.data[i].roll_manip_mult = duration_multiplier * found_ratio;
                            manipulation_found = true;
                            if manipulation_index < ROLL_MAX_LENGTH {
                                manipulation_index += 1.0;
                            }
                        }
                    }
                }
            }
            if !manipulation_found && manipulation_index > 0.0 {
                manipulation_index -= 1.0;
            }
        }
    }

    fn compute_for_jack_manipulation(&mut self) {
        let mut long_jack_size = 0.0f32;
        for i in 0..self.data.len() {
            let mut manipulation_found = false;
            let next = self.data[i].next;
            if next >= 0 {
                let next_index = next as usize;
                if self.data[i].action == Action::SimpleJack
                    && self.data[next_index].action == Action::SimpleJack
                {
                    let duration = self.data[i].action_dur_ms;
                    let duration_value = 1.0f32.min(
                        ((VIBRO_DURATION + VIBRO_TOLERANCE - duration) / VIBRO_TOLERANCE).max(0.0),
                    );
                    let duration_multiplier = 1.0 - duration_value * (1.0 - VIBRO_MULT);
                    let found_ratio =
                        1.0 - long_jack_size / VIBRO_MAX_LENGTH * (1.0 - VIBRO_LENGTH_MULT);
                    self.data[i].roll_manip_mult = duration_multiplier * found_ratio;
                    manipulation_found = true;
                    if long_jack_size < VIBRO_MAX_LENGTH {
                        long_jack_size += 1.0;
                    }
                }
            }
            if !manipulation_found {
                long_jack_size = 0.0;
            }
        }
    }

    fn compute_for_ln_multiplier(&mut self) {
        for i in 0..self.data.len() {
            if self.data[i].end_time <= self.data[i].start_time {
                continue;
            }
            let duration = self.data[i].end_time - self.data[i].start_time;
            let duration_value = 1.0
                - 1.0f32.min(
                    ((LN_LAYER_THRESHOLD + LN_LAYER_TOLERANCE - duration) / LN_LAYER_TOLERANCE)
                        .max(0.0),
                );
            let base_multiplier = 1.0 + duration_value * LN_BASE_MULT;
            for hit in &mut self.data[i].hits {
                hit.ln_mult = base_multiplier;
            }

            let next = self.data[i].next;
            if next < 0 {
                continue;
            }
            let next_index = next as usize;
            let next_start = self.data[next_index].start_time;
            let next_end = self.data[next_index].end_time;
            let start = self.data[i].start_time;
            let end = self.data[i].end_time;
            if next_start < end - LN_END_THRESHOLD_MS && next_start >= start + LN_END_THRESHOLD_MS {
                let factor = if next_end > end + LN_END_THRESHOLD_MS {
                    LN_RELEASE_AFTER
                } else if next_end > 0.0 {
                    LN_RELEASE_BEFORE
                } else {
                    LN_TAP
                };
                for hit in &mut self.data[i].hits {
                    hit.ln_mult *= factor;
                }
            }
        }
    }

    fn calculate_overall_difficulty(&mut self) -> f32 {
        if self.data.is_empty() {
            return 0.0;
        }

        let mut sum = 0.0f64;
        for group in &mut self.data {
            let mut add = 0.0f32;
            for hit in &group.hits {
                add += group.coeff * group.roll_manip_mult * hit.ln_mult;
            }
            group.total_strain += add / group.hits.len() as f32;
            sum += f64::from(group.total_strain);
        }
        let mut calculated_diff = (sum / self.data.len() as f64) as f32;

        const BIN_SIZE: i32 = 1000;
        let mut map_start = self.data[0].start_time;
        let mut map_end = 0.0f32;
        for group in &self.data {
            map_start = map_start.min(group.start_time);
            map_end = map_end.max(group.start_time.max(group.end_time));
        }

        // Same membership and left-to-right sum order as the original
        // per-bin scan, so the float result matches.
        let mut bins = Vec::new();
        let mut left_index = 0usize;
        let mut right_index = 0usize;
        while left_index < self.data.len() && self.data[left_index].start_time < map_start {
            left_index += 1;
        }
        let mut bin_start = map_start;
        while bin_start < map_end {
            let bin_end = bin_start + BIN_SIZE as f32;
            let mut bin_sum = 0.0f32;
            let mut bin_count = 0i32;
            while right_index + 1 < self.data.len()
                && self.data[right_index + 1].start_time < bin_end
            {
                right_index += 1;
            }
            if left_index >= self.data.len() {
                bins.push(0.0);
                bin_start += BIN_SIZE as f32;
                continue;
            }
            // `left_index > right_index` is an empty bin. An inclusive range
            // would panic; the original unsigned loop simply does not run.
            if left_index <= right_index {
                for group in &self.data[left_index..=right_index] {
                    bin_sum += group.total_strain;
                    bin_count += 1;
                }
            }
            left_index = right_index + 1;
            bins.push(if bin_count > 0 {
                bin_sum / bin_count as f32
            } else {
                0.0
            });
            bin_start += BIN_SIZE as f32;
        }

        if !bins.iter().any(|strain| *strain > 0.0) {
            return 0.0;
        }

        let mut sorted = bins.clone();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let cutoff_pos = sorted.len() * 2 / 5;
        let mut cutoff_sum = 0.0f64;
        for strain in sorted.iter().take(cutoff_pos) {
            cutoff_sum += f64::from(*strain);
        }
        let easy_rating_cutoff = if cutoff_pos > 0 {
            cutoff_sum / cutoff_pos as f64
        } else {
            0.0
        };

        let mut continuity_sum = 0.0f64;
        let mut continuity_count = 0i32;
        for strain in &bins {
            if *strain > 0.0 {
                continuity_sum += (f64::from(*strain) / easy_rating_cutoff).sqrt();
                continuity_count += 1;
            }
        }
        let continuity = (continuity_sum / continuity_count as f64) as f32;

        const MAX_CONTINUITY: f32 = 1.00;
        const AVG_CONTINUITY: f32 = 0.85;
        const MIN_CONTINUITY: f32 = 0.60;
        const MAX_ADJUSTMENT: f32 = 1.05;
        const AVG_ADJUSTMENT: f32 = 1.00;
        const MIN_ADJUSTMENT: f32 = 0.90;
        let continuity_adjustment = if continuity > AVG_CONTINUITY {
            let factor = 1.0 - (continuity - AVG_CONTINUITY) / (MAX_CONTINUITY - AVG_CONTINUITY);
            AVG_ADJUSTMENT.min(
                MIN_ADJUSTMENT.max(factor * (AVG_ADJUSTMENT - MIN_ADJUSTMENT) + MIN_ADJUSTMENT),
            )
        } else {
            let factor = 1.0 - (continuity - MIN_CONTINUITY) / (AVG_CONTINUITY - MIN_CONTINUITY);
            MAX_ADJUSTMENT.min(
                AVG_ADJUSTMENT.max(factor * (MAX_ADJUSTMENT - AVG_ADJUSTMENT) + AVG_ADJUSTMENT),
            )
        };
        calculated_diff *= continuity_adjustment;

        const MAX_SHORT_MAP_ADJUSTMENT: f32 = 0.75;
        const SHORT_MAP_THRESHOLD: f32 = 60_000.0;
        let true_drain_time = bins.len() as f32 * continuity * BIN_SIZE as f32;
        let short_map_adjustment = 1.0f32.min(
            MAX_SHORT_MAP_ADJUSTMENT
                .max(0.25 * (true_drain_time / SHORT_MAP_THRESHOLD).sqrt() + 0.75),
        );
        calculated_diff *= short_map_adjustment;
        calculated_diff
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_bits(actual: f64, bits: u64) {
        assert_eq!(
            actual.to_bits(),
            bits,
            "got {actual:.17} ({:#x})",
            actual.to_bits()
        );
    }

    #[test]
    fn empty_or_single_note_is_zero() {
        assert_eq!(quaver_difficulty(&[], 4, 1.0), 0.0);
        assert_eq!(quaver_difficulty(&[(0, None, 0)], 7, 1.5), 0.0);
        assert_eq!(quaver_accuracy(0, 0, 0, 0, 0), 0.0);
        assert_eq!(osu_mania_pp(5.0, 0, 0, 0, 0, 0), 0.0);
    }

    #[test]
    fn non_positive_rate_matches_unity() {
        let notes = [(0, None, 0), (100, None, 0), (200, None, 1)];
        let base = quaver_difficulty(&notes, 4, 1.0);
        assert_eq!(quaver_difficulty(&notes, 4, 0.0), base);
        assert_eq!(quaver_difficulty(&notes, 4, -2.0), base);
    }

    #[test]
    fn difficulty_matches_qss_reference_bits() {
        let jack = [(0, None, 0u8), (100, None, 0)];
        assert_bits(quaver_difficulty(&jack, 4, 1.0), 0x4037_a341_c000_0000);
        assert_bits(quaver_difficulty(&jack, 4, 1.5), 0x403b_b7e7_6000_0000);
        assert_bits(quaver_difficulty(&jack, 7, 1.0), 0x4041_ba71_4000_0000);

        // 0/4/8 ms: the removal skip leaves the third note out on the first
        // pass. A second (7K) pass merges it and the bin span collapses.
        let clump = [(0, None, 0u8), (4, None, 0), (8, None, 0)];
        assert_bits(quaver_difficulty(&clump, 4, 1.0), 0x4041_8f4a_c000_0000);
        assert_bits(quaver_difficulty(&clump, 7, 1.0), 0x4031_8f4a_c000_0000);

        let chord = [(0, None, 0u8), (0, None, 1), (120, None, 0), (120, None, 1)];
        assert_bits(quaver_difficulty(&chord, 4, 1.0), 0x4035_3d0a_0000_0000);

        let ln = [(0, Some(400), 0u8), (180, None, 1), (420, None, 0)];
        assert_bits(quaver_difficulty(&ln, 4, 1.0), 0x401b_24cc_e000_0000);

        let stream: Vec<_> = (0..32).map(|i| (i * 80, None, (i % 4) as u8)).collect();
        assert_bits(quaver_difficulty(&stream, 4, 1.0), 0x4021_4686_a000_0000);
        assert_bits(quaver_difficulty(&stream, 7, 1.25), 0x404d_481c_6000_0000);

        let center = [
            (0, None, 3u8),
            (90, None, 3),
            (180, None, 2),
            (270, None, 4),
        ];
        assert_bits(quaver_difficulty(&center, 7, 1.0), 0x403f_7e3e_8000_0000);
    }

    #[test]
    fn note_order_does_not_change_difficulty() {
        let sorted = [(0, None, 0u8), (100, None, 0), (200, None, 1)];
        let unsorted = [(200, None, 1u8), (0, None, 0), (100, None, 0)];
        assert_eq!(
            quaver_difficulty(&sorted, 4, 1.0),
            quaver_difficulty(&unsorted, 4, 1.0)
        );
    }

    #[test]
    fn quaver_accuracy_and_rating_formulas() {
        assert_eq!(quaver_accuracy(1, 0, 0, 0, 0), 98.25);
        assert_eq!(quaver_accuracy(0, 1, 0, 0, 0), 65.0);
        assert_eq!(quaver_accuracy(0, 0, 1, 0, 0), 25.0);
        assert_eq!(quaver_accuracy(0, 0, 0, 1, 0), 0.0);
        assert_eq!(quaver_accuracy(0, 0, 0, 0, 1), 0.0);
        assert_bits(quaver_accuracy(10, 2, 1, 1, 1), 0x4050_7555_5555_5555);

        assert_eq!(quaver_rating(10.0, 98.0), 10.0);
        assert_eq!(quaver_rating(64.0, 49.0), 1.0);
        assert_eq!(quaver_rating(12.5, 0.0), 0.0);
        assert_bits(quaver_rating(20.0, 98.25), 0x4034_4ede_6c6c_8fb8);
    }

    #[test]
    fn osu_pp_and_estimate_from_counts() {
        assert_eq!(osu_estimate_star_rating(4.4), 1.0);
        assert_eq!(osu_estimate_star_rating(22.0), 5.0);
        assert_eq!(osu_mania_pp(8.0, 0, 0, 0, 0, 4), 0.0);
        assert_bits(osu_mania_pp(5.0, 1000, 20, 5, 1, 2), 0x4065_ae11_3d4f_eb7d);

        let estimate = estimate_from_counts(22.0, 100, 0, 0, 0, 0);
        assert_eq!(estimate.quaver_diff, 22.0);
        assert_eq!(estimate.quaver_acc, 98.25);
        assert_eq!(estimate.osu_star, 5.0);
        assert_bits(estimate.quaver_rating, 0x4036_56c1_7744_37b0);
        assert_bits(estimate.osu_pp, 0x4066_532e_fb85_66d2);
        assert_eq!(
            estimate.quaver_rating,
            quaver_rating(estimate.quaver_diff, estimate.quaver_acc)
        );
        assert_eq!(
            estimate.osu_pp,
            osu_mania_pp(estimate.osu_star, 100, 0, 0, 0, 0)
        );
    }
}
