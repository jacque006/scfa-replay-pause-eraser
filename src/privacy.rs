//! Replaces player names, for sharing a replay.

use crate::read_replay;
use crate::replay::{Command, PROCESS_INFO_PAIR, ParseError};
use std::ops::Range;

/// Returns a copy of `data` with each human player and observer name replaced
/// by "Player 1", "Player 2", and so on. AI and civilian names are kept.
///
/// A name can appear in three places, and each is replaced:
/// - the header's list of players,
/// - the `PlayerName` in that player's army settings,
/// - a command that gives a unit a `CustomName` equal to the name.
///
/// When a replacement changes the length of something that has its size
/// written before it, that size is rewritten too. Also returns how many of
/// the original names can still be found in the result, as a final check.
pub fn strip_private(data: &[u8]) -> Result<(Vec<u8>, usize), ParseError> {
    let replay = read_replay(data)?;
    let names: Vec<&[u8]> = replay
        .players
        .iter()
        .map(|player| &data[player.name.clone()])
        .collect();

    // (range in `data`, bytes to put there instead)
    let mut edits: Vec<(Range<usize>, Vec<u8>)> = Vec::new();

    for (index, player) in replay.players.iter().enumerate() {
        edits.push((player.name.clone(), placeholder_name(index).into_bytes()));
    }

    for army in &replay.armies {
        if let (Some(index), Some(name)) = (army.player, army.player_name.clone()) {
            let new_name = placeholder_name(index).into_bytes();
            let new_size = army.settings.len() - name.len() + new_name.len();
            let Ok(new_size) = u32::try_from(new_size) else {
                continue;
            };
            let size_field = army.settings.start - 4..army.settings.start;
            edits.push((size_field, new_size.to_le_bytes().to_vec()));
            edits.push((name, new_name));
        }
    }

    for command in &replay.commands {
        let Some(name) = custom_name(data, command) else {
            continue;
        };
        let Some(index) = names.iter().position(|n| *n == &data[name.clone()]) else {
            continue;
        };
        let new_name = placeholder_name(index).into_bytes();
        let new_length = command.bytes.len() - name.len() + new_name.len();
        let Ok(new_length) = u16::try_from(new_length) else {
            continue;
        };
        let length_field = command.bytes.start + 1..command.bytes.start + 3;
        edits.push((length_field, new_length.to_le_bytes().to_vec()));
        edits.push((name, new_name));
    }

    let out = apply_edits(data, edits);
    let names_left = names
        .iter()
        .filter(|name| contains_cstring(&out, name))
        .count();
    read_replay(&out)?;
    Ok((out, names_left))
}

/// The name that replaces the name of the player at `index`.
pub fn placeholder_name(index: usize) -> String {
    format!("Player {}", index + 1)
}

/// If `command` gives a unit a custom name, returns where that name is.
fn custom_name(data: &[u8], command: &Command) -> Option<Range<usize>> {
    if command.kind != PROCESS_INFO_PAIR {
        return None;
    }
    // After the 3 bytes of type and length: a 4-byte unit id, then the text
    // "CustomName" and the name, each ending with a zero byte.
    let name = data[command.bytes.clone()]
        .get(7..)?
        .strip_prefix(b"CustomName\0")?
        .strip_suffix(b"\0")?;
    let end = command.bytes.end - 1;
    Some(end - name.len()..end)
}

/// Copies `data`, putting each edit's bytes in place of its range.
/// The ranges must not overlap.
fn apply_edits(data: &[u8], mut edits: Vec<(Range<usize>, Vec<u8>)>) -> Vec<u8> {
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = Vec::with_capacity(data.len());
    let mut copied_up_to = 0;
    for (range, replacement) in edits {
        out.extend_from_slice(&data[copied_up_to..range.start]);
        out.extend_from_slice(&replacement);
        copied_up_to = range.end;
    }
    out.extend_from_slice(&data[copied_up_to..]);
    out
}

/// Whether `text`, followed by a zero byte, appears anywhere in `data`.
/// Replay strings end with a zero byte, so this finds any leftover copy.
fn contains_cstring(data: &[u8], text: &[u8]) -> bool {
    !text.is_empty()
        && data
            .windows(text.len() + 1)
            .any(|w| &w[..text.len()] == text && w[text.len()] == 0)
}
