//! What the rest of this tool knows about a replay: where its parts are.
//!
//! These types only hold positions in the file, never copies of its contents.
//! They are the boundary between reading replays and changing them.
//!
//! To read replays with another parser, write a function that returns a
//! [`Replay`], and use it where `src/lib.rs` picks `read_replay`. Nothing that
//! changes replays depends on which reader is used. The `faf-replay-parser`
//! crate can supply `header_end` and `commands` this way, but it does not say
//! where names are in the file, so `players` and `armies` would still come
//! from `src/reader.rs`.

use std::fmt;
use std::ops::Range;

/// Where the parts of a replay file are.
pub struct Replay {
    /// Where the header ends and the commands begin.
    pub header_end: usize,
    /// The human players and observers. Commands and armies refer to them by
    /// their position in this list.
    pub players: Vec<Player>,
    pub armies: Vec<Army>,
    /// Every command, in order. They start at `header_end` and follow each
    /// other without gaps until the end of the file.
    pub commands: Vec<Command>,
}

/// A human player or an observer.
pub struct Player {
    /// The name, without the zero byte that ends it.
    pub name: Range<usize>,
    /// How many times they may pause the game. Negative means no limit.
    pub pauses_allowed: i32,
}

/// An army, played by a human or by the computer.
pub struct Army {
    /// The army's settings. The 4 bytes before them hold their size.
    pub settings: Range<usize>,
    /// The human player it belongs to, or `None` for AI and civilian armies.
    pub player: Option<usize>,
    /// The `PlayerName` in the settings, without the zero byte that ends it.
    pub player_name: Option<Range<usize>>,
}

/// One command: something that happened in the game.
pub struct Command {
    /// The command type. The ones this tool looks at are listed below.
    pub kind: u8,
    /// The whole command, including its 1-byte type and 2-byte length.
    pub bytes: Range<usize>,
}

/// One beat of time passed: a tenth of a second of game time, unless the game
/// is paused.
pub const ADVANCE: u8 = 0;
/// Names the player that the following commands come from.
pub const SET_COMMAND_SOURCE: u8 = 1;
/// A player left the game.
pub const COMMAND_SOURCE_TERMINATED: u8 = 2;
/// A checksum of the game at a given beat. When playing a replay, the game
/// compares it with its own and warns about a desync if they differ.
pub const VERIFY_CHECKSUM: u8 = 3;
/// A player asked to pause the game.
pub const REQUEST_PAUSE: u8 = 4;
/// A player resumed the game.
pub const RESUME: u8 = 5;
/// A player let a paused game run for one beat.
pub const SINGLE_STEP: u8 = 6;
/// Sets a named value on a unit, e.g. the `CustomName` of a player's commander.
pub const PROCESS_INFO_PAIR: u8 = 11;

/// Why a file could not be read as a replay.
#[derive(Debug)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}
