use nova_codegen::{
    c_abi::{CScalar, Extension},
    CodegenError, CodegenUnit, TargetSpec,
};
use nova_mir::*;
use nova_syntax::Symbol;
use nova_types::{AtomicOp, ClockOp, StreamOp, Type, VariantId};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IrArtifact {
    pub text: String,
    pub sources: Vec<SourceInfo>,
}
// Collect optional runtime declarations in one pass. Emit them in the fixed
// order below regardless of statement order or repeated calls.
#[derive(Default)]
struct RuntimeUsage {
    string_scalar_length: bool,
    string_count: bool,
    string_search: bool,
    string_format: bool,
    string_join: bool,
    string_pad: bool,
    string_repeat: bool,
    string_replace: bool,
    string_transform: bool,
    string_is_blank: bool,
    string_split_once: bool,
    string_split: bool,
    string_to_utf8: bool,
    string_is_valid_utf8: bool,
    string_chars: bool,
    string_scalar_at: bool,
    string_slice_scalars: bool,
    string_slice_bytes: bool,
    string_from_utf8: bool,
    integer_parse: bool,
    integer_format: bool,
    environment_get: bool,
    clock: bool,
    random_fill_secure: bool,
    stream: bool,
    file_path: bool,
    formatted_interpolate: bool,
    checked_cast: bool,
    float_math: bool,
    float_parse: bool,
    string_edit: bool,
}

impl RuntimeUsage {
    fn collect(mir: &Module) -> Self {
        let mut usage = Self::default();
        for statement in mir
            .bodies
            .iter()
            .flat_map(|b| &b.blocks)
            .flat_map(|b| &b.statements)
        {
            let StatementKind::Assign(_, value) = &statement.kind;
            match value {
                Rvalue::StringScalarLength(_) | Rvalue::StringGraphemeLength(_) => {
                    usage.string_scalar_length = true
                }
                Rvalue::StringCount(..) | Rvalue::StringIndex(..) => usage.string_count = true,
                Rvalue::StringSearch(..) => usage.string_search = true,
                Rvalue::StringFormat(..) => usage.string_format = true,
                Rvalue::StringJoin(..) => usage.string_join = true,
                Rvalue::StringPad(..) => usage.string_pad = true,
                Rvalue::StringRepeat(..) => usage.string_repeat = true,
                Rvalue::StringReplace(..) => usage.string_replace = true,
                Rvalue::StringTransform(..) => usage.string_transform = true,
                Rvalue::StringIsBlank(_) => usage.string_is_blank = true,
                Rvalue::StringSplitOnce(..) => usage.string_split_once = true,
                Rvalue::StringSplit(..) => usage.string_split = true,
                Rvalue::StringToUtf8(..) => usage.string_to_utf8 = true,
                Rvalue::StringIsValidUtf8(..) => usage.string_is_valid_utf8 = true,
                Rvalue::StringChars(..) => usage.string_chars = true,
                Rvalue::StringScalarAt(..) => usage.string_scalar_at = true,
                Rvalue::StringSliceScalars(..) => usage.string_slice_scalars = true,
                Rvalue::StringSliceBytes(..) => usage.string_slice_bytes = true,
                Rvalue::StringFromUtf8(..) => usage.string_from_utf8 = true,
                Rvalue::IntegerParse(..) => usage.integer_parse = true,
                Rvalue::IntegerFormat(..) => usage.integer_format = true,
                Rvalue::EnvironmentGet(..) => usage.environment_get = true,
                Rvalue::Clock(..) | Rvalue::LocalOffset(..) => usage.clock = true,
                Rvalue::RandomFillSecure(..) => usage.random_fill_secure = true,
                Rvalue::Stream(..) => usage.stream = true,
                Rvalue::FilePath(..) => usage.file_path = true,
                Rvalue::FormattedInterpolate(..) => usage.formatted_interpolate = true,
                Rvalue::CheckedCast(_, _) | Rvalue::FloatRound(_, _) => usage.checked_cast = true,
                Rvalue::FloatMath(..) => usage.float_math = true,
                Rvalue::FloatParse(..) => usage.float_parse = true,
                Rvalue::StringEdit(..) | Rvalue::StringCapacity(_) => usage.string_edit = true,
                _ => {}
            }
        }
        usage
    }
}

pub fn emit_ir(
    unit: &CodegenUnit,
    target: TargetSpec,
    executable: bool,
) -> Result<IrArtifact, CodegenError> {
    if !matches!(target, TargetSpec::WindowsX64Msvc | TargetSpec::LinuxX64Gnu) {
        return Err(CodegenError::UnsupportedTarget(target));
    }
    let mir = unit.mir();
    if mir.unsupported_native_array().is_some() {
        return Err(CodegenError::UnsupportedArray);
    }
    let entry = if executable {
        Some(unit.executable_entry()?.0)
    } else {
        None
    };
    let mut emitter=Emitter {mir,target,output:format!("; Nova Stage A / P03 / LLVM 21.1.8\nsource_filename = \"nova-stage-a\"\ntarget triple = \"{}\"\n%String = type {{ ptr, i64, ptr }}\n",target.triple()),strings:BTreeMap::new(),sequence:0};
    let mut symbols = std::collections::BTreeSet::new();
    for function in mir.foreign_functions() {
        if symbols.insert(&function.symbol) {
            let signature = target
                .c_signature(
                    &function.value_parameters().collect::<Vec<_>>(),
                    function.result,
                )
                .expect("validated C signature");
            let mut scalars = signature.parameters.into_iter();
            let params = function
                .parameters
                .iter()
                .map(|&ty| {
                    if ty == Type::Function {
                        "ptr".to_owned()
                    } else {
                        c_parameter(scalars.next().expect("validated C parameter"))
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                emitter.output,
                "declare {} @{}({params})",
                c_result(signature.result),
                function.symbol
            );
        }
    }
    if entry.is_some() {
        let _ = writeln!(
            emitter.output,
            "declare void @nova_runtime_abi_v{}()",
            crate::RUNTIME_ABI
        );
    }
    emitter.output.push_str(concat!(
        "declare void @nova_string_retain(ptr)\n",
        "declare void @nova_string_element_retain(ptr)\n",
        "declare void @nova_string_element_release(ptr)\n",
    ));
    let usage = RuntimeUsage::collect(mir);
    if usage.string_scalar_length {
        emitter
            .output
            .push_str("declare i64 @nova_string_count(ptr, i64, i32, i32, i32, i32)\n");
    }
    if usage.string_count {
        emitter
            .output
            .push_str("declare i64 @nova_string_match(ptr, i64, ptr, i64, i32, i32, i32, i32)\n");
    }
    if usage.string_search {
        emitter
            .output
            .push_str("declare i32 @nova_string_search(ptr, i64, ptr, i64, i32, i32, i32, i32)\n");
    }
    if usage.string_format {
        emitter
            .output
            .push_str("declare i64 @nova_string_format(ptr, ptr, i64, ptr, i64, i32, i32, i32)\n");
    }
    if usage.string_join {
        emitter
            .output
            .push_str("declare void @nova_string_join(ptr, ptr, i64, ptr, i64, i32, i32, i32)\n");
    }
    if usage.string_pad {
        emitter.output.push_str(
            "declare void @nova_string_pad(ptr, ptr, i64, i64, i32, i32, i32, i32, i32)\n",
        );
    }
    if usage.string_repeat {
        emitter
            .output
            .push_str("declare void @nova_string_repeat(ptr, ptr, i64, i64, i32, i32, i32)\n");
    }
    if usage.string_replace {
        emitter.output.push_str("declare void @nova_string_replace(ptr, ptr, i64, ptr, i64, ptr, i64, i32, i32, i32, i32)\n");
    }
    if usage.string_transform {
        emitter
            .output
            .push_str("declare void @nova_string_transform(ptr, ptr, i64, i32, i32, i32, i32)\n");
    }
    if usage.string_is_blank {
        emitter
            .output
            .push_str("declare i32 @nova_string_is_blank(ptr, i64, i32, i32, i32)\n");
    }
    if usage.string_split_once {
        emitter.output.push_str(
            "declare i32 @nova_string_split_once(ptr, ptr, ptr, i64, ptr, i64, i32, i32, i32)\n",
        );
    }
    if usage.string_split {
        emitter.output.push_str(
            "declare void @nova_string_split(ptr, ptr, i64, ptr, i64, i32, i32, i32, i32)\n",
        );
    }
    if usage.string_to_utf8 {
        emitter
            .output
            .push_str("declare void @nova_string_to_utf8(ptr, ptr, i64, i32, i32, i32)\n");
    }
    if usage.string_is_valid_utf8 {
        emitter
            .output
            .push_str("declare i32 @nova_string_is_valid_utf8(ptr, i64, i32, i32, i32)\n");
    }
    if usage.string_chars {
        emitter
            .output
            .push_str("declare void @nova_string_chars(ptr, ptr, i64, i32, i32, i32)\n");
    }
    if usage.string_scalar_at {
        emitter
            .output
            .push_str("declare i32 @nova_string_scalar_at(ptr, i64, i64, i32, i32, i32)\n");
    }
    if usage.string_slice_scalars {
        emitter.output.push_str(
            "declare i32 @nova_string_slice_scalars(ptr, ptr, i64, i64, i64, i32, i32, i32, i32)\n",
        );
    }
    if usage.string_slice_bytes {
        emitter.output.push_str(
            "declare i32 @nova_string_slice_bytes(ptr, ptr, i64, i64, i64, i32, i32, i32)\n",
        );
    }
    if usage.string_from_utf8 {
        emitter
            .output
            .push_str("declare i64 @nova_string_from_utf8(ptr, ptr, i64, i32, i32, i32)\n");
    }
    if usage.integer_parse {
        emitter
            .output
            .push_str("declare i32 @nova_integer_parse(ptr, ptr, i64, i64, i64, i32, i32, i32)\ndeclare i32 @nova_integer_parse_radix(ptr, ptr, i64, i64, i64, i64, i32, i32, i32)\n");
    }
    if usage.integer_format {
        emitter.output.push_str(
            "declare i32 @nova_integer_format_radix(ptr, i64, i32, i64, i32, i32, i32)\n",
        );
    }
    if usage.environment_get {
        emitter
            .output
            .push_str("declare i32 @nova_environment_get(ptr, ptr, i64, i32, i32, i32)\n");
    }
    if usage.clock {
        emitter.output.push_str(concat!(
            "declare i64 @nova_clock_monotonic_now()\n",
            "declare i64 @nova_clock_local_offset(i64)\n",
            "declare i64 @nova_clock_wall_now()\n",
            "declare i64 @nova_clock_elapsed(i64)\n",
        ));
    }
    if usage.random_fill_secure {
        emitter
            .output
            .push_str("declare i32 @nova_random_fill_secure(ptr, i64, i32, i32, i32)\n");
    }
    if mir.structs.values().any(|shape| shape.class) {
        emitter.output.push_str(concat!(
            "declare ptr @nova_class_new(i64, i64, ptr, i32, i32, i32)\n",
            "declare void @nova_class_retain(ptr)\n",
            "declare void @nova_class_release(ptr)\n",
        ));
    }
    if mir.has_shared_handles() {
        emitter.output.push_str(concat!(
            "declare ptr @nova_shared_new(ptr, i64, i64, ptr, i32, i32, i32)\n",
            "declare ptr @nova_shared_data(ptr)\n",
            "declare ptr @nova_shared_clone(ptr)\n",
            "declare ptr @nova_shared_downgrade(ptr)\n",
            "declare ptr @nova_weak_clone(ptr)\n",
            "declare ptr @nova_weak_upgrade(ptr)\n",
            "declare void @nova_shared_element_retain(ptr)\n",
            "declare void @nova_shared_element_release(ptr)\n",
            "declare void @nova_weak_element_retain(ptr)\n",
            "declare void @nova_weak_element_release(ptr)\n",
        ));
    }
    if mir
        .enums
        .keys()
        .any(|&id| nova_types::atomic_kind(id).is_some())
    {
        emitter.output.push_str(concat!(
            "declare i32 @nova_atomic_load(ptr, i32, ptr)\n",
            "declare i32 @nova_atomic_store(ptr, i64, i32)\n",
            "declare i32 @nova_atomic_exchange(ptr, i64, i64, i32, i32, ptr)\n",
        ));
    }
    if mir.bodies.iter().any(|body| {
        body.blocks.iter().flat_map(|b| &b.statements).any(|s| {
            let StatementKind::Assign(_, Rvalue::CollectionSearch(_, needle, ..)) = &s.kind else {
                return false;
            };
            match needle {
                Operand::Constant(Constant::String(_)) => true,
                Operand::Place(Place(local)) => body.locals[local.0].ty == Type::String,
                _ => false,
            }
        })
    }) {
        if !mir.has_maps() {
            emitter
                .output
                .push_str("declare i32 @nova_map_equal_string(ptr, ptr)\n");
        }
        // Keep scratch storage in a separate frame, outside the caller's loop.
        emitter.output.push_str(
            "define internal i1 @nova_search_string(ptr %slot, %String %needle) {
entry:
  %temp = alloca %String
  store %String %needle, ptr %temp
  %eq = call i32 @nova_map_equal_string(ptr %slot, ptr %temp)
  %found = icmp ne i32 %eq, 0
  ret i1 %found
}
",
        );
    }
    if mir.has_maps() {
        emitter.output.push_str(concat!(
            "declare ptr @nova_map_new(i64, i64, ptr, ptr, ptr, ptr, i32, i32, i32)\n",
            "declare i32 @nova_map_next(ptr, ptr, ptr, ptr)\n",
            "declare i64 @nova_map_length(ptr)\n",
            "declare i32 @nova_map_insert(ptr, ptr, ptr, ptr)\n",
            "declare i32 @nova_map_remove(ptr, ptr, ptr)\n",
            "declare void @nova_map_retain(ptr)\n",
            "declare void @nova_map_element_retain(ptr)\n",
            "declare void @nova_map_element_release(ptr)\n",
        ));
        for suffix in ["bool", "i8", "i16", "i32", "i64", "string"] {
            let _=writeln!(emitter.output,"declare i64 @nova_map_hash_{suffix}(ptr)\ndeclare i32 @nova_map_equal_{suffix}(ptr, ptr)");
        }
    }
    if mir.has_file_handles() {
        emitter.output.push_str(concat!(
            "declare void @nova_file_retain(ptr)\n",
            "declare void @nova_file_element_retain(ptr)\n",
            "declare void @nova_file_element_release(ptr)\n",
            "declare i64 @nova_file_open(ptr, ptr, i64, i32, i32, i32, i32)\n",
            "declare i64 @nova_file_close(ptr)\n",
            "declare i64 @nova_file_read(ptr, ptr, ptr, i64, i32, i32, i32)\n",
            "declare i64 @nova_file_write(ptr, ptr, ptr, i64, i32, i32, i32)\n",
            "declare i64 @nova_file_cursor(ptr, ptr, i64, i32)\n",
            "declare i64 @nova_file_flush(ptr)\n",
        ));
    }
    if mir.thread_handle_storage().is_some() {
        emitter.output.push_str(concat!(
            "declare ptr @nova_thread_spawn(ptr, ptr, ptr, i32, i32, i32)\n",
            "declare i32 @nova_thread_join(ptr)\n",
        ));
    }
    if mir.has_locks() {
        emitter.output.push_str(concat!(
            "declare ptr @nova_mutex_new(ptr, i64, i64, ptr, i32, i32, i32)\n",
            "declare ptr @nova_mutex_lock(ptr, i32, i32, i32)\n",
            "declare ptr @nova_mutex_guard_data(ptr)\n",
        ));
    }
    if usage.stream {
        emitter.output.push_str(concat!(
            "declare i64 @nova_stdin_text(ptr, i32, i32, i32, i32)\n",
            "declare i64 @nova_stream_read(ptr, ptr, i64, i32, i32, i32)\n",
            "declare i64 @nova_stream_write(ptr, ptr, i64, i32, i32, i32, i32)\n",
            "declare i64 @nova_stream_flush(i32)\n",
        ));
    }
    if usage.file_path {
        emitter
            .output
            .push_str("declare i64 @nova_file_path(ptr, ptr, i64, ptr, i64, i32, i32, i32, i32)\n");
    }
    if mir.array_source().is_some()
        || mir.bodies.iter().any(|body| {
            body.locals
                .iter()
                .any(|local| local.ty.span_element().is_some())
        })
    {
        emitter.output.push_str("%Span = type { ptr, i64 }\n");
    }
    if mir
        .callees
        .iter()
        .any(|callee| callee.builtin == Some(Builtin::Output))
        || mir.bodies.iter().flat_map(|b| &b.blocks).any(|b| {
            matches!(
                b.terminator.as_ref().map(|t| &t.kind),
                Some(TerminatorKind::SumPanic {
                    message: Some(_),
                    ..
                })
            )
        })
    {
        emitter
            .output
            .push_str("declare void @nova_output(ptr, i64, i32, i32, i32, i32)\n");
    }
    if mir
        .callees
        .iter()
        .any(|callee| callee.builtin == Some(Builtin::Args))
    {
        emitter
            .output
            .push_str("declare void @nova_process_args(ptr, i32, i32, i32)\n");
    }
    if mir.bodies.iter().any(|body| {
        body.locals
            .iter()
            .any(|local| local.ty == Type::StringBuilder)
    }) {
        emitter.output.push_str("declare i32 @nova_builder_edit(ptr, i32, i64, ptr, i64, i32, i32, i32)\ndeclare void @nova_builder_write(ptr, i32, ptr, i64, i32, i32, i32)\ndeclare void @nova_builder_text(ptr, ptr, i64, i32, i32, i32)\n");
    }
    if mir
        .bodies
        .iter()
        .flat_map(|b| &b.blocks)
        .flat_map(|b| &b.statements)
        .any(|s| {
            matches!(
                s.kind,
                StatementKind::Assign(
                    _,
                    Rvalue::ArraySort(_) | Rvalue::CollectionSearch(_, _, SearchMode::Binary, _)
                )
            )
        })
    {
        emitter
            .output
            .push_str("declare i64 @nova_collection_order(ptr, i64, i32, ptr)\n");
    }
    if mir
        .bodies
        .iter()
        .flat_map(|b| &b.blocks)
        .flat_map(|b| &b.statements)
        .any(|s| {
            matches!(
                s.kind,
                StatementKind::Assign(
                    _,
                    Rvalue::ArrayInsertRange(..)
                        | Rvalue::ArrayCopyTo(..)
                        | Rvalue::ArrayInsert(..)
                        | Rvalue::CollectionSearch(_, _, SearchMode::RemoveFirst, _)
                        | Rvalue::ArrayResize(..)
                        | Rvalue::ArrayRemoveRange(..)
                        | Rvalue::ArrayRemove(_, _, false, _)
                )
            )
        })
    {
        emitter
            .output
            .push_str("declare void @llvm.memmove.p0.p0.i64(ptr, ptr, i64, i1 immarg)\n");
    }
    if mir.array_source().is_some() {
        emitter.output.push_str(concat!(
            "%Array = type { ptr, i64, i64 }\n",
            "declare ptr @nova_array_new(i64, i64, i32, i32, i32)\n",
            "declare ptr @nova_array_new_nested(i64, i64, i32, i32, i32)\n",
            "declare ptr @nova_array_new_owned(i64, i64, ptr, ptr, i32, i32, i32)\n",
            "declare ptr @nova_array_data(ptr)\n",
            "declare void @nova_array_retain(ptr)\n",
            "declare void @nova_array_release(ptr)\n",
            "declare void @nova_array_element_retain(ptr)\n",
            "declare void @nova_array_element_release(ptr)\n",
            "declare ptr @nova_array_prepare_write(ptr, i64, i64, i64, i64, ptr, ptr, i32, i32, i32)\n",
            "declare void @nova_array_set_initialized(ptr, i64)\n",
            "declare ptr @nova_array_reserve(ptr, i64, i64, i64, i64, ptr, ptr, i32, i32, i32)\n",
        ));
    }
    for (eid, shape) in &mir.enums {
        let payload_align = shape
            .variants
            .iter()
            .map(|v| v.layout.as_ref().expect("layout").align)
            .max()
            .unwrap_or(1);
        let payload_size = shape
            .variants
            .iter()
            .map(|v| v.layout.as_ref().expect("layout").size)
            .max()
            .unwrap_or(0);
        let storage = format!(
            "[{} x i{}]",
            payload_size.div_ceil(payload_align),
            payload_align * 8
        );
        let _ = writeln!(
            emitter.output,
            "%nova_enum_{} = type {{ i32, {storage} }}",
            eid.0
        );
        for (at, variant) in shape.variants.iter().enumerate() {
            let fields = variant
                .fields
                .iter()
                .map(|f| ty(f.ty))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                emitter.output,
                "%nova_variant_{}_{} = type {{ {fields} }}",
                eid.0, at
            );
        }
    }
    for (id, shape) in &mir.structs {
        if mir.enums.contains_key(&nova_types::EnumId(id.0)) {
            continue;
        }
        let fields = shape
            .fields
            .iter()
            .map(|f| ty(f.ty))
            .chain((shape.user_drop && !shape.class).then_some("i1".into()))
            .collect::<Vec<_>>()
            .join(", ");
        if shape.class {
            let _ = writeln!(
                emitter.output,
                "%nova_struct_{} = type {{ ptr }}\n%nova_object_{} = type {{ {fields} }}",
                id.0, id.0
            );
        } else {
            let _ = writeln!(
                emitter.output,
                "%nova_struct_{} = type {{ {fields} }}",
                id.0
            );
        }
    }
    let expanded = mir.callees.iter().flat_map(|c| c.parameters.iter().copied().chain([c.return_type]))
        .chain(mir.bodies.iter().flat_map(|b| b.locals.iter().map(|l| l.ty)))
        .any(|ty| ty != Type::Int32 && ty.integer().is_some())
        || mir.bodies.iter().flat_map(|b| &b.blocks).flat_map(|b| &b.statements).any(|s| {
            matches!(&s.kind, StatementKind::Assign(_, Rvalue::IntegerChecked(..) | Rvalue::IntegerSaturating(..))) ||
            matches!(&s.kind, StatementKind::Assign(_, Rvalue::Interpolate(parts) | Rvalue::FormattedInterpolate(parts, _)) if parts.iter().any(|p| matches!(p, Operand::Constant(Constant::Integer(_)))))
        });
    emitter.output.push_str("declare void @nova_panic(i32, i32, i32, i32) noreturn\ndeclare void @nova_print(ptr, i64, i32, i32, i32)\ndeclare void @nova_format_int(ptr, i32, i32, i32, i32)\n");
    if usage.formatted_interpolate {
        emitter
            .output
            .push_str("declare void @nova_format_padded(ptr, ptr, i64, i32, i32)\n");
    }
    if mir.structs.values().any(|shape| shape.user_drop) {
        emitter.output.push_str(
            "declare void @nova_drop_enter(i32, i32, i32)\ndeclare void @nova_drop_exit()\n",
        );
    }
    if expanded {
        emitter.output.push_str("declare void @nova_format_i64(ptr, i64, i32, i32, i32)\ndeclare void @nova_format_u64(ptr, i64, i32, i32, i32)\n");
    }
    let char_used = mir.callees.iter().flat_map(|c| c.parameters.iter().copied().chain([c.return_type]))
        .chain(mir.bodies.iter().flat_map(|b| b.locals.iter().map(|l| l.ty)))
        .any(|ty| ty == Type::Char)
        || mir.bodies.iter().flat_map(|b| &b.blocks).flat_map(|b| &b.statements).any(|s| {
            matches!(&s.kind, StatementKind::Assign(_, Rvalue::Interpolate(parts) | Rvalue::FormattedInterpolate(parts, _)) if parts.iter().any(|p| matches!(p, Operand::Constant(Constant::Char(_)))))
        });
    if char_used {
        emitter
            .output
            .push_str("declare void @nova_format_char(ptr, i32, i32, i32, i32)\n");
    }
    if mir.enums.contains_key(&nova_types::DURATION)
        || mir.enums.contains_key(&nova_types::TIMESTAMP)
    {
        emitter
            .output
            .push_str("declare void @nova_format_time(ptr, i64, i32, i32, i32, i32)\n");
    }
    emitter.output.push_str("declare void @nova_format_bool(ptr, i32)\ndeclare void @nova_concat(ptr, ptr, i64, i32, i32, i32)\n");
    let float_used = mir.callees.iter().flat_map(|c| c.parameters.iter().copied().chain([c.return_type]))
        .chain(mir.bodies.iter().flat_map(|b| b.locals.iter().map(|l| l.ty))).any(|ty| ty.float().is_some())
        || mir.bodies.iter().flat_map(|b| &b.blocks).flat_map(|b| &b.statements).any(|s| {
            matches!(&s.kind, StatementKind::Assign(_, Rvalue::Interpolate(parts) | Rvalue::FormattedInterpolate(parts, _)) if parts.iter().any(|p| matches!(p, Operand::Constant(Constant::Float(_)))))
        });
    if float_used {
        emitter.output.push_str("declare void @nova_format_f32(ptr, i32, i32, i32, i32)\ndeclare void @nova_format_f64(ptr, i64, i32, i32, i32)\n");
    }
    if usage.checked_cast {
        emitter.output.push_str(
            "declare float @llvm.trunc.f32(float)\ndeclare double @llvm.trunc.f64(double)\n",
        );
        for name in ["floor", "ceil", "round"] {
            writeln!(
                emitter.output,
                "declare float @llvm.{name}.f32(float)\ndeclare double @llvm.{name}.f64(double)"
            )
            .unwrap();
        }
    }
    if mir
        .bodies
        .iter()
        .flat_map(|b| &b.blocks)
        .flat_map(|b| &b.statements)
        .any(|s| {
            matches!(
                &s.kind,
                StatementKind::Assign(_, Rvalue::Extremum { .. } | Rvalue::Clamp(..))
            )
        })
    {
        for name in ["minimum", "maximum"] {
            writeln!(emitter.output,"declare float @llvm.{name}.f32(float, float)\ndeclare double @llvm.{name}.f64(double, double)").unwrap();
        }
    }
    if usage.float_math {
        emitter
            .output
            .push_str("declare i64 @nova_float_math(i32, i32, i64, i64)\n");
    }
    if usage.float_parse {
        emitter
            .output
            .push_str("declare i32 @nova_float_parse(ptr, ptr, i64, i32, i32, i32, i32)\n");
    }
    if usage.string_edit {
        emitter.output.push_str("declare i64 @nova_string_capacity(ptr, i64)\ndeclare i32 @nova_string_edit(ptr, i32, ptr, i64, ptr, i64, i32, i32, i32)\n");
    }
    let bit_ops = mir
        .bodies
        .iter()
        .flat_map(|b| &b.blocks)
        .flat_map(|b| &b.statements)
        .any(|s| {
            matches!(
                &s.kind,
                StatementKind::Assign(
                    _,
                    Rvalue::BitCount(..) | Rvalue::Rotate { .. } | Rvalue::SwapBytes(_)
                )
            )
        });
    for width in [8, 16, 32, 64] {
        if bit_ops {
            let t = format!("i{width}");
            writeln!(emitter.output, "declare {t} @llvm.ctpop.{t}({t})").unwrap();
            if width != 8 {
                writeln!(emitter.output, "declare {t} @llvm.bswap.{t}({t})").unwrap();
            }
            for op in ["ctlz", "cttz"] {
                writeln!(emitter.output, "declare {t} @llvm.{op}.{t}({t}, i1 immarg)").unwrap();
            }
            for op in ["fshl", "fshr"] {
                writeln!(emitter.output, "declare {t} @llvm.{op}.{t}({t}, {t}, {t})").unwrap();
            }
        }
        for op in ["sadd", "ssub", "smul", "uadd", "usub", "umul"] {
            if !expanded && (width != 32 || op.starts_with('u')) {
                continue;
            }
            let _ = writeln!(
                emitter.output,
                "declare {{ i{width}, i1 }} @llvm.{op}.with.overflow.i{width}(i{width}, i{width})"
            );
        }
    }
    for &id in mir.structs.keys() {
        let type_ = mir.aggregate_type(id);
        if mir.needs_drop(type_) {
            emitter.owner_functions(type_);
        }
    }
    let mut drop_arrays = mir
        .array_types()
        .filter(|&ty| mir.has_user_drop(ty))
        .peekable();
    if drop_arrays.peek().is_some() {
        emitter.output.push_str(concat!(
            "declare void @nova_array_finalize(ptr, ptr)\n",
            "declare ptr @nova_array_prepare_write_move(ptr, i64, i64, i64, i64, ptr, ptr, ptr, i32, i32, i32, i32)\n",
        ));
    }
    for array in drop_arrays {
        emitter.array_owner_functions(array);
    }
    // Adapt Nova's fastcc Read parameters to the runtime's C callback ABI.
    for (id, hash, equals) in mir.map_key_methods() {
        let _ = writeln!(
            emitter.output,
            r#"define internal i64 @nova_map_hash_struct_{}(ptr %key) {{
entry:
  %hash = call fastcc i64 @nova_fn_{}(ptr %key)
  ret i64 %hash
}}
define internal i32 @nova_map_equal_struct_{}(ptr %left, ptr %right) {{
entry:
  %same = call fastcc i1 @nova_fn_{}(ptr %left, ptr %right)
  %result = zext i1 %same to i32
  ret i32 %result
}}"#,
            id.0, hash.0, id.0, equals.0
        );
    }
    for body in &mir.bodies {
        emitter.body(body);
    }
    let workers: BTreeMap<_, _> = mir
        .worker_entries()
        .map(|(id, payload)| (id.0, payload))
        .collect();
    for (worker, payload) in workers {
        emitter.worker_trampoline(
            CalleeId(worker),
            mir.shared_payload(payload)
                .expect("verified worker payload"),
        );
    }
    for (symbol, callee) in mir.foreign_exports() {
        emitter.export_function(symbol, callee);
    }
    if let Some(entry) = entry {
        let _ = writeln!(
            emitter.output,
            "define void @nova_stage_a_entry() {{\nentry:\n  call void @nova_runtime_abi_v{}()\n  call fastcc void @nova_fn_{entry}()\n  ret void\n}}",
            crate::RUNTIME_ABI
        );
    }
    let mut ordered = emitter
        .strings
        .iter()
        .map(|(text, &id)| (id, text))
        .collect::<Vec<_>>();
    ordered.sort_by_key(|&(id, _)| id);
    for (id, text) in ordered {
        let escaped = text
            .as_bytes()
            .iter()
            .map(|byte| format!("\\{byte:02X}"))
            .collect::<String>();
        let _ = writeln!(
            emitter.output,
            "@nova_str_{id} = private unnamed_addr constant [{} x i8] c\"{escaped}\", align 1",
            text.len()
        );
    }
    Ok(IrArtifact {
        text: emitter.output,
        sources: mir.sources.clone(),
    })
}
fn collection_order_tag(item: Type) -> u32 {
    match item {
        Type::Bool => 0,
        Type::Int8 => 1,
        Type::Int16 => 2,
        Type::Int32 => 3,
        Type::Int64 => 4,
        Type::UInt8 => 5,
        Type::UInt16 => 6,
        Type::UInt32 | Type::Char => 7,
        Type::UInt64 => 8,
        Type::Float32 => 9,
        Type::Float64 => 10,
        Type::String => 11,
        _ => unreachable!("verified orderable element"),
    }
}

fn ty(ty: Type) -> String {
    match ty {
        Type::Enum(id) => format!("%nova_enum_{}", id.0),
        Type::Struct(id) | Type::Tuple(id) => format!("%nova_struct_{}", id.0),
        Type::Int8 | Type::UInt8 => "i8".into(),
        Type::Int16 | Type::UInt16 => "i16".into(),
        Type::Int32 | Type::UInt32 | Type::Char => "i32".into(),
        Type::Int64 | Type::UInt64 => "i64".into(),
        Type::Float32 => "float".into(),
        Type::Float64 => "double".into(),
        Type::Bool => "i1".into(),
        Type::Shared(_)
        | Type::Weak(_)
        | Type::File
        | Type::Map(..)
        | Type::RawPointer { .. }
        | Type::FunctionPointer(_) => "ptr".into(),
        Type::String => "%String".into(),
        Type::StringBuilder | Type::Array(_) => "%Array".into(),
        Type::ReadOnlySpan(_) | Type::Span(_) => "%Span".into(),
        Type::Unit => "{}".into(),
        _ => unreachable!("verified value type"),
    }
}
fn indirect_argument(ty: Type) -> bool {
    // Keep array argument snapshots separate from the owner slots cleared on take.
    matches!(ty, Type::StringBuilder | Type::Array(_)) || ty.aggregate().is_some()
}

fn return_ty(t: Type) -> String {
    if matches!(t, Type::Unit) || t.aggregate().is_some() {
        "void".into()
    } else {
        ty(t)
    }
}
/// Canonical C ABI spelling used by native object metadata. Keep the
/// parameter and result attributes identical to the generated wrappers.
pub fn c_abi_signature(signature: &nova_codegen::c_abi::CSignature) -> String {
    let params = signature
        .parameters
        .iter()
        .copied()
        .map(c_parameter)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{} ({params})", c_result(signature.result))
}

fn c_parameter(scalar: CScalar) -> String {
    let llvm = ty(scalar.ty);
    match scalar.extension {
        Extension::None => llvm,
        Extension::Sign => format!("{llvm} signext"),
        Extension::Zero => format!("{llvm} zeroext"),
    }
}
fn c_result(result: Option<CScalar>) -> String {
    let Some(scalar) = result else {
        return "void".into();
    };
    let llvm = ty(scalar.ty);
    match scalar.extension {
        Extension::None => llvm,
        Extension::Sign => format!("signext {llvm}"),
        Extension::Zero => format!("zeroext {llvm}"),
    }
}
struct Emitter<'a> {
    target: TargetSpec,
    mir: &'a Module,
    output: String,
    strings: BTreeMap<String, usize>,
    sequence: usize,
}
impl Emitter<'_> {
    fn worker_trampoline(&mut self, worker: CalleeId, payload: Type) {
        let _ = writeln!(
            self.output,
            "define internal void @nova_worker_{}(ptr %environment) {{\nentry:",
            worker.0
        );
        if payload == Type::Unit {
            self.line(format!("call fastcc void @nova_fn_{}()", worker.0));
        } else {
            let llvm = ty(payload);
            self.line(format!("%transfer = alloca {llvm}"));
            self.line(format!("%captures = load {llvm}, ptr %environment"));
            self.line(format!("store {llvm} zeroinitializer, ptr %environment"));
            self.line(format!("store {llvm} %captures, ptr %transfer"));
            self.line(format!(
                "call fastcc void @nova_fn_{}(ptr %transfer)",
                worker.0
            ));
        }
        self.line("ret void");
        self.output.push_str("}\n");
    }

    fn export_function(&mut self, symbol: &str, callee: CalleeId) {
        let function = &self.mir.callees[callee.0];
        let signature = self
            .target
            .c_signature(&function.parameters, function.return_type)
            .expect("verified C export");
        let params = signature
            .parameters
            .iter()
            .enumerate()
            .map(|(index, &arg)| format!("{} %arg{index}", c_parameter(arg)))
            .collect::<Vec<_>>()
            .join(", ");
        let args = function
            .parameters
            .iter()
            .enumerate()
            .map(|(index, &arg)| format!("{} %arg{index}", ty(arg)))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            self.output,
            "define {} @{symbol}({params}) {{\nentry:",
            c_result(signature.result)
        );
        let llvm = return_ty(function.return_type);
        let call = format!("call fastcc {llvm} @nova_fn_{}({args})", callee.0);
        if signature.result.is_none() {
            self.line(call);
            self.line("ret void");
        } else {
            let value = self.instruction(call);
            self.line(format!("ret {llvm} {value}"));
        }
        self.output.push_str("}\n");
    }

    fn retain_array(&mut self, value: &str) {
        let handle = self.instruction(format!("extractvalue %Array {value}, 0"));
        self.line(format!("call void @nova_array_retain(ptr {handle})"));
    }

    fn clear_owner(&mut self, type_: Type, operand: &Operand) {
        if let Operand::Place(Place(local)) = operand {
            self.line(format!(
                "store {} zeroinitializer, ptr %p{}",
                ty(type_),
                local.0
            ));
        }
    }

    fn owner_function(&self, type_: Type, operation: &str) -> String {
        match type_ {
            Type::Array(id) if operation != "retain" && self.mir.has_user_drop(type_) => {
                format!("@nova_array_drop_{operation}_{}", id.index())
            }
            Type::StringBuilder | Type::Array(_) => format!("@nova_array_element_{operation}"),
            Type::Shared(_) => format!("@nova_shared_element_{operation}"),
            Type::Weak(_) => format!("@nova_weak_element_{operation}"),
            Type::String => format!("@nova_string_element_{operation}"),
            Type::Map(..) => format!("@nova_map_element_{operation}"),
            Type::File => format!("@nova_file_element_{operation}"),
            Type::Enum(id) => format!("@nova_{operation}_enum_{}", id.0),
            Type::Struct(id) | Type::Tuple(id) => format!("@nova_{operation}_product_{}", id.0),
            _ => unreachable!("verified array owner"),
        }
    }

    fn element_callbacks(&self, type_: Type) -> String {
        if self.mir.needs_drop(type_) {
            format!(
                "ptr {}, ptr {}",
                self.owner_function(type_, "retain"),
                self.owner_function(type_, "release")
            )
        } else {
            String::from("ptr null, ptr null")
        }
    }

    fn adjust_owner_at(&mut self, type_: Type, pointer: &str, operation: &str) {
        let callback = self.owner_function(type_, operation);
        self.line(format!("call void {callback}(ptr {pointer})"));
    }

    fn class_functions(&mut self, id: nova_types::StructId) {
        let type_ = Type::Struct(id);
        let llvm = ty(type_);
        for operation in ["retain", "release"] {
            let name = self.owner_function(type_, operation);
            let _ = writeln!(
                self.output,
                "define internal void {name}(ptr %slot) {{\nentry:"
            );
            self.line("%object = load ptr, ptr %slot");
            self.line(format!("call void @nova_class_{operation}(ptr %object)"));
            self.line("ret void");
            self.output.push_str("}\n");
        }
        let _ = writeln!(
            self.output,
            "define internal void @nova_class_finalize_{}(ptr %object) {{\nentry:",
            id.0
        );
        if let Some(destructor) = self.mir.destructor(id) {
            self.line(format!("%self = alloca {llvm}"));
            self.line("store ptr %object, ptr %self");
            self.line(format!(
                "call fastcc void @nova_fn_{}(ptr %self)",
                destructor.0
            ));
        }
        for (index, field) in self.mir.structs[&id].fields.iter().enumerate().rev() {
            if self.mir.needs_drop(field.ty) {
                let slot = self.instruction(format!(
                    "getelementptr %nova_object_{}, ptr %object, i32 0, i32 {index}",
                    id.0
                ));
                self.adjust_owner_at(field.ty, &slot, "release");
            }
        }
        self.line("ret void");
        self.output.push_str("}\n");
    }

    fn class_value(
        &mut self,
        body: &Body,
        id: nova_types::StructId,
        fields: &[Operand],
        source: SourceInfo,
    ) -> String {
        let object = format!("%nova_object_{}", id.0);
        let size = format!("ptrtoint (ptr getelementptr ({object}, ptr null, i64 1) to i64)");
        let align = format!(
            "ptrtoint (ptr getelementptr ({{ i8, {object} }}, ptr null, i32 0, i32 1) to i64)"
        );
        let address = self.instruction(format!(
            "call ptr @nova_class_new(i64 {size}, i64 {align}, ptr @nova_class_finalize_{}, {})",
            id.0,
            Self::location(source)
        ));
        for (index, field) in fields.iter().enumerate() {
            let (t, value) = self.operand(body, field);
            let slot = self.instruction(format!(
                "getelementptr {object}, ptr {address}, i32 0, i32 {index}"
            ));
            self.line(format!("store {} {value}, ptr {slot}", ty(t)));
            if self.mir.needs_drop(t) {
                self.clear_owner(t, field);
            }
        }
        self.instruction(format!(
            "insertvalue {} zeroinitializer, ptr {address}, 0",
            ty(Type::Struct(id))
        ))
    }

    fn owner_functions(&mut self, type_: Type) {
        if let Type::Struct(id) = type_ {
            if self.mir.structs[&id].class {
                return self.class_functions(id);
            }
        }
        let llvm = ty(type_);
        let drop_operations = if self.mir.has_user_drop(type_) {
            &["borrow", "finalize"][..]
        } else {
            &[]
        };
        for operation in ["retain", "release"]
            .into_iter()
            .chain(drop_operations.iter().copied())
        {
            let name = self.owner_function(type_, operation);
            let _ = writeln!(
                self.output,
                "define internal void {name}(ptr %slot) {{\nentry:"
            );
            match type_ {
                Type::Struct(id) | Type::Tuple(id) => {
                    if let Some(destructor) = self.mir.destructor(id) {
                        if operation != "retain" {
                            let index = self.mir.structs[&id].fields.len();
                            let flag = self.instruction(format!(
                                "getelementptr {llvm}, ptr %slot, i32 0, i32 {index}"
                            ));
                            if matches!(operation, "release" | "finalize") {
                                let active = self.instruction(format!("load i1, ptr {flag}"));
                                self.line(format!(
                                    "br i1 {active}, label %drop.user, label %drop.fields"
                                ));
                                self.output.push_str("drop.user:\n");
                                self.line(format!("store i1 false, ptr {flag}"));
                                let source = self
                                    .mir
                                    .bodies
                                    .iter()
                                    .find(|body| body.callee == destructor)
                                    .expect("validated destructor body")
                                    .source;
                                self.line(format!(
                                    "call void @nova_drop_enter({})",
                                    Self::location(source)
                                ));
                                self.line(format!(
                                    "call fastcc void @nova_fn_{}(ptr %slot)",
                                    destructor.0
                                ));
                                self.line("call void @nova_drop_exit()");
                                self.line("br label %drop.fields");
                                self.output.push_str("drop.fields:\n");
                            } else {
                                self.line(format!("store i1 false, ptr {flag}"));
                            }
                        }
                    }
                    for (index, field) in self.mir.structs[&id].fields.iter().enumerate().rev() {
                        if self.adjusted_field(field.ty, operation) {
                            let pointer = self.instruction(format!(
                                "getelementptr {llvm}, ptr %slot, i32 0, i32 {index}"
                            ));
                            self.adjust_owner_at(field.ty, &pointer, operation);
                        }
                    }
                }
                Type::Enum(id) => {
                    let variants = self.mir.enums[&id]
                        .variants
                        .iter()
                        .enumerate()
                        .filter(|(_, variant)| {
                            variant
                                .fields
                                .iter()
                                .any(|field| self.adjusted_field(field.ty, operation))
                        })
                        .collect::<Vec<_>>();
                    let tag = self.instruction("load i32, ptr %slot");
                    self.line(format!("switch i32 {tag}, label %done ["));
                    for (index, _) in &variants {
                        self.line(format!("  i32 {index}, label %variant.{index}"));
                    }
                    self.line("]");
                    for (index, variant) in variants {
                        let _ = writeln!(self.output, "variant.{index}:");
                        let storage = self
                            .instruction(format!("getelementptr {llvm}, ptr %slot, i32 0, i32 1"));
                        for (field_index, field) in variant.fields.iter().enumerate().rev() {
                            if self.adjusted_field(field.ty, operation) {
                                let pointer = self.instruction(format!("getelementptr %nova_variant_{}_{index}, ptr {storage}, i32 0, i32 {field_index}", id.0));
                                self.adjust_owner_at(field.ty, &pointer, operation);
                            }
                        }
                        self.line("br label %done");
                    }
                    self.output.push_str("done:\n");
                }
                _ => unreachable!("verified aggregate owner"),
            }
            self.line("ret void");
            self.output.push_str("}\n");
        }
    }

    fn adjusted_field(&self, ty: Type, operation: &str) -> bool {
        if matches!(operation, "borrow" | "finalize") {
            self.mir.has_user_drop(ty)
        } else {
            self.mir.needs_drop(ty)
        }
    }

    fn array_owner_functions(&mut self, array: Type) {
        let Type::Array(element) = array else {
            unreachable!("registered array type")
        };
        let element = self
            .mir
            .array_element(element)
            .expect("verified element type");
        let borrow = self.owner_function(array, "borrow");
        let finalize = self.owner_function(array, "finalize");
        let release = self.owner_function(array, "release");
        let element_finalize = self.owner_function(element, "finalize");
        let _ = writeln!(
            self.output,
            "define internal void {borrow}(ptr %slot) {{\nentry:"
        );
        let capacity_pointer = self.instruction("getelementptr %Array, ptr %slot, i32 0, i32 2");
        let raw_capacity = self.instruction(format!("load i64, ptr {capacity_pointer}"));
        let capacity = self.instruction(format!("and i64 {raw_capacity}, {}", i64::MAX));
        self.line(format!("store i64 {capacity}, ptr {capacity_pointer}"));
        self.line("ret void");
        self.output.push_str("}\n");

        let _ = writeln!(
            self.output,
            "define internal void {finalize}(ptr %slot) {{\nentry:"
        );
        let capacity_pointer = self.instruction("getelementptr %Array, ptr %slot, i32 0, i32 2");
        let raw_capacity = self.instruction(format!("load i64, ptr {capacity_pointer}"));
        let active = self.instruction(format!("icmp slt i64 {raw_capacity}, 0"));
        self.line(format!("br i1 {active}, label %drop.elements, label %done"));
        self.output.push_str("drop.elements:\n");
        self.line(format!("call void {borrow}(ptr %slot)"));
        let handle = self.instruction("load ptr, ptr %slot");
        self.line(format!(
            "call void @nova_array_finalize(ptr {handle}, ptr {element_finalize})"
        ));
        self.line("br label %done");
        self.output.push_str("done:\n  ret void\n}\n");

        let _ = writeln!(
            self.output,
            "define internal void {release}(ptr %slot) {{\nentry:"
        );
        self.line(format!("call void {finalize}(ptr %slot)"));
        self.line("call void @nova_array_element_release(ptr %slot)");
        self.line("ret void");
        self.output.push_str("}\n");
    }

    // Capacities are bounded by isize::MAX. The spare bit records ownership
    // of logical element destruction independently of the buffer refcount.
    fn array_capacity(&mut self, array: &str, logical: bool) -> String {
        let raw_capacity = self.instruction(format!("extractvalue %Array {array}, 2"));
        if logical {
            self.instruction(format!("and i64 {raw_capacity}, {}", i64::MAX))
        } else {
            raw_capacity
        }
    }

    fn owned_array_capacity(&mut self, capacity: &str, logical: bool) -> String {
        if logical {
            self.instruction(format!("or i64 {capacity}, {}", i64::MIN))
        } else {
            capacity.to_owned()
        }
    }

    fn mark_read_snapshot(&mut self, ty: Type, local: usize) {
        if self.mir.has_user_drop(ty) {
            self.adjust_owner_at(ty, &format!("%p{local}"), "borrow");
        }
    }

    fn take_payload(
        &mut self,
        root: Place,
        path: &[(nova_types::VariantId, usize)],
        destination: LocalId,
        value_type: Type,
    ) {
        let mut pointer = format!("%p{}", root.0 .0);
        for (variant, index) in path {
            let enumeration = ty(Type::Enum(variant.enumeration));
            let storage = self.instruction(format!(
                "getelementptr {enumeration}, ptr {pointer}, i32 0, i32 1"
            ));
            pointer = self.instruction(format!(
                "getelementptr %nova_variant_{}_{}, ptr {storage}, i32 0, i32 {index}",
                variant.enumeration.0, variant.index
            ));
        }
        let llvm = ty(value_type);
        let value = self.instruction(format!("load {llvm}, ptr {pointer}"));
        self.line(format!("store {llvm} zeroinitializer, ptr {pointer}"));
        self.release_owner_local(value_type, destination.0);
        self.line(format!("store {llvm} {value}, ptr %p{}", destination.0));
    }

    fn release_array_local(&mut self, ty: Type, local: usize) {
        if self.mir.has_user_drop(ty) {
            self.release_owner_local(ty, local);
            return;
        }
        let value = self.instruction(format!("load %Array, ptr %p{local}"));
        let handle = self.instruction(format!("extractvalue %Array {value}, 0"));
        self.line(format!("call void @nova_array_release(ptr {handle})"));
    }

    fn retain_owner(&mut self, type_: Type, value: &str) {
        match type_ {
            Type::StringBuilder | Type::Array(_) => self.retain_array(value),
            Type::Shared(_) => self.line(format!("call ptr @nova_shared_clone(ptr {value})")),
            Type::Weak(_) => self.line(format!("call ptr @nova_weak_clone(ptr {value})")),
            Type::Map(..) => self.line(format!("call void @nova_map_retain(ptr {value})")),
            Type::File => self.line(format!("call void @nova_file_retain(ptr {value})")),
            Type::String => {
                let owner = self.instruction(format!("extractvalue %String {value}, 2"));
                self.line(format!("call void @nova_string_retain(ptr {owner})"));
            }
            Type::Enum(id) => {
                let scratch = format!("%enum.tmp.{}", id.0);
                self.line(format!("store {} {value}, ptr {scratch}", ty(type_)));
                self.adjust_owner_at(type_, &scratch, "retain");
            }
            Type::Struct(id) if self.mir.structs[&id].class => {
                let address = self.instruction(format!("extractvalue {} {value}, 0", ty(type_)));
                self.line(format!("call void @nova_class_retain(ptr {address})"));
            }
            Type::Struct(id) | Type::Tuple(id) => {
                for (index, field) in self.mir.structs[&id].fields.iter().enumerate().rev() {
                    if self.mir.needs_drop(field.ty) {
                        let field_value = self
                            .instruction(format!("extractvalue {} {value}, {index}", ty(type_)));
                        self.retain_owner(field.ty, &field_value);
                    }
                }
            }
            _ => unreachable!("verified array owner"),
        }
    }

    fn release_owner_local(&mut self, type_: Type, local: usize) {
        self.adjust_owner_at(type_, &format!("%p{local}"), "release");
    }

    fn allocate_payload(
        &mut self,
        body: &Body,
        operand: &Operand,
        scratch: &str,
        source: SourceInfo,
        allocator: &str,
    ) -> String {
        let (payload, value) = self.operand(body, operand);
        let llvm = ty(payload);
        self.line(format!("store {llvm} {value}, ptr {scratch}"));
        let drop = if self.mir.needs_drop(payload) {
            self.clear_owner(payload, operand);
            self.owner_function(payload, "release")
        } else {
            "null".into()
        };
        // Use the target ABI for both stride and alignment, including padded aggregates.
        let size = format!("ptrtoint (ptr getelementptr ({llvm}, ptr null, i64 1) to i64)");
        let align = format!(
            "ptrtoint (ptr getelementptr ({{ i8, {llvm} }}, ptr null, i32 0, i32 1) to i64)"
        );
        self.instruction(format!(
            "call ptr @{allocator}(ptr {scratch}, i64 {size}, i64 {align}, ptr {drop}, {})",
            Self::location(source)
        ))
    }

    fn upgrade(
        &mut self,
        handle: &str,
        payload: nova_types::TypeId,
        option: nova_types::EnumId,
    ) -> String {
        let strong = self.instruction(format!("call ptr @nova_weak_upgrade(ptr {handle})"));
        let live = self.instruction(format!("icmp ne ptr {strong}, null"));
        let variant = |index| nova_types::VariantId {
            enumeration: option,
            index,
        };
        let some = self.enum_value(variant(0), vec![(Type::Shared(payload), strong)]);
        let none = self.enum_value(variant(1), vec![]);
        let llvm = ty(Type::Enum(option));
        self.instruction(format!("select i1 {live}, {llvm} {some}, {llvm} {none}"))
    }

    fn array_value(
        &mut self,
        body: &Body,
        element: nova_types::TypeId,
        elements: &[Operand],
        source: SourceInfo,
    ) -> String {
        if elements.is_empty() {
            return "zeroinitializer".into();
        }
        let element_type = self
            .mir
            .array_element(element)
            .expect("verified array element");
        let owned = self.mir.needs_drop(element_type);
        let logical = self.mir.has_user_drop(element_type);
        let llvm = ty(element_type);
        let count = elements.len();
        let stride = format!("ptrtoint (ptr getelementptr ({llvm}, ptr null, i64 1) to i64)");
        let (allocator, callbacks) = match element_type {
            Type::Array(_) if !logical => ("nova_array_new_nested", String::new()),
            _ if owned => (
                "nova_array_new_owned",
                format!("{}, ", self.element_callbacks(element_type)),
            ),
            _ => ("nova_array_new", String::new()),
        };
        let handle = self.instruction(format!(
            "call ptr @{allocator}(i64 {count}, i64 {stride}, {callbacks}{})",
            Self::location(source)
        ));
        let data = self.instruction(format!("call ptr @nova_array_data(ptr {handle})"));
        for (index, element) in elements.iter().enumerate() {
            let (_, value) = self.operand(body, element);
            if owned {
                self.clear_owner(element_type, element);
            }
            let slot = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {index}"));
            self.line(format!("store {llvm} {value}, ptr {slot}"));
        }
        if owned {
            self.set_initialized(&handle, &count.to_string());
        }
        let array = self.instruction(format!(
            "insertvalue %Array zeroinitializer, ptr {handle}, 0"
        ));
        let array = self.instruction(format!("insertvalue %Array {array}, i64 {count}, 1"));
        let capacity = self.owned_array_capacity(&count.to_string(), logical);
        self.instruction(format!("insertvalue %Array {array}, i64 {capacity}, 2"))
    }

    fn array_index_value(
        &mut self,
        body: &Body,
        receiver: Type,
        array: &str,
        index: &Operand,
        source: SourceInfo,
    ) -> (Type, String) {
        let index = self.index_as_i64(body, index);
        let length = self.instruction(format!("extractvalue {} {array}, 1", ty(receiver)));
        // Sign extension makes every negative index larger than any valid length.
        let invalid = self.instruction(format!("icmp uge i64 {index}, {length}"));
        self.guard(&invalid, 5, source);
        let (Type::Array(element) | Type::ReadOnlySpan(element) | Type::Span(element)) = receiver
        else {
            unreachable!("verified indexed receiver")
        };
        (
            self.mir
                .array_element(element)
                .expect("verified array element"),
            index,
        )
    }

    fn index_as_i64(&mut self, body: &Body, index: &Operand) -> String {
        let (index_type, index) = self.operand(body, index);
        self.widen_index(index_type, index)
    }
    fn widen_index(&mut self, index_type: Type, index: String) -> String {
        let kind = index_type.integer().expect("verified index");
        if kind.bits() == 64 {
            index
        } else {
            let extend = if kind.signed() { "sext" } else { "zext" };
            self.instruction(format!("{extend} {} {index} to i64", ty(index_type)))
        }
    }

    fn span_window(
        &mut self,
        body: &Body,
        receiver: &Operand,
        count: &Operand,
        kind: &WindowKind,
    ) -> (Type, String) {
        let (view, span) = self.operand(body, receiver);
        let (count_ty, raw) = self.operand(body, count);
        let count = self.widen_index(count_ty, raw);
        // Clamp signed negatives before comparing as unsigned, preserving uint64::MAX.
        let count = if count_ty.integer().expect("verified count").signed() {
            let negative = self.instruction(format!("icmp slt i64 {count}, 0"));
            self.instruction(format!("select i1 {negative}, i64 0, i64 {count}"))
        } else {
            count
        };
        let len = self.instruction(format!("extractvalue %Span {span}, 1"));
        let within = self.instruction(format!("icmp ult i64 {count}, {len}"));
        let n = self.instruction(format!("select i1 {within}, i64 {count}, i64 {len}"));
        let data = self.instruction(format!("extractvalue %Span {span}, 0"));
        match kind {
            WindowKind::Take => (view, self.span_value(&data, &n)),
            WindowKind::Skip => {
                let item = self
                    .mir
                    .array_element(view.span_element().expect("verified span"))
                    .expect("verified item");
                let base =
                    self.instruction(format!("getelementptr {}, ptr {data}, i64 {n}", ty(item)));
                let remaining = self.instruction(format!("sub i64 {len}, {n}"));
                (view, self.span_value(&base, &remaining))
            }
        }
    }
    fn span_slice(
        &mut self,
        body: &Body,
        receiver: &Operand,
        start: &Operand,
        end: &Operand,
        source: SourceInfo,
    ) -> (Type, String) {
        let (receiver_type, span) = self.operand(body, receiver);
        let element = receiver_type
            .span_element()
            .expect("verified slice receiver");
        let start = self.index_as_i64(body, start);
        let end = self.index_as_i64(body, end);
        let length = self.instruction(format!("extractvalue %Span {span}, 1"));
        let reversed = self.instruction(format!("icmp ugt i64 {start}, {end}"));
        let beyond = self.instruction(format!("icmp ugt i64 {end}, {length}"));
        let invalid = self.instruction(format!("or i1 {reversed}, {beyond}"));
        self.guard(&invalid, 7, source);
        let data = self.instruction(format!("extractvalue %Span {span}, 0"));
        let llvm = ty(self
            .mir
            .array_element(element)
            .expect("verified span element"));
        let base = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {start}"));
        let length = self.instruction(format!("sub i64 {end}, {start}"));
        (receiver_type, self.span_value(&base, &length))
    }

    fn span_split(
        &mut self,
        body: &Body,
        receiver: &Operand,
        index: &Operand,
        pair: nova_types::StructId,
        source: SourceInfo,
    ) -> (Type, String) {
        let (receiver_type, span) = self.operand(body, receiver);
        let element = receiver_type
            .span_element()
            .expect("verified split receiver");
        let index = self.index_as_i64(body, index);
        let length = self.instruction(format!("extractvalue %Span {span}, 1"));
        let beyond = self.instruction(format!("icmp ugt i64 {index}, {length}"));
        self.guard(&beyond, 8, source);
        let data = self.instruction(format!("extractvalue %Span {span}, 0"));
        let llvm = ty(self
            .mir
            .array_element(element)
            .expect("verified span element"));
        let right = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {index}"));
        let right_length = self.instruction(format!("sub i64 {length}, {index}"));
        let left = self.span_value(&data, &index);
        let right = self.span_value(&right, &right_length);
        let type_ = Type::Tuple(pair);
        let pair_ty = ty(type_);
        let pair = self.instruction(format!(
            "insertvalue {pair_ty} zeroinitializer, %Span {left}, 0"
        ));
        let pair = self.instruction(format!("insertvalue {pair_ty} {pair}, %Span {right}, 1"));
        (type_, pair)
    }

    fn span_value(&mut self, base: &str, length: &str) -> String {
        let span = self.instruction(format!("insertvalue %Span zeroinitializer, ptr {base}, 0"));
        self.instruction(format!("insertvalue %Span {span}, i64 {length}, 1"))
    }

    fn update_indexed_place(
        &mut self,
        body: &Body,
        receiver: Place,
        path: &[PlaceProjection],
        value: &Operand,
    ) {
        let operand = value;
        let (_, value) = self.operand(body, operand);
        let (current_type, pointer) = self.mutable_place_address(body, receiver, path);
        if self.mir.needs_drop(current_type) {
            self.clear_owner(current_type, operand);
            self.adjust_owner_at(current_type, &pointer, "release");
        }
        self.line(format!("store {} {value}, ptr {pointer}", ty(current_type)));
    }

    fn mutable_place_address(
        &mut self,
        body: &Body,
        receiver: Place,
        path: &[PlaceProjection],
    ) -> (Type, String) {
        let mut current_type = body.locals[receiver.0 .0].ty;
        let mut pointer = format!("%p{}", receiver.0 .0);
        for step in path {
            let (index, source) = match step {
                PlaceProjection::Field(field, _) => {
                    let llvm = if self.mir.structs[&field.structure].class {
                        pointer = self.instruction(format!("load ptr, ptr {pointer}"));
                        format!("%nova_object_{}", field.structure.0)
                    } else {
                        ty(current_type)
                    };
                    pointer = self.instruction(format!(
                        "getelementptr {llvm}, ptr {pointer}, i32 0, i32 {}",
                        field.index
                    ));
                    current_type = self.mir.structs[&field.structure].fields[field.index].ty;
                    continue;
                }
                PlaceProjection::Index(index, source) => (index, source),
            };
            if let Some((element, len)) = self.mir.fixed_array(current_type) {
                let index = self.index_as_i64(body, index);
                let invalid = self.instruction(format!("icmp uge i64 {index}, {len}"));
                self.guard(&invalid, 5, *source);
                pointer = self.instruction(format!(
                    "getelementptr {}, ptr {pointer}, i64 {index}",
                    ty(element)
                ));
                current_type = element;
                continue;
            }
            let array = self.instruction(format!("load %Array, ptr {pointer}"));
            let (element_type, index) =
                self.array_index_value(body, current_type, &array, index, *source);
            let llvm = ty(element_type);
            let length = self.instruction(format!("extractvalue %Array {array}, 1"));
            let capacity = self.array_capacity(&array, self.mir.has_user_drop(element_type));
            let handle = self.array_write_handle(
                &array,
                &length,
                (&capacity, &capacity),
                element_type,
                false,
                *source,
            );
            let updated = self.instruction(format!("insertvalue %Array {array}, ptr {handle}, 0"));
            self.line(format!("store %Array {updated}, ptr {pointer}"));
            pointer = self.array_slot(&handle, &index, &llvm);
            current_type = element_type;
        }
        (current_type, pointer)
    }

    fn visitor_argument(&mut self, t: Type, ptr: String) -> String {
        if indirect_argument(t) {
            format!("ptr {ptr}")
        } else {
            let llvm = ty(t);
            let arg = self.instruction(format!("load {llvm}, ptr {ptr}"));
            format!("{llvm} {arg}")
        }
    }

    fn array_slot(&mut self, handle: &str, index: &str, llvm: &str) -> String {
        let data = self.instruction(format!("call ptr @nova_array_data(ptr {handle})"));
        self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {index}"))
    }

    fn array_write_handle(
        &mut self,
        array: &str,
        length: &str,
        capacities: (&str, &str),
        element: Type,
        reserve_only: bool,
        source: SourceInfo,
    ) -> String {
        let handle = self.instruction(format!("extractvalue %Array {array}, 0"));
        let llvm = ty(element);
        let stride = format!("ptrtoint (ptr getelementptr ({llvm}, ptr null, i64 1) to i64)");
        let callbacks = self.element_callbacks(element);
        let (capacity, new_capacity) = capacities;
        let (callee, movement) = if self.mir.has_user_drop(element) {
            let borrow = self.owner_function(element, "borrow");
            (
                "nova_array_prepare_write_move",
                format!(", ptr {borrow}, i32 {}", i32::from(reserve_only)),
            )
        } else if reserve_only {
            ("nova_array_reserve", String::new())
        } else {
            ("nova_array_prepare_write", String::new())
        };
        self.instruction(format!(
            "call ptr @{callee}(ptr {handle}, i64 {length}, i64 {capacity}, i64 {new_capacity}, i64 {stride}, {callbacks}{movement}, {})",
            Self::location(source)
        ))
    }

    fn grow_array(
        &mut self,
        target: Place,
        dst: &str,
        length: &str,
        size: &str,
        item: Type,
        site: SourceInfo,
    ) -> String {
        let cap = self.array_capacity(dst, false);
        let double = self.instruction(format!("shl i64 {cap}, 1"));
        let use_double = self.instruction(format!("icmp sgt i64 {double}, {size}"));
        let grown = self.instruction(format!("select i1 {use_double}, i64 {double}, i64 {size}"));
        let grow = self.instruction(format!("icmp ult i64 {cap}, {size}"));
        let capacity = self.instruction(format!("select i1 {grow}, i64 {grown}, i64 {cap}"));
        let buffer = self.array_write_handle(dst, length, (&cap, &capacity), item, false, site);
        let updated = self.instruction(format!("insertvalue %Array {dst}, ptr {buffer}, 0"));
        let updated = self.instruction(format!("insertvalue %Array {updated}, i64 {size}, 1"));
        let updated = self.instruction(format!("insertvalue %Array {updated}, i64 {capacity}, 2"));
        self.line(format!("store %Array {updated}, ptr %p{}", target.0 .0));

        buffer
    }

    fn find_span_index(
        &mut self,
        body: &Body,
        view: Type,
        span: &str,
        len: &str,
        predicate: &Operand,
        reverse: bool,
    ) -> String {
        let item = self
            .mir
            .array_element(view.span_element().expect("verified view"))
            .expect("verified element");
        let (_, function) = self.operand(body, predicate);
        let data = self.instruction(format!("extractvalue %Span {span}, 0"));
        let p = self.next();
        let _ = writeln!(
            self.output,
            "  br label %{p}.start
{p}.start:
  br label %{p}.check
{p}.check:
  %{p}.i = phi i64 [ 0, %{p}.start ], [ %{p}.next, %{p}.step ]
  %{p}.end = icmp eq i64 %{p}.i, {len}
  br i1 %{p}.end, label %{p}.exit, label %{p}.test
{p}.test:"
        );
        let index = if reverse {
            let remaining = self.instruction(format!("sub i64 {len}, %{p}.i"));
            self.instruction(format!("sub i64 {remaining}, 1"))
        } else {
            format!("%{p}.i")
        };
        let slot = self.instruction(format!(
            "getelementptr {}, ptr {data}, i64 {index}",
            ty(item)
        ));
        let arg = self.visitor_argument(item, slot);
        let yes = self.instruction(format!("call fastcc i1 {function}({arg})"));
        let _ = writeln!(
            self.output,
            "  br i1 {yes}, label %{p}.exit, label %{p}.step
{p}.step:
  %{p}.next = add i64 %{p}.i, 1
  br label %{p}.check
{p}.exit:"
        );
        // Exhaustion returns the one-past-end index for SpanGet's normal none case.
        self.instruction(format!(
            "phi i64 [ {len}, %{p}.check ], [ {index}, %{p}.test ]"
        ))
    }
    fn collection_transform(
        &mut self,
        body: &Body,
        operation: &Rvalue,
        site: SourceInfo,
    ) -> (Type, String) {
        let (source, output, function, right) = match operation {
            Rvalue::CollectionMap(source, callback, output) => {
                (source, *output, Some(self.operand(body, callback).1), None)
            }
            Rvalue::CollectionPairs(source, right, output) => (
                source,
                *output,
                None,
                right.as_ref().map(|r| self.operand(body, r)),
            ),
            _ => unreachable!(),
        };
        let (receiver, array) = self.operand(body, source);
        let (Type::Array(input) | Type::Span(input) | Type::ReadOnlySpan(input)) = receiver else {
            unreachable!()
        };
        let item = self.mir.array_element(input).expect("verified input");
        let result = self.mir.array_element(output).expect("verified output");
        let len = self.instruction(format!("extractvalue {} {array}, 1", ty(receiver)));
        let len = if let Some((t, v)) = &right {
            let n = self.instruction(format!("extractvalue {} {v}, 1", ty(*t)));
            let shorter = self.instruction(format!("icmp ult i64 {n}, {len}"));
            self.instruction(format!("select i1 {shorter}, i64 {n}, i64 {len}"))
        } else {
            len
        };
        let handle = self.instruction(format!("extractvalue {} {array}, 0", ty(receiver)));
        let p = self.next();
        let _ = writeln!(
            self.output,
            "  br label %{p}.check
{p}.check:
  %{p}.empty = icmp eq i64 {len}, 0
  br i1 %{p}.empty, label %{p}.done, label %{p}.start
{p}.start:"
        );
        let data = if receiver.span_element().is_some() {
            handle
        } else {
            self.instruction(format!("call ptr @nova_array_data(ptr {handle})"))
        };
        let other = right.map(|(t, v)| {
            let (Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)) = t else {
                unreachable!()
            };
            let ptr = self.instruction(format!("extractvalue {} {v}, 0", ty(t)));
            let data = if t.span_element().is_some() {
                ptr
            } else {
                self.instruction(format!("call ptr @nova_array_data(ptr {ptr})"))
            };
            (
                self.mir.array_element(id).expect("verified right item"),
                data,
            )
        });
        let buffer =
            self.array_write_handle("zeroinitializer", "0", ("0", &len), result, false, site);
        let dest = self.instruction(format!("call ptr @nova_array_data(ptr {buffer})"));
        let _ = writeln!(
            self.output,
            "  br label %{p}.step
{p}.step:
  %{p}.i = phi i64 [ 0, %{p}.start ], [ %{p}.next, %{p}.step ]"
        );
        let from = self.instruction(format!(
            "getelementptr {}, ptr {data}, i64 %{p}.i",
            ty(item)
        ));
        let llvm = ty(result);
        let to = self.instruction(format!("getelementptr {llvm}, ptr {dest}, i64 %{p}.i"));
        if let Some(function) = function {
            let arg = self.visitor_argument(item, from);
            // Each call transfers a fresh result directly to the uninitialized slot.
            if result.aggregate().is_some() {
                self.line(format!("call fastcc void {function}(ptr {to}, {arg})"));
            } else {
                let value = self.instruction(format!("call fastcc {llvm} {function}({arg})"));
                self.line(format!("store {llvm} {value}, ptr {to}"));
            }
        } else {
            let left = self.instruction(format!("load {}, ptr {from}", ty(item)));
            let (first, second) = if let Some((t, ptr)) = other {
                let rhs =
                    self.instruction(format!("getelementptr {}, ptr {ptr}, i64 %{p}.i", ty(t)));
                let value = self.instruction(format!("load {}, ptr {rhs}", ty(t)));
                ((item, left), (t, value))
            } else {
                ((Type::UInt64, format!("%{p}.i")), (item, left))
            };
            let pair = self.instruction(format!(
                "insertvalue {llvm} zeroinitializer, {} {}, 0",
                ty(first.0),
                first.1
            ));
            let pair = self.instruction(format!(
                "insertvalue {llvm} {pair}, {} {}, 1",
                ty(second.0),
                second.1
            ));
            self.line(format!("store {llvm} {pair}, ptr {to}"));
            if self.mir.needs_drop(result) {
                self.adjust_owner_at(result, &to, "retain");
            }
        }
        self.line(format!("%{p}.next = add i64 %{p}.i, 1"));
        if self.mir.needs_drop(result) {
            self.set_initialized(&buffer, &format!("%{p}.next"));
        }
        let _ = writeln!(
            self.output,
            "  %{p}.last = icmp eq i64 %{p}.next, {len}
  br i1 %{p}.last, label %{p}.finish, label %{p}.step
{p}.finish:"
        );
        let capacity = self.owned_array_capacity(&len, self.mir.has_user_drop(result));
        let out = self.instruction(format!(
            "insertvalue %Array zeroinitializer, ptr {buffer}, 0"
        ));
        let out = self.instruction(format!("insertvalue %Array {out}, i64 {len}, 1"));
        let out = self.instruction(format!("insertvalue %Array {out}, i64 {capacity}, 2"));
        let _ = writeln!(
            self.output,
            "  br label %{p}.done
{p}.done:"
        );
        (
            Type::Array(output),
            self.instruction(format!(
                "phi %Array [ zeroinitializer, %{p}.check ], [ {out}, %{p}.finish ]"
            )),
        )
    }

    fn collection_fold(&mut self, body: &Body, operation: &Rvalue, id: &str) -> (Type, String) {
        let Rvalue::CollectionFold {
            source,
            seed,
            callback,
            option,
        } = operation
        else {
            unreachable!()
        };
        let (receiver, array) = self.operand(body, source);
        let (Type::Array(element) | Type::Span(element) | Type::ReadOnlySpan(element)) = receiver
        else {
            unreachable!()
        };
        let item = self.mir.array_element(element).expect("verified item");
        let (_, function) = self.operand(body, callback);
        let len = self.instruction(format!("extractvalue {} {array}, 1", ty(receiver)));
        let handle = self.instruction(format!("extractvalue {} {array}, 0", ty(receiver)));
        let data = if receiver.span_element().is_some() {
            handle
        } else {
            self.instruction(format!("call ptr @nova_array_data(ptr {handle})"))
        };
        let slot = format!("%fold.{id}");
        let p = self.next();
        let (acc, init) = seed.as_ref().map_or_else(
            || (item, "zeroinitializer".into()),
            |v| self.operand(body, v),
        );
        let llvm = ty(acc);
        let present = self.instruction(format!("icmp ne i64 {len}, 0"));
        self.line(format!("store {llvm} {init}, ptr {slot}"));
        if seed.is_none() {
            let _ = writeln!(
                self.output,
                "  br i1 {present}, label %{p}.first, label %{p}.done
{p}.first:"
            );
            let first = self.instruction(format!("load {llvm}, ptr {data}"));
            self.line(format!("store {llvm} {first}, ptr {slot}"));
        }
        // The seed or first element is borrowed. Own one reference until replaced or returned.
        if self.mir.needs_drop(acc) {
            self.adjust_owner_at(acc, &slot, "retain");
        }
        let start = usize::from(seed.is_none());
        let _ = writeln!(
            self.output,
            "  br label %{p}.start
{p}.start:
  br label %{p}.check
{p}.check:
  %{p}.i = phi i64 [ {start}, %{p}.start ], [ %{p}.next, %{p}.step ]
  %{p}.end = icmp eq i64 %{p}.i, {len}
  br i1 %{p}.end, label %{p}.done, label %{p}.step
{p}.step:"
        );
        let ptr = self.instruction(format!(
            "getelementptr {}, ptr {data}, i64 %{p}.i",
            ty(item)
        ));
        let left = self.visitor_argument(acc, slot.clone());
        let right = self.visitor_argument(item, ptr);
        let next = if acc.aggregate().is_some() {
            self.line(format!(
                "call fastcc void {function}(ptr %fold.next.{id}, {left}, {right})"
            ));
            self.instruction(format!("load {llvm}, ptr %fold.next.{id}"))
        } else {
            self.instruction(format!("call fastcc {llvm} {function}({left}, {right})"))
        };
        if self.mir.needs_drop(acc) {
            self.adjust_owner_at(acc, &slot, "release");
        }
        self.line(format!("store {llvm} {next}, ptr {slot}"));
        let _ = writeln!(
            self.output,
            "  %{p}.next = add i64 %{p}.i, 1
  br label %{p}.check
{p}.done:"
        );
        let value = self.instruction(format!("load {llvm}, ptr {slot}"));
        if let Some(e) = option {
            self.sum_value(*e, &present, (acc, value), None)
        } else {
            (acc, value)
        }
    }
    fn collection_predicate(
        &mut self,
        body: &Body,
        collection: &Operand,
        callback: &Operand,
        mode: PredicateMode,
        site: SourceInfo,
    ) -> (Type, String) {
        let (receiver, array) = self.operand(body, collection);
        let (Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)) = receiver else {
            unreachable!()
        };
        let item = self.mir.array_element(id).expect("verified element");
        let (_, function) = self.operand(body, callback);
        let len = self.instruction(format!("extractvalue {} {array}, 1", ty(receiver)));
        let handle = self.instruction(format!("extractvalue {} {array}, 0", ty(receiver)));
        let data = if receiver.span_element().is_some() {
            handle
        } else {
            self.instruction(format!("call ptr @nova_array_data(ptr {handle})"))
        };
        let p = self.next();
        let _ = writeln!(
            self.output,
            "  br label %{p}.start
{p}.start:
  br label %{p}.check
{p}.check:
  %{p}.i = phi i64 [ 0, %{p}.start ], [ %{p}.next, %{p}.step ]"
        );
        if mode == PredicateMode::Filter {
            let _ = writeln!(
                self.output,
                "  %{p}.buffer = phi ptr [ null, %{p}.start ], [ %{p}.updated, %{p}.step ]"
            );
        }
        if matches!(mode, PredicateMode::Filter | PredicateMode::Count) {
            let _ = writeln!(
                self.output,
                "  %{p}.count = phi i64 [ 0, %{p}.start ], [ %{p}.sum, %{p}.step ]"
            );
        }
        let _ = writeln!(
            self.output,
            "  %{p}.end = icmp eq i64 %{p}.i, {len}
  br i1 %{p}.end, label %{p}.exit, label %{p}.test
{p}.test:"
        );
        let slot = self.instruction(format!(
            "getelementptr {}, ptr {data}, i64 %{p}.i",
            ty(item)
        ));
        let arg = self.visitor_argument(item, slot.clone());
        let yes = self.instruction(format!("call fastcc i1 {function}({arg})"));
        match mode {
            PredicateMode::Any => {
                self.line(format!("br i1 {yes}, label %{p}.exit, label %{p}.step"))
            }
            PredicateMode::All => {
                self.line(format!("br i1 {yes}, label %{p}.step, label %{p}.exit"))
            }
            PredicateMode::Filter => {
                // Reserve once at the first match. A wholly rejected input allocates nothing.
                let _ = writeln!(
                    self.output,
                    "  br i1 {yes}, label %{p}.accept, label %{p}.step
{p}.accept:
  %{p}.first = icmp eq i64 %{p}.count, 0
  br i1 %{p}.first, label %{p}.allocate, label %{p}.copy
{p}.allocate:"
                );
                let fresh =
                    self.array_write_handle("zeroinitializer", "0", ("0", &len), item, false, site);
                let _ = writeln!(
                    self.output,
                    "  br label %{p}.copy
{p}.copy:
  %{p}.dest = phi ptr [ {fresh}, %{p}.allocate ], [ %{p}.buffer, %{p}.accept ]"
                );
                let llvm = ty(item);
                let to = self.array_slot(&format!("%{p}.dest"), &format!("%{p}.count"), &llvm);
                if self.mir.needs_drop(item) {
                    self.adjust_owner_at(item, &slot, "retain");
                }
                let value = self.instruction(format!("load {llvm}, ptr {slot}"));
                self.line(format!("store {llvm} {value}, ptr {to}"));
                self.line(format!("%{p}.inc = add i64 %{p}.count, 1"));
                if self.mir.needs_drop(item) {
                    self.set_initialized(&format!("%{p}.dest"), &format!("%{p}.inc"));
                }
                self.line(format!("br label %{p}.step"));
            }
            PredicateMode::Count => {
                let bit = self.instruction(format!("zext i1 {yes} to i64"));
                self.line(format!("%{p}.sum = add i64 %{p}.count, {bit}"));
                self.line(format!("br label %{p}.step"));
            }
        }
        let _ = writeln!(self.output, "{p}.step:");
        if mode == PredicateMode::Filter {
            let _ = writeln!(
                self.output,
                "  %{p}.sum = phi i64 [ %{p}.count, %{p}.test ], [ %{p}.inc, %{p}.copy ]
  %{p}.updated = phi ptr [ %{p}.buffer, %{p}.test ], [ %{p}.dest, %{p}.copy ]"
            );
        }
        let _ = writeln!(
            self.output,
            "  %{p}.next = add i64 %{p}.i, 1
  br label %{p}.check
{p}.exit:"
        );
        // Only exhaustion reaches the exit with end=true.
        match mode {
            PredicateMode::Any => (
                Type::Bool,
                self.instruction(format!("xor i1 %{p}.end, true")),
            ),
            PredicateMode::All => (Type::Bool, format!("%{p}.end")),
            PredicateMode::Count => (Type::UInt64, format!("%{p}.count")),
            PredicateMode::Filter => {
                let empty = self.instruction(format!("icmp eq i64 %{p}.count, 0"));
                let cap = self.instruction(format!("select i1 {empty}, i64 0, i64 {len}"));
                let out = self.instruction(format!(
                    "insertvalue %Array zeroinitializer, ptr %{p}.buffer, 0"
                ));
                let out = self.instruction(format!("insertvalue %Array {out}, i64 %{p}.count, 1"));
                (
                    Type::Array(id),
                    self.instruction(format!("insertvalue %Array {out}, i64 {cap}, 2")),
                )
            }
        }
    }

    fn array_retain(&mut self, body: &Body, root: Place, predicate: &Operand, site: SourceInfo) {
        let (receiver, array) = self.operand(body, &Operand::Place(root));
        let Type::Array(id) = receiver else {
            unreachable!()
        };
        let item = self.mir.array_element(id).expect("verified array");
        let llvm = ty(item);
        let (_, function) = self.operand(body, predicate);
        let len = self.instruction(format!("extractvalue %Array {array}, 1"));
        let p = self.next();
        let _ = writeln!(
            self.output,
            "  %{p}.empty = icmp eq i64 {len}, 0
  br i1 %{p}.empty, label %{p}.done, label %{p}.start
{p}.start:"
        );
        let data = self.writable_collection_data(root, receiver, &array, &len, item, site);
        let _ = writeln!(
            self.output,
            "  br label %{p}.test
{p}.test:
  %{p}.index = phi i64 [ 0, %{p}.start ], [ %{p}.next, %{p}.step ]
  %{p}.out = phi i64 [ 0, %{p}.start ], [ %{p}.count, %{p}.step ]"
        );
        let slot = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 %{p}.index"));
        let arg = self.visitor_argument(item, slot.clone());
        let keep = self.instruction(format!("call fastcc i1 {function}({arg})"));
        let _ = writeln!(
            self.output,
            "  br i1 {keep}, label %{p}.keep, label %{p}.remove
{p}.remove:"
        );
        if self.mir.needs_drop(item) {
            self.adjust_owner_at(item, &slot, "release");
        }
        // Moving a retained value into an earlier hole transfers its ownership.
        // The stale suffix is excluded from the initialized length below.
        let _ = writeln!(
            self.output,
            "  br label %{p}.step
{p}.keep:
  %{p}.target = getelementptr {llvm}, ptr {data}, i64 %{p}.out
  %{p}.item = load {llvm}, ptr {slot}
  store {llvm} %{p}.item, ptr %{p}.target
  %{p}.inc = add i64 %{p}.out, 1
  br label %{p}.step
{p}.step:
  %{p}.count = phi i64 [ %{p}.inc, %{p}.keep ], [ %{p}.out, %{p}.remove ]
  %{p}.next = add i64 %{p}.index, 1
  %{p}.last = icmp eq i64 %{p}.next, {len}
  br i1 %{p}.last, label %{p}.commit, label %{p}.test
{p}.commit:"
        );
        let count = format!("%{p}.count");
        if self.mir.needs_drop(item) {
            let handle = self.instruction(format!("load ptr, ptr %p{}", root.0 .0));
            self.set_initialized(&handle, &count);
        }
        let size = self.instruction(format!(
            "getelementptr %Array, ptr %p{}, i32 0, i32 1",
            root.0 .0
        ));
        let _ = writeln!(
            self.output,
            "  store i64 {count}, ptr {size}
  br label %{p}.done
{p}.done:"
        );
    }

    fn array_resize(
        &mut self,
        body: &Body,
        root: Place,
        count: &Operand,
        fill: &Operand,
        site: SourceInfo,
    ) -> String {
        let (_, array) = self.operand(body, &Operand::Place(root));
        let (item, value) = self.operand(body, fill);
        let llvm = ty(item);
        let size = self.index_as_i64(body, count);
        let len = self.instruction(format!("extractvalue %Array {array}, 1"));
        let valid = self.instruction(format!("icmp sge i64 {size}, 0"));
        let growing = self.instruction(format!("icmp sgt i64 {size}, {len}"));
        let p = self.next();
        let _ = writeln!(
            self.output,
            "  br i1 {growing}, label %{p}.grow, label %{p}.truncate
{p}.truncate:"
        );
        // The unsigned range check skips negative sizes and unchanged lengths.
        self.array_remove_range(body, root, size.clone(), len.clone(), site);
        let _ = writeln!(
            self.output,
            "  br label %{p}.done
{p}.grow:"
        );
        let buffer = self.grow_array(root, &array, &len, &size, item, site);
        let data = self.instruction(format!("call ptr @nova_array_data(ptr {buffer})"));
        let _ = writeln!(
            self.output,
            "  br label %{p}.fill
{p}.fill:
  %{p}.i = phi i64 [ {len}, %{p}.grow ], [ %{p}.next, %{p}.fill ]"
        );
        let slot = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 %{p}.i"));
        self.line(format!("store {llvm} {value}, ptr {slot}"));
        if self.mir.needs_drop(item) {
            self.adjust_owner_at(item, &slot, "retain");
        }
        let _ = writeln!(
            self.output,
            "  %{p}.next = add i64 %{p}.i, 1
  %{p}.end = icmp eq i64 %{p}.next, {size}
  br i1 %{p}.end, label %{p}.publish, label %{p}.fill
{p}.publish:"
        );
        if self.mir.needs_drop(item) {
            self.set_initialized(&buffer, &size);
        }
        let _ = writeln!(
            self.output,
            "  br label %{p}.done
{p}.done:"
        );
        valid
    }

    fn array_copy_to(
        &mut self,
        body: &Body,
        source: &Operand,
        target: Place,
        operation: &Rvalue,
        site: SourceInfo,
    ) -> String {
        if *source == Operand::Place(target) {
            return "true".into();
        }
        let Operand::Place(source) = source else {
            unreachable!("collection operands are places")
        };
        let (input, _, src, count) = self.collection_storage(body, *source);
        let (output, item, dst, length) = self.collection_storage(body, target);
        let llvm = ty(item);
        let insertion = match operation {
            Rvalue::ArrayInsertRange(_, _, index) => Some(
                index
                    .as_ref()
                    .map_or_else(|| length.clone(), |i| self.index_as_i64(body, i)),
            ),
            _ => None,
        };
        let fits = if let Some(at) = &insertion {
            let valid = self.instruction(format!("icmp ule i64 {at}, {length}"));
            let room = self.instruction(format!("sub i64 {}, {length}", i64::MAX));
            let enough = self.instruction(format!("icmp ule i64 {count}, {room}"));
            self.instruction(format!("and i1 {valid}, {enough}"))
        } else {
            self.instruction(format!("icmp ule i64 {count}, {length}"))
        };
        let nonempty = self.instruction(format!("icmp ne i64 {count}, 0"));
        let write = self.instruction(format!("and i1 {fits}, {nonempty}"));
        let p = self.next();
        self.line(format!("br i1 {write}, label %{p}.copy, label %{p}.done"));
        let _ = writeln!(self.output, "{p}.copy:");
        let from = if self.mir.fixed_array(input).is_some() {
            src
        } else {
            let handle = self.instruction(format!("extractvalue {} {src}, 0", ty(input)));
            if input.span_element().is_some() {
                handle
            } else {
                self.instruction(format!("call ptr @nova_array_data(ptr {handle})"))
            }
        };
        let mut publish = None;
        let to = if let Some(at) = &insertion {
            let size = self.instruction(format!("add i64 {length}, {count}"));
            let buffer = self.grow_array(target, &dst, &length, &size, item, site);
            let gap = self.array_slot(&buffer, at, &llvm);
            if matches!(operation, Rvalue::ArrayInsertRange(_, _, Some(_))) {
                let tail = self.instruction(format!("sub i64 {length}, {at}"));
                let next =
                    self.instruction(format!("getelementptr {llvm}, ptr {gap}, i64 {count}"));
                self.move_slots(&llvm, &next, &gap, &tail);
            }
            publish = Some((buffer, size));
            gap
        } else if self.mir.fixed_array(output).is_some() {
            dst
        } else if output.span_element().is_some() {
            self.instruction(format!("extractvalue %Span {dst}, 0"))
        } else {
            let capacity = self.array_capacity(&dst, false);
            let handle =
                self.array_write_handle(&dst, &length, (&capacity, &capacity), item, false, site);
            let updated = self.instruction(format!("insertvalue %Array {dst}, ptr {handle}, 0"));
            self.line(format!("store %Array {updated}, ptr %p{}", target.0 .0));
            self.instruction(format!("call ptr @nova_array_data(ptr {handle})"))
        };
        if self.mir.needs_drop(item) {
            // Writable spans are Copy-only. Owned destinations are distinct
            // arrays after prepare_write, so retain before replacing each slot.
            let _ = writeln!(
                self.output,
                "  br label %{p}.loop
{p}.loop:
  %{p}.i = phi i64 [ 0, %{p}.copy ], [ %{p}.next, %{p}.loop ]"
            );
            let a = self.instruction(format!("getelementptr {llvm}, ptr {from}, i64 %{p}.i"));
            let b = self.instruction(format!("getelementptr {llvm}, ptr {to}, i64 %{p}.i"));
            self.adjust_owner_at(item, &a, "retain");
            let value = self.instruction(format!("load {llvm}, ptr {a}"));
            // A shifted slot has already transferred ownership to the suffix.
            if insertion.is_none() {
                self.adjust_owner_at(item, &b, "release");
            }
            self.line(format!("store {llvm} {value}, ptr {b}"));
            let _ = writeln!(
                self.output,
                "  %{p}.next = add i64 %{p}.i, 1
  %{p}.end = icmp eq i64 %{p}.next, {count}
  br i1 %{p}.end, label %{p}.commit, label %{p}.loop
{p}.commit:"
            );
            if let Some((buffer, size)) = publish {
                self.set_initialized(&buffer, &size);
            }
            self.line(format!("br label %{p}.done"));
        } else {
            self.move_slots(&llvm, &to, &from, &count);
            self.line(format!("br label %{p}.done"));
        }
        let _ = writeln!(self.output, "{p}.done:");
        fits
    }

    // Fixed arrays expose the local address directly. Dynamic collections carry
    // a descriptor that must survive until the guarded copy-on-write step.
    fn collection_storage(&mut self, body: &Body, root: Place) -> (Type, Type, String, String) {
        let receiver = body.locals[root.0 .0].ty;
        if let Some((item, n)) = self.mir.fixed_array(receiver) {
            return (receiver, item, format!("%p{}", root.0 .0), n.to_string());
        }
        let (Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)) = receiver else {
            unreachable!("verified collection")
        };
        let item = self.mir.array_element(id).expect("verified element");
        let (_, array) = self.operand(body, &Operand::Place(root));
        let length = self.instruction(format!("extractvalue {} {array}, 1", ty(receiver)));
        (receiver, item, array, length)
    }

    fn writable_collection_data(
        &mut self,
        root: Place,
        receiver: Type,
        array: &str,
        length: &str,
        item: Type,
        source: SourceInfo,
    ) -> String {
        if self.mir.fixed_array(receiver).is_some() {
            array.to_owned()
        } else if receiver.span_element().is_some() {
            self.instruction(format!("extractvalue %Span {array}, 0"))
        } else {
            let capacity = self.array_capacity(array, self.mir.has_user_drop(item));
            let handle =
                self.array_write_handle(array, length, (&capacity, &capacity), item, false, source);
            let updated = self.instruction(format!("insertvalue %Array {array}, ptr {handle}, 0"));
            self.line(format!("store %Array {updated}, ptr %p{}", root.0 .0));
            self.instruction(format!("call ptr @nova_array_data(ptr {handle})"))
        }
    }

    fn swap_slots(&mut self, llvm: &str, slot: &str, other: &str) {
        let a = self.instruction(format!("load {llvm}, ptr {slot}"));
        let b = self.instruction(format!("load {llvm}, ptr {other}"));
        self.line(format!("store {llvm} {b}, ptr {slot}"));
        self.line(format!("store {llvm} {a}, ptr {other}"));
    }

    fn array_swap(
        &mut self,
        body: &Body,
        root: Place,
        first: &Operand,
        second: &Operand,
        source: SourceInfo,
    ) -> String {
        let (receiver, item, array, length) = self.collection_storage(body, root);
        let i = self.index_as_i64(body, first);
        let j = self.index_as_i64(body, second);
        let left = self.instruction(format!("icmp ult i64 {i}, {length}"));
        let right = self.instruction(format!("icmp ult i64 {j}, {length}"));
        let valid = self.instruction(format!("and i1 {left}, {right}"));
        let distinct = self.instruction(format!("icmp ne i64 {i}, {j}"));
        let write = self.instruction(format!("and i1 {valid}, {distinct}"));
        let p = self.next();
        self.line(format!("br i1 {write}, label %{p}.swap, label %{p}.done"));
        let _ = writeln!(self.output, "{p}.swap:");
        let data = self.writable_collection_data(root, receiver, &array, &length, item, source);
        let llvm = ty(item);
        let a = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {i}"));
        let b = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {j}"));
        self.swap_slots(&llvm, &a, &b);
        let _ = writeln!(self.output, "  br label %{p}.done\n{p}.done:");
        valid
    }

    fn array_clear(&mut self, body: &Body, root: Place, source: SourceInfo) {
        let (Type::Array(id), array) = self.operand(body, &Operand::Place(root)) else {
            unreachable!("verified array")
        };
        let item = self.mir.array_element(id).expect("verified element");
        let slot = root.0 .0;
        if self.mir.needs_drop(item) {
            let length = self.instruction(format!("extractvalue %Array {array}, 1"));
            let empty = self.instruction(format!("icmp eq i64 {length}, 0"));
            let p = self.next();
            self.line(format!("br i1 {empty}, label %{p}.done, label %{p}.clear"));
            let _ = writeln!(self.output, "{p}.clear:");
            let data =
                self.writable_collection_data(root, Type::Array(id), &array, &length, item, source);
            let handle = self.instruction(format!("load ptr, ptr %p{slot}"));
            let _ = writeln!(
                self.output,
                "  br label %{p}.loop
{p}.loop:
  %{p}.n = phi i64 [ {length}, %{p}.clear ], [ %{p}.prev, %{p}.loop ]
  %{p}.prev = sub i64 %{p}.n, 1"
            );
            self.set_initialized(&handle, &format!("%{p}.prev"));
            let ptr = self.instruction(format!(
                "getelementptr {}, ptr {data}, i64 %{p}.prev",
                ty(item)
            ));
            self.adjust_owner_at(item, &ptr, "release");
            let _ = writeln!(
                self.output,
                "  %{p}.end = icmp eq i64 %{p}.prev, 0
  br i1 %{p}.end, label %{p}.done, label %{p}.loop
{p}.done:"
            );
        }
        let len = self.instruction(format!("getelementptr %Array, ptr %p{slot}, i32 0, i32 1"));
        self.line(format!("store i64 0, ptr {len}"));
    }

    fn array_bulk_edit(
        &mut self,
        body: &Body,
        root: Place,
        fill: Option<&Operand>,
        sort: bool,
        source: SourceInfo,
    ) {
        let (receiver, item, array, length) = self.collection_storage(body, root);
        let llvm = ty(item);
        let replacement = fill.map(|arg| self.operand(body, arg).1);
        let limit = if fill.is_some() {
            length.clone()
        } else {
            self.instruction(format!("lshr i64 {length}, 1"))
        };
        let skip = self.instruction(format!("icmp eq i64 {limit}, 0"));
        let p = self.next();
        self.line(format!("br i1 {skip}, label %{p}.done, label %{p}.prepare"));
        let _ = writeln!(self.output, "{p}.prepare:");
        // Detach once, and only when there is at least one write.
        let data = self.writable_collection_data(root, receiver, &array, &length, item, source);
        if sort {
            let tag = collection_order_tag(item);
            self.line(format!(
                "call i64 @nova_collection_order(ptr {data}, i64 {length}, i32 {tag}, ptr null)"
            ));
            let _ = writeln!(self.output, "  br label %{p}.done\n{p}.done:");
            return;
        }
        let _ = writeln!(
            self.output,
            "  br label %{p}.loop
{p}.loop:
  %{p}.i = phi i64 [ 0, %{p}.prepare ], [ %{p}.next, %{p}.loop ]"
        );
        let slot = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 %{p}.i"));
        if let Some(value) = replacement {
            let owned = self.mir.needs_drop(item);
            if owned {
                self.adjust_owner_at(item, &slot, "release");
            }
            self.line(format!("store {llvm} {value}, ptr {slot}"));
            if owned {
                self.adjust_owner_at(item, &slot, "retain");
            }
        } else {
            // Swapping transfers both slots without running element destructors.
            let remaining = self.instruction(format!("sub i64 {length}, %{p}.i"));
            let back = self.instruction(format!("sub i64 {remaining}, 1"));
            let other = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {back}"));
            self.swap_slots(&llvm, &slot, &other);
        }
        let _ = writeln!(
            self.output,
            "  %{p}.next = add i64 %{p}.i, 1
  %{p}.end = icmp eq i64 %{p}.next, {limit}
  br i1 %{p}.end, label %{p}.done, label %{p}.loop
{p}.done:"
        );
    }

    fn move_slots(&mut self, element: &str, to: &str, from: &str, count: &str) {
        let bytes = self.instruction(format!(
            "mul i64 {count}, ptrtoint (ptr getelementptr ({element}, ptr null, i64 1) to i64)"
        ));
        self.line(format!(
            "call void @llvm.memmove.p0.p0.i64(ptr {to}, ptr {from}, i64 {bytes}, i1 false)"
        ));
    }

    fn array_remove_range(
        &mut self,
        body: &Body,
        root: Place,
        start: String,
        end: String,
        source: SourceInfo,
    ) -> String {
        let (Type::Array(id), array) = self.operand(body, &Operand::Place(root)) else {
            unreachable!("verified array")
        };
        let item = self.mir.array_element(id).expect("verified element");
        let llvm = ty(item);
        let len = self.instruction(format!("extractvalue %Array {array}, 1"));
        let ordered = self.instruction(format!("icmp ule i64 {start}, {end}"));
        let fits = self.instruction(format!("icmp ule i64 {end}, {len}"));
        let valid = self.instruction(format!("and i1 {ordered}, {fits}"));
        let nonempty = self.instruction(format!("icmp ne i64 {start}, {end}"));
        let write = self.instruction(format!("and i1 {valid}, {nonempty}"));
        let p = self.next();
        self.line(format!("br i1 {write}, label %{p}.edit, label %{p}.done"));
        let _ = writeln!(self.output, "{p}.edit:");
        let data = self.writable_collection_data(root, Type::Array(id), &array, &len, item, source);
        let slot = root.0 .0;
        if self.mir.needs_drop(item) {
            let _ = writeln!(
                self.output,
                "  br label %{p}.drop
{p}.drop:
  %{p}.i = phi i64 [ {end}, %{p}.edit ], [ %{p}.prev, %{p}.drop ]
  %{p}.prev = sub i64 %{p}.i, 1"
            );
            let ptr = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 %{p}.prev"));
            self.adjust_owner_at(item, &ptr, "release");
            let _ = writeln!(
                self.output,
                "  %{p}.last = icmp eq i64 %{p}.prev, {start}
  br i1 %{p}.last, label %{p}.shift, label %{p}.drop
{p}.shift:"
            );
        }
        let tail = self.instruction(format!("sub i64 {len}, {end}"));
        let new_len = self.instruction(format!("add i64 {start}, {tail}"));
        let from = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {end}"));
        let to = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {start}"));
        self.move_slots(&llvm, &to, &from, &tail);
        if self.mir.needs_drop(item) {
            let handle = self.instruction(format!("load ptr, ptr %p{slot}"));
            self.set_initialized(&handle, &new_len);
        }
        let ptr = self.instruction(format!("getelementptr %Array, ptr %p{slot}, i32 0, i32 1"));
        self.line(format!("store i64 {new_len}, ptr {ptr}"));
        let _ = writeln!(self.output, "  br label %{p}.done\n{p}.done:");
        valid
    }

    fn array_insert(
        &mut self,
        body: &Body,
        receiver: Place,
        index: Option<&str>,
        value: &Operand,
        source: SourceInfo,
    ) {
        let (_, array) = self.operand(body, &Operand::Place(receiver));
        let operand = value;
        let (element_type, value) = self.operand(body, operand);
        let owned = self.mir.needs_drop(element_type);
        let logical = self.mir.has_user_drop(element_type);
        let element = ty(element_type);
        let length = self.instruction(format!("extractvalue %Array {array}, 1"));
        let capacity = self.array_capacity(&array, logical);
        let new_length = self.instruction(format!("add i64 {length}, 1"));
        let overflow = self.instruction(format!("icmp ugt i64 {new_length}, {}", i64::MAX));
        self.guard(&overflow, 6, source);
        let full = self.instruction(format!("icmp eq i64 {length}, {capacity}"));
        let empty = self.instruction(format!("icmp eq i64 {capacity}, 0"));
        let doubled = self.instruction(format!("mul i64 {capacity}, 2"));
        let too_large = self.instruction(format!("icmp ugt i64 {doubled}, {}", i64::MAX));
        let bounded = self.instruction(format!(
            "select i1 {too_large}, i64 {}, i64 {doubled}",
            i64::MAX
        ));
        let grown = self.instruction(format!("select i1 {empty}, i64 1, i64 {bounded}"));
        let new_capacity =
            self.instruction(format!("select i1 {full}, i64 {grown}, i64 {capacity}"));
        let handle = self.array_write_handle(
            &array,
            &length,
            (&capacity, &new_capacity),
            element_type,
            false,
            source,
        );
        let slot = self.array_slot(&handle, index.unwrap_or(&length), &element);
        if let Some(index) = index {
            let count = self.instruction(format!("sub i64 {length}, {index}"));
            let next = self.instruction(format!("getelementptr {element}, ptr {slot}, i64 1"));
            self.move_slots(&element, &next, &slot, &count);
        }
        if owned {
            self.clear_owner(element_type, operand);
        }
        self.line(format!("store {element} {value}, ptr {slot}"));
        if owned {
            self.set_initialized(&handle, &new_length);
        }
        let array = self.instruction(format!("insertvalue %Array {array}, ptr {handle}, 0"));
        let array = self.instruction(format!("insertvalue %Array {array}, i64 {new_length}, 1"));
        let capacity = self.owned_array_capacity(&new_capacity, logical);
        let array = self.instruction(format!("insertvalue %Array {array}, i64 {capacity}, 2"));
        self.line(format!("store %Array {array}, ptr %p{}", receiver.0 .0));
    }

    fn set_initialized(&mut self, handle: &str, length: &str) {
        self.line(format!(
            "call void @nova_array_set_initialized(ptr {handle}, i64 {length})"
        ));
    }

    fn array_capacity_change(
        &mut self,
        body: &Body,
        receiver: Place,
        additional: Option<&Operand>,
        source: SourceInfo,
    ) {
        let (Type::Array(element), array) = self.operand(body, &Operand::Place(receiver)) else {
            unreachable!("verified Array operand")
        };
        let element = self
            .mir
            .array_element(element)
            .expect("verified element type");
        let logical = self.mir.has_user_drop(element);
        let length = self.instruction(format!("extractvalue %Array {array}, 1"));
        let capacity = self.array_capacity(&array, logical);
        let new_capacity = if let Some(additional) = additional {
            let (_, additional) = self.operand(body, additional);
            let available = self.instruction(format!("sub i64 {}, {length}", i64::MAX));
            let overflow = self.instruction(format!("icmp ugt i64 {additional}, {available}"));
            self.guard(&overflow, 6, source);
            let needed = self.instruction(format!("add i64 {length}, {additional}"));
            let grow = self.instruction(format!("icmp ugt i64 {needed}, {capacity}"));
            self.instruction(format!("select i1 {grow}, i64 {needed}, i64 {capacity}"))
        } else {
            length.clone()
        };
        let handle = self.array_write_handle(
            &array,
            &length,
            (&capacity, &new_capacity),
            element,
            true,
            source,
        );
        let array = self.instruction(format!("insertvalue %Array {array}, ptr {handle}, 0"));
        let capacity = self.owned_array_capacity(&new_capacity, logical);
        let array = self.instruction(format!("insertvalue %Array {array}, i64 {capacity}, 2"));
        self.line(format!("store %Array {array}, ptr %p{}", receiver.0 .0));
    }

    fn collection_search(
        &mut self,
        body: &Body,
        array: &Operand,
        needle: &Operand,
        mode: SearchMode,
        option: Option<nova_types::EnumId>,
        (scratch, site): (Option<String>, SourceInfo),
    ) -> (Type, String) {
        let root = array;
        let reverse = mode == SearchMode::Last;
        let (item, needle) = self.operand(body, needle);
        let llvm = ty(item);
        let fixed = match root {
            Operand::Place(place) => self
                .mir
                .fixed_array(body.locals[place.0 .0].ty)
                .map(|(_, len)| (len.to_string(), format!("%p{}", place.0 .0))),
            _ => None,
        };
        let (length, data) = fixed.unwrap_or_else(|| {
            let (receiver, array) = self.operand(body, array);
            let length = self.instruction(format!("extractvalue {} {array}, 1", ty(receiver)));
            let handle = self.instruction(format!("extractvalue {} {array}, 0", ty(receiver)));
            let data = if receiver.span_element().is_some() {
                handle
            } else {
                self.instruction(format!("call ptr @nova_array_data(ptr {handle})"))
            };
            (length, data)
        });
        let (offset, found) = if let Some(key) = scratch {
            let tag = collection_order_tag(item);
            self.line(format!("store {llvm} {needle}, ptr {key}"));
            let pos = self.instruction(format!(
                "call i64 @nova_collection_order(ptr {data}, i64 {length}, i32 {tag}, ptr {key})"
            ));
            let found = self.instruction(format!("icmp ne i64 {pos}, -1"));
            (Some(pos), found)
        } else {
            let p = self.next();
            // The header guards the load even for an empty, null-backed view.
            let _ = writeln!(
                self.output,
                "  br label %{p}.entry
{p}.entry:
  br label %{p}.check
{p}.check:
  %{p}.pos = phi i64 [ 0, %{p}.entry ], [ %{p}.next, %{p}.step ]
  %{p}.end = icmp eq i64 %{p}.pos, {length}
  br i1 %{p}.end, label %{p}.exit, label %{p}.test
{p}.test:"
            );
            let index = if reverse {
                let remaining = self.instruction(format!("sub i64 {length}, %{p}.pos"));
                self.instruction(format!("sub i64 {remaining}, 1"))
            } else {
                format!("%{p}.pos")
            };
            let slot = self.instruction(format!("getelementptr {llvm}, ptr {data}, i64 {index}"));
            let equal = if item == Type::String {
                self.instruction(format!(
                    "call i1 @nova_search_string(ptr {slot}, %String {needle})"
                ))
            } else {
                let current = self.instruction(format!("load {llvm}, ptr {slot}"));
                let compare = if item.float().is_some() {
                    "fcmp oeq"
                } else {
                    "icmp eq"
                };
                self.instruction(format!("{compare} {llvm} {current}, {needle}"))
            };
            let _ = writeln!(
                self.output,
                "  br i1 {equal}, label %{p}.exit, label %{p}.step
{p}.step:
  %{p}.next = add i64 %{p}.pos, 1
  br label %{p}.check
{p}.exit:"
            );
            if mode == SearchMode::RemoveFirst {
                let Operand::Place(place) = root else {
                    unreachable!()
                };
                // A miss leaves pos at length. The range check then rejects length + 1.
                let start = format!("%{p}.pos");
                let end = self.instruction(format!("add i64 {start}, 1"));
                return (
                    Type::Bool,
                    self.array_remove_range(body, *place, start, end, site),
                );
            }
            let offset = option.map(|_| {
                self.instruction(format!("phi i64 [ 0, %{p}.check ], [ {index}, %{p}.test ]"))
            });
            let found = self.instruction(format!("xor i1 %{p}.end, true"));
            (offset, found)
        };
        if let (Some(enumeration), Some(offset)) = (option, offset) {
            let variant = |index| nova_types::VariantId { enumeration, index };
            let some = self.enum_value(variant(0), vec![(Type::UInt64, offset)]);
            let none = self.enum_value(variant(1), vec![]);
            let result = Type::Enum(enumeration);
            let llvm = ty(result);
            (
                result,
                self.instruction(format!("select i1 {found}, {llvm} {some}, {llvm} {none}")),
            )
        } else {
            (Type::Bool, found)
        }
    }

    fn checked_index(
        &mut self,
        body: &Body,
        array: &Operand,
        index: &Operand,
        source: SourceInfo,
    ) -> (Type, String) {
        if let Operand::Place(place) = array {
            if let Some((element, len)) = self.mir.fixed_array(body.locals[place.0 .0].ty) {
                let index = self.index_as_i64(body, index);
                let invalid = self.instruction(format!("icmp uge i64 {index}, {len}"));
                self.guard(&invalid, 5, source);
                let llvm = ty(element);
                let ptr = self.instruction(format!(
                    "getelementptr {llvm}, ptr %p{}, i64 {index}",
                    place.0 .0
                ));
                return (element, self.instruction(format!("load {llvm}, ptr {ptr}")));
            }
        }
        let (receiver, array) = self.operand(body, array);
        let (ty_, index) = self.array_index_value(body, receiver, &array, index, source);
        let handle = self.instruction(format!("extractvalue {} {array}, 0", ty(receiver)));
        let llvm = ty(ty_);
        let slot = if receiver.span_element().is_some() {
            self.instruction(format!("getelementptr {llvm}, ptr {handle}, i64 {index}"))
        } else {
            self.array_slot(&handle, &index, &llvm)
        };
        let value = self.instruction(format!("load {llvm}, ptr {slot}"));
        (ty_, value)
    }

    fn next(&mut self) -> String {
        let id = self.sequence;
        self.sequence += 1;
        format!("v{id}")
    }
    fn instruction(&mut self, text: impl AsRef<str>) -> String {
        let id = format!("%v{}", self.sequence);
        self.sequence += 1;
        let _ = writeln!(self.output, "  {id} = {}", text.as_ref());
        id
    }
    fn line(&mut self, text: impl AsRef<str>) {
        self.output.push_str("  ");
        self.output.push_str(text.as_ref());
        self.output.push('\n');
    }
    fn source(&mut self, source: SourceInfo) {
        let _ = writeln!(
            self.output,
            "  ; hir {} file {} bytes {}..{} origin {:?}",
            source.hir.0,
            source.span.file().as_u32(),
            source.span.start(),
            source.span.end(),
            source.origin
        );
    }
    fn location(source: SourceInfo) -> String {
        format!(
            "i32 {}, i32 {}, i32 {}",
            source.span.file().as_u32(),
            source.span.start(),
            source.span.end()
        )
    }
    fn operand(&mut self, body: &Body, operand: &Operand) -> (Type, String) {
        match operand {
            Operand::Place(Place(local)) => {
                let type_ = body.locals[local.0].ty;
                let value = self.instruction(format!("load {}, ptr %p{}", ty(type_), local.0));
                (type_, value)
            }
            Operand::Constant(Constant::Integer(value)) => {
                (value.kind().ty(), value.value().to_string())
            }
            Operand::Constant(Constant::Int32(value)) => (Type::Int32, value.to_string()),
            Operand::Constant(Constant::Float(value)) => (
                value.kind().ty(),
                format!(
                    "bitcast (i{} {} to {})",
                    value.kind().bits(),
                    value.bits(),
                    ty(value.kind().ty())
                ),
            ),
            Operand::Constant(Constant::Bool(value)) => (Type::Bool, value.to_string()),
            Operand::Constant(Constant::Char(value)) => (Type::Char, (*value as u32).to_string()),
            Operand::Constant(Constant::Enum(v, fields)) => {
                let fields = fields
                    .iter()
                    .map(|f| self.operand(body, &Operand::Constant(f.clone())))
                    .collect::<Vec<_>>();
                (Type::Enum(v.enumeration), self.enum_value(*v, fields))
            }
            Operand::Constant(Constant::Struct(id, fields) | Constant::Tuple(id, fields)) => {
                let mut value = String::from("zeroinitializer");
                for (index, field) in fields.iter().enumerate() {
                    let (t, v) = self.operand(body, &Operand::Constant(field.clone()));
                    value = self.instruction(format!(
                        "insertvalue {} {value}, {} {v}, {index}",
                        ty(self.mir.aggregate_type(*id)),
                        ty(t)
                    ));
                }
                (self.mir.aggregate_type(*id), value)
            }
            Operand::Constant(Constant::Unit) => (Type::Unit, "zeroinitializer".into()),
            Operand::Constant(Constant::String(text)) => {
                let next = self.strings.len();
                let id = *self.strings.entry(text.clone()).or_insert(next);
                (
                    Type::String,
                    format!("{{ ptr @nova_str_{id}, i64 {}, ptr null }}", text.len()),
                )
            }
        }
    }
    fn enum_value(
        &mut self,
        variant: nova_types::VariantId,
        fields: Vec<(Type, String)>,
    ) -> String {
        let t = ty(Type::Enum(variant.enumeration));
        if fields.is_empty() {
            return self.instruction(format!(
                "insertvalue {t} zeroinitializer, i32 {}, 0",
                variant.index
            ));
        }
        let scratch = format!("%enum.tmp.{}", variant.enumeration.0);
        // Initialize opaque storage before any whole-value Copy. Only active
        // payload fields are ever interpreted with their semantic LLVM types.
        self.line(format!("store {t} zeroinitializer, ptr {scratch}"));
        let tag = self.instruction(format!("getelementptr {t}, ptr {scratch}, i32 0, i32 0"));
        self.line(format!("store i32 {}, ptr {tag}", variant.index));
        let storage = self.instruction(format!("getelementptr {t}, ptr {scratch}, i32 0, i32 1"));
        for (at, (ft, value)) in fields.into_iter().enumerate() {
            let field = self.instruction(format!(
                "getelementptr %nova_variant_{}_{}, ptr {storage}, i32 0, i32 {at}",
                variant.enumeration.0, variant.index
            ));
            self.line(format!("store {} {value}, ptr {field}", ty(ft)));
        }
        self.instruction(format!("load {t}, ptr {scratch}"))
    }
    fn enum_payload(&mut self, value: &str, variant: VariantId, at: usize) -> (Type, String) {
        let enumeration = variant.enumeration;
        let scratch = format!("%enum.tmp.{}", enumeration.0);
        let llvm = ty(Type::Enum(enumeration));
        self.line(format!("store {llvm} {value}, ptr {scratch}"));
        let storage =
            self.instruction(format!("getelementptr {llvm}, ptr {scratch}, i32 0, i32 1"));
        let field = self.instruction(format!(
            "getelementptr %nova_variant_{}_{}, ptr {storage}, i32 0, i32 {at}",
            enumeration.0, variant.index
        ));
        let type_ = self.mir.enums[&enumeration].variants[variant.index].fields[at].ty;
        let value = self.instruction(format!("load {}, ptr {field}", ty(type_)));
        (type_, value)
    }

    fn atomic_bits(&mut self, body: &Body, operand: &Operand) -> String {
        let (kind, value) = self.operand(body, operand);
        if kind.integer().expect("verified atomic integer").bits() == 64 {
            value
        } else {
            self.instruction(format!("zext {} {value} to i64", ty(kind)))
        }
    }

    fn atomic_order(&mut self, body: &Body, operand: &Operand) -> String {
        let (order, value) = self.operand(body, operand);
        self.instruction(format!("extractvalue {} {value}, 0", ty(order)))
    }

    fn atomic_call(
        &mut self,
        body: &Body,
        operation: AtomicOp,
        receiver: &Operand,
        arguments: &[Operand],
        result: nova_types::EnumId,
        scratch: &str,
    ) -> (Type, String) {
        let (Type::Enum(atomic), value) = self.operand(body, receiver) else {
            unreachable!("verified atomic");
        };
        let kind = nova_types::atomic_kind(atomic).expect("verified atomic kind");
        let (_, handle) = self.enum_payload(
            &value,
            VariantId {
                enumeration: atomic,
                index: 0,
            },
            0,
        );
        let (call, invalid, operation_index) = match operation {
            AtomicOp::Load => {
                let order = self.atomic_order(body, &arguments[0]);
                (
                    format!("call i32 @nova_atomic_load(ptr {handle}, i32 {order}, ptr {scratch})"),
                    1,
                    0,
                )
            }
            AtomicOp::Store => {
                let input = self.atomic_bits(body, &arguments[0]);
                let order = self.atomic_order(body, &arguments[1]);
                (
                    format!("call i32 @nova_atomic_store(ptr {handle}, i64 {input}, i32 {order})"),
                    1,
                    1,
                )
            }
            AtomicOp::CompareExchange => {
                let expected = self.atomic_bits(body, &arguments[0]);
                let desired = self.atomic_bits(body, &arguments[1]);
                let success = self.atomic_order(body, &arguments[2]);
                let failure = self.atomic_order(body, &arguments[3]);
                (format!("call i32 @nova_atomic_exchange(ptr {handle}, i64 {expected}, i64 {desired}, i32 {success}, i32 {failure}, ptr {scratch})"), 2, 2)
            }
        };
        if operation != AtomicOp::Store {
            self.line(format!("store i64 0, ptr {scratch}"));
        }
        let status = self.instruction(call);
        let ok = self.instruction(format!("icmp ult i32 {status}, {invalid}"));
        let success = if operation == AtomicOp::Store {
            (Type::Unit, "zeroinitializer".into())
        } else {
            let value = self.instruction(format!("load i64, ptr {scratch}"));
            let integer = kind.ty();
            let value = if kind.bits() == 64 {
                value
            } else {
                self.instruction(format!("trunc i64 {value} to {}", ty(integer)))
            };
            if operation == AtomicOp::CompareExchange {
                let pair = self.mir.enums[&result].variants[0].fields[0].ty;
                let exchanged = self.instruction(format!("icmp eq i32 {status}, 0"));
                let tuple = self.instruction(format!(
                    "insertvalue {} zeroinitializer, i1 {exchanged}, 0",
                    ty(pair)
                ));
                (
                    pair,
                    self.instruction(format!(
                        "insertvalue {} {tuple}, {} {value}, 1",
                        ty(pair),
                        ty(integer)
                    )),
                )
            } else {
                (integer, value)
            }
        };
        let error_type = Type::Enum(nova_types::ATOMIC_ORDER_ERROR);
        let error = self.enum_value(
            VariantId {
                enumeration: nova_types::ATOMIC_ORDER_ERROR,
                index: operation_index,
            },
            vec![],
        );
        self.sum_value(result, &ok, success, Some((error_type, error)))
    }

    fn sum_value(
        &mut self,
        result: nova_types::EnumId,
        ok: &str,
        value: (Type, String),
        alternative: Option<(Type, String)>,
    ) -> (Type, String) {
        let variant = |index| nova_types::VariantId {
            enumeration: result,
            index,
        };
        let success = self.enum_value(variant(0), vec![value]);
        let failure = self.enum_value(variant(1), alternative.into_iter().collect());
        let result = Type::Enum(result);
        let llvm = ty(result);
        (
            result,
            self.instruction(format!(
                "select i1 {ok}, {llvm} {success}, {llvm} {failure}"
            )),
        )
    }

    fn io_result(
        &mut self,
        result: nova_types::EnumId,
        status: &str,
        success: (Type, String),
        operation: usize,
    ) -> (Type, String) {
        let ok = self.instruction(format!("icmp eq i64 {status}, 0"));
        let kind = self.instruction(format!("trunc i64 {status} to i32"));
        let kind = self.instruction(format!("sub i32 {kind}, 1"));
        let kind = self.instruction(format!("select i1 {ok}, i32 0, i32 {kind}"));
        let kind_type = Type::Enum(nova_types::IO_ERROR_KIND);
        let kind = self.instruction(format!(
            "insertvalue {} zeroinitializer, i32 {kind}, 0",
            ty(kind_type)
        ));
        let raw = self.instruction(format!("lshr i64 {status}, 32"));
        let raw = self.instruction(format!("trunc i64 {raw} to i32"));
        let variant = VariantId {
            enumeration: nova_types::IO_ERROR,
            index: operation,
        };
        let error = self.enum_value(variant, vec![(kind_type, kind), (Type::Int32, raw)]);
        self.sum_value(
            result,
            &ok,
            success,
            Some((Type::Enum(variant.enumeration), error)),
        )
    }
    fn empty_error_variant(
        &mut self,
        status: &str,
        enumeration: nova_types::EnumId,
        second_status: u32,
    ) -> (Type, String) {
        let second_variant = self.instruction(format!("icmp eq i32 {status}, {second_status}"));
        let tag = self.instruction(format!("zext i1 {second_variant} to i32"));
        let type_ = Type::Enum(enumeration);
        let value = self.instruction(format!(
            "insertvalue {} zeroinitializer, i32 {tag}, 0",
            ty(type_)
        ));
        (type_, value)
    }
    fn guard(&mut self, condition: &str, reason: i32, source: SourceInfo) {
        let label = self.next();
        self.line(format!(
            "br i1 {condition}, label %panic.{label}, label %ok.{label}"
        ));
        let _ = writeln!(self.output, "panic.{label}:");
        self.line(format!(
            "call void @nova_panic(i32 {reason}, {})",
            Self::location(source)
        ));
        self.line("unreachable");
        let _ = writeln!(self.output, "ok.{label}:");
    }
    /// Exponentiation by squaring. Only square if another exponent bit remains.
    fn power(&mut self, t: Type, left: &str, right: &str, source: SourceInfo) -> String {
        let value_ty = ty(t);
        let float = t.float().is_some();
        let (count_ty, count, negative, one) = if float {
            let low = self.instruction(format!("fcmp oge {value_ty} {right}, -2147483648.0"));
            let high = self.instruction(format!("fcmp olt {value_ty} {right}, 2147483648.0"));
            let valid = self.instruction(format!("and i1 {low}, {high}"));
            let bad = self.instruction(format!("xor i1 {valid}, true"));
            self.guard(&bad, 10, source);
            let n = self.instruction(format!("fptosi {value_ty} {right} to i32"));
            let round = self.instruction(format!("sitofp i32 {n} to {value_ty}"));
            let fractional = self.instruction(format!("fcmp one {value_ty} {round}, {right}"));
            self.guard(&fractional, 10, source);
            let neg = self.instruction(format!("icmp slt i32 {n}, 0"));
            let abs = self.instruction(format!("sub i32 0, {n}"));
            let magnitude = self.instruction(format!("select i1 {neg}, i32 {abs}, i32 {n}"));
            ("i32".to_owned(), magnitude, Some(neg), "1.0")
        } else {
            if t.integer().is_some_and(|k| k.signed()) {
                let neg = self.instruction(format!("icmp slt {value_ty} {right}, 0"));
                self.guard(&neg, 10, source);
            }
            (value_ty.clone(), right.to_string(), None, "1")
        };
        let p = self.next();
        self.line(format!("br label %{p}.start"));
        self.line(format!("{p}.start:"));
        self.line(format!("br label %{p}.loop"));
        self.line(format!("{p}.loop:"));
        let body_start = self.output.len();
        let bit = self.instruction(format!("trunc {count_ty} %{p}.n to i1"));
        let multiplier = self.instruction(format!(
            "select i1 {bit}, {value_ty} %{p}.base, {value_ty} {one}"
        ));
        let multiply = |this: &mut Self, a: &str, b: &str| {
            if float {
                this.float_binary(Symbol::Star, t, a, b)
            } else {
                this.checked("mul", t, a, b, source)
            }
        };
        let result = multiply(self, &format!("%{p}.acc"), &multiplier);
        self.line(format!("%{p}.n.next = lshr {count_ty} %{p}.n, 1"));
        let done = self.instruction(format!("icmp eq {count_ty} %{p}.n.next, 0"));
        self.line(format!("br i1 {done}, label %{p}.exit, label %{p}.square"));
        self.line(format!("{p}.square:"));
        let base = format!("%{p}.base");
        let squared = multiply(self, &base, &base);

        // Emit loop phis once both back-edge SSA names are known.
        let body = self.output.split_off(body_start);
        for (name, kind, initial, next) in [
            ("n", &count_ty, count.as_str(), format!("%{p}.n.next")),
            ("base", &value_ty, left, squared),
            ("acc", &value_ty, one, result.clone()),
        ] {
            self.line(format!(
                "%{p}.{name} = phi {kind} [ {initial}, %{p}.start ], [ {next}, %{p}.latch ]"
            ));
        }
        self.output.push_str(&body);
        self.line(format!("br label %{p}.latch"));
        self.line(format!("{p}.latch:"));
        self.line(format!("br label %{p}.loop"));
        self.line(format!("{p}.exit:"));
        if let Some(negative) = negative {
            let divisor = self.instruction(format!(
                "select i1 {negative}, {value_ty} {result}, {value_ty} 1.0"
            ));
            let reciprocal = self.float_binary(Symbol::Slash, t, "1.0", &divisor);
            self.instruction(format!(
                "select i1 {negative}, {value_ty} {reciprocal}, {value_ty} {result}"
            ))
        } else {
            result
        }
    }
    fn checked(
        &mut self,
        op: &str,
        type_: Type,
        left: &str,
        right: &str,
        source: SourceInfo,
    ) -> String {
        let (value, overflow) = self.overflowing(op, type_, left, right);
        self.guard(&overflow, if type_ == Type::Int32 { 1 } else { 3 }, source);
        value
    }
    fn extremum(&mut self, input: Type, left: &str, right: &str, maximum: bool) -> String {
        let t = ty(input);
        if let Some(kind) = input.integer() {
            let sign = if kind.signed() { "s" } else { "u" };
            let cmp = if maximum { "gt" } else { "lt" };
            let choose = self.instruction(format!("icmp {sign}{cmp} {t} {left}, {right}"));
            self.instruction(format!("select i1 {choose}, {t} {left}, {t} {right}"))
        } else {
            let bits = input.float().expect("validated numeric type").bits();
            let name = if maximum { "maximum" } else { "minimum" };
            self.instruction(format!(
                "call {t} @llvm.{name}.f{bits}({t} {left}, {t} {right})"
            ))
        }
    }
    fn checked_division(&mut self, input: Type, left: &str, right: &str) -> (String, String) {
        let kind = input.integer().expect("validated integer");
        let t = ty(input);
        let zero = self.instruction(format!("icmp eq {t} {right}, 0"));
        let invalid = if kind.signed() {
            let min = self.instruction(format!("icmp eq {t} {left}, {}", kind.min()));
            let minus_one = self.instruction(format!("icmp eq {t} {right}, -1"));
            let overflow = self.instruction(format!("and i1 {min}, {minus_one}"));
            self.instruction(format!("or i1 {zero}, {overflow}"))
        } else {
            zero
        };
        // Select before division so even a discarded quotient is defined in LLVM.
        let divisor = self.instruction(format!("select i1 {invalid}, {t} 1, {t} {right}"));
        let op = if kind.signed() { "sdiv" } else { "udiv" };
        (
            self.instruction(format!("{op} {t} {left}, {divisor}")),
            invalid,
        )
    }
    fn overflowing(&mut self, op: &str, type_: Type, left: &str, right: &str) -> (String, String) {
        let kind = type_.integer().expect("verified integer arithmetic");
        let llvm = ty(type_);
        let sign = if kind.signed() { "s" } else { "u" };
        let pair = self.instruction(format!("call {{ {llvm}, i1 }} @llvm.{sign}{op}.with.overflow.{llvm}({llvm} {left}, {llvm} {right})"));
        let value = self.instruction(format!("extractvalue {{ {llvm}, i1 }} {pair}, 0"));
        let overflow = self.instruction(format!("extractvalue {{ {llvm}, i1 }} {pair}, 1"));
        (value, overflow)
    }
    fn float_in_integer_range(
        &mut self,
        source: Type,
        d: nova_types::IntKind,
        truncated: &str,
    ) -> String {
        let kind = source.float().expect("numeric cast");
        let width = kind.bits();
        let (fraction, bias) = if width == 32 { (23, 127) } else { (52, 1023) };
        let power = |exponent: u32| ((bias + exponent) as u64) << fraction;
        let upper = power(d.bits() - u32::from(d.signed()));
        let lower = if d.signed() {
            upper | (1u64 << (width - 1))
        } else {
            0
        };
        let low = self.instruction(format!(
            "fcmp oge {} {truncated}, bitcast (i{width} {lower} to {})",
            ty(source),
            ty(source)
        ));
        let high = self.instruction(format!(
            "fcmp olt {} {truncated}, bitcast (i{width} {upper} to {})",
            ty(source),
            ty(source)
        ));
        self.instruction(format!("and i1 {low}, {high}"))
    }
    fn exact_convert(&mut self, source: Type, dest: Type, x: &str) -> (String, String) {
        let from = ty(source);
        let to = ty(dest);
        if source == dest {
            return ("true".into(), x.into());
        }
        if let (Some(s), Some(d)) = (source.integer(), dest.integer()) {
            let extend = if s.signed() { "sext" } else { "zext" };
            let wide = self.instruction(format!("{extend} {from} {x} to i128"));
            let low = self.instruction(format!("icmp sge i128 {wide}, {}", d.min()));
            let high = self.instruction(format!("icmp sle i128 {wide}, {}", d.max()));
            let ok = self.instruction(format!("and i1 {low}, {high}"));
            return (ok, self.instruction(format!("trunc i128 {wide} to {to}")));
        }
        if let Some(kind) = source.integer().or_else(|| dest.integer()) {
            let (int, fp) = if source.integer().is_some() {
                (source, dest)
            } else {
                (dest, source)
            };
            let it = ty(int);
            let ft = ty(fp);
            let (to_fp, to_int) = if kind.signed() {
                ("sitofp", "fptosi")
            } else {
                ("uitofp", "fptoui")
            };
            let value = if source == int {
                self.instruction(format!("{to_fp} {it} {x} to {ft}"))
            } else {
                x.to_owned()
            };
            let valid = self.float_in_integer_range(fp, kind, &value);
            // A rounded integer can reach the exclusive upper bound. Never execute
            // fptoi on an out-of-range value, even when the Option will be empty.
            let safe = self.instruction(format!("select i1 {valid}, {ft} {value}, {ft} 0.0"));
            let integer = self.instruction(format!("{to_int} {ft} {safe} to {it}"));
            let (same, result) = if source == int {
                (
                    self.instruction(format!("icmp eq {it} {integer}, {x}")),
                    value,
                )
            } else {
                let back = self.instruction(format!("{to_fp} {it} {integer} to {ft}"));
                (
                    self.instruction(format!("fcmp oeq {ft} {back}, {x}")),
                    integer,
                )
            };
            return (self.instruction(format!("and i1 {valid}, {same}")), result);
        }
        let (ok, result) = if dest == Type::Float64 {
            (
                "true".to_owned(),
                self.instruction(format!("fpext float {x} to double")),
            )
        } else {
            let single = self.instruction(format!("fptrunc double {x} to float"));
            let back = self.instruction(format!("fpext float {single} to double"));
            // NaN is one canonical value in Nova.
            (
                self.instruction(format!("fcmp ueq double {back}, {x}")),
                single,
            )
        };
        (ok, self.canonical_float(dest, result))
    }
    fn checked_cast(
        &mut self,
        source: Type,
        dest: Type,
        value: String,
        location: SourceInfo,
    ) -> String {
        if source == dest {
            return value;
        }
        if let (Some(s), Some(d)) = (source.integer(), dest.integer()) {
            // i128 is backend scratch space, never a Nova semantic type.
            let op = if s.signed() { "sext" } else { "zext" };
            let wide = self.instruction(format!("{op} {} {value} to i128", ty(source)));
            let low = self.instruction(format!("icmp slt i128 {wide}, {}", d.min()));
            let high = self.instruction(format!("icmp sgt i128 {wide}, {}", d.max()));
            let invalid = self.instruction(format!("or i1 {low}, {high}"));
            self.guard(&invalid, 4, location);
            return self.instruction(format!("trunc i128 {wide} to {}", ty(dest)));
        }
        if let Some(s) = source.integer() {
            let op = if s.signed() { "sitofp" } else { "uitofp" };
            let result = self.instruction(format!("{op} {} {value} to {}", ty(source), ty(dest)));
            return self.canonical_float(dest, result);
        }
        if let Some(d) = dest.integer() {
            let width = source.float().expect("numeric cast").bits();
            let truncated = self.instruction(format!(
                "call {} @llvm.trunc.f{width}({} {value})",
                ty(source),
                ty(source)
            ));
            let valid = self.float_in_integer_range(source, d, &truncated);
            let invalid = self.instruction(format!("xor i1 {valid}, true"));
            // Ordered comparisons reject NaN. fptoi only exists on the valid edge.
            self.guard(&invalid, 4, location);
            let op = if d.signed() { "fptosi" } else { "fptoui" };
            return self.instruction(format!("{op} {} {truncated} to {}", ty(source), ty(dest)));
        }
        let op = if dest == Type::Float64 {
            "fpext"
        } else {
            "fptrunc"
        };
        let result = self.instruction(format!("{op} {} {value} to {}", ty(source), ty(dest)));
        if dest == Type::Float32 {
            let bits = self.instruction(format!("bitcast double {value} to i64"));
            let exponent = self.instruction(format!("and i64 {bits}, 9218868437227405312"));
            let finite = self.instruction(format!("icmp ne i64 {exponent}, 9218868437227405312"));
            let bits = self.instruction(format!("bitcast float {result} to i32"));
            let absolute = self.instruction(format!("and i32 {bits}, 2147483647"));
            let infinite = self.instruction(format!("icmp eq i32 {absolute}, 2139095040"));
            let invalid = self.instruction(format!("and i1 {finite}, {infinite}"));
            self.guard(&invalid, 4, location);
        }
        self.canonical_float(dest, result)
    }
    fn math_bits(&mut self, t: Type, value: &str) -> String {
        let width = t.float().expect("verified float").bits();
        let bits = self.instruction(format!("bitcast {} {value} to i{width}", ty(t)));
        if width == 32 {
            self.instruction(format!("zext i32 {bits} to i64"))
        } else {
            bits
        }
    }
    fn canonical_float(&mut self, type_: Type, value: String) -> String {
        let kind = type_.float().expect("float operation");
        let nan = self.instruction(format!("fcmp uno {} {value}, {value}", ty(type_)));
        self.instruction(format!(
            "select i1 {nan}, {} bitcast (i{} {} to {}), {} {value}",
            ty(type_),
            kind.bits(),
            kind.nan_bits(),
            ty(type_),
            ty(type_)
        ))
    }
    fn float_binary(&mut self, op: Symbol, type_: Type, left: &str, right: &str) -> String {
        let arithmetic = match op {
            Symbol::Plus => Some("fadd"),
            Symbol::Minus => Some("fsub"),
            Symbol::Star => Some("fmul"),
            Symbol::Slash => Some("fdiv"),
            _ => None,
        };
        if let Some(op) = arithmetic {
            let value = self.instruction(format!("{op} {} {left}, {right}", ty(type_)));
            self.canonical_float(type_, value)
        } else {
            let predicate = match op {
                Symbol::EqualEqual => "oeq",
                Symbol::BangEqual => "une",
                Symbol::Less => "olt",
                Symbol::LessEqual => "ole",
                Symbol::Greater => "ogt",
                Symbol::GreaterEqual => "oge",
                _ => unreachable!("verified float operator"),
            };
            self.instruction(format!("fcmp {predicate} {} {left}, {right}", ty(type_)))
        }
    }
    fn body(&mut self, body: &Body) {
        let signature = &self.mir.callees[body.callee.0];
        let parameters = signature
            .parameters
            .iter()
            .enumerate()
            .map(|(id, &type_)| {
                if signature.change_parameters.contains(&id) {
                    format!("ptr %arg{id}")
                } else if indirect_argument(type_) {
                    format!("ptr readonly %arg{id}")
                } else {
                    format!("{} %arg{id}", ty(type_))
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let parameters = if signature.return_type.aggregate().is_some() {
            if parameters.is_empty() {
                "ptr %out".into()
            } else {
                format!("ptr %out, {parameters}")
            }
        } else {
            parameters
        };
        let _ = writeln!(
            self.output,
            "define internal fastcc {} @nova_fn_{}({parameters}) {{\nentry:",
            return_ty(signature.return_type),
            body.callee.0
        );
        // Preserve the ordinary function-pointer ABI. Direct assertion calls
        // enter the second body and carry their original source through fail().
        let assertion = self.mir.is_assertion(body.callee);
        if assertion {
            let id = body.callee.0;
            let site = Self::location(body.source);
            let _=writeln!(self.output,"  call fastcc void @nova_assert_{id}({parameters}, ptr null, i64 0, {site})\n  ret void\n}}\ndefine internal fastcc void @nova_assert_{id}({parameters}, ptr %caller_file, i64 %caller_len, i32 %caller_id, i32 %caller_start, i32 %caller_end) {{\nentry:");
        }
        let caller_span = "i32 %caller_id, i32 %caller_start, i32 %caller_end";
        // Scratch storage is shared per used Enum schema, never allocated in a loop.
        let mut used = std::collections::BTreeSet::new();
        let mut pending = body
            .locals
            .iter()
            .map(|l| l.ty)
            .chain(signature.parameters.iter().copied())
            .chain([signature.return_type])
            .filter_map(Type::aggregate)
            .collect::<Vec<_>>();
        for block in &body.blocks {
            if let Some(Terminator {
                kind: TerminatorKind::Call { callee, .. },
                ..
            }) = &block.terminator
            {
                pending.extend(
                    self.mir
                        .call_signature(callee)
                        .expect("validated signature")
                        .parameters
                        .iter()
                        .copied()
                        .filter_map(Type::aggregate),
                );
            }
        }
        while let Some(id) = pending.pop() {
            if !used.insert(id) {
                continue;
            }
            pending.extend(
                self.mir.structs[&id]
                    .fields
                    .iter()
                    .filter_map(|f| f.ty.aggregate()),
            );
        }
        for id in used {
            if self.mir.enums.contains_key(&nova_types::EnumId(id.0)) {
                self.line(format!("%enum.tmp.{} = alloca %nova_enum_{}", id.0, id.0));
            }
        }
        let change_references = body.change_references();
        let change_parameters = signature
            .change_parameters
            .iter()
            .map(|&index| (body.parameters[index], index))
            .collect::<std::collections::BTreeMap<_, _>>();
        // All allocas are hoisted so a future cyclic CFG does not grow the stack.
        for (id, local) in body.locals.iter().enumerate() {
            if let Some(index) = change_parameters.get(&LocalId(id)) {
                self.line(format!("%p{id} = getelementptr i8, ptr %arg{index}, i64 0"));
                continue;
            }
            if change_references.contains(&LocalId(id)) {
                self.line(format!("%p{id} = alloca ptr"));
                continue;
            }
            self.line(format!("%p{id} = alloca {}", ty(local.ty)));
            if self.mir.needs_drop(local.ty) {
                self.line(format!(
                    "store {} zeroinitializer, ptr %p{id}",
                    ty(local.ty)
                ));
            }
        }
        for (bb, block) in body.blocks.iter().enumerate() {
            if let Some(Terminator {
                kind:
                    TerminatorKind::Call {
                        callee, arguments, ..
                    },
                ..
            }) = &block.terminator
            {
                for (index, _) in arguments.iter().enumerate() {
                    let signature = self
                        .mir
                        .call_signature(callee)
                        .expect("validated signature");
                    let t = signature.parameters[index];
                    if indirect_argument(t) && !signature.change_parameters.contains(&index) {
                        self.line(format!("%call.{bb}.{index} = alloca {}", ty(t)));
                    }
                }
            }
        }
        // nova_concat copies all borrowed parts before the next statement,
        // so only simultaneously formatted integers need separate storage.
        let mut digit_slots = 0;
        for (bb, block) in body.blocks.iter().enumerate() {
            for (s, statement) in block.statements.iter().enumerate() {
                let payload = match &statement.kind {
                    StatementKind::Assign(_, Rvalue::SharedNew(payload, _)) => Some(*payload),
                    StatementKind::Assign(_, Rvalue::MutexNew(_, mutex)) => {
                        self.mir.lock_payload(*mutex)
                    }
                    _ => None,
                };
                if let Some(payload) = payload {
                    let payload = self
                        .mir
                        .shared_payload(payload)
                        .expect("verified shared payload");
                    self.line(format!("%shared.{bb}.{s} = alloca {}", ty(payload)));
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(_, Rvalue::AtomicNew(..) | Rvalue::Atomic(..))
                ) {
                    self.line(format!("%atomic.{bb}.{s} = alloca i64"));
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(_, Rvalue::ThreadSpawn(..))
                ) {
                    self.line(format!("%spawn.error.{bb}.{s} = alloca i32"));
                }
                if let StatementKind::Assign(Place(dest), Rvalue::CollectionFold { option, .. }) =
                    &statement.kind
                {
                    let acc =
                        option.map_or(body.locals[dest.0].ty, |e| self.mir.sums[&e].arguments[0]);
                    self.line(format!("%fold.{bb}.{s} = alloca {}", ty(acc)));
                    if acc.aggregate().is_some() {
                        self.line(format!("%fold.next.{bb}.{s} = alloca {}", ty(acc)));
                    }
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(_, Rvalue::ForEach(..))
                ) {
                    self.line(format!("%visit.cursor.{bb}.{s} = alloca i64"));
                    for part in ["key", "value"] {
                        self.line(format!("%visit.{part}.{bb}.{s} = alloca ptr"));
                    }
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(_, Rvalue::CollectionSearch(_, _, SearchMode::Binary, _))
                ) {
                    // The largest search key is a string handle. Allocate once in the entry block.
                    self.line(format!("%key.{bb}.{s} = alloca %String, align 8"));
                }
                if let StatementKind::Assign(_, Rvalue::MapUpdate(Place(local), _, item, _)) =
                    &statement.kind
                {
                    let Type::Map(k, v) = body.locals[local.0].ty else {
                        unreachable!()
                    };
                    let (key, value) = self.mir.map_types(k, v).expect("verified map");
                    self.line(format!("%map.key.{bb}.{s} = alloca {}", ty(key)));
                    self.line(format!("%map.old.{bb}.{s} = alloca {}", ty(value)));
                    if item.is_some() {
                        self.line(format!("%map.value.{bb}.{s} = alloca {}", ty(value)));
                    }
                }
                if let StatementKind::Assign(
                    _,
                    Rvalue::Interpolate(parts) | Rvalue::FormattedInterpolate(parts, _),
                ) = &statement.kind
                {
                    self.line(format!(
                        "%parts.{bb}.{s} = alloca [{} x %String]",
                        parts.len()
                    ));
                    if let StatementKind::Assign(_, Rvalue::FormattedInterpolate(_, widths)) =
                        &statement.kind
                    {
                        let needed = widths.iter().filter(|&&width| width != 0).count();
                        while digit_slots < needed {
                            self.line(format!("%digits.{digit_slots} = alloca [64 x i8]"));
                            digit_slots += 1;
                        }
                    }
                    for part in 0..parts.len() {
                        self.line(format!("%part.{bb}.{s}.{part} = getelementptr [{} x %String], ptr %parts.{bb}.{s}, i32 0, i32 {part}",parts.len()));
                    }
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(
                        _,
                        Rvalue::StringReplace(..)
                            | Rvalue::IntegerFormat(..)
                            | Rvalue::StringFormat(..)
                            | Rvalue::BuilderText(_)
                            | Rvalue::StringJoin(..)
                            | Rvalue::StringPad(..)
                            | Rvalue::StringRepeat(..)
                            | Rvalue::StringTransform(..)
                            | Rvalue::StringSliceScalars(..)
                            | Rvalue::StringSliceBytes(..)
                            | Rvalue::StringFromUtf8(..)
                            | Rvalue::EnvironmentGet(..)
                    )
                ) {
                    self.line(format!("%utf8.{bb}.{s} = alloca %String"));
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(
                        _,
                        Rvalue::StringSplit(..)
                            | Rvalue::StringToUtf8(..)
                            | Rvalue::StringChars(..)
                    )
                ) {
                    self.line(format!("%chars.{bb}.{s} = alloca %Array"));
                }
                if let StatementKind::Assign(_, Rvalue::StringSplitOnce(_, _, option)) =
                    &statement.kind
                {
                    let pair = ty(self.mir.sums[option].arguments[0]);
                    self.line(format!("%split.{bb}.{s} = alloca {pair}"));
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(_, Rvalue::IntegerParse(..) | Rvalue::FloatParse(..))
                ) {
                    self.line(format!("%integer.parse.{bb}.{s} = alloca i64"));
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(_, Rvalue::FileOpen(..))
                ) {
                    self.line(format!("%file.open.{bb}.{s} = alloca ptr"));
                } else if let StatementKind::Assign(_, Rvalue::FilePath(_, _, _, result)) =
                    &statement.kind
                {
                    if self.mir.sums[result].arguments[0] != Type::Unit {
                        self.line(format!(
                            "%file.path.{bb}.{s} = alloca {}",
                            ty(self.mir.sums[result].arguments[0])
                        ));
                    }
                }
                if matches!(
                    statement.kind,
                    StatementKind::Assign(
                        _,
                        Rvalue::FileCursor(..)
                            | Rvalue::FileRead(..)
                            | Rvalue::FileWrite(..)
                            | Rvalue::Stream(_, Some(_), _)
                    )
                ) {
                    self.line(format!("%io.count.{bb}.{s} = alloca i64"));
                } else if let StatementKind::Assign(_, Rvalue::Stream(op, None, _)) =
                    &statement.kind
                {
                    if op.text_mode().is_some() {
                        self.line(format!(
                            "%io.text.{bb}.{s} = alloca {}",
                            ty(op.value_type())
                        ));
                    }
                }
            }
        }
        let transferred = self
            .mir
            .owned_argument_transfers(signature.signature())
            .collect::<std::collections::BTreeSet<_>>();
        for (id, parameter) in body.parameters.iter().enumerate() {
            if signature.change_parameters.contains(&id) {
                continue;
            }
            if indirect_argument(signature.parameters[id]) {
                let t = ty(signature.parameters[id]);
                let v = self.instruction(format!("load {t}, ptr %arg{id}"));
                if self.mir.needs_drop(signature.parameters[id]) && !transferred.contains(&id) {
                    self.retain_owner(signature.parameters[id], &v);
                }
                self.line(format!("store {t} {v}, ptr %p{}", parameter.0));
                if !transferred.contains(&id) {
                    self.mark_read_snapshot(signature.parameters[id], parameter.0);
                }
                continue;
            }
            if self.mir.needs_drop(signature.parameters[id]) && !transferred.contains(&id) {
                self.retain_owner(signature.parameters[id], &format!("%arg{id}"));
            }
            self.line(format!(
                "store {} %arg{id}, ptr %p{}",
                ty(signature.parameters[id]),
                parameter.0
            ));
            if !transferred.contains(&id) {
                self.mark_read_snapshot(signature.parameters[id], parameter.0);
            }
        }
        self.line(format!("br label %bb{}", body.entry.0));
        for (bb, block) in body.blocks.iter().enumerate() {
            let _ = writeln!(self.output, "bb{bb}:");
            for (s, statement) in block.statements.iter().enumerate() {
                self.source(statement.source);
                let StatementKind::Assign(Place(destination), rvalue) = &statement.kind;
                let result = match rvalue {
                    Rvalue::Enum(v, fields) => {
                        let fields = fields
                            .iter()
                            .map(|field| {
                                let loaded = self.operand(body, field);
                                if self.mir.needs_drop(loaded.0) {
                                    self.clear_owner(loaded.0, field);
                                }
                                loaded
                            })
                            .collect::<Vec<_>>();
                        Some((Type::Enum(v.enumeration), self.enum_value(*v, fields)))
                    }
                    Rvalue::EnumPayload(receiver, v, at) => {
                        let (_, value) = self.operand(body, receiver);
                        Some(self.enum_payload(&value, *v, *at))
                    }
                    Rvalue::TakePayload(root, path) => {
                        self.take_payload(*root, path, *destination, body.locals[destination.0].ty);
                        None
                    }
                    Rvalue::Aggregate(id, fields) if self.mir.structs[id].class => Some((
                        Type::Struct(*id),
                        self.class_value(body, *id, fields, statement.source),
                    )),
                    Rvalue::Aggregate(id, fields) => {
                        let mut v = String::from("zeroinitializer");
                        for (index, field) in fields.iter().enumerate() {
                            let (t, f) = self.operand(body, field);
                            if self.mir.needs_drop(t) {
                                self.clear_owner(t, field);
                            }
                            v = self.instruction(format!(
                                "insertvalue {} {v}, {} {f}, {index}",
                                ty(self.mir.aggregate_type(*id)),
                                ty(t)
                            ));
                        }
                        if self.mir.destructor(*id).is_some() {
                            v = self.instruction(format!(
                                "insertvalue {} {v}, i1 true, {}",
                                ty(self.mir.aggregate_type(*id)),
                                fields.len()
                            ));
                        }
                        Some((self.mir.aggregate_type(*id), v))
                    }
                    Rvalue::Project(receiver, field)
                        if self.mir.structs[&field.structure].class =>
                    {
                        let (t, handle) = self.operand(body, receiver);
                        let object =
                            self.instruction(format!("extractvalue {} {handle}, 0", ty(t)));
                        let slot = self.instruction(format!(
                            "getelementptr %nova_object_{}, ptr {object}, i32 0, i32 {}",
                            field.structure.0, field.index
                        ));
                        let ft = self.mir.structs[&field.structure].fields[field.index].ty;
                        Some((ft, self.instruction(format!("load {}, ptr {slot}", ty(ft)))))
                    }
                    Rvalue::Project(receiver, field) => {
                        let (t, v) = self.operand(body, receiver);
                        let v = self.instruction(format!(
                            "extractvalue {} {v}, {}",
                            ty(t),
                            field.index
                        ));
                        Some((self.mir.structs[&field.structure].fields[field.index].ty, v))
                    }
                    Rvalue::Update(receiver, path, value) => {
                        let (t, root) = self.operand(body, receiver);
                        let (ft, v) = self.operand(body, value);
                        let indices = path
                            .iter()
                            .map(|f| f.index.to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        let result = self.instruction(format!(
                            "insertvalue {} {root}, {} {v}, {indices}",
                            ty(t),
                            ty(ft)
                        ));
                        Some((t, result))
                    }
                    Rvalue::ExactConvert(input, dest, result) => {
                        let (source, x) = self.operand(body, input);
                        let (ok, value) = self.exact_convert(source, *dest, &x);
                        Some(self.sum_value(*result, &ok, (*dest, value), None))
                    }
                    Rvalue::CheckedCast(value, dest) => {
                        let (source, value) = self.operand(body, value);
                        Some((
                            *dest,
                            self.checked_cast(source, *dest, value, statement.source),
                        ))
                    }
                    Rvalue::NumericConvert(value, dest) => {
                        let (source, value) = self.operand(body, value);
                        let result = if source == *dest {
                            value
                        } else {
                            let op = if source.float().is_some() {
                                "fpext"
                            } else if source.integer().expect("numeric conversion").signed() {
                                "sitofp"
                            } else {
                                "uitofp"
                            };
                            let value = self.instruction(format!(
                                "{op} {} {value} to {}",
                                ty(source),
                                ty(*dest)
                            ));
                            self.canonical_float(*dest, value)
                        };
                        Some((*dest, result))
                    }
                    Rvalue::Widen(value, dest) => {
                        let (source, value) = self.operand(body, value);
                        let result = if source == *dest {
                            value
                        } else {
                            let op = if source.integer().expect("verified widening").signed() {
                                "sext"
                            } else {
                                "zext"
                            };
                            self.instruction(format!(
                                "{op} {} {value} to {}",
                                ty(source),
                                ty(*dest)
                            ))
                        };
                        Some((*dest, result))
                    }
                    Rvalue::CollectionPairs(..) | Rvalue::CollectionMap(..) => {
                        Some(self.collection_transform(body, rvalue, statement.source))
                    }
                    Rvalue::CollectionFold { .. } => {
                        Some(self.collection_fold(body, rvalue, &format!("{bb}.{s}")))
                    }
                    Rvalue::CollectionPredicate(collection, callback, mode) => {
                        Some(self.collection_predicate(
                            body,
                            collection,
                            callback,
                            *mode,
                            statement.source,
                        ))
                    }
                    Rvalue::ArrayRetain(root, predicate) => {
                        self.array_retain(body, *root, predicate, statement.source);
                        Some((Type::Unit, "zeroinitializer".into()))
                    }
                    Rvalue::ForEach(collection, callback, fields) => {
                        let (receiver, handle) = self.operand(body, collection);
                        let (_, function) = self.operand(body, callback);
                        let id = format!("{bb}.{s}");
                        self.line(format!("store i64 0, ptr %visit.cursor.{id}"));
                        self.line(format!("br label %visit.next.{id}"));
                        let _ = writeln!(self.output, "visit.next.{id}:");
                        let (found, index) = if matches!(receiver, Type::Map(..)) {
                            let status=self.instruction(format!("call i32 @nova_map_next(ptr {handle}, ptr %visit.cursor.{id}, ptr %visit.key.{id}, ptr %visit.value.{id})"));
                            (self.instruction(format!("icmp ne i32 {status}, 0")), None)
                        } else {
                            let len = self
                                .instruction(format!("extractvalue {} {handle}, 1", ty(receiver)));
                            let index =
                                self.instruction(format!("load i64, ptr %visit.cursor.{id}"));
                            (
                                self.instruction(format!("icmp ult i64 {index}, {len}")),
                                Some(index),
                            )
                        };
                        self.line(format!(
                            "br i1 {found}, label %visit.entry.{id}, label %visit.done.{id}"
                        ));
                        let _ = writeln!(self.output, "visit.entry.{id}:");
                        let (key, value, slot) = match receiver {
                            Type::Map(k, v) => {
                                let (key, value) = self.mir.map_types(k, v).expect("verified map");
                                let ptr =
                                    self.instruction(format!("load ptr, ptr %visit.key.{id}"));
                                let slot =
                                    self.instruction(format!("load ptr, ptr %visit.value.{id}"));
                                (self.visitor_argument(key, ptr), value, slot)
                            }
                            Type::Array(v) | Type::Span(v) | Type::ReadOnlySpan(v) => {
                                let index = index.expect("indexed receiver");
                                let value = self.mir.array_element(v).expect("verified element");
                                let base = self.instruction(format!(
                                    "extractvalue {} {handle}, 0",
                                    ty(receiver)
                                ));
                                let slot = if matches!(receiver, Type::Array(_)) {
                                    self.array_slot(&base, &index, &ty(value))
                                } else {
                                    self.instruction(format!(
                                        "getelementptr {}, ptr {base}, i64 {index}",
                                        ty(value)
                                    ))
                                };
                                let next = self.instruction(format!("add i64 {index}, 1"));
                                self.line(format!("store i64 {next}, ptr %visit.cursor.{id}"));
                                (format!("i64 {index}"), value, slot)
                            }
                            _ => unreachable!(),
                        };
                        let value = self.visitor_argument(value, slot);
                        let mut arguments = Vec::with_capacity(fields.len() + 2);
                        for &field in fields {
                            let ptr = format!("%p{}", field.0);
                            arguments.push(if change_parameters.contains_key(&field) {
                                format!("ptr {ptr}")
                            } else {
                                self.visitor_argument(body.locals[field.0].ty, ptr)
                            });
                        }
                        arguments.extend([key, value]);
                        self.line(format!(
                            "call fastcc void {function}({})",
                            arguments.join(", ")
                        ));
                        self.line(format!("br label %visit.next.{id}"));
                        let _ = writeln!(self.output, "visit.done.{id}:");
                        Some((Type::Unit, "zeroinitializer".into()))
                    }
                    Rvalue::CollectionSearch(op, needle, mode, option) => {
                        let scratch =
                            (*mode == SearchMode::Binary).then(|| format!("%key.{bb}.{s}"));
                        Some(self.collection_search(
                            body,
                            op,
                            needle,
                            *mode,
                            *option,
                            (scratch, statement.source),
                        ))
                    }
                    Rvalue::CollectionIsEmpty(op) => {
                        let (receiver, x) = self.operand(body, op);
                        let len = if matches!(receiver, Type::Map(..)) {
                            self.instruction(format!("call i64 @nova_map_length(ptr {x})"))
                        } else {
                            self.instruction(format!("extractvalue {} {x}, 1", ty(receiver)))
                        };
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp eq i64 {len}, 0")),
                        ))
                    }
                    Rvalue::MapLength(op) => {
                        let (_, map) = self.operand(body, op);
                        Some((
                            Type::UInt64,
                            self.instruction(format!("call i64 @nova_map_length(ptr {map})")),
                        ))
                    }
                    Rvalue::MapUpdate(root, key, item, option) => {
                        let (Type::Map(k, v), map) = self.operand(body, &Operand::Place(*root))
                        else {
                            unreachable!()
                        };
                        let (kt, vt) = self.mir.map_types(k, v).expect("verified map");
                        let (_, input) = self.operand(body, key);
                        let llvm = ty(vt);
                        self.line(format!("store {} {input}, ptr %map.key.{bb}.{s}", ty(kt)));
                        self.line(format!(
                            "store {llvm} zeroinitializer, ptr %map.old.{bb}.{s}"
                        ));
                        let status = if let Some(item) = item {
                            let (_, value) = self.operand(body, item);
                            self.line(format!("store {llvm} {value}, ptr %map.value.{bb}.{s}"));
                            if self.mir.needs_drop(kt) {
                                self.clear_owner(kt, key);
                            }
                            if self.mir.needs_drop(vt) {
                                self.clear_owner(vt, item);
                            }
                            self.instruction(format!("call i32 @nova_map_insert(ptr {map}, ptr %map.key.{bb}.{s}, ptr %map.value.{bb}.{s}, ptr %map.old.{bb}.{s})"))
                        } else {
                            self.instruction(format!("call i32 @nova_map_remove(ptr {map}, ptr %map.key.{bb}.{s}, ptr %map.old.{bb}.{s})"))
                        };
                        let found = self.instruction(format!("icmp ne i32 {status}, 0"));
                        let old = self.instruction(format!("load {llvm}, ptr %map.old.{bb}.{s}"));
                        Some(self.sum_value(*option, &found, (vt, old), None))
                    }
                    Rvalue::MapNew(k, v) => {
                        let (key, value) = self.mir.map_types(*k, *v).expect("verified map");
                        let suffix = match key {
                            Type::Struct(id) => format!("struct_{}", id.0),
                            Type::Bool => "bool".to_owned(),
                            Type::String => "string".to_owned(),
                            _ => ty(key),
                        };
                        let size = |t| {
                            format!(
                                "i64 ptrtoint (ptr getelementptr ({}, ptr null, i64 1) to i64)",
                                ty(t)
                            )
                        };
                        let release = |t| {
                            if self.mir.needs_drop(t) {
                                self.owner_function(t, "release")
                            } else {
                                "null".into()
                            }
                        };
                        let handle=self.instruction(format!("call ptr @nova_map_new({}, {}, ptr @nova_map_hash_{suffix}, ptr @nova_map_equal_{suffix}, ptr {}, ptr {}, {})",size(key),size(value),release(key),release(value),Self::location(statement.source)));
                        Some((Type::Map(*k, *v), handle))
                    }
                    Rvalue::Array(element, elements) => Some((
                        Type::Array(*element),
                        self.array_value(body, *element, elements, statement.source),
                    )),
                    Rvalue::CheckedIndex(array, index) => {
                        Some(self.checked_index(body, array, index, statement.source))
                    }
                    Rvalue::ArrayUpdate(receiver, index, value) => {
                        self.update_indexed_place(
                            body,
                            *receiver,
                            &[PlaceProjection::Index(index.clone(), statement.source)],
                            value,
                        );
                        None
                    }
                    Rvalue::ArrayUpdatePath(receiver, indices, value) => {
                        let path = indices
                            .iter()
                            .cloned()
                            .map(|(index, source)| PlaceProjection::Index(index, source))
                            .collect::<Vec<_>>();
                        self.update_indexed_place(body, *receiver, &path, value);
                        None
                    }
                    Rvalue::UpdatePlace(receiver, path, value) => {
                        self.update_indexed_place(body, *receiver, path, value);
                        None
                    }
                    Rvalue::BorrowChange(receiver, path) => {
                        let (_, pointer) = self.mutable_place_address(body, *receiver, path);
                        self.line(format!("store ptr {pointer}, ptr %p{}", destination.0));
                        None
                    }
                    Rvalue::BorrowString(owner, element) => {
                        let (_, string) = self.operand(body, &Operand::Place(*owner));
                        let data = self.instruction(format!("extractvalue %String {string}, 0"));
                        let length = self.instruction(format!("extractvalue %String {string}, 1"));
                        Some((
                            Type::ReadOnlySpan(*element),
                            self.span_value(&data, &length),
                        ))
                    }
                    Rvalue::BorrowGuard(owner, element, mutable) => {
                        let (Type::Enum(guard), value) =
                            self.operand(body, &Operand::Place(*owner))
                        else {
                            unreachable!("verified guard view");
                        };
                        let (_, owner) = self.enum_payload(
                            &value,
                            VariantId {
                                enumeration: guard,
                                index: 0,
                            },
                            0,
                        );
                        let data = self
                            .instruction(format!("call ptr @nova_mutex_guard_data(ptr {owner})"));
                        let view = if *mutable {
                            Type::Span(*element)
                        } else {
                            Type::ReadOnlySpan(*element)
                        };
                        Some((view, self.span_value(&data, "1")))
                    }
                    Rvalue::BorrowArray(owner) | Rvalue::BorrowArrayMut(owner)
                        if self.mir.fixed_array(body.locals[owner.0 .0].ty).is_some() =>
                    {
                        let (_, _, data, length) = self.collection_storage(body, *owner);
                        Some((
                            body.locals[destination.0].ty,
                            self.span_value(&data, &length),
                        ))
                    }
                    Rvalue::BorrowArray(owner) | Rvalue::BorrowArrayMut(owner) => {
                        let (Type::Array(element), array) =
                            self.operand(body, &Operand::Place(*owner))
                        else {
                            unreachable!("verified borrow owner")
                        };
                        let length = self.instruction(format!("extractvalue %Array {array}, 1"));
                        let (type_, handle) = if matches!(rvalue, Rvalue::BorrowArrayMut(_)) {
                            let element_type = self
                                .mir
                                .array_element(element)
                                .expect("verified span element");
                            let capacity =
                                self.instruction(format!("extractvalue %Array {array}, 2"));
                            let handle = self.array_write_handle(
                                &array,
                                &length,
                                (&capacity, &capacity),
                                element_type,
                                false,
                                statement.source,
                            );
                            let updated = self.instruction(format!(
                                "insertvalue %Array {array}, ptr {handle}, 0"
                            ));
                            self.line(format!("store %Array {updated}, ptr %p{}", owner.0 .0));
                            (Type::Span(element), handle)
                        } else {
                            let handle =
                                self.instruction(format!("extractvalue %Array {array}, 0"));
                            (Type::ReadOnlySpan(element), handle)
                        };
                        let data =
                            self.instruction(format!("call ptr @nova_array_data(ptr {handle})"));
                        Some((type_, self.span_value(&data, &length)))
                    }
                    Rvalue::WriteSpan(span, index, value) => {
                        let (receiver, span) = self.operand(body, &Operand::Place(*span));
                        let (element, index) =
                            self.array_index_value(body, receiver, &span, index, statement.source);
                        let (_, value) = self.operand(body, value);
                        let data = self.instruction(format!("extractvalue %Span {span}, 0"));
                        let llvm = ty(element);
                        let slot = self
                            .instruction(format!("getelementptr {llvm}, ptr {data}, i64 {index}"));
                        self.line(format!("store {llvm} {value}, ptr {slot}"));
                        None
                    }
                    Rvalue::SpanGet(span, index, option) => {
                        let (receiver, span) = self.operand(body, span);
                        let len = self.instruction(format!("extractvalue %Span {span}, 1"));
                        let index = match index {
                            SpanIndex::Find { predicate, reverse } => self
                                .find_span_index(body, receiver, &span, &len, predicate, *reverse),
                            SpanIndex::At(i) => self.index_as_i64(body, i),
                            // Empty spans wrap to u64::MAX and fail the unsigned bounds check.
                            SpanIndex::Last => self.instruction(format!("sub i64 {len}, 1")),
                        };
                        let valid = self.instruction(format!("icmp ult i64 {index}, {len}"));
                        let offset =
                            self.instruction(format!("select i1 {valid}, i64 {index}, i64 0"));
                        let data = self.instruction(format!("extractvalue %Span {span}, 0"));
                        let element = self
                            .mir
                            .array_element(receiver.span_element().expect("verified span"))
                            .expect("verified element");
                        let base = self.instruction(format!(
                            "getelementptr {}, ptr {data}, i64 {offset}",
                            ty(element)
                        ));
                        let value = self.span_value(&base, "1");
                        let view = self.mir.sums[option].arguments[0];
                        Some(self.sum_value(*option, &valid, (view, value), None))
                    }
                    Rvalue::SpanAt(span, index, mutable) => {
                        let (receiver, span) = self.operand(body, span);
                        let (element, index) =
                            self.array_index_value(body, receiver, &span, index, statement.source);
                        let data = self.instruction(format!("extractvalue %Span {span}, 0"));
                        let base = self.instruction(format!(
                            "getelementptr {}, ptr {data}, i64 {index}",
                            ty(element)
                        ));
                        let element_id = receiver.span_element().expect("verified span");
                        let type_ = if *mutable {
                            Type::Span(element_id)
                        } else {
                            Type::ReadOnlySpan(element_id)
                        };
                        Some((type_, self.span_value(&base, "1")))
                    }
                    Rvalue::SpanSplit(span, index, pair) => {
                        Some(self.span_split(body, span, index, *pair, statement.source))
                    }
                    Rvalue::SpanIter(source) => {
                        let (view, span) = self.operand(body, source);
                        Some((
                            Type::ReadOnlySpan(view.span_element().expect("verified view")),
                            span,
                        ))
                    }
                    Rvalue::SpanWindow(span, count, kind) => {
                        Some(self.span_window(body, span, count, kind))
                    }
                    Rvalue::SpanSlice(span, start, end) => {
                        Some(self.span_slice(body, span, start, end, statement.source))
                    }
                    Rvalue::ForeignCall(site, operands) => {
                        let function = self.mir.foreign_call(*site).expect("validated C call");
                        let signature = self
                            .target
                            .c_signature(
                                &function.value_parameters().collect::<Vec<_>>(),
                                function.result,
                            )
                            .expect("validated C signature");
                        let mut values = operands.iter().zip(signature.parameters);
                        let args = (0..function.parameters.len())
                            .map(|index| {
                                if let Some(callback) = function.callbacks.get(&index) {
                                    let symbol =
                                        callback.symbol.as_deref().expect("validated C export");
                                    return format!("ptr @{symbol}");
                                }
                                let (op, scalar) = values.next().expect("validated C argument");
                                let (_, value) = self.operand(body, op);
                                format!("{} {value}", c_parameter(scalar))
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        let call = format!(
                            "call {} @{}({args})",
                            c_result(signature.result),
                            function.symbol
                        );
                        if function.result == Type::Unit {
                            self.line(call);
                            Some((Type::Unit, "zeroinitializer".into()))
                        } else {
                            let result = self.instruction(call);
                            Some((function.result, result))
                        }
                    }
                    Rvalue::SharedNew(payload, operand) => {
                        let value = self.allocate_payload(
                            body,
                            operand,
                            &format!("%shared.{bb}.{s}"),
                            statement.source,
                            "nova_shared_new",
                        );
                        Some((Type::Shared(*payload), value))
                    }
                    Rvalue::MutexNew(input, mutex) => {
                        let handle = self.allocate_payload(
                            body,
                            input,
                            &format!("%shared.{bb}.{s}"),
                            statement.source,
                            "nova_mutex_new",
                        );
                        let storage = self
                            .mir
                            .lock_storage(*mutex)
                            .expect("verified mutex storage");
                        let variant = VariantId {
                            enumeration: *mutex,
                            index: 0,
                        };
                        Some((
                            Type::Enum(*mutex),
                            self.enum_value(variant, vec![(storage, handle)]),
                        ))
                    }
                    Rvalue::MutexLock(receiver, result) => {
                        let (Type::Enum(mutex), value) = self.operand(body, receiver) else {
                            unreachable!("verified mutex receiver");
                        };
                        let (_, handle) = self.enum_payload(
                            &value,
                            VariantId {
                                enumeration: mutex,
                                index: 0,
                            },
                            0,
                        );
                        let guard = self.instruction(format!(
                            "call ptr @nova_mutex_lock(ptr {handle}, {})",
                            Self::location(statement.source)
                        ));
                        let ok = self.instruction(format!("icmp ne ptr {guard}, null"));
                        let kind = self.mir.sums[result].arguments[0];
                        let Type::Enum(guard_id) = kind else {
                            unreachable!("verified lock result");
                        };
                        let storage = self
                            .mir
                            .lock_storage(guard_id)
                            .expect("verified guard storage");
                        let guard = self.enum_value(
                            VariantId {
                                enumeration: guard_id,
                                index: 0,
                            },
                            vec![(storage, guard)],
                        );
                        let error = self.enum_value(
                            VariantId {
                                enumeration: nova_types::MUTEX_ERROR,
                                index: 0,
                            },
                            vec![],
                        );
                        Some(self.sum_value(
                            *result,
                            &ok,
                            (kind, guard),
                            Some((Type::Enum(nova_types::MUTEX_ERROR), error)),
                        ))
                    }
                    Rvalue::AtomicNew(operand, atomic) => {
                        let scratch = format!("%atomic.{bb}.{s}");
                        let value = self.atomic_bits(body, operand);
                        self.line(format!("store i64 {value}, ptr {scratch}"));
                        let handle = self.instruction(format!(
                            "call ptr @nova_shared_new(ptr {scratch}, i64 8, i64 8, ptr null, {})",
                            Self::location(statement.source)
                        ));
                        let storage = self
                            .mir
                            .atomic_storage(*atomic)
                            .expect("verified atomic storage");
                        let variant = VariantId {
                            enumeration: *atomic,
                            index: 0,
                        };
                        Some((
                            Type::Enum(*atomic),
                            self.enum_value(variant, vec![(storage, handle)]),
                        ))
                    }
                    Rvalue::Atomic(operation, receiver, arguments, result) => {
                        Some(self.atomic_call(
                            body,
                            *operation,
                            receiver,
                            arguments,
                            *result,
                            &format!("%atomic.{bb}.{s}"),
                        ))
                    }
                    Rvalue::ThreadSpawn(entry, environment, result) => {
                        let (storage, pointer) = self.operand(body, environment);
                        self.clear_owner(storage, environment);
                        let error_slot = format!("%spawn.error.{bb}.{s}");
                        self.line(format!("store i32 0, ptr {error_slot}"));
                        let handle = self.instruction(format!(
                            "call ptr @nova_thread_spawn(ptr @nova_worker_{}, ptr {pointer}, ptr {error_slot}, {})",
                            entry.0, Self::location(statement.source)
                        ));
                        let ok = self.instruction(format!("icmp ne ptr {handle}, null"));
                        let raw = self.instruction(format!("load i32, ptr {error_slot}"));
                        let variant = VariantId {
                            enumeration: nova_types::THREAD_HANDLE,
                            index: 0,
                        };
                        let storage = self
                            .mir
                            .thread_handle_storage()
                            .expect("verified thread handle");
                        let handle = self.enum_value(variant, vec![(storage, handle)]);
                        let error = VariantId {
                            enumeration: nova_types::THREAD_ERROR,
                            index: 0,
                        };
                        let error = self.enum_value(error, vec![(Type::Int32, raw)]);
                        Some(self.sum_value(
                            *result,
                            &ok,
                            (Type::Enum(variant.enumeration), handle),
                            Some((Type::Enum(nova_types::THREAD_ERROR), error)),
                        ))
                    }
                    Rvalue::ThreadJoin(handle, result) => {
                        let (handle_type, value) = self.operand(body, handle);
                        self.clear_owner(handle_type, handle);
                        let (_, pointer) = self.enum_payload(
                            &value,
                            VariantId {
                                enumeration: nova_types::THREAD_HANDLE,
                                index: 0,
                            },
                            0,
                        );
                        let status =
                            self.instruction(format!("call i32 @nova_thread_join(ptr {pointer})"));
                        let ok = self.instruction(format!("icmp eq i32 {status}, 0"));
                        let error = self.enum_value(
                            VariantId {
                                enumeration: nova_types::THREAD_ERROR,
                                index: 1,
                            },
                            vec![],
                        );
                        Some(self.sum_value(
                            *result,
                            &ok,
                            (Type::Unit, "zeroinitializer".into()),
                            Some((Type::Enum(nova_types::THREAD_ERROR), error)),
                        ))
                    }
                    Rvalue::IntegerChecked(op, left, right, _)
                    | Rvalue::IntegerSaturating(op, left, right)
                    | Rvalue::IntegerWrapping(op, left, right) => {
                        let (input, left) = self.operand(body, left);
                        let (_, right) = self.operand(body, right);
                        let instruction = match op {
                            Symbol::Plus => "add",
                            Symbol::Minus => "sub",
                            Symbol::Star => "mul",
                            Symbol::Slash => "div",
                            _ => unreachable!("validated integer method"),
                        };
                        if let Rvalue::IntegerChecked(_, _, _, option) = rvalue {
                            let (value, overflow) = if *op == Symbol::Slash {
                                self.checked_division(input, &left, &right)
                            } else {
                                self.overflowing(instruction, input, &left, &right)
                            };
                            let variant = |index| nova_types::VariantId {
                                enumeration: *option,
                                index,
                            };
                            let some = self.enum_value(variant(0), vec![(input, value)]);
                            let none = self.enum_value(variant(1), vec![]);
                            let result = Type::Enum(*option);
                            let llvm = ty(result);
                            Some((
                                result,
                                self.instruction(format!(
                                    "select i1 {overflow}, {llvm} {none}, {llvm} {some}"
                                )),
                            ))
                        } else if matches!(rvalue, Rvalue::IntegerSaturating(..)) {
                            let (value, overflow) =
                                self.overflowing(instruction, input, &left, &right);
                            let kind = input.integer().expect("validated integer");
                            let t = ty(input);
                            let bound = if kind.signed() {
                                // On overflow, add/sub follow the left sign. Products use both signs.
                                let sign = if *op == Symbol::Star {
                                    self.instruction(format!("xor {t} {left}, {right}"))
                                } else {
                                    left
                                };
                                let negative = self.instruction(format!("icmp slt {t} {sign}, 0"));
                                self.instruction(format!(
                                    "select i1 {negative}, {t} {}, {t} {}",
                                    kind.min(),
                                    kind.max()
                                ))
                            } else if *op == Symbol::Minus {
                                "0".into()
                            } else {
                                kind.max().to_string()
                            };
                            Some((
                                input,
                                self.instruction(format!(
                                    "select i1 {overflow}, {t} {bound}, {t} {value}"
                                )),
                            ))
                        } else {
                            // Plain LLVM arithmetic has modulo semantics without nsw/nuw.
                            Some((
                                input,
                                self.instruction(format!(
                                    "{instruction} {} {left}, {right}",
                                    ty(input)
                                )),
                            ))
                        }
                    }
                    Rvalue::IntegerAbs(op) => {
                        let (input, x) = self.operand(body, op);
                        let kind = input.integer().expect("validated integer");
                        let t = ty(input);
                        let magnitude = if kind.signed() {
                            let negative = self.instruction(format!("icmp slt {t} {x}, 0"));
                            // Modular negation keeps MIN's bit pattern as the unsigned magnitude.
                            let neg = self.instruction(format!("sub {t} 0, {x}"));
                            self.instruction(format!("select i1 {negative}, {t} {neg}, {t} {x}"))
                        } else {
                            x
                        };
                        Some((kind.unsigned().ty(), magnitude))
                    }
                    Rvalue::Extremum { left, right, .. } | Rvalue::Clamp(left, right, _) => {
                        let (input, x) = self.operand(body, left);
                        let (_, a) = self.operand(body, right);
                        let result = match rvalue {
                            Rvalue::Extremum { maximum, .. } => {
                                self.extremum(input, &x, &a, *maximum)
                            }
                            Rvalue::Clamp(_, _, end) => {
                                let (_, b) = self.operand(body, end);
                                // The two endpoints define a closed interval in either order.
                                let low = self.extremum(input, &a, &b, false);
                                let high = self.extremum(input, &a, &b, true);
                                let bounded = self.extremum(input, &x, &low, true);
                                self.extremum(input, &bounded, &high, false)
                            }
                            _ => unreachable!(),
                        };
                        let result = if input.float().is_some() {
                            self.canonical_float(input, result)
                        } else {
                            result
                        };
                        Some((input, result))
                    }
                    Rvalue::Sign(op) => {
                        let (input, x) = self.operand(body, op);
                        let t = ty(input);
                        let result = if let Some(kind) = input.integer() {
                            let nonzero = self.instruction(format!("icmp ne {t} {x}, 0"));
                            let unit = self.instruction(format!("zext i1 {nonzero} to {t}"));
                            if kind.signed() {
                                let negative = self.instruction(format!("icmp slt {t} {x}, 0"));
                                self.instruction(format!(
                                    "select i1 {negative}, {t} -1, {t} {unit}"
                                ))
                            } else {
                                unit
                            }
                        } else {
                            // Ordered comparisons leave both signed zeros and NaN in the fallback.
                            let positive = self.instruction(format!("fcmp ogt {t} {x}, 0.0"));
                            let negative = self.instruction(format!("fcmp olt {t} {x}, 0.0"));
                            let partial =
                                self.instruction(format!("select i1 {positive}, {t} 1.0, {t} {x}"));
                            let result = self.instruction(format!(
                                "select i1 {negative}, {t} -1.0, {t} {partial}"
                            ));
                            self.canonical_float(input, result)
                        };
                        Some((input, result))
                    }
                    Rvalue::BitCount(op, mode) => {
                        use nova_types::BitCount;
                        let (input, x) = self.operand(body, op);
                        let t = ty(input);
                        let count = match mode {
                            BitCount::Ones | BitCount::Zeros => {
                                let bits = if matches!(mode, BitCount::Zeros) {
                                    self.instruction(format!("xor {t} {x}, -1"))
                                } else {
                                    x
                                };
                                self.instruction(format!("call {t} @llvm.ctpop.{t}({t} {bits})"))
                            }
                            BitCount::LeadingZeros | BitCount::TrailingZeros => {
                                let name = if matches!(mode, BitCount::LeadingZeros) {
                                    "ctlz"
                                } else {
                                    "cttz"
                                };
                                // false makes the count for zero equal to the operand width.
                                self.instruction(format!(
                                    "call {t} @llvm.{name}.{t}({t} {x}, i1 false)"
                                ))
                            }
                        };
                        let result = if t == "i64" {
                            count
                        } else {
                            self.instruction(format!("zext {t} {count} to i64"))
                        };
                        Some((Type::UInt64, result))
                    }
                    Rvalue::SwapBytes(op) => {
                        let (input, x) = self.operand(body, op);
                        let t = ty(input);
                        let result = if t == "i8" {
                            x
                        } else {
                            self.instruction(format!("call {t} @llvm.bswap.{t}({t} {x})"))
                        };
                        Some((input, result))
                    }
                    Rvalue::Rotate {
                        value,
                        amount,
                        left,
                    } => {
                        let (input, x) = self.operand(body, value);
                        let (_, n) = self.operand(body, amount);
                        let t = ty(input);
                        // Funnel shifts reduce modulo the power-of-two width, so low bits suffice.
                        let n = if t == "i64" {
                            n
                        } else {
                            self.instruction(format!("trunc i64 {n} to {t}"))
                        };
                        let name = if *left { "fshl" } else { "fshr" };
                        Some((
                            input,
                            self.instruction(format!(
                                "call {t} @llvm.{name}.{t}({t} {x}, {t} {x}, {t} {n})"
                            )),
                        ))
                    }
                    Rvalue::FloatMath(left, right, op) => {
                        let (input, x) = self.operand(body, left);
                        let width = input.float().expect("verified float").bits();
                        let x = self.math_bits(input, &x);
                        let y = if let Some(other) = right {
                            let (_, y) = self.operand(body, other);
                            self.math_bits(input, &y)
                        } else {
                            "0".into()
                        };
                        let bits = self.instruction(format!(
                            "call i64 @nova_float_math(i32 {}, i32 {width}, i64 {x}, i64 {y})",
                            *op as u32
                        ));
                        let bits = if width == 32 {
                            self.instruction(format!("trunc i64 {bits} to i32"))
                        } else {
                            bits
                        };
                        let value =
                            self.instruction(format!("bitcast i{width} {bits} to {}", ty(input)));
                        Some((input, self.canonical_float(input, value)))
                    }
                    Rvalue::FloatRound(op, mode) => {
                        use nova_types::FloatRounding;
                        let (input, x) = self.operand(body, op);
                        let bits = input.float().expect("validated float method").bits();
                        let t = ty(input);
                        let name = match mode {
                            FloatRounding::Floor => "floor",
                            FloatRounding::Ceil => "ceil",
                            FloatRounding::Round => "round",
                            FloatRounding::Trunc | FloatRounding::Fract => "trunc",
                        };
                        let rounded =
                            self.instruction(format!("call {t} @llvm.{name}.f{bits}({t} {x})"));
                        let result = if matches!(mode, FloatRounding::Fract) {
                            self.instruction(format!("fsub {t} {x}, {rounded}"))
                        } else {
                            rounded
                        };
                        Some((input, self.canonical_float(input, result)))
                    }
                    Rvalue::FloatIsFinite(op)
                    | Rvalue::FloatIsNan(op)
                    | Rvalue::FloatIsInfinite(op)
                    | Rvalue::FloatAbs(op) => {
                        let (input, x) = self.operand(body, op);
                        let bits = input.float().expect("validated float method").bits();
                        let raw = self.instruction(format!("bitcast {} {x} to i{bits}", ty(input)));
                        let mask = (1u64 << (bits - 1)) - 1;
                        let magnitude = self.instruction(format!("and i{bits} {raw}, {mask}"));
                        if matches!(rvalue, Rvalue::FloatAbs(_)) {
                            Some((
                                input,
                                self.instruction(format!(
                                    "bitcast i{bits} {magnitude} to {}",
                                    ty(input)
                                )),
                            ))
                        } else {
                            let infinity = if bits == 32 {
                                u64::from(f32::INFINITY.to_bits())
                            } else {
                                f64::INFINITY.to_bits()
                            };
                            let test = if matches!(rvalue, Rvalue::FloatIsFinite(_)) {
                                "ult"
                            } else if matches!(rvalue, Rvalue::FloatIsNan(_)) {
                                "ugt"
                            } else {
                                "eq"
                            };
                            Some((
                                Type::Bool,
                                self.instruction(format!(
                                    "icmp {test} i{bits} {magnitude}, {infinity}"
                                )),
                            ))
                        }
                    }
                    Rvalue::CharIsAscii(op) => {
                        let (_, x) = self.operand(body, op);
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp ult i32 {x}, 128")),
                        ))
                    }
                    Rvalue::SumIsVariant(op, variant) => {
                        let (input, value) = self.operand(body, op);
                        let tag =
                            self.instruction(format!("extractvalue {} {value}, 0", ty(input)));
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp eq i32 {tag}, {}", variant.index)),
                        ))
                    }
                    Rvalue::StringIsValidUtf8(bytes) => {
                        let (_, array) = self.operand(body, bytes);
                        let handle = self.instruction(format!("extractvalue %Array {array}, 0"));
                        let len = self.instruction(format!("extractvalue %Array {array}, 1"));
                        let valid = self.instruction(format!(
                            "call i32 @nova_string_is_valid_utf8(ptr {handle}, i64 {len}, {})",
                            Self::location(statement.source)
                        ));
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp ne i32 {valid}, 0")),
                        ))
                    }
                    Rvalue::StringToUtf8(op, element)
                    | Rvalue::StringSplit(op, _, element)
                    | Rvalue::StringChars(op, element) => {
                        let (_, string) = self.operand(body, op);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let out = format!("%chars.{bb}.{s}");
                        if let Rvalue::StringSplit(_, separator, _) = rvalue {
                            let (sep, size) = if let Some(operand) = separator {
                                let (_, value) = self.operand(body, operand);
                                (
                                    self.instruction(format!("extractvalue %String {value}, 0")),
                                    self.instruction(format!("extractvalue %String {value}, 1")),
                                )
                            } else {
                                ("null".to_owned(), "0".to_owned())
                            };
                            self.line(format!(
                                "call void @nova_string_split(ptr {out}, ptr {ptr}, i64 {len}, ptr {sep}, i64 {size}, i32 {}, {})",
                                u32::from(separator.is_none()), Self::location(statement.source)
                            ));
                        } else {
                            let function = if matches!(rvalue, Rvalue::StringToUtf8(..)) {
                                "nova_string_to_utf8"
                            } else {
                                "nova_string_chars"
                            };
                            self.line(format!(
                                "call void @{function}(ptr {out}, ptr {ptr}, i64 {len}, {})",
                                Self::location(statement.source)
                            ));
                        }
                        Some((
                            Type::Array(*element),
                            self.instruction(format!("load %Array, ptr {out}")),
                        ))
                    }
                    Rvalue::StringCount(text, pattern)
                    | Rvalue::StringSplitOnce(text, pattern, _)
                    | Rvalue::StringIndex(text, pattern, ..)
                    | Rvalue::StringSearch(text, pattern, _) => {
                        let (_, text) = self.operand(body, text);
                        let (_, pattern) = self.operand(body, pattern);
                        let ptr = self.instruction(format!("extractvalue %String {text}, 0"));
                        let len = self.instruction(format!("extractvalue %String {text}, 1"));
                        let needle = self.instruction(format!("extractvalue %String {pattern}, 0"));
                        let size = self.instruction(format!("extractvalue %String {pattern}, 1"));
                        if let Rvalue::StringSplitOnce(_, _, option) = rvalue {
                            let pair = self.mir.sums[option].arguments[0];
                            let layout = ty(pair);
                            let out = format!("%split.{bb}.{s}");
                            self.line(format!("store {layout} zeroinitializer, ptr {out}"));
                            let right = self.instruction(format!(
                                "getelementptr {layout}, ptr {out}, i32 0, i32 1"
                            ));
                            let status=self.instruction(format!(
 "call i32 @nova_string_split_once(ptr {out}, ptr {right}, ptr {ptr}, i64 {len}, ptr {needle}, i64 {size}, {})",
 Self::location(statement.source)
 ));
                            let found = self.instruction(format!("icmp ne i32 {status}, 0"));
                            let value = self.instruction(format!("load {layout}, ptr {out}"));
                            let variant = |index| nova_types::VariantId {
                                enumeration: *option,
                                index,
                            };
                            let some = self.enum_value(variant(0), vec![(pair, value)]);
                            let none = self.enum_value(variant(1), vec![]);
                            let result = Type::Enum(*option);
                            let llvm = ty(result);
                            Some((
                                result,
                                self.instruction(format!(
                                    "select i1 {found}, {llvm} {some}, {llvm} {none}"
                                )),
                            ))
                        } else if let Rvalue::StringSearch(_, _, kind) = rvalue {
                            let found=self.instruction(format!("call i32 @nova_string_search(ptr {ptr}, i64 {len}, ptr {needle}, i64 {size}, i32 {}, {})",*kind as u32,Self::location(statement.source)));
                            Some((
                                Type::Bool,
                                self.instruction(format!("icmp ne i32 {found}, 0")),
                            ))
                        } else {
                            let operation = match rvalue {
                                Rvalue::StringIndex(_, _, last, _) => u32::from(*last),
                                _ => 2,
                            };
                            let index=self.instruction(format!("call i64 @nova_string_match(ptr {ptr}, i64 {len}, ptr {needle}, i64 {size}, i32 {operation}, {})",Self::location(statement.source)));
                            if let Rvalue::StringIndex(_, _, _, option) = rvalue {
                                let found = self.instruction(format!("icmp ne i64 {index}, -1"));
                                let value = self
                                    .instruction(format!("select i1 {found}, i64 {index}, i64 0"));
                                let variant = |index| nova_types::VariantId {
                                    enumeration: *option,
                                    index,
                                };
                                let some = self.enum_value(variant(0), vec![(Type::UInt64, value)]);
                                let none = self.enum_value(variant(1), vec![]);
                                let result = Type::Enum(*option);
                                let llvm = ty(result);
                                Some((
                                    result,
                                    self.instruction(format!(
                                        "select i1 {found}, {llvm} {some}, {llvm} {none}"
                                    )),
                                ))
                            } else {
                                Some((Type::UInt64, index))
                            }
                        }
                    }
                    Rvalue::StringFormat(template, fields, result) => {
                        let (_, string) = self.operand(body, template);
                        let (_, array) = self.operand(body, fields);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let handle = self.instruction(format!("extractvalue %Array {array}, 0"));
                        let count = self.instruction(format!("extractvalue %Array {array}, 1"));
                        let out = format!("%utf8.{bb}.{s}");
                        self.line(format!("store %String zeroinitializer, ptr {out}"));
                        let offset=self.instruction(format!(
                            "call i64 @nova_string_format(ptr {out}, ptr {ptr}, i64 {len}, ptr {handle}, i64 {count}, {})",
                            Self::location(statement.source)
                        ));
                        let ok = self.instruction(format!("icmp eq i64 {offset}, -1"));
                        let value = self.instruction(format!("load %String, ptr {out}"));
                        Some(self.sum_value(
                            *result,
                            &ok,
                            (Type::String, value),
                            Some((Type::UInt64, offset)),
                        ))
                    }
                    Rvalue::StringJoin(op, _)
                    | Rvalue::StringPad(op, ..)
                    | Rvalue::StringRepeat(op, _)
                    | Rvalue::StringReplace(op, ..)
                    | Rvalue::StringTransform(op, _) => {
                        let (_, string) = self.operand(body, op);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let out = format!("%utf8.{bb}.{s}");
                        let location = Self::location(statement.source);
                        match rvalue {
                            Rvalue::StringJoin(_, fields) => {
                                let (_, array) = self.operand(body, fields);
                                let handle =
                                    self.instruction(format!("extractvalue %Array {array}, 0"));
                                let count =
                                    self.instruction(format!("extractvalue %Array {array}, 1"));
                                self.line(format!(
                                    "call void @nova_string_join(ptr {out}, ptr {ptr}, i64 {len}, ptr {handle}, i64 {count}, {location})"
                                ));
                            }
                            Rvalue::StringPad(_, width, fill, left) => {
                                let (_, width) = self.operand(body, width);
                                let (_, fill) = self.operand(body, fill);
                                self.line(format!(
                                    "call void @nova_string_pad(ptr {out}, ptr {ptr}, i64 {len}, i64 {width}, i32 {fill}, i32 {}, {location})",
                                    u32::from(*left)
                                ));
                            }
                            Rvalue::StringRepeat(_, count) => {
                                let (_, count) = self.operand(body, count);
                                self.line(format!(
                                    "call void @nova_string_repeat(ptr {out}, ptr {ptr}, i64 {len}, i64 {count}, {location})"
                                ));
                            }
                            Rvalue::StringReplace(_, pattern, replacement, first) => {
                                let (_, pattern) = self.operand(body, pattern);
                                let (_, replacement) = self.operand(body, replacement);
                                let needle =
                                    self.instruction(format!("extractvalue %String {pattern}, 0"));
                                let size =
                                    self.instruction(format!("extractvalue %String {pattern}, 1"));
                                let sub = self
                                    .instruction(format!("extractvalue %String {replacement}, 0"));
                                let sublen = self
                                    .instruction(format!("extractvalue %String {replacement}, 1"));
                                self.line(format!(
                                    "call void @nova_string_replace(ptr {out}, ptr {ptr}, i64 {len}, ptr {needle}, i64 {size}, ptr {sub}, i64 {sublen}, i32 {}, {location})",
                                    u32::from(*first)
                                ));
                            }
                            Rvalue::StringTransform(_, kind) => {
                                self.line(format!(
                                    "call void @nova_string_transform(ptr {out}, ptr {ptr}, i64 {len}, i32 {}, {location})",
                                    *kind as u32
                                ));
                            }
                            _ => unreachable!(),
                        }
                        Some((
                            Type::String,
                            self.instruction(format!("load %String, ptr {out}")),
                        ))
                    }
                    Rvalue::StringIsBlank(op) => {
                        let (_, string) = self.operand(body, op);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let blank = self.instruction(format!(
                            "call i32 @nova_string_is_blank(ptr {ptr}, i64 {len}, {})",
                            Self::location(statement.source)
                        ));
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp ne i32 {blank}, 0")),
                        ))
                    }
                    Rvalue::StringByteLength(op) | Rvalue::StringIsEmpty(op) => {
                        let (_, string) = self.operand(body, op);
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        if matches!(rvalue, Rvalue::StringByteLength(_)) {
                            Some((Type::UInt64, len))
                        } else {
                            Some((
                                Type::Bool,
                                self.instruction(format!("icmp eq i64 {len}, 0")),
                            ))
                        }
                    }
                    Rvalue::StringScalarLength(op) | Rvalue::StringGraphemeLength(op) => {
                        let (_, string) = self.operand(body, op);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let clusters = u32::from(matches!(rvalue, Rvalue::StringGraphemeLength(_)));
                        Some((Type::UInt64, self.instruction(format!("call i64 @nova_string_count(ptr {ptr}, i64 {len}, i32 {clusters}, {})", Self::location(statement.source)))))
                    }
                    Rvalue::StringScalarAt(op, index, option) => {
                        let (_, string) = self.operand(body, op);
                        let (_, index) = self.operand(body, index);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let scalar = self.instruction(format!("call i32 @nova_string_scalar_at(ptr {ptr}, i64 {len}, i64 {index}, {})", Self::location(statement.source)));
                        let found = self.instruction(format!("icmp ne i32 {scalar}, -1"));
                        let value =
                            self.instruction(format!("select i1 {found}, i32 {scalar}, i32 0"));
                        let variant = |index| nova_types::VariantId {
                            enumeration: *option,
                            index,
                        };
                        let some = self.enum_value(variant(0), vec![(Type::Char, value)]);
                        let none = self.enum_value(variant(1), vec![]);
                        let result = Type::Enum(*option);
                        let llvm = ty(result);
                        Some((
                            result,
                            self.instruction(format!(
                                "select i1 {found}, {llvm} {some}, {llvm} {none}"
                            )),
                        ))
                    }
                    Rvalue::StringSliceScalars(op, first, last, result, _)
                    | Rvalue::StringSliceBytes(op, first, last, result) => {
                        let (_, string) = self.operand(body, op);
                        let (_, first) = self.operand(body, first);
                        let (_, last) = self.operand(body, last);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let out = format!("%utf8.{bb}.{s}");
                        self.line(format!("store %String zeroinitializer, ptr {out}"));
                        let location = Self::location(statement.source);
                        let status = if let Rvalue::StringSliceScalars(_, _, _, _, by_count) =
                            rvalue
                        {
                            self.instruction(format!(
                                "call i32 @nova_string_slice_scalars(ptr {out}, ptr {ptr}, i64 {len}, i64 {first}, i64 {last}, i32 {}, {location})",
                                u32::from(*by_count)
                            ))
                        } else {
                            self.instruction(format!(
                                "call i32 @nova_string_slice_bytes(ptr {out}, ptr {ptr}, i64 {len}, i64 {first}, i64 {last}, {location})"
                            ))
                        };
                        let ok = self.instruction(format!("icmp eq i32 {status}, 0"));
                        let error =
                            self.empty_error_variant(&status, nova_types::BOUNDARY_ERROR, 2);
                        let string = self.instruction(format!("load %String, ptr {out}"));
                        Some(self.sum_value(*result, &ok, (Type::String, string), Some(error)))
                    }
                    Rvalue::StringFromUtf8(bytes, result) => {
                        let (array_type, array) = self.operand(body, bytes);
                        let handle = self.instruction(format!("extractvalue %Array {array}, 0"));
                        let len = self.instruction(format!("extractvalue %Array {array}, 1"));
                        let out = format!("%utf8.{bb}.{s}");
                        self.line(format!("store %String zeroinitializer, ptr {out}"));
                        let offset = self.instruction(format!(
                            "call i64 @nova_string_from_utf8(ptr {out}, ptr {handle}, i64 {len}, {})",
                            Self::location(statement.source)
                        ));
                        let ok = self.instruction(format!("icmp eq i64 {offset}, -1"));
                        let consumed =
                            self.instruction(format!("select i1 {ok}, ptr {handle}, ptr null"));
                        self.line(format!("call void @nova_array_release(ptr {consumed})"));
                        let recovered = self.instruction(format!(
                            "select i1 {ok}, %Array zeroinitializer, %Array {array}"
                        ));
                        self.clear_owner(array_type, bytes);
                        let error = self.enum_value(
                            nova_types::VariantId {
                                enumeration: nova_types::UTF8_ERROR,
                                index: 0,
                            },
                            vec![(Type::UInt64, offset), (array_type, recovered)],
                        );
                        let string = self.instruction(format!("load %String, ptr {out}"));
                        Some(self.sum_value(
                            *result,
                            &ok,
                            (Type::String, string),
                            Some((Type::Enum(nova_types::UTF8_ERROR), error)),
                        ))
                    }
                    Rvalue::IntegerFormat(input, base, result) => {
                        let (t, x) = self.operand(body, input);
                        let (_, radix) = self.operand(body, base);
                        let kind = t.integer().expect("validated integer");
                        let bits = if kind.bits() == 64 {
                            x
                        } else {
                            let extend = if kind.signed() { "sext" } else { "zext" };
                            self.instruction(format!("{extend} {} {x} to i64", ty(t)))
                        };
                        let out = format!("%utf8.{bb}.{s}");
                        self.line(format!("store %String zeroinitializer, ptr {out}"));
                        let status=self.instruction(format!("call i32 @nova_integer_format_radix(ptr {out}, i64 {bits}, i32 {}, i64 {radix}, {})",u32::from(kind.signed()),Self::location(statement.source)));
                        let ok = self.instruction(format!("icmp eq i32 {status}, 0"));
                        let value = self.instruction(format!("load %String, ptr {out}"));
                        Some(self.sum_value(*result, &ok, (Type::String, value), None))
                    }
                    Rvalue::FloatParse(text, kind, result) => {
                        let (_, string) = self.operand(body, text);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let out = format!("%integer.parse.{bb}.{s}");
                        self.line(format!("store i64 0, ptr {out}"));
                        let width = kind.bits();
                        let status=self.instruction(format!("call i32 @nova_float_parse(ptr {out}, ptr {ptr}, i64 {len}, i32 {width}, {})",Self::location(statement.source)));
                        let ok = self.instruction(format!("icmp eq i32 {status}, 0"));
                        let raw = self.instruction(format!("load i64, ptr {out}"));
                        let bits = if width == 32 {
                            self.instruction(format!("trunc i64 {raw} to i32"))
                        } else {
                            raw
                        };
                        let value = self
                            .instruction(format!("bitcast i{width} {bits} to {}", ty(kind.ty())));
                        let value = self.canonical_float(kind.ty(), value);
                        let error = self.empty_error_variant(&status, nova_types::PARSE_ERROR, 2);
                        Some(self.sum_value(*result, &ok, (kind.ty(), value), Some(error)))
                    }
                    Rvalue::IntegerParse(text, base, kind, result) => {
                        let (_, string) = self.operand(body, text);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let out = format!("%integer.parse.{bb}.{s}");
                        self.line(format!("store i64 0, ptr {out}"));
                        let (suffix, extra) = if let Some(base) = base {
                            let (_, radix) = self.operand(body, base);
                            ("_radix", format!(", i64 {radix}"))
                        } else {
                            ("", String::new())
                        };
                        let status = self.instruction(format!(
                            "call i32 @nova_integer_parse{suffix}(ptr {out}, ptr {ptr}, i64 {len}, i64 {}, i64 {}{extra}, {})",
                            kind.max(), kind.min().unsigned_abs(), Self::location(statement.source)
                        ));
                        let ok = self.instruction(format!("icmp eq i32 {status}, 0"));
                        let bits = self.instruction(format!("load i64, ptr {out}"));
                        let value = if kind.bits() == 64 {
                            bits
                        } else {
                            self.instruction(format!("trunc i64 {bits} to {}", ty(kind.ty())))
                        };
                        let error = self.empty_error_variant(&status, nova_types::PARSE_ERROR, 2);
                        Some(self.sum_value(*result, &ok, (kind.ty(), value), Some(error)))
                    }
                    Rvalue::EnvironmentGet(name, result) => {
                        let (_, name) = self.operand(body, name);
                        let ptr = self.instruction(format!("extractvalue %String {name}, 0"));
                        let len = self.instruction(format!("extractvalue %String {name}, 1"));
                        let out = format!("%utf8.{bb}.{s}");
                        self.line(format!("store %String zeroinitializer, ptr {out}"));
                        let status = self.instruction(format!(
                            "call i32 @nova_environment_get(ptr {out}, ptr {ptr}, i64 {len}, {})",
                            Self::location(statement.source)
                        ));
                        let present = self.instruction(format!("icmp eq i32 {status}, 0"));
                        let ok = self.instruction(format!("icmp ult i32 {status}, 2"));
                        let Type::Enum(option) = self.mir.sums[result].arguments[0] else {
                            unreachable!("verified environment lookup result");
                        };
                        let string = self.instruction(format!("load %String, ptr {out}"));
                        let value = self.sum_value(option, &present, (Type::String, string), None);
                        let error = self.empty_error_variant(&status, nova_types::ENV_ERROR, 3);
                        Some(self.sum_value(*result, &ok, value, Some(error)))
                    }
                    Rvalue::DurationFrom(unit, arg) => {
                        let (_, value) = self.operand(body, arg);
                        let nanos = if *unit == nova_types::DurationUnit::Nanos {
                            value
                        } else {
                            self.checked(
                                "mul",
                                Type::UInt64,
                                &value,
                                &(*unit as u64).to_string(),
                                statement.source,
                            )
                        };
                        let enumeration = nova_types::DURATION;
                        Some((
                            Type::Enum(enumeration),
                            self.enum_value(
                                VariantId {
                                    enumeration,
                                    index: 0,
                                },
                                vec![(Type::UInt64, nanos)],
                            ),
                        ))
                    }
                    Rvalue::DurationAs(unit, arg) => {
                        let (_, value) = self.operand(body, arg);
                        let (_, nanos) = self.enum_payload(
                            &value,
                            VariantId {
                                enumeration: nova_types::DURATION,
                                index: 0,
                            },
                            0,
                        );
                        Some((
                            Type::UInt64,
                            self.instruction(format!("udiv i64 {nanos}, {}", *unit as u64)),
                        ))
                    }
                    Rvalue::DurationSince(end, start) => {
                        let variant = VariantId {
                            enumeration: nova_types::INSTANT,
                            index: 0,
                        };
                        let (_, end) = self.operand(body, end);
                        let (_, start) = self.operand(body, start);
                        let (_, end) = self.enum_payload(&end, variant, 0);
                        let (_, start) = self.enum_payload(&start, variant, 0);
                        let reversed = self.instruction(format!("icmp ult i64 {end}, {start}"));
                        let delta = self.instruction(format!("sub i64 {end}, {start}"));
                        let nanos =
                            self.instruction(format!("select i1 {reversed}, i64 0, i64 {delta}"));
                        let enumeration = nova_types::DURATION;
                        Some((
                            Type::Enum(enumeration),
                            self.enum_value(
                                VariantId {
                                    enumeration,
                                    index: 0,
                                },
                                vec![(Type::UInt64, nanos)],
                            ),
                        ))
                    }
                    Rvalue::LocalOffset(stamp, result) => {
                        let (_, stamp) = self.operand(body, stamp);
                        let offset = self
                            .instruction(format!("call i64 @nova_clock_local_offset(i64 {stamp})"));
                        let ok = self.instruction(format!("icmp ne i64 {offset}, {}", i64::MIN));
                        Some(self.sum_value(*result, &ok, (Type::Int64, offset), None))
                    }
                    Rvalue::Clock(operation, argument) => {
                        let (type_, call) = match (operation, argument) {
                            (ClockOp::MonotonicNow, None) => {
                                (Type::UInt64, "call i64 @nova_clock_monotonic_now()".into())
                            }
                            (ClockOp::WallNow, None) => {
                                (Type::Int64, "call i64 @nova_clock_wall_now()".into())
                            }
                            (ClockOp::Elapsed, Some(argument)) => {
                                let (_, start) = self.operand(body, argument);
                                let variant = VariantId {
                                    enumeration: nova_types::INSTANT,
                                    index: 0,
                                };
                                let (_, ticks) = self.enum_payload(&start, variant, 0);
                                (
                                    Type::UInt64,
                                    format!("call i64 @nova_clock_elapsed(i64 {ticks})"),
                                )
                            }
                            _ => unreachable!("verified clock operation"),
                        };
                        let value = self.instruction(call);
                        let enumeration = operation.result();
                        let variant = VariantId {
                            enumeration,
                            index: 0,
                        };
                        Some((
                            Type::Enum(enumeration),
                            self.enum_value(variant, vec![(type_, value)]),
                        ))
                    }
                    Rvalue::RandomFillSecure(buffer, result) => {
                        let (_, span) = self.operand(body, buffer);
                        let ptr = self.instruction(format!("extractvalue %Span {span}, 0"));
                        let len = self.instruction(format!("extractvalue %Span {span}, 1"));
                        let status = self.instruction(format!(
                            "call i32 @nova_random_fill_secure(ptr {ptr}, i64 {len}, {})",
                            Self::location(statement.source)
                        ));
                        let ok = self.instruction(format!("icmp eq i32 {status}, 0"));
                        let error = VariantId {
                            enumeration: nova_types::RANDOM_ERROR,
                            index: 0,
                        };
                        let code = self.enum_value(error, vec![(Type::Int32, status)]);
                        Some(self.sum_value(
                            *result,
                            &ok,
                            (Type::Unit, "zeroinitializer".into()),
                            Some((Type::Enum(error.enumeration), code)),
                        ))
                    }
                    Rvalue::RandomSeeded(seed) => {
                        let (_, seed) = self.operand(body, seed);
                        let variant = VariantId {
                            enumeration: nova_types::RANDOM_STATE,
                            index: 0,
                        };
                        Some((
                            Type::Enum(variant.enumeration),
                            self.enum_value(variant, vec![(Type::UInt64, seed)]),
                        ))
                    }
                    Rvalue::RandomNext(state, result) => {
                        let (_, state) = self.operand(body, state);
                        let variant = VariantId {
                            enumeration: nova_types::RANDOM_STATE,
                            index: 0,
                        };
                        let (_, state) = self.enum_payload(&state, variant, 0);
                        // SplitMix64 advances and multiplies modulo 2^64.
                        let next = self
                            .instruction(format!("add i64 {state}, {}", 0x9e3779b97f4a7c15_u64));
                        let mut word = next.clone();
                        for (shift, multiplier) in
                            [(30, 0xbf58476d1ce4e5b9_u64), (27, 0x94d049bb133111eb_u64)]
                        {
                            let shifted = self.instruction(format!("lshr i64 {word}, {shift}"));
                            let mixed = self.instruction(format!("xor i64 {word}, {shifted}"));
                            word = self.instruction(format!("mul i64 {mixed}, {multiplier}"));
                        }
                        let tail = self.instruction(format!("lshr i64 {word}, 31"));
                        let draw = self.instruction(format!("xor i64 {word}, {tail}"));
                        let next = self.enum_value(variant, vec![(Type::UInt64, next)]);
                        let result = Type::Tuple(*result);
                        let llvm = ty(result);
                        let state_llvm = ty(Type::Enum(variant.enumeration));
                        let tuple = self.instruction(format!(
                            "insertvalue {llvm} zeroinitializer, i64 {draw}, 0"
                        ));
                        let tuple = self.instruction(format!(
                            "insertvalue {llvm} {tuple}, {state_llvm} {next}, 1"
                        ));
                        Some((result, tuple))
                    }
                    Rvalue::FilePath(op, path, data, result) => {
                        let (_, path) = self.operand(body, path);
                        let ptr = self.instruction(format!("extractvalue %String {path}, 0"));
                        let len = self.instruction(format!("extractvalue %String {path}, 1"));
                        let success = self.mir.sums[result].arguments[0];
                        let llvm = ty(success);
                        let out = if success == Type::Unit {
                            "null".to_string()
                        } else {
                            let out = format!("%file.path.{bb}.{s}");
                            self.line(format!("store {llvm} zeroinitializer, ptr {out}"));
                            out
                        };
                        let (input, size) = if let Some(data) = data {
                            let (t, v) = self.operand(body, data);
                            let t = ty(t);
                            (
                                self.instruction(format!("extractvalue {t} {v}, 0")),
                                self.instruction(format!("extractvalue {t} {v}, 1")),
                            )
                        } else {
                            ("null".to_string(), "0".to_string())
                        };
                        let status=self.instruction(format!("call i64 @nova_file_path(ptr {out}, ptr {ptr}, i64 {len}, ptr {input}, i64 {size}, i32 {}, {})",*op as u32,Self::location(statement.source)));
                        let value = if success == Type::Unit {
                            "zeroinitializer".into()
                        } else {
                            self.instruction(format!("load {llvm}, ptr {out}"))
                        };
                        Some(self.io_result(
                            *result,
                            &status,
                            (success, value),
                            match success {
                                Type::File => 0,
                                Type::Unit => 3,
                                _ => 2,
                            },
                        ))
                    }
                    Rvalue::FileOpen(path, mode, result) => {
                        let (_, path) = self.operand(body, path);
                        let (mode_type, mode) = self.operand(body, mode);
                        let mode =
                            self.instruction(format!("extractvalue {} {mode}, 0", ty(mode_type)));
                        let ptr = self.instruction(format!("extractvalue %String {path}, 0"));
                        let len = self.instruction(format!("extractvalue %String {path}, 1"));
                        let out = format!("%file.open.{bb}.{s}");
                        self.line(format!("store ptr null, ptr {out}"));
                        let status = self.instruction(format!(
                            "call i64 @nova_file_open(ptr {out}, ptr {ptr}, i64 {len}, i32 {mode}, {})",
                            Self::location(statement.source)
                        ));
                        let owner = self.instruction(format!("load ptr, ptr {out}"));
                        Some(self.io_result(*result, &status, (Type::File, owner), 0))
                    }
                    Rvalue::FileClose(file, result) => {
                        let (_, owner) = self.operand(body, file);
                        self.clear_owner(Type::File, file);
                        let status =
                            self.instruction(format!("call i64 @nova_file_close(ptr {owner})"));
                        Some(self.io_result(
                            *result,
                            &status,
                            (Type::Unit, "zeroinitializer".into()),
                            1,
                        ))
                    }
                    Rvalue::FileRead(file, buffer, result)
                    | Rvalue::FileWrite(file, buffer, result) => {
                        let (function, error) = if matches!(rvalue, Rvalue::FileRead(..)) {
                            ("nova_file_read", 2)
                        } else {
                            ("nova_file_write", 3)
                        };
                        let (_, owner) = self.operand(body, file);
                        let (_, buffer) = self.operand(body, buffer);
                        let ptr = self.instruction(format!("extractvalue %Span {buffer}, 0"));
                        let len = self.instruction(format!("extractvalue %Span {buffer}, 1"));
                        let out = format!("%io.count.{bb}.{s}");
                        self.line(format!("store i64 0, ptr {out}"));
                        let status = self.instruction(format!(
                            "call i64 @{function}(ptr {out}, ptr {owner}, ptr {ptr}, i64 {len}, {})",
                            Self::location(statement.source)
                        ));
                        let count = self.instruction(format!("load i64, ptr {out}"));
                        Some(self.io_result(*result, &status, (Type::UInt64, count), error))
                    }
                    Rvalue::FileCursor(op, file, offset, result) => {
                        let (_, owner) = self.operand(body, file);
                        let offset = offset
                            .as_ref()
                            .map(|x| self.operand(body, x).1)
                            .unwrap_or_else(|| "0".into());
                        let out = format!("%io.count.{bb}.{s}");
                        self.line(format!("store i64 0, ptr {out}"));
                        let status=self.instruction(format!("call i64 @nova_file_cursor(ptr {out}, ptr {owner}, i64 {offset}, i32 {})",*op as u32));
                        let value = self.instruction(format!("load i64, ptr {out}"));
                        Some(self.io_result(*result, &status, (Type::UInt64, value), 2))
                    }
                    Rvalue::FileFlush(file, result) => {
                        let (_, owner) = self.operand(body, file);
                        let status =
                            self.instruction(format!("call i64 @nova_file_flush(ptr {owner})"));
                        Some(self.io_result(
                            *result,
                            &status,
                            (Type::Unit, "zeroinitializer".into()),
                            4,
                        ))
                    }
                    Rvalue::Stream(operation, buffer, result) => {
                        if let Some(mode) = operation.text_mode() {
                            let Type::Enum(option) = self.mir.sums[result].arguments[0] else {
                                unreachable!()
                            };
                            let out = format!("%io.text.{bb}.{s}");
                            let location = Self::location(statement.source);
                            let inner = operation.value_type();
                            let llvm = ty(inner);
                            self.line(format!("store {llvm} zeroinitializer, ptr {out}"));
                            let status = self.instruction(format!(
                                "call i64 @nova_stdin_text(ptr {out}, i32 {mode}, {location})"
                            ));
                            let value = self.instruction(format!("load {llvm}, ptr {out}"));
                            let present = self.instruction(format!("icmp eq i64 {status}, 0"));
                            let eof = self.instruction(format!("icmp eq i64 {status}, -1"));
                            let status =
                                self.instruction(format!("select i1 {eof}, i64 0, i64 {status}"));
                            let success = self.sum_value(option, &present, (inner, value), None);
                            Some(self.io_result(*result, &status, success, 2))
                        } else if let StreamOp::Flush { stderr } = operation {
                            let stream = u32::from(*stderr);
                            let status = self
                                .instruction(format!("call i64 @nova_stream_flush(i32 {stream})"));
                            Some(self.io_result(
                                *result,
                                &status,
                                (Type::Unit, "zeroinitializer".into()),
                                4,
                            ))
                        } else {
                            let (_, buffer) = self
                                .operand(body, buffer.as_ref().expect("verified stream buffer"));
                            let ptr = self.instruction(format!("extractvalue %Span {buffer}, 0"));
                            let len = self.instruction(format!("extractvalue %Span {buffer}, 1"));
                            let out = format!("%io.count.{bb}.{s}");
                            self.line(format!("store i64 0, ptr {out}"));
                            let location = Self::location(statement.source);
                            let (call, error) = match operation {
                                StreamOp::Read => (format!("call i64 @nova_stream_read(ptr {out}, ptr {ptr}, i64 {len}, {location})"), 2),
                                StreamOp::Write { stderr } => {
                                    let stream = u32::from(*stderr);
                                    (format!("call i64 @nova_stream_write(ptr {out}, ptr {ptr}, i64 {len}, i32 {stream}, {location})"), 3)
                                }
                                _ => unreachable!("handled bufferless stream operation"),
                            };
                            let status = self.instruction(call);
                            let count = self.instruction(format!("load i64, ptr {out}"));
                            Some(self.io_result(*result, &status, (Type::UInt64, count), error))
                        }
                    }
                    Rvalue::PointerIsNull(op) => {
                        let (_, value) = self.operand(body, op);
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp eq ptr {value}, null")),
                        ))
                    }
                    Rvalue::HandleClone(op)
                    | Rvalue::Downgrade(op)
                    | Rvalue::Upgrade(op, _)
                    | Rvalue::SharedGet(op) => {
                        let (receiver, handle) = self.operand(body, op);
                        let (receiver, handle, variant) = match receiver {
                            Type::Enum(atomic) => {
                                let variant = VariantId {
                                    enumeration: atomic,
                                    index: 0,
                                };
                                let (storage, pointer) = self.enum_payload(&handle, variant, 0);
                                (storage, pointer, Some(variant))
                            }
                            _ => (receiver, handle, None),
                        };
                        let payload = receiver.shared_payload().expect("verified handle operand");
                        let result = body.locals[destination.0].ty;
                        let value = match rvalue {
                            Rvalue::SharedGet(_) => {
                                let ptr = self.instruction(format!(
                                    "call ptr @nova_shared_data(ptr {handle})"
                                ));
                                self.instruction(format!("load {}, ptr {ptr}", ty(result)))
                            }
                            Rvalue::Upgrade(_, option) => self.upgrade(&handle, payload, *option),
                            Rvalue::Downgrade(_) => self.instruction(format!(
                                "call ptr @nova_shared_downgrade(ptr {handle})"
                            )),
                            Rvalue::HandleClone(_) => {
                                let kind = if matches!(receiver, Type::Shared(_)) {
                                    "shared"
                                } else {
                                    "weak"
                                };
                                self.instruction(format!(
                                    "call ptr @nova_{kind}_clone(ptr {handle})"
                                ))
                            }
                            _ => unreachable!(),
                        };
                        let value = if let Some(variant) = variant {
                            self.enum_value(variant, vec![(receiver, value)])
                        } else {
                            value
                        };
                        Some((result, value))
                    }
                    Rvalue::ArrayLength(array) | Rvalue::ArrayCapacity(array) => {
                        let (receiver, array) = self.operand(body, array);
                        let field = if matches!(rvalue, Rvalue::ArrayLength(_)) {
                            1
                        } else {
                            2
                        };
                        let value = if field == 2 {
                            self.array_capacity(&array, self.mir.has_user_drop(receiver))
                        } else {
                            self.instruction(format!(
                                "extractvalue {} {array}, {field}",
                                ty(receiver)
                            ))
                        };
                        Some((Type::UInt64, value))
                    }
                    Rvalue::BuilderNew => Some((Type::StringBuilder, "zeroinitializer".into())),
                    Rvalue::BuilderLength(op) | Rvalue::BuilderCapacity(op) => {
                        let (_, builder) = self.operand(body, op);
                        let index = if matches!(rvalue, Rvalue::BuilderLength(_)) {
                            1
                        } else {
                            2
                        };
                        Some((
                            Type::UInt64,
                            self.instruction(format!("extractvalue %Array {builder}, {index}")),
                        ))
                    }
                    Rvalue::StringEdit(place, op, args) => {
                        let mut slots =
                            ["ptr null, i64 0".to_owned(), "ptr null, i64 0".to_owned()];
                        for (slot, arg) in slots.iter_mut().zip(args) {
                            let (kind, v) = self.operand(body, arg);
                            *slot = match kind {
                                Type::String => {
                                    let ptr =
                                        self.instruction(format!("extractvalue %String {v}, 0"));
                                    let len =
                                        self.instruction(format!("extractvalue %String {v}, 1"));
                                    format!("ptr {ptr}, i64 {len}")
                                }
                                Type::UInt64 => format!("ptr null, i64 {v}"),
                                Type::Char => {
                                    let ch = self.instruction(format!("zext i32 {v} to i64"));
                                    format!("ptr null, i64 {ch}")
                                }
                                _ => unreachable!("validated string edit"),
                            };
                        }
                        let status = self.instruction(format!(
                            "call i32 @nova_string_edit(ptr %p{}, i32 {}, {}, {}, {})",
                            place.0 .0,
                            *op as u32,
                            slots[0],
                            slots[1],
                            Self::location(statement.source)
                        ));
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp eq i32 {status}, 0")),
                        ))
                    }
                    Rvalue::StringCapacity(op) => {
                        let (_, v) = self.operand(body, op);
                        let len = self.instruction(format!("extractvalue %String {v}, 1"));
                        let owner = self.instruction(format!("extractvalue %String {v}, 2"));
                        Some((
                            Type::UInt64,
                            self.instruction(format!(
                                "call i64 @nova_string_capacity(ptr {owner}, i64 {len})"
                            )),
                        ))
                    }
                    Rvalue::ToBuilder(op) => {
                        let (_, v) = self.operand(body, op);
                        let ptr = self.instruction(format!("extractvalue %String {v}, 0"));
                        let len = self.instruction(format!("extractvalue %String {v}, 1"));
                        self.release_owner_local(Type::StringBuilder, destination.0);
                        self.line(format!(
                            "store %Array zeroinitializer, ptr %p{}",
                            destination.0
                        ));
                        self.line(format!("call void @nova_builder_write(ptr %p{}, i32 0, ptr {ptr}, i64 {len}, {})",destination.0,Self::location(statement.source)));
                        None
                    }
                    Rvalue::BuilderClear(place) => {
                        let length = self.instruction(format!(
                            "getelementptr %Array, ptr %p{}, i32 0, i32 1",
                            place.0 .0
                        ));
                        self.line(format!("store i64 0, ptr {length}"));
                        None
                    }
                    Rvalue::BuilderInsert(place, index, arg)
                    | Rvalue::BuilderRemove(place, index, arg) => {
                        let (_, index) = self.operand(body, index);
                        let (_, value) = self.operand(body, arg);
                        let (insert, ptr, size) = if matches!(rvalue, Rvalue::BuilderInsert(..)) {
                            (
                                1,
                                self.instruction(format!("extractvalue %String {value}, 0")),
                                self.instruction(format!("extractvalue %String {value}, 1")),
                            )
                        } else {
                            (0, "null".to_owned(), value)
                        };
                        let status=self.instruction(format!(
                            "call i32 @nova_builder_edit(ptr %p{}, i32 {insert}, i64 {index}, ptr {ptr}, i64 {size}, {})",
                            place.0.0,Self::location(statement.source)
                        ));
                        Some((
                            Type::Bool,
                            self.instruction(format!("icmp ne i32 {status}, 0")),
                        ))
                    }
                    Rvalue::BuilderWrite(place, op, arg) => {
                        let (kind, value) = self.operand(body, arg);
                        let (ptr, size) = match kind {
                            Type::String => (
                                self.instruction(format!("extractvalue %String {value}, 0")),
                                self.instruction(format!("extractvalue %String {value}, 1")),
                            ),
                            Type::Char => (
                                "null".to_owned(),
                                self.instruction(format!("zext i32 {value} to i64")),
                            ),
                            Type::UInt64 => ("null".to_owned(), value),
                            _ => unreachable!(),
                        };
                        self.line(format!(
                            "call void @nova_builder_write(ptr %p{}, i32 {}, ptr {ptr}, i64 {size}, {})",
                            place.0.0,*op as u32,Self::location(statement.source)
                        ));
                        None
                    }
                    Rvalue::BuilderText(op) => {
                        let (_, builder) = self.operand(body, op);
                        let handle = self.instruction(format!("extractvalue %Array {builder}, 0"));
                        let count = self.instruction(format!("extractvalue %Array {builder}, 1"));
                        let out = format!("%utf8.{bb}.{s}");
                        self.line(format!("call void @nova_builder_text(ptr {out}, ptr {handle}, i64 {count}, {})",Self::location(statement.source)));
                        Some((
                            Type::String,
                            self.instruction(format!("load %String, ptr {out}")),
                        ))
                    }
                    Rvalue::ArrayInsertRange(src, dest, _) | Rvalue::ArrayCopyTo(src, dest) => {
                        Some((
                            Type::Bool,
                            self.array_copy_to(body, src, *dest, rvalue, statement.source),
                        ))
                    }
                    Rvalue::ArrayResize(receiver, size, fill) => Some((
                        Type::Bool,
                        self.array_resize(body, *receiver, size, fill, statement.source),
                    )),
                    Rvalue::ArrayRemoveRange(receiver, start, end) => Some((Type::Bool, {
                        let start = self.index_as_i64(body, start);
                        let end = self.index_as_i64(body, end);
                        self.array_remove_range(body, *receiver, start, end, statement.source)
                    })),
                    Rvalue::ArrayInsert(receiver, index, value)
                    | Rvalue::ArraySet(receiver, index, value) => {
                        let insert = matches!(rvalue, Rvalue::ArrayInsert(..));
                        let (collection, _, handle, length) =
                            self.collection_storage(body, *receiver);
                        let offset = self.index_as_i64(body, index);
                        let pred = if insert { "ule" } else { "ult" };
                        let valid = self.instruction(format!("icmp {pred} i64 {offset}, {length}"));
                        let label = self.next();
                        self.line(format!(
                            "br i1 {valid}, label %set.write.{label}, label %set.skip.{label}"
                        ));
                        let _ = writeln!(self.output, "set.write.{label}:");
                        if insert {
                            self.array_insert(
                                body,
                                *receiver,
                                Some(&offset),
                                value,
                                statement.source,
                            );
                        } else if matches!(collection, Type::Span(_)) {
                            let (element, replacement) = self.operand(body, value);
                            let data = self.instruction(format!("extractvalue %Span {handle}, 0"));
                            let llvm = ty(element);
                            let ptr = self.instruction(format!(
                                "getelementptr {llvm}, ptr {data}, i64 {offset}"
                            ));
                            self.line(format!("store {llvm} {replacement}, ptr {ptr}"));
                        } else {
                            self.update_indexed_place(
                                body,
                                *receiver,
                                &[PlaceProjection::Index(index.clone(), statement.source)],
                                value,
                            );
                        }
                        self.line(format!("br label %set.done.{label}"));
                        let _ = writeln!(self.output, "set.skip.{label}:");
                        // The take argument is consumed even if no slot was replaced.
                        if let Operand::Place(Place(local)) = value {
                            let element = body.locals[local.0].ty;
                            if self.mir.needs_drop(element) {
                                self.release_owner_local(element, local.0);
                                self.clear_owner(element, value);
                            }
                        }
                        self.line(format!("br label %set.done.{label}"));
                        let _ = writeln!(self.output, "set.done.{label}:");
                        Some((Type::Bool, valid))
                    }
                    Rvalue::ArrayFill(receiver, value) => {
                        self.array_bulk_edit(body, *receiver, Some(value), false, statement.source);
                        None
                    }
                    Rvalue::ArrayReverse(receiver) | Rvalue::ArraySort(receiver) => {
                        self.array_bulk_edit(
                            body,
                            *receiver,
                            None,
                            matches!(rvalue, Rvalue::ArraySort(_)),
                            statement.source,
                        );
                        None
                    }
                    Rvalue::ArrayClear(root) => {
                        self.array_clear(body, *root, statement.source);
                        None
                    }
                    Rvalue::ArrayShrink(root) => {
                        self.array_capacity_change(body, *root, None, statement.source);
                        None
                    }
                    Rvalue::ArraySwap(root, i, j) => Some((
                        Type::Bool,
                        self.array_swap(body, *root, i, j, statement.source),
                    )),
                    Rvalue::ArrayPush(receiver, value) => {
                        self.array_insert(body, *receiver, None, value, statement.source);
                        None
                    }
                    Rvalue::ArrayReserve(receiver, additional) => {
                        self.array_capacity_change(
                            body,
                            *receiver,
                            Some(additional),
                            statement.source,
                        );
                        None
                    }
                    Rvalue::DropArray(Place(local)) => {
                        self.release_array_local(body.locals[local.0].ty, local.0);
                        self.line(format!("store %Array zeroinitializer, ptr %p{}", local.0));
                        None
                    }
                    Rvalue::DropOption(Place(local))
                    | Rvalue::DropResult(Place(local))
                    | Rvalue::DropProduct(Place(local))
                    | Rvalue::DropEnum(Place(local))
                    | Rvalue::DropHandle(Place(local))
                    | Rvalue::DropString(Place(local)) => {
                        let type_ = body.locals[local.0].ty;
                        self.release_owner_local(type_, local.0);
                        self.line(format!(
                            "store {} zeroinitializer, ptr %p{}",
                            ty(type_),
                            local.0
                        ));
                        None
                    }
                    Rvalue::Take(source) => {
                        let (source_ty, value) = self.operand(body, &Operand::Place(*source));
                        let llvm_ty = ty(source_ty);
                        self.line(format!(
                            "store {llvm_ty} zeroinitializer, ptr %p{}",
                            source.0 .0
                        ));
                        if self.mir.needs_drop(source_ty) {
                            self.release_owner_local(source_ty, destination.0);
                        }
                        self.line(format!("store {llvm_ty} {value}, ptr %p{}", destination.0));
                        None
                    }
                    Rvalue::ArrayRemove(receiver, _, _, option)
                    | Rvalue::ArrayPop(receiver, option) => {
                        let (Type::Array(element), array) =
                            self.operand(body, &Operand::Place(*receiver))
                        else {
                            unreachable!("verified Array operand")
                        };
                        let element = self
                            .mir
                            .array_element(element)
                            .expect("verified element type");
                        let owned = self.mir.needs_drop(element);
                        if owned {
                            self.release_owner_local(Type::Enum(*option), destination.0);
                        }
                        let length = self.instruction(format!("extractvalue %Array {array}, 1"));
                        let index = if let Rvalue::ArrayRemove(_, i, ..) = rvalue {
                            Some(self.index_as_i64(body, i))
                        } else {
                            None
                        };
                        let invalid = if let Some(i) = &index {
                            self.instruction(format!("icmp uge i64 {i}, {length}"))
                        } else {
                            self.instruction(format!("icmp eq i64 {length}, 0"))
                        };
                        let label = self.next();
                        self.line(format!(
                            "br i1 {invalid}, label %pop.empty.{label}, label %pop.some.{label}"
                        ));
                        let variant = |index| nova_types::VariantId {
                            enumeration: *option,
                            index,
                        };
                        let sum = ty(Type::Enum(*option));
                        let _ = writeln!(self.output, "pop.empty.{label}:");
                        let none = self.enum_value(variant(1), vec![]);
                        self.line(format!("store {sum} {none}, ptr %p{}", destination.0));
                        self.line(format!("br label %pop.done.{label}"));
                        let _ = writeln!(self.output, "pop.some.{label}:");
                        let last = self.instruction(format!("sub i64 {length}, 1"));
                        let llvm = ty(element);
                        let mut shortened = array;
                        let handle = if owned || index.is_some() {
                            let capacity =
                                self.array_capacity(&shortened, self.mir.has_user_drop(element));
                            let handle = self.array_write_handle(
                                &shortened,
                                &length,
                                (&capacity, &capacity),
                                element,
                                false,
                                statement.source,
                            );
                            shortened = self.instruction(format!(
                                "insertvalue %Array {shortened}, ptr {handle}, 0"
                            ));
                            handle
                        } else {
                            self.instruction(format!("extractvalue %Array {shortened}, 0"))
                        };
                        let tail = self.array_slot(&handle, &last, &llvm);
                        let slot = if let Some(i) = &index {
                            self.array_slot(&handle, i, &llvm)
                        } else {
                            tail.clone()
                        };
                        let value = self.instruction(format!("load {llvm}, ptr {slot}"));
                        if let Some(i) = index {
                            // Move slots without duplicating ownership. Only the shortened
                            // prefix is live after the removed value transfers to Some.
                            if matches!(rvalue, Rvalue::ArrayRemove(_, _, true, _)) {
                                let moved = self.instruction(format!("load {llvm}, ptr {tail}"));
                                self.line(format!("store {llvm} {moved}, ptr {slot}"));
                            } else {
                                let count = self.instruction(format!("sub i64 {last}, {i}"));
                                let from = self.instruction(format!(
                                    "getelementptr {llvm}, ptr {slot}, i64 1"
                                ));
                                self.move_slots(&llvm, &slot, &from, &count);
                            }
                        }
                        if owned {
                            self.line(format!("store {llvm} zeroinitializer, ptr {tail}"));
                            self.set_initialized(&handle, &last);
                        }
                        let shortened = self
                            .instruction(format!("insertvalue %Array {shortened}, i64 {last}, 1"));
                        self.line(format!("store %Array {shortened}, ptr %p{}", receiver.0 .0));
                        let some = self.enum_value(variant(0), vec![(element, value)]);
                        self.line(format!("store {sum} {some}, ptr %p{}", destination.0));
                        self.line(format!("br label %pop.done.{label}"));
                        let _ = writeln!(self.output, "pop.done.{label}:");
                        None
                    }
                    Rvalue::Use(value) => Some(self.operand(body, value)),
                    Rvalue::FunctionPointer(callee, signature) => Some((
                        Type::FunctionPointer(*signature),
                        format!("@nova_fn_{}", callee.0),
                    )),
                    Rvalue::Unary(op, value) => {
                        let (type_, value) = self.operand(body, value);
                        let result = match op {
                            Symbol::Plus => value,
                            Symbol::Minus if type_.float().is_some() => {
                                let value = self.instruction(format!("fneg {} {value}", ty(type_)));
                                self.canonical_float(type_, value)
                            }
                            Symbol::Minus => {
                                self.checked("sub", type_, "0", &value, statement.source)
                            }
                            Symbol::BitNot => {
                                self.instruction(format!("xor {} {value}, -1", ty(type_)))
                            }
                            Symbol::Bang => self.instruction(format!("xor i1 {value}, true")),
                            _ => unreachable!(),
                        };
                        Some((type_, result))
                    }
                    Rvalue::Binary(op, left, right) => {
                        let (type_, left) = self.operand(body, left);
                        let (_, right) = self.operand(body, right);
                        let result = if *op == Symbol::Power {
                            self.power(type_, &left, &right, statement.source)
                        } else if type_.float().is_some() {
                            self.float_binary(*op, type_, &left, &right)
                        } else {
                            match op {
                                Symbol::Plus => {
                                    self.checked("add", type_, &left, &right, statement.source)
                                }
                                Symbol::Minus => {
                                    self.checked("sub", type_, &left, &right, statement.source)
                                }
                                Symbol::Star => {
                                    self.checked("mul", type_, &left, &right, statement.source)
                                }
                                Symbol::ShiftLeft | Symbol::ShiftRight => {
                                    let kind = type_.integer().expect("validated integer shift");
                                    let llvm = ty(type_);
                                    let invalid = self.instruction(format!(
                                        "icmp uge {llvm} {right}, {}",
                                        kind.bits()
                                    ));
                                    self.guard(&invalid, 9, statement.source);
                                    let opcode = if *op == Symbol::ShiftLeft {
                                        "shl"
                                    } else if kind.signed() {
                                        "ashr"
                                    } else {
                                        "lshr"
                                    };
                                    self.instruction(format!("{opcode} {llvm} {left}, {right}"))
                                }
                                Symbol::BitAnd | Symbol::BitXor | Symbol::BitOr => {
                                    let opcode = match op {
                                        Symbol::BitAnd => "and",
                                        Symbol::BitOr => "or",
                                        _ => "xor",
                                    };
                                    self.instruction(format!(
                                        "{opcode} {} {left}, {right}",
                                        ty(type_)
                                    ))
                                }
                                Symbol::Slash | Symbol::Percent => {
                                    let kind = type_.integer().expect("verified division");
                                    let llvm = ty(type_);
                                    let zero =
                                        self.instruction(format!("icmp eq {llvm} {right}, 0"));
                                    self.guard(&zero, 2, statement.source);
                                    if kind.signed() {
                                        let min = self.instruction(format!(
                                            "icmp eq {llvm} {left}, {}",
                                            kind.min()
                                        ));
                                        let minus =
                                            self.instruction(format!("icmp eq {llvm} {right}, -1"));
                                        let overflow =
                                            self.instruction(format!("and i1 {min}, {minus}"));
                                        self.guard(
                                            &overflow,
                                            if type_ == Type::Int32 { 1 } else { 3 },
                                            statement.source,
                                        );
                                    }
                                    let sign = if kind.signed() { "s" } else { "u" };
                                    let op = if *op == Symbol::Slash { "div" } else { "rem" };
                                    self.instruction(format!("{sign}{op} {llvm} {left}, {right}"))
                                }
                                _ => {
                                    let unsigned = type_ == Type::Char
                                        || type_.integer().is_some_and(|kind| !kind.signed());
                                    let predicate = match op {
                                        Symbol::EqualEqual => "eq",
                                        Symbol::BangEqual => "ne",
                                        Symbol::Less => {
                                            if unsigned {
                                                "ult"
                                            } else {
                                                "slt"
                                            }
                                        }
                                        Symbol::LessEqual => {
                                            if unsigned {
                                                "ule"
                                            } else {
                                                "sle"
                                            }
                                        }
                                        Symbol::Greater => {
                                            if unsigned {
                                                "ugt"
                                            } else {
                                                "sgt"
                                            }
                                        }
                                        Symbol::GreaterEqual => {
                                            if unsigned {
                                                "uge"
                                            } else {
                                                "sge"
                                            }
                                        }
                                        _ => unreachable!(),
                                    };
                                    self.instruction(format!(
                                        "icmp {predicate} {} {left}, {right}",
                                        ty(type_)
                                    ))
                                }
                            }
                        };
                        Some((body.locals[destination.0].ty, result))
                    }
                    Rvalue::Interpolate(parts) | Rvalue::FormattedInterpolate(parts, _) => {
                        let mut slot = 0;
                        for (part, value) in parts.iter().enumerate() {
                            let (type_, value) = self.operand(body, value);
                            let pointer = format!("%part.{bb}.{s}.{part}");
                            if let Rvalue::FormattedInterpolate(_, widths) = rvalue {
                                let width = widths[part];
                                if width != 0 {
                                    let kind = type_.integer().expect("validated integer format");
                                    let signed = kind.signed();
                                    let bits = if kind.bits() < 64 {
                                        let op = if signed { "sext" } else { "zext" };
                                        self.instruction(format!(
                                            "{op} {} {value} to i64",
                                            ty(type_)
                                        ))
                                    } else {
                                        value
                                    };
                                    self.line(format!("call void @nova_format_padded(ptr {pointer}, ptr %digits.{slot}, i64 {bits}, i32 {}, i32 {width})",u32::from(signed)));
                                    slot += 1;
                                    continue;
                                }
                            }
                            match type_ {
                                type_ if type_.float().is_some() => {
                                    let width = type_.float().expect("float formatting").bits();
                                    let bits = self.instruction(format!(
                                        "bitcast {} {value} to i{width}",
                                        ty(type_)
                                    ));
                                    self.line(format!("call void @nova_format_f{width}(ptr {pointer}, i{width} {bits}, {})", Self::location(statement.source)));
                                }
                                Type::String => {
                                    self.retain_owner(Type::String, &value);
                                    self.line(format!("store %String {value}, ptr {pointer}"));
                                }
                                Type::Enum(enumeration) if type_.display_time() => {
                                    let (_, bits) = self.enum_payload(
                                        &value,
                                        VariantId {
                                            enumeration,
                                            index: 0,
                                        },
                                        0,
                                    );
                                    let timestamp = u32::from(enumeration == nova_types::TIMESTAMP);
                                    self.line(format!("call void @nova_format_time(ptr {pointer}, i64 {bits}, i32 {timestamp}, {})",Self::location(statement.source)));
                                }
                                Type::Int32 => self.line(format!(
                                    "call void @nova_format_int(ptr {pointer}, i32 {value}, {})",
                                    Self::location(statement.source)
                                )),
                                Type::Char => self.line(format!(
                                    "call void @nova_format_char(ptr {pointer}, i32 {value}, {})",
                                    Self::location(statement.source)
                                )),
                                type_ if type_.integer().is_some() => {
                                    let kind = type_.integer().expect("integer formatting");
                                    let signed = kind.signed();
                                    let value = if kind.bits() < 64 {
                                        let op = if signed { "sext" } else { "zext" };
                                        self.instruction(format!(
                                            "{op} {} {value} to i64",
                                            ty(type_)
                                        ))
                                    } else {
                                        value
                                    };
                                    let name = if signed { "i64" } else { "u64" };
                                    self.line(format!("call void @nova_format_{name}(ptr {pointer}, i64 {value}, {})", Self::location(statement.source)));
                                }
                                Type::Bool => {
                                    let extended =
                                        self.instruction(format!("zext i1 {value} to i32"));
                                    self.line(format!("call void @nova_format_bool(ptr {pointer}, i32 {extended})"));
                                }
                                _ => unreachable!(),
                            }
                        }
                        self.release_owner_local(Type::String, destination.0);
                        self.line(format!(
                            "call void @nova_concat(ptr %p{}, ptr %parts.{bb}.{s}, i64 {}, {})",
                            destination.0,
                            parts.len(),
                            Self::location(statement.source)
                        ));
                        None
                    }
                };
                if let Some((type_, value)) = result {
                    let creates_owner = matches!(
                        rvalue,
                        Rvalue::CollectionPairs(..)
                            | Rvalue::CollectionMap(..)
                            | Rvalue::CollectionFold { .. }
                            | Rvalue::CollectionPredicate(_, _, PredicateMode::Filter)
                            | Rvalue::BuilderNew
                            | Rvalue::BuilderText(_)
                            | Rvalue::MapUpdate(..)
                            | Rvalue::StringReplace(..)
                            | Rvalue::IntegerFormat(..)
                            | Rvalue::StringFormat(..)
                            | Rvalue::StringJoin(..)
                            | Rvalue::StringPad(..)
                            | Rvalue::StringRepeat(..)
                            | Rvalue::StringTransform(..)
                            | Rvalue::MapNew(..)
                            | Rvalue::StringSplitOnce(..)
                            | Rvalue::StringSplit(..)
                            | Rvalue::StringToUtf8(..)
                            | Rvalue::StringChars(..)
                            | Rvalue::Array(..)
                            | Rvalue::Enum(..)
                            | Rvalue::Aggregate(..)
                            | Rvalue::SharedNew(..)
                            | Rvalue::AtomicNew(..)
                            | Rvalue::ThreadSpawn(..)
                            | Rvalue::MutexNew(..)
                            | Rvalue::MutexLock(..)
                            | Rvalue::HandleClone(_)
                            | Rvalue::Downgrade(_)
                            | Rvalue::Upgrade(..)
                            | Rvalue::StringSliceScalars(..)
                            | Rvalue::StringSliceBytes(..)
                            | Rvalue::StringFromUtf8(..)
                            | Rvalue::EnvironmentGet(..)
                            | Rvalue::FilePath(..)
                            | Rvalue::FileOpen(..)
                    );
                    if self.mir.needs_drop(type_) {
                        if !creates_owner {
                            self.retain_owner(type_, &value);
                        }
                        self.release_owner_local(type_, destination.0);
                    }
                    self.line(format!(
                        "store {} {value}, ptr %p{}",
                        ty(type_),
                        destination.0
                    ));
                    if !creates_owner {
                        self.mark_read_snapshot(type_, destination.0);
                    }
                }
            }
            let terminator = block.terminator.as_ref().expect("verified terminator");
            self.source(terminator.source);
            match &terminator.kind {
                TerminatorKind::Try {
                    snapshot,
                    success,
                    error,
                } => {
                    let (t, value) = self.operand(body, &Operand::Place(*snapshot));
                    let tag = self.instruction(format!("extractvalue {} {value}, 0", ty(t)));
                    self.line(format!("switch i32 {tag}, label %try.invalid.{bb} ["));
                    self.line(format!("  i32 0, label %bb{}", success.0));
                    self.line(format!("  i32 1, label %bb{}", error.0));
                    self.line("]");
                    let _ = writeln!(self.output, "try.invalid.{bb}:");
                    self.line("unreachable");
                }
                TerminatorKind::Match { scrutinee, arms } => {
                    let (t, value) = self.operand(body, scrutinee);
                    let (tag, tag_ty, domain) = if let Type::Enum(e) = t {
                        (
                            self.instruction(format!("extractvalue {} {value}, 0", ty(t))),
                            "i32",
                            self.mir.enums[&e].variants.len(),
                        )
                    } else {
                        (value, "i1", 2)
                    };
                    let mut targets = vec![None; domain];
                    for (pattern, block) in arms {
                        match pattern {
                            MatchPattern::Variant(v) => targets[v.index] = Some(*block),
                            MatchPattern::Bool(b) => targets[usize::from(*b)] = Some(*block),
                            MatchPattern::Wildcard => {
                                for target in &mut targets {
                                    if target.is_none() {
                                        *target = Some(*block);
                                    }
                                }
                            }
                        }
                    }
                    self.line(format!(
                        "switch {tag_ty} {tag}, label %match.invalid.{bb} ["
                    ));
                    for (at, target) in targets.iter().enumerate() {
                        self.line(format!(
                            "  {tag_ty} {at}, label %bb{}",
                            target.expect("exhaustive match").0
                        ));
                    }
                    self.line("]");
                    let _ = writeln!(self.output, "match.invalid.{bb}:");
                    self.line("unreachable");
                }
                TerminatorKind::Goto(target) => self.line(format!("br label %bb{}", target.0)),
                TerminatorKind::Branch {
                    condition,
                    then_block,
                    else_block,
                } => {
                    let (_, condition) = self.operand(body, condition);
                    self.line(format!(
                        "br i1 {condition}, label %bb{}, label %bb{}",
                        then_block.0, else_block.0
                    ));
                }
                TerminatorKind::Return(value) => {
                    if signature.return_type.aggregate().is_some() {
                        let (t, v) = self.operand(body, value);
                        self.line(format!("store {} {v}, ptr %out", ty(t)));
                        self.line("ret void");
                    } else if signature.return_type == Type::Unit {
                        self.line("ret void");
                    } else {
                        let (type_, value) = self.operand(body, value);
                        self.line(format!("ret {} {value}", ty(type_)));
                    }
                }
                TerminatorKind::SumPanic { expected, message } => {
                    let location = Self::location(terminator.source);
                    if let Some(op) = message {
                        let (_, string) = self.operand(body, op);
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        self.line(format!(
                            "call void @nova_output(ptr {ptr}, i64 {len}, i32 3, {location})"
                        ));
                    }
                    let reason = if expected.index == 1 {
                        13
                    } else if self.mir.sums[&expected.enumeration].family
                        == nova_types::SumFamily::Option
                    {
                        11
                    } else {
                        12
                    };
                    self.line(format!("call void @nova_panic(i32 {reason}, {location})"));
                    self.line("unreachable");
                }
                TerminatorKind::Unreachable => self.line("unreachable"),
                TerminatorKind::Call {
                    callee,
                    arguments,
                    destination: Place(destination),
                    target,
                } => {
                    let callee_ = self
                        .mir
                        .call_signature(callee)
                        .expect("validated signature");
                    let args = arguments
                        .iter()
                        .enumerate()
                        .map(|(index, arg)| {
                            if callee_.change_parameters.contains(&index) {
                                let Operand::Place(place) = arg else {
                                    unreachable!("validated change argument")
                                };
                                let pointer =
                                    self.instruction(format!("load ptr, ptr %p{}", place.0 .0));
                                (callee_.parameters[index], pointer)
                            } else {
                                self.operand(body, arg)
                            }
                        })
                        .collect::<Vec<_>>();
                    for index in self.mir.owned_argument_transfers(callee_) {
                        let Operand::Place(place) = arguments[index] else {
                            unreachable!("validated array transfer");
                        };
                        self.line(format!(
                            "store {} zeroinitializer, ptr %p{}",
                            ty(callee_.parameters[index]),
                            place.0 .0
                        ));
                    }
                    if callee_.builtin == Some(Builtin::Args) {
                        self.release_owner_local(callee_.return_type, destination.0);
                        self.line(format!(
                            "call void @nova_process_args(ptr %p{}, {})",
                            destination.0,
                            Self::location(terminator.source)
                        ));
                    } else if callee_.builtin == Some(Builtin::Assert) {
                        let failed = self.instruction(format!("xor i1 {}, true", args[0].1));
                        self.guard(&failed, 14, terminator.source);
                        self.line(format!(
                            "store {{}} zeroinitializer, ptr %p{}",
                            destination.0
                        ));
                    } else if callee_.builtin == Some(Builtin::Output) && args.is_empty() {
                        let location = Self::location(terminator.source);
                        self.line(format!(
                            "call void @nova_output(ptr null, i64 0, i32 4, {location})"
                        ));
                        self.line(format!(
                            "store {{}} zeroinitializer, ptr %p{}",
                            destination.0
                        ));
                    } else if matches!(callee_.builtin, Some(Builtin::Print | Builtin::Output)) {
                        let string = &args[0].1;
                        let ptr = self.instruction(format!("extractvalue %String {string}, 0"));
                        let len = self.instruction(format!("extractvalue %String {string}, 1"));
                        let location = Self::location(terminator.source);
                        if callee_.builtin == Some(Builtin::Output) {
                            let CallTarget::Direct(target) = callee else {
                                unreachable!("only direct calls can target a builtin")
                            };
                            let mode = match self.mir.callees[target.0].name.as_str() {
                                "print" => 0,
                                "println" => 1,
                                "eprint" => 2,
                                "eprintln" => 3,
                                "panicMessage" | "panic" => 5,
                                _ => unreachable!("validated output builtin"),
                            };
                            let location = if assertion && mode == 5 {
                                self.line(format!("call void @nova_output(ptr %caller_file, i64 %caller_len, i32 2, {caller_span})"));
                                caller_span
                            } else {
                                &location
                            };
                            self.line(format!("call void @nova_output(ptr {ptr}, i64 {len}, i32 {mode}, {location})"));
                        } else {
                            self.line(format!(
                                "call void @nova_print(ptr {ptr}, i64 {len}, {location})"
                            ));
                        }
                        self.line(format!(
                            "store {{}} zeroinitializer, ptr %p{}",
                            destination.0
                        ));
                    } else {
                        let mut arguments = vec![];
                        if callee_.return_type.aggregate().is_some() {
                            if self.mir.needs_drop(callee_.return_type) {
                                self.release_owner_local(callee_.return_type, destination.0);
                            }
                            arguments.push(format!("ptr %p{}", destination.0));
                        }
                        for (index, (type_, value)) in args.iter().enumerate() {
                            if callee_.change_parameters.contains(&index) {
                                arguments.push(format!("ptr {value}"));
                            } else if indirect_argument(*type_) {
                                self.line(format!(
                                    "store {} {value}, ptr %call.{bb}.{index}",
                                    ty(*type_)
                                ));
                                arguments.push(format!("ptr %call.{bb}.{index}"));
                            } else {
                                arguments.push(format!("{} {value}", ty(*type_)));
                            }
                        }
                        let function = match callee {
                            CallTarget::Direct(id) if self.mir.is_assertion(*id) => {
                                if assertion {
                                    arguments.push(format!(
                                        "ptr %caller_file, i64 %caller_len, {caller_span}"
                                    ));
                                } else {
                                    let site = self
                                        .mir
                                        .assertion_site(terminator.source)
                                        .unwrap_or("<unknown>");
                                    let text = format!("{site}: ");
                                    let len = text.len();
                                    let next = self.strings.len();
                                    let string = self.strings.entry(text).or_insert(next);
                                    arguments.push(format!(
                                        "ptr @nova_str_{string}, i64 {len}, {}",
                                        Self::location(terminator.source)
                                    ));
                                }
                                format!("@nova_assert_{}", id.0)
                            }
                            CallTarget::Direct(id) => format!("@nova_fn_{}", id.0),
                            CallTarget::Indirect { pointer, .. } => {
                                self.operand(body, &Operand::Place(*pointer)).1
                            }
                        };
                        let arguments = arguments.join(", ");
                        let call = format!(
                            "call fastcc {} {function}({arguments})",
                            return_ty(callee_.return_type)
                        );
                        if callee_.return_type.aggregate().is_some() {
                            self.line(call);
                        } else if callee_.return_type == Type::Unit {
                            self.line(call);
                            self.line(format!(
                                "store {{}} zeroinitializer, ptr %p{}",
                                destination.0
                            ));
                        } else {
                            let result = self.instruction(call);
                            if self.mir.needs_drop(callee_.return_type) {
                                self.release_owner_local(callee_.return_type, destination.0);
                            }
                            self.line(format!(
                                "store {} {result}, ptr %p{}",
                                ty(callee_.return_type),
                                destination.0
                            ));
                        }
                    }
                    self.line(format!("br label %bb{}", target.0));
                }
            }
        }
        self.output.push_str("}\n");
    }
}
