//! Removes pause commands from Supreme Commander: Forged Alliance replays.
//!
//! A replay is a header followed by a list of commands. Pausing and resuming
//! the game are recorded as their own tiny commands that carry no data and do
//! not change the game simulation. This tool copies the replay unchanged,
//! except that it leaves each pause, and the resume that ends it, out.
//! See [`erase_pauses`].
//!
//! The rest is in `privacy`, which can replace player names, `replay`, which
//! describes where the parts of a replay are, and `reader`, which finds them.

#![forbid(unsafe_code)]

pub mod privacy;
mod reader;
pub mod replay;

/// Finds the parts of a replay. To read replays with another parser, use its
/// function here instead. See `src/replay.rs`.
pub use reader::read_replay;

use privacy::strip_private;
use replay::{ParseError, REQUEST_PAUSE, RESUME, SINGLE_STEP};

#[derive(Default)]
pub struct Options {
    /// Keep `SingleStep` commands instead of removing them.
    pub keep_single_step: bool,
    /// Also replace player names. See [`privacy::strip_private`].
    pub strip_private: bool,
}

/// What [`erase_pauses`] did.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub pause_requests_removed: usize,
    pub resumes_removed: usize,
    pub single_steps_removed: usize,
    /// Resumes with no pause before them. These are kept: the sample replay
    /// has one at the very start, likely the game starting, and removing it
    /// could stop the replay from playing.
    pub resumes_kept: usize,
    /// How many human player and observer names the replay contains.
    pub player_names: usize,
    /// Whether those names were replaced.
    pub names_stripped: bool,
    /// After replacing, how many of the original names could still be found
    /// somewhere in the file. Should always be 0.
    pub names_left: usize,
}

/// Returns a copy of `data` with the pause commands left out.
///
/// Every pause request is removed, along with the resume that ends it.
/// A resume that does not follow a pause request is kept. Single steps are
/// removed unless `keep_single_step` is set. The header and every other
/// command are copied byte for byte.
///
/// The result is parsed again before it is returned, so a malformed output
/// is reported as an error instead of being written.
pub fn erase_pauses(data: &[u8], options: &Options) -> Result<(Vec<u8>, Report), ParseError> {
    let replay = read_replay(data)?;
    let mut report = Report {
        player_names: replay.players.len(),
        ..Report::default()
    };

    let mut out = data[..replay.header_end].to_vec();

    let mut paused = false;
    for command in &replay.commands {
        let remove = match command.kind {
            REQUEST_PAUSE => {
                report.pause_requests_removed += 1;
                paused = true;
                true
            }
            RESUME if paused => {
                report.resumes_removed += 1;
                paused = false;
                true
            }
            RESUME => {
                report.resumes_kept += 1;
                false
            }
            SINGLE_STEP if !options.keep_single_step => {
                report.single_steps_removed += 1;
                true
            }
            _ => false,
        };
        if !remove {
            out.extend_from_slice(&data[command.bytes.clone()]);
        }
    }

    if options.strip_private {
        let (stripped, names_left) = strip_private(&out)?;
        out = stripped;
        report.names_stripped = true;
        report.names_left = names_left;
    }

    read_replay(&out)?;
    Ok((out, report))
}
