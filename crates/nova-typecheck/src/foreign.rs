use crate::Checker;
use nova_hir::{HirId, HirKind, PassingMode};
use nova_resolve::{DefinitionKind, Resolution};
use nova_types::Type;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForeignCallback {
    pub parameters: Vec<Type>,
    pub result: Type,
    /// Bound only at a call site, after checking the exported C signature.
    pub symbol: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForeignFunction {
    pub library: String,
    pub symbol: String,
    /// Callback positions contain Type::Function. They are static symbols, not MIR operands.
    pub parameters: Vec<Type>,
    pub callbacks: BTreeMap<usize, ForeignCallback>,
    pub result: Type,
    pub declaration: HirId,
}

impl ForeignFunction {
    pub fn value_parameters(&self) -> impl Iterator<Item = Type> + '_ {
        self.parameters
            .iter()
            .copied()
            .filter(|ty| *ty != Type::Function)
    }
}

// Pass only simple linker names. Never interpret a source string as a path,
// command line option, response file, linker directive or LLVM token.
fn external_name(value: &str, library: bool) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 255
        && matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || (library && b == b'-'))
}

impl Checker<'_> {
    fn callback_type(&mut self, id: HirId) -> ForeignCallback {
        let node = &self.module.nodes()[id.0];
        let (&ret, params) = node.children.split_last().expect("validated function type");
        let mut parameters = Vec::with_capacity(params.len());
        for &param in params {
            let parameter = &self.module.nodes()[param.0];
            let ty = self.type_syntax(param);
            let ty = self.ty(ty);
            if parameter.kind.passing_mode() != PassingMode::Read || !ty.c_scalar() {
                self.report(
                    5101,
                    parameter.span,
                    "C callback parameters require numbers or raw pointers by value",
                    None,
                );
            }
            parameters.push(ty);
        }
        let result = self.type_syntax(ret);
        let result = self.ty(result);
        if !result.c_scalar() && !matches!(result, Type::Unit | Type::Error) {
            self.report(
                5101,
                self.module.nodes()[ret.0].span,
                "C callback return type must be a number, raw pointer or void",
                None,
            );
        }
        self.set(id, Type::Function);
        ForeignCallback {
            parameters,
            result,
            symbol: None,
        }
    }

    fn callback_target(&self, id: HirId, callback: &ForeignCallback) -> Option<String> {
        if !matches!(self.module.nodes()[id.0].kind, HirKind::Name(_)) {
            return None;
        }
        let Resolution::Definition(def) = self.resolved.references[id.0]? else {
            return None;
        };
        let DefinitionKind::Function(item) = self.resolved.definitions[def.0].kind else {
            return None;
        };
        let symbol = self.result.foreign_exports.get(&item)?;
        let signature = self.result.signatures[def.0].as_ref()?;
        (self.ty(signature.return_type) == callback.result
            && signature
                .parameters
                .iter()
                .map(|&ty| self.ty(ty))
                .eq(callback.parameters.iter().copied()))
        .then(|| symbol.clone())
    }

    pub(super) fn collect_foreign(&mut self) {
        let mut symbols = BTreeMap::new();
        for item in self.module.items() {
            let node = &self.module.nodes()[item.0];
            let HirKind::Foreign {
                name,
                name_span,
                ref library,
            } = node.kind
            else {
                continue;
            };
            let unit = self.module.owner(item).expect("foreign module");
            let owner = name;
            let namespace = self.module.symbol(name).unwrap();
            if !external_name(library, true) {
                self.report(5101, node.span, "invalid C library name", None);
            }
            if !self.foreign_modules.insert((unit, name))
                || self.type_definition(item, name).is_some()
                || matches!(namespace, "Shared" | "Option" | "Result")
            {
                self.report(
                    2002,
                    name_span,
                    "duplicate or conflicting foreign namespace",
                    None,
                );
            }
            self.set(item, Type::Unit);
            for &member in &node.children {
                let function = &self.module.nodes()[member.0];
                let HirKind::ForeignFunction {
                    name,
                    name_span,
                    ref symbol,
                    parameters,
                } = function.kind
                else {
                    continue;
                };
                if !external_name(symbol, false) || symbol.starts_with("nova_") || symbol == "main"
                {
                    self.report(5101, name_span, "invalid or reserved C symbol", None);
                }
                let mut args = Vec::with_capacity(parameters);
                let mut callbacks = BTreeMap::new();
                let mut labels = BTreeSet::new();
                for &param in &function.children[..parameters] {
                    let parameter = &self.module.nodes()[param.0];
                    let HirKind::Parameter { name, .. } = parameter.kind else {
                        continue;
                    };
                    if !labels.insert(name.0) {
                        self.report(2002, parameter.span, "duplicate foreign parameter", None);
                    }
                    let syntax = parameter.children[0];
                    if self.module.nodes()[syntax.0].kind == HirKind::FunctionType {
                        if parameter.kind.passing_mode() != PassingMode::Read {
                            self.report(
                                5101,
                                parameter.span,
                                "C callbacks are passed by value",
                                None,
                            );
                        }
                        callbacks.insert(args.len(), self.callback_type(syntax));
                        args.push(Type::Function);
                        self.set(param, Type::Function);
                        continue;
                    }
                    let id = self.type_syntax(syntax);
                    let ty = self.ty(id);
                    if !ty.c_scalar() && ty != Type::Error
                        || parameter.kind.passing_mode() != PassingMode::Read
                    {
                        self.report(
                            5101,
                            parameter.span,
                            "C parameters require fixed-width numbers or raw pointers passed by value",
                            None,
                        );
                    }
                    args.push(ty);
                    self.set(param, ty);
                }
                let ret = function.children[parameters];
                let id = self.type_syntax(ret);
                let result = self.ty(id);
                if !result.c_scalar() && !matches!(result, Type::Unit | Type::Error) {
                    self.report(
                        5101,
                        self.module.nodes()[ret.0].span,
                        "C return type must be a number, raw pointer or void",
                        None,
                    );
                }
                let decl = ForeignFunction {
                    library: library.clone(),
                    symbol: symbol.clone(),
                    parameters: args,
                    callbacks,
                    result,
                    declaration: member,
                };
                if let Some(previous) = symbols.insert(symbol.as_str(), decl.clone()) {
                    if previous.library != decl.library
                        || previous.parameters != decl.parameters
                        || previous.callbacks != decl.callbacks
                        || previous.result != decl.result
                    {
                        self.report(
                            5101,
                            name_span,
                            "conflicting C symbol declarations",
                            Some(self.module.nodes()[previous.declaration.0].span),
                        );
                    }
                }
                if self
                    .foreign_functions
                    .insert((unit, owner, name), decl)
                    .is_some()
                {
                    self.report(2002, name_span, "duplicate foreign function", None);
                }
                self.set(member, Type::Function);
            }
        }

        let mut exports = BTreeSet::new();
        for unit in self.module.units() {
            for &wrapper in &self.module.nodes()[unit.root.0].children {
                let node = &self.module.nodes()[wrapper.0];
                let HirKind::Visible {
                    c_symbol: Some(ref symbol),
                    ..
                } = node.kind
                else {
                    continue;
                };
                let item = node.children[0];
                if !external_name(symbol, false) || symbol.starts_with("nova_") || symbol == "main"
                {
                    self.report(5101, node.span, "invalid or reserved C export symbol", None);
                    continue;
                }
                if symbols.contains_key(symbol.as_str()) || !exports.insert(symbol) {
                    self.report(
                        5101,
                        node.span,
                        "duplicate or imported C export symbol",
                        None,
                    );
                    continue;
                }
                if self.module.is_template_node(item) {
                    self.report(
                        5101,
                        node.span,
                        "a C export requires a concrete function",
                        None,
                    );
                    continue;
                }
                let Some(def) = self.resolved.declaration_ids[item.0] else {
                    continue;
                };
                let Some(signature) = self.result.signatures[def.0].as_ref() else {
                    continue;
                };
                let ret = self.ty(signature.return_type);
                if (!ret.c_scalar() && !matches!(ret, Type::Unit | Type::Error))
                    || self
                        .module
                        .function_parameters(item)
                        .iter()
                        .zip(&signature.parameters)
                        .any(|(param, &ty)| {
                            self.module.nodes()[param.0].kind.passing_mode() != PassingMode::Read
                                || !self.ty(ty).c_scalar()
                        })
                {
                    self.report(5101,node.span,"C exports require numbers or raw pointers by value, with void also allowed for returns",None);
                    continue;
                }
                self.result.foreign_exports.insert(item, symbol.clone());
            }
        }
    }

    pub(super) fn prepare_foreign_call(
        &mut self,
        id: HirId,
        context: crate::Context,
        pending: &mut Vec<crate::Work>,
    ) -> bool {
        let node = &self.module.nodes()[id.0];
        let head = node.children[0];
        let HirKind::VariantPath { owner, name, .. } = self.module.nodes()[head.0].kind else {
            return false;
        };
        let Some(unit) = self.module.owner(id) else {
            return false;
        };
        if !self.foreign_modules.contains(&(unit, owner)) {
            return false;
        }
        self.set(head, Type::Function);
        let Some(mut function) = self.foreign_functions.get(&(unit, owner, name)).cloned() else {
            self.report(
                2001,
                self.module.nodes()[head.0].span,
                "undefined foreign function",
                None,
            );
            self.set(id, Type::Error);
            return true;
        };
        pending.push(crate::Work::Exit(id, context));
        let origin = self.module.nodes()[function.declaration.0].span;
        if !context.in_unsafe {
            self.report(
                5102,
                node.span,
                "a raw C call requires an unsafe block",
                Some(origin),
            );
        }
        if self.has_named(id) {
            self.reject_named_constructor(id);
        }
        if function.parameters.len() != node.children.len() - 1 {
            self.report(2201, node.span, "incorrect C argument count", Some(origin));
        }
        for (at, &child) in node.children[1..].iter().enumerate().rev() {
            if let Some(callback) = function.callbacks.get_mut(&at) {
                callback.symbol = self.callback_target(child, callback);
                if callback.symbol.is_none() {
                    self.report(5101, self.module.nodes()[child.0].span,
                        "a C callback requires the name of an exported function with the exact signature", Some(origin));
                    self.set(child, Type::Error);
                } else {
                    self.set(child, Type::Function);
                }
                continue;
            }
            let expected = function
                .parameters
                .get(at)
                .map(|&ty| self.result.types.intern(ty));
            pending.push(crate::Work::Enter(
                child,
                crate::Context {
                    expected,
                    expected_span: Some(origin),
                    direct_callee: false,
                    ..context
                },
            ));
        }
        self.result.foreign_calls.insert(id, function);
        true
    }
}
