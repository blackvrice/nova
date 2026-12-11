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
        let mut queue: VecDeque<_> = (0..reachable.len()).filter(|&at| reachable[at]).collect();
        let mut queued = reachable.to_vec();
        // A call generates its loan, and closure creation kills it going backwards.
        // Propagate only new loans. This also handles a fresh binding per iteration.
        while let Some(at) = queue.pop_front() {
            queued[at] = false;
            let mut live = live_out[at].clone();
            for access in self.blocks.get(&BlockId(at)).into_iter().flatten().rev() {
                access.transfer(&mut live);
            }
            for &BlockId(pred) in &predecessors[at] {
                let old = live_out[pred].len();
                live_out[pred].extend(&live);
                if live_out[pred].len() != old && !queued[pred] {
                    queued[pred] = true;
                    queue.push_back(pred);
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
