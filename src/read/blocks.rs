//! Declaration boundaries shared with `read --at`.

use super::{block, declarations, outlined, places, qualified, source_extension};
use std::{cmp::Reverse, collections::BinaryHeap, path::Path};

/// 0-based declaration lines. The end is exclusive.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    pub first: usize,
    pub end: usize,
    pub line: usize,
    pub name: String,
}

pub(crate) struct BlockAt {
    pub block: Option<Block>,
    /// Boundaries for context around a match outside declarations.
    pub floor: usize,
    pub ceiling: usize,
}

/// Resolve the sorted targets in one pass over declaration starts. Prefer the same narrowest
/// block as `read --at`. A loose match's context stops at its neighboring declarations.
pub(crate) fn enclosing_blocks(lines: &[&str], path: &Path, targets: &[usize]) -> Vec<BlockAt> {
    let extension = source_extension(path);
    let places = outlined(&extension).then(|| places(lines, &extension));
    let declarations = places
        .as_ref()
        .map_or_else(Vec::new, |places| declarations(lines, places, &extension));
    let places = places.as_deref().unwrap_or_default();
    let mut blocks: Vec<_> = (0..declarations.len())
        .map(|index| {
            let (first, end) = block(lines, places, &declarations, index, &extension);
            (first, end, index)
        })
        .collect();
    blocks.sort_unstable();
    let mut active = BinaryHeap::new();
    let mut before = 0;
    let mut next = 0;
    targets
        .iter()
        .map(|&target| {
            while let Some(&(first, end, index)) = blocks.get(next).filter(|b| b.0 <= target) {
                let decl = &declarations[index];
                active.push(Reverse((
                    end - first,
                    Reverse(decl.depth),
                    Reverse(decl.line),
                    next,
                )));
                before = before.max(end);
                next += 1;
            }
            while active
                .peek()
                .is_some_and(|Reverse((_, _, _, at))| blocks[*at].1 <= target)
            {
                active.pop();
            }
            let block = active.peek().map(|Reverse((_, _, _, at))| {
                let (first, end, index) = blocks[*at];
                let decl = &declarations[index];
                Block {
                    first,
                    end,
                    line: decl.line,
                    name: qualified(decl),
                }
            });
            BlockAt {
                block,
                floor: before.min(target),
                ceiling: blocks.get(next).map_or(lines.len(), |&(first, _, _)| first),
            }
        })
        .collect()
}
