//! Keep C linkage for the runtime symbols referenced by this LLVM module.
//! Leave function bodies intact so rustc follows internal Rust dependencies.
use std::collections::HashSet;

const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/runtime.rs"));

pub fn for_module(ir: &str) -> String {
    // The emitter uses unquoted ASCII names for private runtime calls.
    // A quoted name could contain LLVM escapes. Keep the full ABI in that case.
    if ir.contains("@\"") {
        return SOURCE.to_owned();
    }
    let names: HashSet<_> = ir
        .split("@nova_")
        .skip(1)
        .map(|tail| {
            tail.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap()
        })
        .collect();
    let mut output = String::with_capacity(SOURCE.len());
    let mut lines = SOURCE.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[no_mangle]" {
            if let Some(name) = lines.peek().and_then(|line| export_name(line.trim_start())) {
                if !names.contains(name) {
                    // Preserve source line numbers in runtime debug information.
                    output.push('\n');
                    continue;
                }
            }
        }
        output.push_str(line);
    }
    output
}

// Unknown attributes, macros and other signatures retain their exports.
fn export_name(signature: &str) -> Option<&str> {
    let rest = signature
        .strip_prefix("pub unsafe extern \"C\" fn nova_")
        .or_else(|| signature.strip_prefix("pub extern \"C\" fn nova_"))?;
    let (name, _) = rest.split_once('(')?;
    (!name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        .then_some(name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn runtime_exports_keep_exact_names_and_function_pointers() {
        use super::*;
        let source = for_module(
            "declare void @nova_runtime_abi_v2()\nptr @nova_array_retain, ptr @nova_print_extra",
        );
        let exported = |name: &str| {
            source.lines().zip(source.lines().skip(1)).any(|(a, b)| {
                a.trim() == "#[no_mangle]" && export_name(b.trim_start()) == Some(name)
            })
        };
        assert!(exported("runtime_abi_v2") && exported("array_retain"));
        assert!(!exported("print") && !exported("array_release"));
        assert!(source.contains("fn nova_array_release("));
        assert_eq!(source.lines().count(), SOURCE.lines().count());
        assert_eq!(for_module("call void @\"nova_print\"()"), SOURCE);
        assert_eq!(export_name("pub extern \"C\" fn $name()"), None);
    }
}
