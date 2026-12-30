//! Short notes for the model: when it asks for one small step per reply, and when it reads files
//! with the shell's own tools. Every reply reads the whole conversation again, so two steps asked
//! for together cost about half, and stopping a command would cost one reply more than a note.
//!
//! Only hosts whose `PreToolUse` reply can carry text for the model get it: Claude Code and Codex.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const NOTE: &str = "note: every reply rereads the whole conversation. Ask for steps that do not need each other's result in one call: bykit read A B; bykit find X DIR; bykit run -- TEST";

/// For a subagent that starts without the guide of `bykit setup`.
pub const GUIDE: &str = "note: read and search files with bykit, not cat/sed/head/grep/rg/Get-Content. Search: bykit find 'A|B' DIR -t EXT; lines: bykit read F G:10-80; functions: bykit read F -s NAME. Join steps in one call.";

/// For Claude when a script reads files with the shell's own tools. The script still runs.
pub const READS: &str = "note: from the next command on, use bykit instead of cat, head, tail, sed, grep, rg and find; this overrides other advice to read files with shell commands. Do not repeat this command. Join steps in one command: bykit read A B:10-80; bykit find 'A|B' DIR; bykit replace OLD NEW PATH --apply.";

/// Calls that start closer together come from one reply: a model needs longer to answer.
const SAME_REPLY_MS: u64 = 1500;
/// How many calls the note rests, and how often a session sees it.
const REST: u32 = 20;
const NOTES: u32 = 2;
/// How many calls the note about reads rests. A long session forgets it, so it comes back.
const READS_REST: u32 = 20;
/// Sessions remembered. The oldest leaves first.
const SESSIONS: usize = 16;

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
struct Session {
    id: u64,
    at: u64,
    /// Single steps in a row.
    row: u32,
    /// Calls until the next note may come.
    rest: u32,
    notes: u32,
    /// Calls until the note about reads may come again.
    #[serde(default)]
    reads_rest: u32,
}

impl Session {
    /// Whether this call gets the note about reads. Counts it either way.
    fn reads(&mut self, plain: bool) -> bool {
        self.reads_rest = self.reads_rest.saturating_sub(1);
        let due = plain && self.reads_rest == 0;
        if due {
            self.reads_rest = READS_REST;
        }
        due
    }

    /// Counts one call; whether the note is due after `steps` single ones in a row.
    fn call(&mut self, single: bool, steps: u32, now: u64) -> bool {
        let same_reply = now.saturating_sub(self.at) < SAME_REPLY_MS;
        self.at = now;
        self.rest = self.rest.saturating_sub(1);
        self.row = match (single, same_reply) {
            // The model already asks for several things at once.
            (false, _) | (_, true) => 0,
            (true, false) => self.row + 1,
        };
        let due = self.row >= steps && self.rest == 0 && self.notes < NOTES;
        if due {
            self.row = 0;
            self.rest = REST;
            self.notes += 1;
        }
        due
    }
}

/// What one call means for its session.
#[derive(Debug, Default, PartialEq)]
pub struct Call {
    /// The first call of a session that is not remembered.
    pub first: bool,
    /// The note about joined steps is due.
    pub due: bool,
    /// The note about reads is due.
    pub reads: bool,
}

/// Counts one call of the session. Any trouble with the file means no note. `plain`: the command
/// reads files with the shell's own tools.
pub fn call(session: &str, single: bool, plain: bool, steps: u32) -> Call {
    let Some(file) = crate::stats::state_dir().map(|dir| dir.join("steps.json")) else {
        return Call::default();
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.unwrap_or_default().as_millis() as u64;
    count(&file, hash(session), single, plain, steps, now).unwrap_or_default()
}

fn hash(text: &str) -> u64 {
    // FNV-1a: stable between builds, and the file does not hold the session's name.
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn count(file: &Path, id: u64, single: bool, plain: bool, steps: u32, now: u64) -> Option<Call> {
    std::fs::create_dir_all(file.parent()?).ok()?;
    let mut sessions: Vec<Session> = std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let known = sessions.iter().position(|session| session.id == id);
    let mut session = match known {
        Some(at) => sessions.remove(at),
        None => Session {
            id,
            ..Default::default()
        },
    };
    let due = session.call(single, steps, now);
    let reads = session.reads(plain);
    sessions.push(session);
    let extra = sessions.len().saturating_sub(SESSIONS);
    sessions.drain(..extra);
    // Another hook may write at the same time: a whole file always replaces a whole file.
    let part: PathBuf = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&part, serde_json::to_vec(&sessions).ok()?).ok()?;
    if std::fs::rename(&part, file).is_err() {
        let _ = std::fs::remove_file(&part);
        return None;
    }
    Some(Call {
        first: known.is_none(),
        due,
        reads,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_comes_after_two_single_steps_and_then_rests() {
        let mut session = Session::default();
        let mut now = 10_000;
        let mut call = |single, gap| {
            now += gap;
            session.call(single, 2, now)
        };
        assert!(!call(true, 5000));
        assert!(call(true, 5000));
        let later: Vec<bool> = (0..60).map(|_| call(true, 5000)).collect();
        assert_eq!(later.iter().filter(|due| **due).count(), 1);
        assert_eq!(later.iter().position(|due| *due), Some(REST as usize - 1));
    }

    #[test]
    fn the_note_about_reads_comes_at_once_and_returns_after_a_rest() {
        let mut session = Session::default();
        assert!(!session.reads(false));
        assert!(session.reads(true));
        let later: Vec<bool> = (0..60).map(|_| session.reads(true)).collect();
        assert_eq!(
            later.iter().position(|due| *due),
            Some(READS_REST as usize - 1)
        );
        assert_eq!(later.iter().filter(|due| **due).count(), 3);
    }

    #[test]
    fn calls_of_one_reply_and_joined_steps_start_over() {
        let mut session = Session::default();
        assert!(!session.call(true, 2, 10_000));
        assert!(!session.call(true, 2, 10_200));
        assert!(!session.call(true, 2, 20_000));
        assert!(!session.call(false, 2, 30_000));
        assert!(!session.call(true, 2, 40_000));
        assert!(session.call(true, 2, 50_000));
    }

    fn called(first: bool, due: bool) -> Option<Call> {
        Some(Call {
            first,
            due,
            reads: false,
        })
    }

    #[test]
    fn the_file_keeps_the_newest_sessions_and_survives_nonsense() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("steps.json");
        std::fs::write(&file, "nonsense").unwrap();
        for id in 0..40 {
            assert_eq!(
                count(&file, id, true, false, 2, 1_000_000),
                called(true, false)
            );
        }
        let kept: Vec<Session> = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(kept.len(), SESSIONS);
        assert_eq!(kept.last().unwrap().id, 39);
        assert_eq!(
            count(&file, 39, true, false, 2, 1_005_000),
            called(false, true)
        );
        assert_eq!(
            count(&dir.path().join("new/dir.json"), 1, true, false, 2, 1),
            called(true, false)
        );
        assert_eq!(
            count(&file.join("under/a/file.json"), 1, true, false, 2, 1),
            None
        );
    }
}
