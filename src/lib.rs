//! Removes pauses from Supreme Commander: Forged Alliance replays.
//!
//! A replay is a header followed by a list of commands: what each player did,
//! and one `Advance` command for every beat of time that passed. While the
//! game is paused it keeps recording beats, but the game stands still. So a
//! pause is the request to pause, the resume, and all the beats in between.
//! If those beats were left in, they would be played as normal game time, and
//! every later order would come too late.
//!
//! See [`erase_pauses`]. The rest is in `privacy`, which can replace player
//! names, `replay`, which describes where the parts of a replay are, and
//! `reader`, which finds them.

#![forbid(unsafe_code)]

pub mod privacy;
mod reader;
pub mod replay;

/// Finds the parts of a replay. To read replays with another parser, use its
/// function here instead. See `src/replay.rs`.
pub use reader::read_replay;

use replay::{
    ADVANCE, COMMAND_SOURCE_TERMINATED, ParseError, REQUEST_PAUSE, RESUME, Replay,
    SET_COMMAND_SOURCE, SINGLE_STEP, VERIFY_CHECKSUM,
};

/// What [`erase_pauses`] left out.
#[derive(Debug, Default, PartialEq)]
pub struct Removed {
    /// Requests to pause the game.
    pub pause_requests: usize,
    /// Beats that passed while the game was paused.
    pub paused_beats: usize,
    /// Checksums that came after the first of those beats.
    pub checksums: usize,
}

/// Returns a copy of `data` without its pauses, and what was left out.
///
/// The header and all other commands are copied byte for byte.
pub fn erase_pauses(data: &[u8]) -> Result<(Vec<u8>, Removed), ParseError> {
    let replay = read_replay(data)?;
    let mut game = Game::new(&replay);
    let mut removed = Removed::default();
    let mut out = data[..replay.header_end].to_vec();

    for command in &replay.commands {
        let bytes = &data[command.bytes.clone()];

        let keep = match command.kind {
            // Pausing, and stepping through a pause one beat at a time.
            REQUEST_PAUSE | SINGLE_STEP => false,
            // Resuming. The game also writes this once for each player when it
            // starts. Nothing is paused then, and those are kept.
            RESUME => !game.is_paused(),
            // A beat of time. It is left out if the game stood still.
            ADVANCE => !game.stands_still(),
            // A checksum is for one numbered beat. The numbers are no longer
            // right once beats have been left out.
            VERIFY_CHECKSUM => removed.paused_beats == 0,
            // Everything else is what the players did.
            _ => true,
        };

        if keep {
            out.extend_from_slice(bytes);
        } else {
            match command.kind {
                REQUEST_PAUSE => removed.pause_requests += 1,
                ADVANCE => removed.paused_beats += 1,
                VERIFY_CHECKSUM => removed.checksums += 1,
                _ => {}
            }
        }

        game.follow(command.kind, bytes);
    }

    // Read the result back, so that a malformed replay is never written.
    read_replay(&out)?;
    Ok((out, removed))
}

/// Follows whether the game is paused, by the game's own rules.
struct Game {
    /// Who sent the current command: a position in the list of players.
    player: u8,
    /// Who paused the game, or `None` while it is running.
    paused_by: Option<u8>,
    /// Whether the next beat runs even if the game is paused.
    single_step: bool,
    /// How many more times each player may pause. Negative means no limit.
    pauses_left: Vec<i32>,
}

impl Game {
    fn new(replay: &Replay) -> Self {
        Game {
            player: u8::MAX, // nobody yet
            paused_by: None,
            single_step: false,
            pauses_left: replay.players.iter().map(|p| p.pauses_allowed).collect(),
        }
    }

    fn is_paused(&self) -> bool {
        self.paused_by.is_some()
    }

    /// Whether the next beat passes without anything happening in the game.
    fn stands_still(&self) -> bool {
        self.is_paused() && !self.single_step
    }

    /// Takes in the next command of the replay.
    fn follow(&mut self, kind: u8, bytes: &[u8]) {
        match kind {
            // The player is in the first byte after the type and length.
            SET_COMMAND_SOURCE => self.player = bytes.get(3).copied().unwrap_or(u8::MAX),
            REQUEST_PAUSE => self.request_pause(),
            RESUME => self.paused_by = None,
            SINGLE_STEP if self.is_paused() => self.single_step = true,
            ADVANCE => self.single_step = false,
            // A pause ends when the player who asked for it leaves.
            COMMAND_SOURCE_TERMINATED if self.paused_by == Some(self.player) => {
                self.paused_by = None;
            }
            _ => {}
        }
    }

    /// The game ignores a request while it is already paused, and from a
    /// player who has no pauses left.
    fn request_pause(&mut self) {
        if self.is_paused() {
            return;
        }
        match self.pauses_left.get_mut(usize::from(self.player)) {
            None | Some(0) => return,
            Some(left) if *left > 0 => *left -= 1,
            Some(_) => {}
        }
        self.paused_by = Some(self.player);
    }
}
