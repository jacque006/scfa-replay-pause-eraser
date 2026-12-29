# scfa-replay-pause-eraser
Rust tool to remove game pauses from Supreme Commander: Forged Alliance (SCFA) replays, including replays from the [LOUD mod](https://www.moddb.com/mods/loud-ai-supreme-commander-forged-alliance).

**Not tested in the game yet.** Cleaned replays have only been checked outside of it. Your original replay is never changed, so it is safe to try. If a cleaned replay plays out differently from the original, please [open an issue](https://github.com/jacque006/scfa-replay-pause-eraser/issues).

## motivation
The author plays solo SCFA games using the [LOUD mod](https://www.moddb.com/mods/loud-ai-supreme-commander-forged-alliance) with frequent pausing to evaluate the state of the game & queue up orders. During the viewing of replays the pause/unpause dialog will pop up frequently which is very annoying. This tool seeks to strip those pause/unpause events from the replay file.

## usage
```
scfa-replay-pause-eraser [options] <replay>
```

Remove the pauses from a replay. This writes `my-game.nopause.SCFAReplay` next to the original, which is never changed:
```
scfa-replay-pause-eraser my-game.SCFAReplay
```

Options:
* `-o, --output <file>` choose the output file name. Use `-` to write to standard output.
* `--strip-private` replace player and observer names with `Player 1`, `Player 2`, ... before sharing a replay. AI and civilian names are kept. See [privacy](#privacy) for what it does not cover.
* `-f, --force` overwrite the output file if it already exists. Without it, the tool refuses.
* `-h, --help`, `-V, --version`

Use `-` as the replay to read from standard input. The cleaned replay then goes to standard output, and messages go to standard error, so it can be used in pipes:
```
cat my-game.SCFAReplay | scfa-replay-pause-eraser - > clean.SCFAReplay
```

Clean every replay in a folder, and put the results in a new folder called `nopause`. When run again, it only cleans new replays, and says that the others already exist:
```
mkdir -p nopause
for f in *.SCFAReplay; do scfa-replay-pause-eraser -o "nopause/$f" "$f"; done
```

The tool exits with `0` on success, `1` if a replay could not be read or written, and `2` for a mistake in the options. If a replay looks damaged, nothing is written.

### privacy
Replays contain the names of the human players and observers. The tool reminds you of this after writing a replay. Use `--strip-private` to replace the names before sharing, or share the replay as-is if you accept that.

`--strip-private` replaces a name in the header's player list, in that player's army settings, and in the `CustomName` the game gives that player's commander. That was every place it appeared in the solo LOUD game used for testing. Multiplayer replays can contain more that it does not change: names in the lobby settings, account numbers, and chat messages. The tool warns you if it can still find any of the names in the replay.

## how it works
A replay is a header (game settings, mods, players) followed by a list of commands, one after another. Each command starts with a 1-byte type and a 2-byte length.

The game measures time in beats, a tenth of a second each, and writes an `Advance` command for every one. It keeps doing that while it is paused, even though nothing in the game moves. So it is not enough to remove the pause and the resume: the beats in between would be played as normal game time, and every later order would come too late.

The tool copies the header and every command byte for byte, except for these, which it leaves out:

| command | type | left out |
| --- | --- | --- |
| `RequestPause` | 4 | always |
| `Resume` | 5 | when it ends a pause. The game also writes one for each player at the start of a game, and those are kept. |
| `SingleStep` | 6 | always. It runs a paused game for one beat, and that beat is kept. |
| `Advance` | 0 | when the game is paused |
| `VerifyChecksum` | 3 | after the first `Advance` that was left out |

The checksums let the game warn about a desync, which is when a replay plays out differently from the original game. Each one belongs to a numbered beat, and those numbers are no longer right once beats are left out. This means that the game can't warn about a desync in a cleaned replay after the first pause.

The output is then read back in, to check it is a well-formed replay, before it is written.

The rules for when the game is paused come from [faf-re](https://github.com/Draiget/faf-re), a reconstruction of the game's engine. For example, a multiplayer game ignores a pause request from a player who has used up their pauses.

### where to look in the code
* [`src/lib.rs`](src/lib.rs) removes the pauses. Start with `erase_pauses`.
* [`src/privacy.rs`](src/privacy.rs) replaces the names.
* [`src/reader.rs`](src/reader.rs) finds where things are in a replay file. The rest of the code only uses the types in [`src/replay.rs`](src/replay.rs), so it can be swapped for another parser.
* [`src/main.rs`](src/main.rs) is the command line.

The tool uses no third-party code.

## building
```
cargo build --release
cargo test
```
