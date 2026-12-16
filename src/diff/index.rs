//! Fast read-only proof that `.git/index` matches `HEAD`'s root tree.
//!
//! When proven, `bykit diff --file` can skip its parallel `git diff --cached` probe and
//! `bykit diff` can compare index-to-worktree directly instead of walking `HEAD`'s tree objects.
//! Any ambiguity, override, packed/reftable/unborn ref, split/sparse index, conflict or
//! unrecognized format returns `false` so callers fall back to Git unchanged.
use std::{fs::File, io::Read, path::Path};

const MAX_INDEX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PACKED_REFS_BYTES: u64 = 256 * 1024;
const MAX_COMMIT: u64 = 128 * 1024;

const INDEX_ENV_OVERRIDES: [&str; 5] = [
    "BYKIT_GIT",
    "GIT_INDEX_FILE",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_REPLACE_REF_BASE",
    "GIT_NO_REPLACE_OBJECTS",
];

const SAFE_EXTENSIONS: [[u8; 4]; 6] = [*b"TREE", *b"REUC", *b"UNTR", *b"FSMN", *b"EOIE", *b"IEOT"];

/// Returns `true` only when `.git/index` is proven to have the exact same tree as `head_oid`,
/// with no unmerged or intent-to-add entries and no split/sparse index extensions.
pub(super) fn matches_head(gitdir: &Path, common: &Path, head_oid: &str) -> bool {
    if INDEX_ENV_OVERRIDES
        .iter()
        .any(|name| std::env::var_os(name).is_some())
    {
        return false;
    }
    let hash_len = match head_oid.len() {
        40 => 20,
        64 => 32,
        _ => return false,
    };
    if !head_oid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    if has_replace_refs(common) {
        return false;
    }
    let Some(head_tree) = loose_commit_tree_oid(common, head_oid, hash_len) else {
        return false;
    };
    index_root_tree_matches(&gitdir.join("index"), &head_tree[..hash_len])
}

fn has_replace_refs(common: &Path) -> bool {
    let replace_dir = common.join("refs").join("replace");
    if let Ok(meta) = std::fs::symlink_metadata(&replace_dir) {
        if !meta.is_dir() {
            return true;
        }
        match std::fs::read_dir(&replace_dir) {
            Ok(mut entries) => {
                if entries.next().is_some() {
                    return true;
                }
            }
            Err(_) => return true,
        }
    }
    let packed = common.join("packed-refs");
    let Ok(meta) = std::fs::symlink_metadata(&packed) else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_PACKED_REFS_BYTES {
        return true;
    }
    let Ok(bytes) = std::fs::read(&packed) else {
        return true;
    };
    bytes
        .windows(b"refs/replace/".len())
        .any(|w| w == b"refs/replace/")
}

fn loose_commit_tree_oid(common: &Path, head_oid: &str, hash_len: usize) -> Option<[u8; 32]> {
    let dir = head_oid[..2].to_ascii_lowercase();
    let rest = head_oid[2..].to_ascii_lowercase();
    let path = common.join("objects").join(dir).join(rest);
    let file = File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut inflated = Vec::new();
    flate2::read::ZlibDecoder::new(file.take(MAX_COMMIT))
        .take(MAX_COMMIT)
        .read_to_end(&mut inflated)
        .ok()?;
    let expected = decode_hex_oid(head_oid.as_bytes(), hash_len)?;
    if inflated.len() >= MAX_COMMIT as usize || !matches_oid(&inflated, &expected[..hash_len]) {
        return None;
    }
    parse_commit_tree_oid(&inflated, hash_len)
}

fn matches_oid(bytes: &[u8], expected: &[u8]) -> bool {
    use sha1::{Digest, Sha1};
    if expected.len() == 20 {
        return &Sha1::digest(bytes)[..] == expected;
    }
    let mut hash = crate::sha256::Sha256::new();
    hash.update(bytes);
    hash.finalize() == expected
}

fn parse_commit_tree_oid(data: &[u8], hash_len: usize) -> Option<[u8; 32]> {
    let rest = data.strip_prefix(b"commit ")?;
    let nul = rest.iter().position(|&b| b == 0)?;
    if nul == 0 || !rest[..nul].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let body = rest.get(nul + 1..)?;
    let tree = body.strip_prefix(b"tree ")?;
    let hex_len = hash_len * 2;
    if tree.len() <= hex_len || tree[hex_len] != b'\n' {
        return None;
    }
    decode_hex_oid(&tree[..hex_len], hash_len)
}

fn decode_hex_oid(hex: &[u8], hash_len: usize) -> Option<[u8; 32]> {
    if hex.len() != hash_len * 2 || hash_len > 32 {
        return None;
    }
    let nibble = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    for (i, pair) in hex.as_chunks::<2>().0.iter().enumerate() {
        out[i] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    Some(out)
}

fn index_root_tree_matches(index_path: &Path, head_tree: &[u8]) -> bool {
    let Ok(meta) = std::fs::metadata(index_path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_INDEX_BYTES {
        return false;
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    if File::open(index_path)
        .and_then(|f| f.take(MAX_INDEX_BYTES + 1).read_to_end(&mut data))
        .is_err()
        || data.len() as u64 > MAX_INDEX_BYTES
        || data.len() < head_tree.len()
    {
        return false;
    }
    let (content, checksum) = data.split_at(data.len() - head_tree.len());
    // Git's index.skipHash (also enabled by feature.manyFiles) writes a zero
    // trailer. The cache-tree and entry checks still apply in that format.
    if checksum.iter().any(|&byte| byte != 0) && !matches_oid(content, checksum) {
        return false;
    };
    index_bytes_match_tree(&data, head_tree)
}

fn index_bytes_match_tree(data: &[u8], head_tree: &[u8]) -> bool {
    let hash_len = head_tree.len();
    if data.len() < 12 + hash_len || &data[..4] != b"DIRC" {
        return false;
    }
    let version = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    if !(2..=4).contains(&version) {
        return false;
    }
    let num_entries = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);
    let body = &data[..data.len() - hash_len];

    let Some(ext_offset) = walk_entries_end(body, version, num_entries, hash_len) else {
        return false;
    };

    let mut pos = ext_offset;
    let mut matched_tree = false;
    while pos < body.len() {
        let Some(header) = body.get(pos..pos + 8) else {
            return false;
        };
        let sig = [header[0], header[1], header[2], header[3]];
        let len = u32::from_be_bytes([header[4], header[5], header[6], header[7]]) as usize;
        pos += 8;
        let Some(payload) = body.get(pos..pos.saturating_add(len)) else {
            return false;
        };
        if !SAFE_EXTENSIONS.contains(&sig) {
            return false;
        }
        if sig == *b"TREE" {
            if matched_tree || !root_cache_tree_matches(payload, num_entries, head_tree) {
                return false;
            }
            matched_tree = true;
        }
        pos += len;
    }
    pos == body.len() && matched_tree
}

/// Walk entries even when EOIE is present so stage and intent flags are always checked.
fn walk_entries_end(body: &[u8], version: u32, num_entries: u32, hash_len: usize) -> Option<usize> {
    let mut previous_len = 0usize;
    let fixed_len = 40 + hash_len + 2;
    let mut pos = 12usize;
    for _ in 0..num_entries {
        let entry_start = pos;
        let flags_off = entry_start.checked_add(40 + hash_len)?;
        let flags_bytes = body.get(flags_off..flags_off + 2)?;
        let flags = u16::from_be_bytes([flags_bytes[0], flags_bytes[1]]);
        // Non-zero stage means an unmerged conflict entry.
        if (flags & 0x3000) != 0 {
            return None;
        }
        pos = entry_start + fixed_len;
        if (flags & 0x4000) != 0 {
            if version == 2 {
                return None;
            }
            let ext_bytes = body.get(pos..pos + 2)?;
            let ext_flags = u16::from_be_bytes([ext_bytes[0], ext_bytes[1]]);
            // CE_INTENT_TO_ADD (0x2000).
            if (ext_flags & 0x2000) != 0 {
                return None;
            }
            pos += 2;
        }
        let name_len = usize::from(flags & 0x0fff);
        // Version 4 stores a Git varint (bytes removed from the previous path)
        // and a NUL-terminated suffix. There is no padding.
        if version == 4 {
            let mut remove = 0usize;
            loop {
                let byte = *body.get(pos)?;
                pos += 1;
                remove = remove
                    .checked_mul(128)?
                    .checked_add(usize::from(byte & 127))?;
                if byte < 128 {
                    break;
                }
                remove = remove.checked_add(1)?;
            }
            let suffix = memchr::memchr(0, body.get(pos..)?)?;
            previous_len = previous_len.checked_sub(remove)?.checked_add(suffix)?;
            if previous_len.min(0xfff) != name_len {
                return None;
            }
            pos += suffix + 1;
            continue;
        }
        let nul_pos = if name_len < 0x0fff {
            let at = pos.checked_add(name_len)?;
            if *body.get(at)? != 0 {
                return None;
            }
            at
        } else {
            let rel = memchr::memchr(0, body.get(pos..)?)?;
            pos + rel
        };
        let padded = ((nul_pos - entry_start) + 8) & !7;
        pos = entry_start.checked_add(padded)?;
        if pos > body.len() {
            return None;
        }
    }
    Some(pos)
}

/// Checks the root (`""`) entry of a `TREE` (cache-tree) extension.
fn root_cache_tree_matches(payload: &[u8], num_entries: u32, head_tree: &[u8]) -> bool {
    // Root path is empty, terminated by NUL.
    if payload.first() != Some(&0) {
        return false;
    }
    let rest = &payload[1..];
    let Some(space) = rest.iter().position(|&b| b == b' ') else {
        return false;
    };
    let count_bytes = &rest[..space];
    if count_bytes.is_empty() || !count_bytes.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let Ok(entry_count) = std::str::from_utf8(count_bytes)
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or(())
    else {
        return false;
    };
    if entry_count != num_entries {
        return false;
    }
    let after_space = &rest[space + 1..];
    let Some(nl) = after_space.iter().position(|&b| b == b'\n') else {
        return false;
    };
    let oid_start = nl + 1;
    let Some(oid) = after_space.get(oid_start..oid_start + head_tree.len()) else {
        return false;
    };
    oid == head_tree
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_rejects_malformed_commit_headers() {
        let oid = "0123456789abcdef0123456789abcdef01234567";
        let header = format!("commit 180\0tree {oid}\nparent {oid}\n");
        let parsed = parse_commit_tree_oid(header.as_bytes(), 20).unwrap();
        assert_eq!(parsed[0], 0x01);
        assert_eq!(parsed[1], 0x23);
        assert_eq!(parsed[19], 0x67);

        for bad in [
            format!("blob 10\0tree {oid}\n"),
            format!("commit \0tree {oid}\n"),
            format!("commit 10\0parent {oid}\n"),
            format!("commit 10\0tree {}Z\n", &oid[..39]),
            format!("commit 10\0tree {oid} "),
        ] {
            assert!(
                parse_commit_tree_oid(bad.as_bytes(), 20).is_none(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn v4_prefixes_are_bounded_and_every_stage_is_checked() {
        let mut b = vec![0u8; 12 + 62];
        b[73] = 3;
        b.extend_from_slice(b"\0abc\0");
        b.extend_from_slice(&[0; 62]);
        b[140] = 3;
        b.extend_from_slice(b"\x01d\0");
        assert_eq!(walk_entries_end(&b, 4, 2, 20), Some(b.len()));
        b[141] = 4;
        assert_eq!(walk_entries_end(&b, 4, 2, 20), None);
        b[141] = 1;
        b[139] = 0x10;
        assert_eq!(walk_entries_end(&b, 4, 2, 20), None);
    }

    #[test]
    fn rejects_invalid_and_split_or_sparse_indexes() {
        let tree = [0xabu8; 20];
        let mut idx = Vec::new();
        idx.extend_from_slice(b"DIRC");
        idx.extend_from_slice(&2u32.to_be_bytes());
        idx.extend_from_slice(&0u32.to_be_bytes());
        // Valid TREE extension for 0 entries.
        let mut tree_ext = Vec::new();
        tree_ext.extend_from_slice(b"\x000 0\n");
        tree_ext.extend_from_slice(&tree);
        idx.extend_from_slice(b"TREE");
        idx.extend_from_slice(&(tree_ext.len() as u32).to_be_bytes());
        idx.extend_from_slice(&tree_ext);
        idx.extend_from_slice(&[0u8; 20]); // trailing index checksum
        assert!(index_bytes_match_tree(&idx, &tree));

        // Different tree OID must fail.
        let mut other = tree;
        other[0] ^= 1;
        assert!(!index_bytes_match_tree(&idx, &other));

        // Appending a LINK extension (split index) before checksum must fail.
        let mut split = idx[..idx.len() - 20].to_vec();
        split.extend_from_slice(b"LINK");
        split.extend_from_slice(&0u32.to_be_bytes());
        split.extend_from_slice(&[0u8; 20]);
        assert!(!index_bytes_match_tree(&split, &tree));

        // Invalidated cache-tree (-1) must fail.
        let mut invalid = Vec::new();
        invalid.extend_from_slice(b"DIRC");
        invalid.extend_from_slice(&2u32.to_be_bytes());
        invalid.extend_from_slice(&0u32.to_be_bytes());
        let bad_ext = b"\0-1 0\n";
        invalid.extend_from_slice(b"TREE");
        invalid.extend_from_slice(&(bad_ext.len() as u32).to_be_bytes());
        invalid.extend_from_slice(bad_ext);
        invalid.extend_from_slice(&[0u8; 20]);
        assert!(!index_bytes_match_tree(&invalid, &tree));
    }
}
