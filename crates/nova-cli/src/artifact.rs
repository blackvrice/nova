use super::{backend_error, publish, Failure};
use nova_codegen::{CodegenBackend, CodegenOptions, CodegenUnit, TargetSpec};
use nova_codegen_llvm::{object_matches_target, LlvmBackend};
use nova_driver::package::{
    artifact::{Artifact, Inputs},
    Graph,
};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

pub(super) struct PackageBuild<'a> {
    pub graph: &'a Graph,
    pub runtime: &'a [u8],
    pub name: &'a str,
    pub profile: &'a str,
    pub runtime_debug: bool,
    pub no_cache: bool,
    pub verbose: bool,
}

impl PackageBuild<'_> {
    pub fn compile(
        &self,
        backend: &LlvmBackend,
        unit: &CodegenUnit,
        target: TargetSpec,
        options: &CodegenOptions,
        ir: &str,
    ) -> Result<(), Failure> {
        let version = backend.checked_version().map_err(backend_error)?;
        let packages = self.graph.identities().map_err(|e| (2, e))?;
        let mut exports = vec![("nova_stage_a_entry".to_owned(), "void ()".to_owned())];
        for (symbol, id) in unit.mir().foreign_exports() {
            let function = &unit.mir().callees[id.0];
            let signature = target
                .c_signature(&function.parameters, function.return_type)
                .map_err(|e| (101, format!("invalid exported ABI: {e:?}")))?;
            exports.push((
                symbol.to_owned(),
                nova_codegen_llvm::c_abi_signature(&signature),
            ));
        }
        let artifact = Artifact::new(Inputs {
            compiler: env!("CARGO_PKG_VERSION"),
            compiler_build: super::version::COMPILER_BUILD,
            runtime_abi: super::version::RUNTIME_ABI,
            runtime: self.runtime,
            target: target.triple(),
            target_name: self.name,
            profile: self.profile,
            options: &format!(
                "optimization={:?},debug={},executable={}",
                options.optimization, self.runtime_debug, options.executable
            ),
            llvm_ir: ir.as_bytes(),
            toolchain: &version.output,
            root: &self.graph.root,
            packages: &packages,
            exports,
        })
        .ok_or_else(|| (2, "package object metadata exceeds limits".into()))?;
        let pin = std::env::var_os("NOVA_OBJECT_CACHE_PIN");
        let slot = std::env::var_os("NOVA_OBJECT_CACHE")
            .filter(|_| !self.no_cache)
            .and_then(|root| {
                let root = PathBuf::from(root);
                if pin.is_some() {
                    artifact.existing_slot(&root)
                } else {
                    artifact.slot(&root)
                }
            });
        let cached = slot
            .as_ref()
            .and_then(|s| match &pin {
                Some(value) => s.read_pinned(value.to_str()?),
                None => s.read(),
            })
            .filter(|data| object_matches_target(target, data));
        if self.verbose {
            let state = if slot.is_none() {
                "disabled"
            } else if cached.is_some() {
                "hit"
            } else {
                "miss"
            };
            eprintln!("object cache: {state}");
        }
        let object = if let Some(bytes) = cached {
            publish(&options.object_path, |f| f.write_all(&bytes))?;
            bytes
        } else {
            backend
                .codegen_unit(unit, &target, options)
                .map_err(backend_error)?;
            let bytes = fs::read(&options.object_path).map_err(|e| (3, e.to_string()))?;
            if let Some(slot) = slot.filter(|_| pin.is_none()) {
                if let Err(error) = slot.publish(&bytes) {
                    if self.verbose {
                        eprintln!("object cache write skipped: {error}");
                    }
                }
            }
            bytes
        };
        let metadata = artifact.metadata(&object);
        publish(
            &options.object_path.with_extension("metadata.json"),
            |file| file.write_all(metadata.as_bytes()),
        )
    }
}
