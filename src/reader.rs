//! The built-in reader: finds the parts of a `.SCFAReplay` file.
//!
//! This module only finds where things are. It never changes any bytes. The
//! rest of the tool uses it through [`read_replay`](crate::read_replay) and
//! only sees the types in `src/replay.rs`, so it can be swapped for another
//! parser.
//!
//! Layout (all integers are little-endian):
//!
//! ```text
//! header
//!   cstring      game version, e.g. "Supreme Commander v1.60.   6"
//!   3 bytes      separator
//!   cstring      "Replay v1.9\r\n<map path>"
//!   4 bytes      separator
//!   u32 + blob   mods (a serialized Lua table)
//!   u32 + blob   scenario (a serialized Lua table)
//!   u8           number of players and observers; for each:
//!                  cstring  name
//!                  i32      how many times they may pause, or -1 for no limit
//!   u8           cheats enabled
//!   u8           number of armies; for each:
//!                  u32 + blob  army settings (a serialized Lua table)
//!                  u8          which player the army belongs to, or 255 for none
//!                  u8          present only when the army belongs to a player
//!   u32          random seed
//! body
//!   commands until the end of the file; each:
//!     u8    command type
//!     u16   length of the whole command in bytes, including these 3 bytes
//!     ...   payload
//! ```

use crate::replay::{Army, Command, ParseError, Player, Replay};
use std::ops::Range;

type Result<T> = std::result::Result<T, ParseError>;

/// The highest command type the game writes (`EndGame`).
const MAX_COMMAND_TYPE: u8 = 23;

/// Reads a whole replay and checks that every part fits together exactly:
/// every size matches its contents, and the commands end exactly at the end
/// of the file.
pub fn read_replay(data: &[u8]) -> Result<Replay> {
    let mut r = Reader::new(data, 0..data.len());
    let (players, armies) = read_header(&mut r)?;
    let header_end = r.pos;
    let commands = read_commands(&mut r)?;
    Ok(Replay {
        header_end,
        players,
        armies,
        commands,
    })
}

fn read_header(r: &mut Reader) -> Result<(Vec<Player>, Vec<Army>)> {
    let version = r.cstring()?;
    if !r.data[version].starts_with(b"Supreme Commander") {
        return Err(error_at(0, "not a Supreme Commander replay"));
    }
    r.take(3)?;
    r.cstring()?;
    r.take(4)?;

    let mods_size = r.u32()? as usize;
    r.take(mods_size)?;
    let scenario_size = r.u32()? as usize;
    r.take(scenario_size)?;

    let mut players = Vec::new();
    for _ in 0..r.u8()? {
        let name = r.cstring()?;
        let pauses_allowed = r.u32()? as i32;
        players.push(Player {
            name,
            pauses_allowed,
        });
    }

    r.u8()?; // cheats enabled

    let mut armies = Vec::new();
    for _ in 0..r.u8()? {
        let size = r.u32()? as usize;
        let settings = r.take(size)?;
        let player_name = find_player_name(r.data, settings.clone())?;
        let player = match r.u8()? {
            255 => None,
            index => {
                r.u8()?;
                Some(usize::from(index))
            }
        };
        armies.push(Army {
            settings,
            player,
            player_name,
        });
    }

    r.u32()?; // random seed
    Ok((players, armies))
}

fn read_commands(r: &mut Reader) -> Result<Vec<Command>> {
    let mut commands = Vec::new();
    while r.pos < r.end {
        let start = r.pos;
        let kind = r.u8()?;
        if kind > MAX_COMMAND_TYPE {
            return Err(error_at(start, &format!("unknown command type {kind}")));
        }
        let length = usize::from(r.u16()?);
        if length < 3 {
            return Err(error_at(start, "command length is too short"));
        }
        r.take(length - 3)?;
        commands.push(Command {
            kind,
            bytes: start..r.pos,
        });
    }
    Ok(commands)
}

// Type tags in a serialized Lua table.
const LUA_NUMBER: u8 = 0;
const LUA_STRING: u8 = 1;
const LUA_NIL: u8 = 2;
const LUA_BOOL: u8 = 3;
const LUA_TABLE: u8 = 4;
const LUA_TABLE_END: u8 = 5;

/// Nested tables deeper than this are treated as a corrupt file.
const MAX_LUA_DEPTH: usize = 32;

/// Walks an army's settings table and returns where its `PlayerName` is.
fn find_player_name(data: &[u8], settings: Range<usize>) -> Result<Option<Range<usize>>> {
    let mut r = Reader::new(data, settings.clone());
    if r.u8()? != LUA_TABLE {
        return Err(error_at(settings.start, "army settings are not a table"));
    }
    let mut player_name = None;
    while r.peek()? != LUA_TABLE_END {
        let key = r.lua_value(0)?;
        let value = r.lua_value(0)?;
        if let (Some(key), Some(value)) = (key, value)
            && &data[key] == b"PlayerName"
        {
            player_name = Some(value);
        }
    }
    r.u8()?;
    if r.pos != settings.end {
        return Err(error_at(r.pos, "army settings have extra bytes"));
    }
    Ok(player_name)
}

fn error_at(offset: usize, message: &str) -> ParseError {
    ParseError(format!("{message} (at byte {offset})"))
}

/// Reads bytes from `data[pos..end]`, failing instead of reading past `end`.
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    end: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], range: Range<usize>) -> Self {
        Reader {
            data,
            pos: range.start,
            end: range.end,
        }
    }

    fn take(&mut self, n: usize) -> Result<Range<usize>> {
        if n > self.end - self.pos {
            return Err(error_at(self.pos, "file ends too early"));
        }
        let start = self.pos;
        self.pos += n;
        Ok(start..self.pos)
    }

    fn peek(&self) -> Result<u8> {
        if self.pos >= self.end {
            return Err(error_at(self.pos, "file ends too early"));
        }
        Ok(self.data[self.pos])
    }

    fn u8(&mut self) -> Result<u8> {
        let b = self.take(1)?;
        Ok(self.data[b.start])
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([
            self.data[b.start],
            self.data[b.start + 1],
        ]))
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        let mut bytes = [0; 4];
        bytes.copy_from_slice(&self.data[b]);
        Ok(u32::from_le_bytes(bytes))
    }

    /// A zero-terminated string. Returns the text without the zero byte.
    fn cstring(&mut self) -> Result<Range<usize>> {
        let start = self.pos;
        let len = self.data[start..self.end]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| error_at(start, "string has no end"))?;
        self.pos += len + 1;
        Ok(start..start + len)
    }

    /// Skips one Lua value. Returns the text range if the value is a string.
    fn lua_value(&mut self, depth: usize) -> Result<Option<Range<usize>>> {
        let start = self.pos;
        match self.u8()? {
            LUA_NUMBER => {
                self.take(4)?;
            }
            LUA_STRING => return Ok(Some(self.cstring()?)),
            LUA_NIL => {}
            LUA_BOOL => {
                self.u8()?;
            }
            LUA_TABLE => {
                if depth >= MAX_LUA_DEPTH {
                    return Err(error_at(start, "tables are nested too deeply"));
                }
                while self.peek()? != LUA_TABLE_END {
                    self.lua_value(depth + 1)?;
                    self.lua_value(depth + 1)?;
                }
                self.u8()?;
            }
            other => return Err(error_at(start, &format!("unknown Lua type {other}"))),
        }
        Ok(None)
    }
}
