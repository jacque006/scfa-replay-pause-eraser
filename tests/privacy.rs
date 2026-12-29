//! Tests replacing player names.

use scfa_replay_pause_eraser::privacy::strip_private;
use scfa_replay_pause_eraser::read_replay;

const SAMPLE: &[u8] = include_bytes!("../data/pause-test.SCFAReplay");
const NAME: &[u8] = b"jacque006-loud";

fn contains(data: &[u8], text: &[u8]) -> bool {
    data.windows(text.len()).any(|w| w == text)
}

#[test]
fn replaces_the_name_everywhere_in_the_sample() {
    let (out, names_left) = strip_private(SAMPLE).unwrap();
    assert_eq!(names_left, 0);
    assert!(!contains(&out, NAME));

    let replay = read_replay(&out).unwrap();
    assert_eq!(out[replay.players[0].name.clone()], *b"Player 1");

    // The player's army is renamed. AI and civilian armies are not.
    let armies: Vec<_> = replay
        .armies
        .iter()
        .map(|army| str::from_utf8(&out[army.player_name.clone().unwrap()]).unwrap())
        .collect();
    let expected = ["Player 1", "Doc Tater (AI: LOUD)", "civilian", "civilian"];
    assert_eq!(armies, expected);

    // So is the player's commander.
    assert!(contains(&out, b"CustomName\0Player 1\0"));
}

#[test]
fn changes_nothing_but_the_name() {
    let (out, _) = strip_private(SAMPLE).unwrap();
    let before = read_replay(SAMPLE).unwrap();
    let after = read_replay(&out).unwrap();
    assert_eq!(before.commands.len(), after.commands.len());

    let changed = before
        .commands
        .iter()
        .zip(&after.commands)
        .filter(|(a, b)| SAMPLE[a.bytes.clone()] != out[b.bytes.clone()])
        .count();
    assert_eq!(changed, 1); // the one that names the commander
}

#[test]
fn reports_names_that_it_did_not_replace() {
    // A command with the name in it, like a chat message in a multiplayer game.
    let length = 3 + NAME.len() as u8 + 1;
    let chat = [&[22, length, 0], NAME, b"\0"].concat();
    let (_, names_left) = strip_private(&[SAMPLE, &chat].concat()).unwrap();
    assert_eq!(names_left, 1);
}
