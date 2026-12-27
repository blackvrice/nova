//! Keep C linkage for the runtime symbols referenced by this LLVM module.
//! Only explicitly delimited, self-contained runtime sections may be omitted.
use std::collections::HashSet;

const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/runtime.rs"));

pub fn for_module(ir: &str) -> String {
    // The emitter uses unquoted ASCII names for private runtime calls.
    // A quoted name could contain LLVM escapes. Keep the full ABI in that case.
    if ir.contains("@\"") {
        return SOURCE.to_owned();
    }
    let names: HashSet<_> = ir
        .lines()
        // A declaration alone creates no relocation. Keep the ABI marker
        // even for modules inspected before the entry call is emitted.
        .filter(|line| !line.starts_with("declare ") || line.contains("@nova_runtime_abi_v"))
        .flat_map(|line| line.split("@nova_").skip(1))
        .map(|tail| {
            tail.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap()
        })
        .collect();
    // Map equality can also be used by string array searches without a Map.
    let map = names.iter().any(|name| name.starts_with("map_"));
    let grapheme = names.contains("string_count") || names.contains("string_transform");
    let mut output = String::with_capacity(SOURCE.len());
    let mut lines = SOURCE.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let omit = match line.trim_end() {
            "// nova:begin map" => !map,
            "// nova:begin grapheme" => !grapheme,
            _ => false,
        };
        if omit {
            // Keep source locations stable. Fall back to the full runtime if
            // a section was accidentally left open or nested.
            output.push('\n');
            loop {
                let Some(next) = lines.next() else {
                    return SOURCE.to_owned();
                };
                output.push('\n');
                if next.trim_end() == "// nova:end" {
                    break;
                }
                if next.starts_with("// nova:begin ") {
                    return SOURCE.to_owned();
                }
            }
            continue;
        }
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
    fn declarations_alone_do_not_export_unused_helpers() {
        use super::*;
        let source = for_module(
            "declare void @nova_format_int(ptr, i32, i32, i32, i32)\n\
             declare void @nova_print(ptr, i64, i32, i32, i32)\n\
             declare ptr @nova_map_new()\n\
             declare void @nova_array_release(ptr)\n\
             call void @nova_print(ptr null, i64 0, i32 0, i32 0, i32 0)\n\
             @callbacks = constant [1 x ptr] [ptr @nova_array_release]",
        );
        let exports: Vec<_> = source
            .lines()
            .zip(source.lines().skip(1))
            .filter(|(a, _)| a.trim() == "#[no_mangle]")
            .filter_map(|(_, b)| export_name(b.trim_start()))
            .collect();
        assert!(exports.contains(&"print") && exports.contains(&"array_release"));
        assert!(!exports.contains(&"format_int"));
        assert!(source.contains("fn nova_format_int("));
        assert!(!source.contains("mod map {"));
    }

    #[test]
    fn independent_runtime_sections_follow_references() {
        use super::*;
        let simple = for_module("call void @nova_print()");
        assert!(!simple.contains("mod map {"));
        assert!(!simple.contains("mod grapheme {"));
        assert!(!simple.contains("fn nova_string_count("));
        assert!(!simple.contains("fn nova_string_transform("));
        assert!(simple.contains("fn nova_string_chars("));
        for symbol in ["map_equal_string", "map_element_release", "map_new"] {
            let source = for_module(&format!("ptr @nova_{symbol}"));
            assert!(source.contains("mod map {"));
            assert!(!source.contains("mod grapheme {"));
            assert_eq!(source.lines().count(), SOURCE.lines().count());
        }
        for symbol in ["string_count", "string_transform"] {
            let source = for_module(&format!("ptr @nova_{symbol}"));
            assert!(source.contains("mod grapheme {"));
            assert!(!source.contains("mod map {"));
            assert_eq!(source.lines().count(), SOURCE.lines().count());
        }
    }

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
