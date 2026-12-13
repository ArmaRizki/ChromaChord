//! End-to-end checks for the rhythm layer, driven through the public API.

use ct_rhythm::{infer, Change, Meter, Rhythm};

const NAMES: [&str; 4] = ["C:maj", "G:maj", "A:min", "F:maj"];

fn changes(times: &[f64]) -> Vec<Change<'static>> {
    times
        .iter()
        .enumerate()
        .map(|(index, time)| Change {
            time_seconds: *time,
            name: NAMES[index % NAMES.len()],
        })
        .collect()
}

fn grid(times: &[f64], duration: f64) -> Rhythm {
    infer(&changes(times), duration)
}

fn regular(start: f64, step: f64, count: usize) -> Vec<f64> {
    (0..count).map(|i| start + i as f64 * step).collect()
}

/// The gate from the spec: tempo within 2 %, and the expected meter.
fn assert_grid(rhythm: &Rhythm, meter: Meter, bpm: f64, bar_seconds: f64) {
    assert_eq!(rhythm.meter, meter, "meter");
    assert!(
        (rhythm.tempo_bpm - bpm).abs() < 0.02 * bpm,
        "tempo {} BPM, expected {bpm}",
        rhythm.tempo_bpm
    );
    // The least-squares refit moves the period slightly on jittered input, so
    // this uses the same 0.5 % window as a tempo gate rather than exactness.
    assert!(
        (rhythm.bar_seconds - bar_seconds).abs() < 0.005 * bar_seconds,
        "bar {} s, expected {bar_seconds}",
        rhythm.bar_seconds
    );
}

fn assert_tiles(rhythm: &Rhythm, duration: f64) {
    assert!(!rhythm.bars.is_empty(), "no bars for {duration} s");
    assert_eq!(rhythm.bars[0].start_seconds, 0.0);
    for (index, bar) in rhythm.bars.iter().enumerate() {
        assert_eq!(bar.index, index);
        assert!(bar.end_seconds > bar.start_seconds, "bar {index} is empty");
        for chord in &bar.chords {
            assert!(
                (0.0..=1.0 + 1e-9).contains(&chord.share),
                "bar {index} chord share {}",
                chord.share
            );
            assert!(chord.end_seconds > chord.start_seconds);
        }
        let total: f64 = bar.chords.iter().map(|c| c.share).sum();
        assert!(
            total <= 1.0 + 1e-9,
            "bar {index} chords cover {total} of the bar"
        );
    }
    for pair in rhythm.bars.windows(2) {
        assert_eq!(
            pair[0].end_seconds, pair[1].start_seconds,
            "gap between bars {} and {}",
            pair[0].index, pair[1].index
        );
    }
    let last = rhythm.bars.last().unwrap();
    assert!(
        (last.end_seconds - duration).abs() < 1e-6,
        "bars end at {} s, audio is {duration} s",
        last.end_seconds
    );
}

#[test]
fn four_four_at_120_with_one_chord_per_bar() {
    let times = regular(0.0, 2.0, 31); // 0..60 s
    let rhythm = grid(&times, 60.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert_eq!(rhythm.bars.len(), 30);
    assert_eq!(rhythm.first_downbeat_seconds, 0.0);
    assert_tiles(&rhythm, 60.0);

    for bar in &rhythm.bars {
        assert_eq!(bar.chords.len(), 1, "bar {} has {:?}", bar.index, bar.chords);
        assert!((bar.chords[0].share - 1.0).abs() < 1e-9);
    }
}

#[test]
fn three_four_at_120_with_one_chord_per_bar() {
    let times = regular(0.0, 1.5, 21); // 0..30 s
    let rhythm = grid(&times, 30.0);

    assert_grid(&rhythm, Meter::ThreeFour, 120.0, 1.5);
    assert_eq!(rhythm.bars.len(), 20);
    assert_tiles(&rhythm, 30.0);
}

#[test]
fn two_chords_per_bar_keeps_the_four_four_bar() {
    let times = regular(0.0, 1.0, 61); // 0..60 s
    let rhythm = grid(&times, 60.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert_eq!(rhythm.bars.len(), 30);
    assert_tiles(&rhythm, 60.0);

    for bar in &rhythm.bars {
        assert_eq!(bar.chords.len(), 2, "bar {} has {:?}", bar.index, bar.chords);
        assert!((bar.chords[0].share - 0.5).abs() < 1e-9);
    }
    // A half-bar change is a strong position, so the fit is perfect.
    assert!(rhythm.bar_fit > 0.99, "bar fit {}", rhythm.bar_fit);
}

#[test]
fn three_four_with_two_chords_per_bar() {
    let times = regular(0.0, 0.75, 41); // 0..30 s, two chords per 1.5 s bar
    let rhythm = grid(&times, 30.0);

    assert_grid(&rhythm, Meter::ThreeFour, 120.0, 1.5);
    assert_eq!(rhythm.bars.len(), 20);
    for bar in &rhythm.bars {
        assert_eq!(bar.chords.len(), 2, "bar {} has {:?}", bar.index, bar.chords);
    }
}

#[test]
fn a_chord_held_for_two_bars_stays_on_the_bar_grid() {
    let times = regular(0.0, 4.0, 16); // 0..60 s
    let rhythm = grid(&times, 60.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert_eq!(rhythm.bars.len(), 30);
    assert_tiles(&rhythm, 60.0);
    // Every bar still shows exactly one chord, because each chord spans two.
    for bar in &rhythm.bars {
        assert_eq!(bar.chords.len(), 1);
        assert!((bar.chords[0].share - 1.0).abs() < 1e-9);
    }
}

#[test]
fn jittered_changes_from_the_decoder_still_snap_to_the_grid() {
    // Times taken from a real analysis of a 2 s progression.
    let times = [
        0.0, 1.97, 4.02, 5.92, 7.96, 9.98, 12.03, 13.93, 15.95, 17.98,
    ];
    let rhythm = grid(&times, 20.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert!(rhythm.bar_fit > 0.9, "bar fit {}", rhythm.bar_fit);
    assert!(rhythm.beat_fit > 0.9, "beat fit {}", rhythm.beat_fit);
    assert_tiles(&rhythm, 20.0);
}

#[test]
fn half_bar_changes_with_jitter_leave_no_slivers() {
    // The decoder's own output for a song that changes chord on every half
    // bar at 120 BPM. The times are 20..80 ms late, which used to leave a
    // two-millisecond fragment of the next chord at the end of each bar.
    let times = [
        0.0, 1.045, 2.020, 2.926, 3.971, 4.992, 6.014, 6.920, 7.964, 9.033, 10.008, 10.912,
        11.957, 12.978, 13.986, 14.890, 15.935, 16.956, 17.964, 18.868, 19.913, 20.934, 21.942,
        22.846, 23.891, 24.912, 25.920, 26.824, 27.869, 28.890,
    ];
    let rhythm = grid(&times, 30.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert_tiles(&rhythm, 30.0);

    // A beat is a quarter of a 4/4 bar, so a notated change can never own less
    // than that of a complete bar.
    let beat_share = 1.0 / rhythm.meter.beats_per_bar() as f64;
    for bar in &rhythm.bars {
        assert!(
            bar.chords.len() <= 2,
            "bar {} holds {} chords: {:?}",
            bar.index,
            bar.chords.len(),
            bar.chords
        );
        for chord in &bar.chords {
            assert!(
                chord.share >= beat_share - 1e-9 || bar.chords.len() == 1,
                "bar {} holds a {:.4} of a bar of {}",
                bar.index,
                chord.share,
                chord.name
            );
        }
    }
}

#[test]
fn no_changes_falls_back_to_four_four_at_120() {
    let rhythm = infer(&[], 10.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert_eq!(rhythm.bars.len(), 5);
    assert_eq!(rhythm.beat_fit, 0.0);
    assert_eq!(rhythm.bar_fit, 0.0);
    for bar in &rhythm.bars {
        assert!(bar.chords.is_empty());
        assert!(bar.primary.is_none());
    }
    assert_tiles(&rhythm, 10.0);
}

#[test]
fn a_single_chord_fills_the_whole_timeline() {
    let rhythm = grid(&[0.0], 5.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert_eq!(rhythm.bars.len(), 3);
    for bar in &rhythm.bars {
        assert_eq!(bar.primary.as_deref(), Some("C:maj"));
        assert!((bar.chords[0].share - 1.0).abs() < 1e-9);
    }
    assert_tiles(&rhythm, 5.0);
}

#[test]
fn a_pickup_starts_the_grid_part_way_in() {
    let times = [0.5, 2.5, 4.5, 6.5];
    let rhythm = grid(&times, 8.0);

    assert_grid(&rhythm, Meter::FourFour, 120.0, 2.0);
    assert!((rhythm.first_downbeat_seconds - 0.5).abs() < 1e-9);
    // The audio before the first change has no chord information.
    assert!(rhythm.bars[0].chords.is_empty());
    assert!((rhythm.bars[0].end_seconds - 0.5).abs() < 1e-9);
    assert_tiles(&rhythm, 8.0);
}

#[test]
fn unsorted_changes_produce_the_same_grid() {
    let mut times = regular(0.0, 2.0, 31);
    let forward = grid(&times, 60.0);

    times.reverse();
    let backward = grid(&times, 60.0);

    assert_eq!(forward.meter, backward.meter);
    assert!((forward.bar_seconds - backward.bar_seconds).abs() < 1e-12);
    assert_eq!(forward.bars.len(), backward.bars.len());
}

#[test]
fn zero_duration_produces_no_bars() {
    for duration in [0.0, -3.0, f64::NAN, f64::INFINITY] {
        let rhythm = grid(&[0.0, 2.0], duration);
        assert!(rhythm.bars.is_empty(), "duration {duration}");
        assert_eq!(rhythm.meter, Meter::FourFour);
        assert!(rhythm.bar_seconds.is_finite() && rhythm.bar_seconds > 0.0);
    }
}

#[test]
fn absurdly_fast_changes_stay_within_the_tempo_range() {
    let times = regular(0.0, 0.05, 201); // a change every 50 ms
    let rhythm = grid(&times, 10.0);

    assert!(
        (50.0..=200.0).contains(&rhythm.tempo_bpm),
        "tempo {}",
        rhythm.tempo_bpm
    );
    assert!(rhythm.bar_seconds.is_finite() && rhythm.bar_seconds > 0.0);
    assert!(rhythm.beat_fit.is_finite() && rhythm.bar_fit.is_finite());
    assert_tiles(&rhythm, 10.0);
}

#[test]
fn bars_are_clipped_to_a_short_audio_file() {
    let rhythm = grid(&[0.0, 2.0], 0.4);

    assert_eq!(rhythm.bars.len(), 1);
    assert_eq!(rhythm.bars[0].start_seconds, 0.0);
    assert!((rhythm.bars[0].end_seconds - 0.4).abs() < 1e-9);
    assert!((rhythm.bars[0].chords[0].share - 1.0).abs() < 1e-9);
}

#[test]
fn a_small_remainder_is_absorbed_by_the_last_bar() {
    // The audio is a hair longer than 30 bars; a two-millisecond stub bar
    // would be a rendering artefact, not a musical one.
    let times = regular(0.0, 2.0, 30); // last change at 58 s
    let rhythm = grid(&times, 60.002);

    assert_eq!(rhythm.bars.len(), 30);
    let last = rhythm.bars.last().unwrap();
    assert!((last.end_seconds - 60.002).abs() < 1e-9);
    assert_eq!(last.chords.len(), 1);
    assert!((last.chords[0].share - 1.0).abs() < 1e-9);
    assert_tiles(&rhythm, 60.002);
}

#[test]
fn a_large_remainder_keeps_its_own_bar() {
    let times = regular(0.0, 2.0, 31);
    let rhythm = grid(&times, 61.0);

    assert_eq!(rhythm.bars.len(), 31);
    let last = rhythm.bars.last().unwrap();
    assert!((last.start_seconds - 60.0).abs() < 1e-9);
    assert!((last.end_seconds - 61.0).abs() < 1e-9);
    assert_tiles(&rhythm, 61.0);
}

#[test]
fn jittered_changes_are_notated_on_the_bar_lines() {
    let times = [
        0.0, 1.97, 4.02, 5.92, 7.96, 9.98, 12.03, 13.93, 15.95, 17.98,
    ];
    let rhythm = grid(&times, 20.0);

    // Every bar holds exactly one chord, because each change belongs to a bar
    // line and not to a 30 ms sliver before it.
    for bar in &rhythm.bars {
        assert_eq!(
            bar.chords.len(),
            1,
            "bar {} has {:?}",
            bar.index,
            bar.chords
        );
        assert!(
            (bar.chords[0].share - 1.0).abs() < 1e-9,
            "bar {} share {}",
            bar.index,
            bar.chords[0].share
        );
    }
    assert_tiles(&rhythm, 20.0);
}
