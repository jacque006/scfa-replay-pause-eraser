//! Tests the pause removal, first on the sample replay in `data/`, then on
//! small made-up replays, one for each of the game's pause rules.

use scfa_replay_pause_eraser::{Removed, erase_pauses, read_replay};

const SAMPLE: &[u8] = include_bytes!("../data/pause-test.SCFAReplay");

/// All commands of a replay, as bytes. The first byte is the command type.
fn commands(data: &[u8]) -> Vec<&[u8]> {
    let replay = read_replay(data).unwrap();
    let commands = replay.commands.iter();
    commands.map(|c| &data[c.bytes.clone()]).collect()
}

/// What players did, as (beat, command type). Leaves out beats, checksums, and
/// the marks for which player is next.
fn events(data: &[u8]) -> Vec<(usize, u8)> {
    let mut beat = 0;
    let mut events = Vec::new();
    for command in commands(data) {
        match command[0] {
            0 => beat += 1,
            1 | 3 => {}
            kind => events.push((beat, kind)),
        }
    }
    events
}

/// The sample has 6 pauses, which begin at beats 60, 180, 272, 377, 462, and
/// 521, and last 11, 1, 1, 1, 3, and 9 beats.
#[test]
fn everything_in_the_sample_keeps_its_game_time() {
    let (out, _) = erase_pauses(SAMPLE).unwrap();
    let expected = [
        (0, 5),    // the game starting, written as a resume
        (0, 11),   // the commander's name
        (35, 20),  // three debug commands
        (35, 20),  //
        (35, 20),  //
        (60, 12),  // recorded at 66, during the pause that began at 60
        (126, 12), // recorded at 137, after 11 paused beats
        (448, 22), // recorded at 464, during the pause that began at 462
        (639, 23), // the end of the game, recorded at 665, after 26 paused beats
    ];
    assert_eq!(events(&out), expected);
}

#[test]
fn everything_else_in_the_sample_is_unchanged() {
    let (out, removed) = erase_pauses(SAMPLE).unwrap();
    let expected = Removed {
        pause_requests: 6,
        paused_beats: 26,
        checksums: 12,
    };
    assert_eq!(removed, expected);
    // 6 pause requests and 6 resumes of 3 bytes, beats of 7, checksums of 23.
    assert_eq!(out.len(), SAMPLE.len() - 12 * 3 - 26 * 7 - 12 * 23);

    let header_end = read_replay(SAMPLE).unwrap().header_end;
    assert_eq!(out[..header_end], SAMPLE[..header_end]);

    let others = |data| -> Vec<&[u8]> {
        let mut commands = commands(data);
        commands.retain(|c| ![0, 3, 4, 5, 6].contains(&c[0]));
        commands
    };
    assert_eq!(others(&out), others(SAMPLE));
}

#[test]
fn a_replay_without_pauses_is_unchanged() {
    let (once, _) = erase_pauses(SAMPLE).unwrap();
    let (twice, removed) = erase_pauses(&once).unwrap();
    assert_eq!(once, twice);
    assert_eq!(removed, Removed::default());
}

// The commands of the made-up replays: type, length, and contents.
const BEAT: &[u8] = &[0, 7, 0, 1, 0, 0, 0];
const PLAYER_1: &[u8] = &[1, 4, 0, 0]; // the next commands are from player 1
const PLAYER_2: &[u8] = &[1, 4, 0, 1];
const LEAVE: &[u8] = &[2, 3, 0];
const CHECKSUM: &[u8] = &[
    3, 23, 0, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 0, 0, 0, 0,
];
const PAUSE: &[u8] = &[4, 3, 0];
const RESUME: &[u8] = &[5, 3, 0];
const STEP: &[u8] = &[6, 3, 0];
const ORDER: &[u8] = &[12, 4, 0, 9];

const NO_LIMIT: i32 = -1;

/// Records the commands as a replay, erases its pauses, and returns the
/// commands that are left. There is one player for each number in
/// `pauses_allowed`.
fn erase(pauses_allowed: &[i32], recorded: &[&[u8]]) -> Vec<Vec<u8>> {
    let mut replay = b"Supreme Commander v1.50.3599\0\r\n\0".to_vec();
    replay.extend(b"Replay v1.9\r\n/maps/made-up.scmap\0\r\n\x1a\0");
    replay.extend([2, 0, 0, 0, 4, 5]); // mods: an empty table
    replay.extend([2, 0, 0, 0, 4, 5]); // scenario: an empty table
    replay.push(pauses_allowed.len() as u8);
    for allowed in pauses_allowed {
        replay.extend(b"name\0");
        replay.extend(allowed.to_le_bytes());
    }
    replay.push(0); // cheats are off
    replay.push(0); // no armies
    replay.extend([0; 4]); // random seed
    replay.extend(recorded.concat());

    let (out, _) = erase_pauses(&replay).unwrap();
    commands(&out).iter().map(|c| c.to_vec()).collect()
}

#[test]
fn beats_during_a_pause_are_left_out() {
    let recorded = [PLAYER_1, BEAT, PAUSE, BEAT, ORDER, BEAT, RESUME, BEAT];
    assert_eq!(erase(&[NO_LIMIT], &recorded), [PLAYER_1, BEAT, ORDER, BEAT]);
}

#[test]
fn resumes_at_the_start_of_the_game_are_kept() {
    let recorded = [PLAYER_1, RESUME, PLAYER_2, RESUME, BEAT];
    assert_eq!(erase(&[NO_LIMIT, NO_LIMIT], &recorded), recorded);
}

#[test]
fn a_single_step_keeps_the_beat_that_it_ran() {
    let recorded = [PLAYER_1, PAUSE, BEAT, STEP, BEAT, ORDER, BEAT, RESUME];
    assert_eq!(erase(&[NO_LIMIT], &recorded), [PLAYER_1, BEAT, ORDER]);
}

#[test]
fn checksums_are_kept_until_the_first_beat_is_left_out() {
    let recorded = [
        PLAYER_1, CHECKSUM, BEAT, PAUSE, CHECKSUM, BEAT, CHECKSUM, RESUME, BEAT, CHECKSUM,
    ];
    let left = [PLAYER_1, CHECKSUM, BEAT, CHECKSUM, BEAT];
    assert_eq!(erase(&[NO_LIMIT], &recorded), left);
}

#[test]
fn a_player_with_no_pauses_left_does_not_pause_the_game() {
    let recorded = [
        PLAYER_1, PAUSE, BEAT, RESUME, BEAT, PAUSE, BEAT, ORDER, BEAT,
    ];
    let left = [PLAYER_1, BEAT, BEAT, ORDER, BEAT];
    assert_eq!(erase(&[1], &recorded), left);
}

#[test]
fn asking_during_a_pause_does_not_use_one_up() {
    let recorded = [
        PLAYER_1, PAUSE, PLAYER_2, PAUSE, BEAT, RESUME, BEAT, PAUSE, BEAT, RESUME, BEAT,
    ];
    let left = [PLAYER_1, PLAYER_2, BEAT, BEAT];
    assert_eq!(erase(&[1, 1], &recorded), left);
}

#[test]
fn a_pause_ends_when_its_player_leaves() {
    let recorded = [PLAYER_1, PAUSE, BEAT, LEAVE, BEAT];
    assert_eq!(erase(&[NO_LIMIT], &recorded), [PLAYER_1, LEAVE, BEAT]);
}

#[test]
fn a_pause_goes_on_when_another_player_leaves() {
    let recorded = [
        PLAYER_1, PAUSE, PLAYER_2, LEAVE, BEAT, PLAYER_1, RESUME, BEAT,
    ];
    let left = [PLAYER_1, PLAYER_2, LEAVE, PLAYER_1, BEAT];
    assert_eq!(erase(&[NO_LIMIT, NO_LIMIT], &recorded), left);
}
