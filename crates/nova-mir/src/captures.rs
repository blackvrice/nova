//! Capture lifetimes follow the CFG, including back edges and early returns.
//! Record access at expression evaluation: a direct name may produce no MIR
//! statement or be folded into an operand used after another call.
use crate::{BlockId, HirId, LocalId, SourceInfo};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Access {
    local: LocalId,
    write: bool,
    source: SourceInfo,
    loan: Option<HirId>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Accesses {
    blocks: BTreeMap<BlockId, Vec<Access>>,
    starts: BTreeMap<HirId, Access>,
    sites: BTreeMap<(BlockId, usize), Vec<HirId>>,
}

impl Accesses {
    pub fn record(
        &mut self,
        block: BlockId,
        before: usize,
        local: LocalId,
        source: SourceInfo,
        write: bool,
        captures: &[(HirId, bool)],
    ) {
        let events = captures
            .iter()
            .copied()
            .map(Some)
            .chain(captures.is_empty().then_some(None));
        for capture in events {
            let event = Access {
                local,
                source,
                write: write || capture.is_some_and(|(_, exclusive)| exclusive),
                loan: capture.map(|(id, _)| id),
            };
            if event.loan == Some(source.hir) {
                self.starts.insert(source.hir, event);
                self.sites
                    .entry((block, before))
                    .or_default()
                    .push(source.hir);
            }
            self.blocks.entry(block).or_default().push(event);
        }
    }

    pub fn has_loans(&self) -> bool {
        !self.starts.is_empty()
    }

    pub fn starts_at(
        &self,
        block: BlockId,
        before: usize,
    ) -> impl Iterator<Item = (LocalId, bool, SourceInfo)> + '_ {
        self.sites
            .get(&(block, before))
            .into_iter()
            .flatten()
            .map(|id| {
                let access = self.starts[id];
                (access.local, access.write, access.source)
            })
    }

    pub fn conflicts(
        &self,
        reachable: &[bool],
        predecessors: &[Vec<BlockId>],
    ) -> Vec<(BlockId, SourceInfo, SourceInfo)> {
        let mut live_out = vec![BTreeSet::new(); reachable.len()];
        // Scan each reachable event list once. A use before the first local
        // definition needs a loan on entry. A definition cuts off propagation
        // from successors, including a back edge to a fresh loop binding.
        let mut definitions = BTreeSet::new();
        let mut queue = VecDeque::new();
        for (&block, accesses) in &self.blocks {
            if reachable.get(block.0) != Some(&true) {
                continue;
            }
            let mut incoming = BTreeSet::new();
            for access in accesses {
                let Some(loan) = access.loan else { continue };
                if access.source.hir == loan {
                    definitions.insert((block, loan));
                } else if !definitions.contains(&(block, loan)) {
                    incoming.insert(loan);
                }
            }
            queue.extend(incoming.into_iter().map(|loan| (block, loan)));
        }
        // Each (predecessor, loan) exit fact is inserted at most once.
        // Unrelated loans never trigger a rescan of the block's events.
        while let Some((block, loan)) = queue.pop_front() {
            for &pred in &predecessors[block.0] {
                if live_out[pred.0].insert(loan) && !definitions.contains(&(pred, loan)) {
                    queue.push_back((pred, loan));
                }
            }
        }

        let mut errors = Vec::new();
        for (&block, accesses) in &self.blocks {
            if reachable.get(block.0) != Some(&true) {
                continue;
            }
            let live = &mut live_out[block.0];
            for access in accesses.iter().rev() {
                access.transfer(live);
                if let Some(origin) = live.iter().find_map(|loan| {
                    let start = self.starts.get(loan)?;
                    (access.loan != Some(*loan)
                        && access.local == start.local
                        && (access.write || start.write))
                        .then_some(start.source)
                }) {
                    errors.push((block, access.source, origin));
                }
            }
        }
        errors
    }
}

impl Access {
    fn transfer(&self, live: &mut BTreeSet<HirId>) {
        if let Some(loan) = self.loan {
            if self.source.hir == loan {
                live.remove(&loan);
            } else {
                live.insert(loan);
            }
        }
    }
}
