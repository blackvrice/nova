use crate::{Checker, DefinitionKind, HirId, HirKind, Resolution};
use nova_hir::PassingMode;

impl Checker<'_> {
    /// Track the first outstanding borrow through expression structure and immutable
    /// aliases. Moving a closure does not give it ownership of its borrowed captures.
    pub(super) fn check_closure_escapes(&mut self) {
        let mut loans = vec![None::<HirId>; self.module.nodes().len()];
        for (index, node) in self.module.nodes().iter().enumerate() {
            let id = HirId(index);
            let returned = match node.kind {
                HirKind::Return => node.children.first(),
                HirKind::Lambda { .. } => node.children.last(),
                _ => None,
            };
            if let Some(&value) = returned {
                if let Some(origin) = loans[value.0] {
                    self.report(
                        4202,
                        self.module.nodes()[value.0].span,
                        "a closure borrowing an outer binding cannot escape by return",
                        Some(self.module.nodes()[origin.0].span),
                    );
                }
            }
            loans[index] = match node.kind {
                HirKind::Lambda { .. } => self.resolved.captures.get(&id).and_then(|captures| {
                    captures.iter().find_map(|capture| {
                        if capture.mode != PassingMode::Take {
                            return Some(capture.source);
                        }
                        match self.resolved.definitions[capture.definition.0].kind {
                            DefinitionKind::Local(binding) => loans[binding.0],
                            _ => None,
                        }
                    })
                }),
                HirKind::Name(_) => match self.resolved.references[index] {
                    Some(Resolution::Definition(def)) => {
                        match self.resolved.definitions[def.0].kind {
                            DefinitionKind::Local(binding) => loans[binding.0],
                            _ => None,
                        }
                    }
                    _ => None,
                },
                HirKind::Binding { mutable: false, .. } | HirKind::Group | HirKind::Take { .. } => {
                    node.children.last().and_then(|child| loans[child.0])
                }
                HirKind::Tuple | HirKind::Array => {
                    node.children.iter().find_map(|child| loans[child.0])
                }
                _ => None,
            };
        }
    }
}
