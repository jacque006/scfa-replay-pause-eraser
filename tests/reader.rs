//! Tests `read_replay`. Any reader that takes the built-in one's place has to
//! pass these too.

use scfa_replay_pause_eraser::read_replay;

const SAMPLE: &[u8] = include_bytes!("../data/pause-test.SCFAReplay");

#[test]
fn commands_cover_the_file_without_gaps() {
    let replay = read_replay(SAMPLE).unwrap();
    assert_eq!(replay.header_end, 10639);
    assert_eq!(replay.commands.len(), 701);

    let mut end = replay.header_end;
    for command in &replay.commands {
        assert_eq!(command.bytes.start, end);
        assert_eq!(command.kind, SAMPLE[end]);
        end = command.bytes.end;
    }
    assert_eq!(end, SAMPLE.len());
}

#[test]
fn finds_the_players_and_armies() {
    let replay = read_replay(SAMPLE).unwrap();
    let text = |range: &std::ops::Range<usize>| str::from_utf8(&SAMPLE[range.clone()]).unwrap();

    let players: Vec<_> = replay.players.iter().collect();
    assert_eq!(players.len(), 1);
    assert_eq!(text(&players[0].name), "jacque006-loud");
    assert_eq!(players[0].pauses_allowed, -1);

    let armies: Vec<_> = replay
        .armies
        .iter()
        .map(|army| (text(army.player_name.as_ref().unwrap()), army.player))
        .collect();
    let expected = [
        ("jacque006-loud", Some(0)),
        ("Doc Tater (AI: LOUD)", None),
        ("civilian", None),
        ("civilian", None),
    ];
    assert_eq!(armies, expected);

    // The size of each army's settings is in the 4 bytes before them.
    for army in &replay.armies {
        let start = army.settings.start;
        let size = u32::from_le_bytes(SAMPLE[start - 4..start].try_into().unwrap());
        assert_eq!(size as usize, army.settings.len());
    }
}

#[test]
fn rejects_damaged_files() {
    // Cut off in the middle of a command, and in the header.
    assert!(read_replay(&SAMPLE[..SAMPLE.len() - 1]).is_err());
    assert!(read_replay(&SAMPLE[..5000]).is_err());
    // Not a replay at all.
    assert!(read_replay(b"hello").is_err());
    assert!(read_replay(&[]).is_err());
    // A command that claims to be shorter than its own type and length.
    assert!(read_replay(&[SAMPLE, &[0, 1, 0]].concat()).is_err());
    // A command type that does not exist.
    assert!(read_replay(&[SAMPLE, &[24, 3, 0]].concat()).is_err());
}
