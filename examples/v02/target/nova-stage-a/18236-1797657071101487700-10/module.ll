; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare i32 @abs(i32)
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_i64(ptr, i64, i32, i32, i32)
declare void @nova_format_u64(ptr, i64, i32, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare float @llvm.trunc.f32(float)
declare double @llvm.trunc.f64(double)
declare { i8, i1 } @llvm.sadd.with.overflow.i8(i8, i8)
declare { i8, i1 } @llvm.ssub.with.overflow.i8(i8, i8)
declare { i8, i1 } @llvm.smul.with.overflow.i8(i8, i8)
declare { i8, i1 } @llvm.uadd.with.overflow.i8(i8, i8)
declare { i8, i1 } @llvm.usub.with.overflow.i8(i8, i8)
declare { i8, i1 } @llvm.umul.with.overflow.i8(i8, i8)
declare { i16, i1 } @llvm.sadd.with.overflow.i16(i16, i16)
declare { i16, i1 } @llvm.ssub.with.overflow.i16(i16, i16)
declare { i16, i1 } @llvm.smul.with.overflow.i16(i16, i16)
declare { i16, i1 } @llvm.uadd.with.overflow.i16(i16, i16)
declare { i16, i1 } @llvm.usub.with.overflow.i16(i16, i16)
declare { i16, i1 } @llvm.umul.with.overflow.i16(i16, i16)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.uadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.usub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.umul.with.overflow.i32(i32, i32)
declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.uadd.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.usub.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.umul.with.overflow.i64(i64, i64)
define internal fastcc i32 @nova_fn_1(i16 %arg0, i16 %arg1) {
entry:
  %p0 = alloca i16
  %p1 = alloca i16
  %p2 = alloca i32
  %p3 = alloca i32
  %p4 = alloca i32
  %p5 = alloca i32
  %p6 = alloca i32
  store i16 %arg0, ptr %p0
  store i16 %arg1, ptr %p1
  br label %bb0
bb0:
  ; hir 13 file 0 bytes 177..187 origin Source(AstNodeId(13))
  %v0 = load i16, ptr %p0
  %v1 = sext i16 %v0 to i128
  %v2 = icmp slt i128 %v1, -2147483648
  %v3 = icmp sgt i128 %v1, 2147483647
  %v4 = or i1 %v2, %v3
  br i1 %v4, label %panic.v5, label %ok.v5
panic.v5:
  call void @nova_panic(i32 4, i32 0, i32 177, i32 187)
  unreachable
ok.v5:
  %v6 = trunc i128 %v1 to i32
  store i32 %v6, ptr %p2
  ; hir 17 file 0 bytes 192..202 origin Source(AstNodeId(17))
  %v7 = load i16, ptr %p1
  %v8 = sext i16 %v7 to i128
  %v9 = icmp slt i128 %v8, -2147483648
  %v10 = icmp sgt i128 %v8, 2147483647
  %v11 = or i1 %v9, %v10
  br i1 %v11, label %panic.v12, label %ok.v12
panic.v12:
  call void @nova_panic(i32 4, i32 0, i32 192, i32 202)
  unreachable
ok.v12:
  %v13 = trunc i128 %v8 to i32
  store i32 %v13, ptr %p3
  ; hir 19 file 0 bytes 176..203 origin Source(AstNodeId(19))
  %v14 = load i32, ptr %p2
  %v15 = load i32, ptr %p3
  %v16 = call { i32, i1 } @llvm.ssub.with.overflow.i32(i32 %v14, i32 %v15)
  %v17 = extractvalue { i32, i1 } %v16, 0
  %v18 = extractvalue { i32, i1 } %v16, 1
  br i1 %v18, label %panic.v19, label %ok.v19
panic.v19:
  call void @nova_panic(i32 1, i32 0, i32 176, i32 203)
  unreachable
ok.v19:
  store i32 %v17, ptr %p4
  ; hir 20 file 0 bytes 157..203 origin Source(AstNodeId(20))
  %v20 = load i32, ptr %p4
  store i32 %v20, ptr %p5
  ; hir 23 file 0 bytes 232..254 origin Source(AstNodeId(23))
  %v21 = load i32, ptr %p5
  %v22 = call i32 @abs(i32 %v21)
  store i32 %v22, ptr %p6
  ; hir 24 file 0 bytes 225..254 origin Source(AstNodeId(24))
  %v23 = load i32, ptr %p6
  ret i32 %v23
}
define internal fastcc void @nova_fn_2() {
entry:
  %p0 = alloca i32
  %p1 = alloca %String
  store %String zeroinitializer, ptr %p1
  %p2 = alloca {}
  %parts.1.0 = alloca [2 x %String]
  %digits.0 = alloca [64 x i8]
  %part.1.0.0 = getelementptr [2 x %String], ptr %parts.1.0, i32 0, i32 0
  %part.1.0.1 = getelementptr [2 x %String], ptr %parts.1.0, i32 0, i32 1
  br label %bb0
bb0:
  ; hir 35 file 0 bytes 301..323 origin Source(AstNodeId(35))
  %v24 = call fastcc i32 @nova_fn_1(i16 -32768, i16 32767)
  store i32 %v24, ptr %p0
  br label %bb1
bb1:
  ; hir 37 file 0 bytes 289..325 origin Source(AstNodeId(37))
  %v25 = extractvalue %String { ptr @nova_str_0, i64 9, ptr null }, 2
  call void @nova_string_retain(ptr %v25)
  store %String { ptr @nova_str_0, i64 9, ptr null }, ptr %part.1.0.0
  %v26 = load i32, ptr %p0
  %v27 = sext i32 %v26 to i64
  call void @nova_format_padded(ptr %part.1.0.1, ptr %digits.0, i64 %v27, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p1)
  call void @nova_concat(ptr %p1, ptr %parts.1.0, i64 2, i32 0, i32 289, i32 325)
  ; hir 38 file 0 bytes 281..326 origin Source(AstNodeId(38))
  %v28 = load %String, ptr %p1
  %v29 = extractvalue %String %v28, 0
  %v30 = extractvalue %String %v28, 1
  call void @nova_output(ptr %v29, i64 %v30, i32 1, i32 0, i32 281, i32 326)
  store {} zeroinitializer, ptr %p2
  br label %bb2
bb2:
  ; hir 40 file 0 bytes 275..328 origin Source(AstNodeId(40))
  call void @nova_string_element_release(ptr %p1)
  store %String zeroinitializer, ptr %p1
  ; hir 42 file 0 bytes 263..328 origin Source(AstNodeId(41))
  ret void
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_2()
  ret void
}
@nova_str_0 = private unnamed_addr constant [9 x i8] c"\64\69\73\74\61\6E\63\65\3D", align 1
