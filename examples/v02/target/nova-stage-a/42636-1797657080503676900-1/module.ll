; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
%Span = type { ptr, i64 }
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
%Array = type { ptr, i64, i64 }
declare ptr @nova_array_new(i64, i64, i32, i32, i32)
declare ptr @nova_array_new_nested(i64, i64, i32, i32, i32)
declare ptr @nova_array_new_owned(i64, i64, ptr, ptr, i32, i32, i32)
declare ptr @nova_array_data(ptr)
declare void @nova_array_retain(ptr)
declare void @nova_array_release(ptr)
declare void @nova_array_element_retain(ptr)
declare void @nova_array_element_release(ptr)
declare ptr @nova_array_prepare_write(ptr, i64, i64, i64, i64, ptr, ptr, i32, i32, i32)
declare void @nova_array_set_initialized(ptr, i64)
declare ptr @nova_array_reserve(ptr, i64, i64, i64, i64, ptr, ptr, i32, i32, i32)
%nova_struct_1 = type { %String, i1 }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_i64(ptr, i64, i32, i32, i32)
declare void @nova_format_u64(ptr, i64, i32, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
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
define internal void @nova_retain_product_1(ptr %slot) {
entry:
  %v0 = getelementptr %nova_struct_1, ptr %slot, i32 0, i32 0
  call void @nova_string_element_retain(ptr %v0)
  ret void
}
define internal void @nova_release_product_1(ptr %slot) {
entry:
  %v1 = getelementptr %nova_struct_1, ptr %slot, i32 0, i32 0
  call void @nova_string_element_release(ptr %v1)
  ret void
}
define internal fastcc void @nova_fn_1(i64 %arg0, ptr readonly %arg1) {
entry:
  %p0 = alloca i64
  %p1 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p1
  %p2 = alloca i1
  %p3 = alloca %String
  store %String zeroinitializer, ptr %p3
  %p4 = alloca %String
  store %String zeroinitializer, ptr %p4
  %p5 = alloca i64
  %p6 = alloca %String
  store %String zeroinitializer, ptr %p6
  %p7 = alloca %String
  store %String zeroinitializer, ptr %p7
  %p8 = alloca {}
  %parts.3.3 = alloca [5 x %String]
  %digits.0 = alloca [64 x i8]
  %part.3.3.0 = getelementptr [5 x %String], ptr %parts.3.3, i32 0, i32 0
  %part.3.3.1 = getelementptr [5 x %String], ptr %parts.3.3, i32 0, i32 1
  %part.3.3.2 = getelementptr [5 x %String], ptr %parts.3.3, i32 0, i32 2
  %part.3.3.3 = getelementptr [5 x %String], ptr %parts.3.3, i32 0, i32 3
  %part.3.3.4 = getelementptr [5 x %String], ptr %parts.3.3, i32 0, i32 4
  store i64 %arg0, ptr %p0
  %v2 = load %nova_struct_1, ptr %arg1
  %v3 = extractvalue %nova_struct_1 %v2, 0
  %v4 = extractvalue %String %v3, 2
  call void @nova_string_retain(ptr %v4)
  store %nova_struct_1 %v2, ptr %p1
  br label %bb0
bb0:
  ; hir 10 file 0 bytes 129..138 origin Source(AstNodeId(10))
  %v5 = load %nova_struct_1, ptr %p1
  %v6 = extractvalue %nova_struct_1 %v5, 1
  store i1 %v6, ptr %p2
  ; hir 13 file 0 bytes 129..150 origin Source(AstNodeId(13))
  %v7 = load i1, ptr %p2
  br i1 %v7, label %bb1, label %bb2
bb1:
  ; hir 11 file 0 bytes 141..144 origin Source(AstNodeId(11))
  %v8 = extractvalue %String { ptr @nova_str_0, i64 1, ptr null }, 2
  call void @nova_string_retain(ptr %v8)
  call void @nova_string_element_release(ptr %p3)
  store %String { ptr @nova_str_0, i64 1, ptr null }, ptr %p3
  ; hir 11 file 0 bytes 141..144 origin Source(AstNodeId(11))
  br label %bb3
bb2:
  ; hir 12 file 0 bytes 147..150 origin Source(AstNodeId(12))
  %v9 = extractvalue %String { ptr @nova_str_1, i64 1, ptr null }, 2
  call void @nova_string_retain(ptr %v9)
  call void @nova_string_element_release(ptr %p3)
  store %String { ptr @nova_str_1, i64 1, ptr null }, ptr %p3
  ; hir 12 file 0 bytes 147..150 origin Source(AstNodeId(12))
  br label %bb3
bb3:
  ; hir 14 file 0 bytes 116..150 origin Source(AstNodeId(14))
  %v10 = load %String, ptr %p3
  %v11 = extractvalue %String %v10, 2
  call void @nova_string_retain(ptr %v11)
  call void @nova_string_element_release(ptr %p4)
  store %String %v10, ptr %p4
  ; hir 18 file 0 bytes 166..176 origin Source(AstNodeId(18))
  %v12 = load i64, ptr %p0
  %v13 = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %v12, i64 1)
  %v14 = extractvalue { i64, i1 } %v13, 0
  %v15 = extractvalue { i64, i1 } %v13, 1
  br i1 %v15, label %panic.v16, label %ok.v16
panic.v16:
  call void @nova_panic(i32 3, i32 0, i32 166, i32 176)
  unreachable
ok.v16:
  store i64 %v14, ptr %p5
  ; hir 25 file 0 bytes 193..202 origin Source(AstNodeId(25))
  %v17 = load %nova_struct_1, ptr %p1
  %v18 = extractvalue %nova_struct_1 %v17, 0
  %v19 = extractvalue %String %v18, 2
  call void @nova_string_retain(ptr %v19)
  call void @nova_string_element_release(ptr %p6)
  store %String %v18, ptr %p6
  ; hir 27 file 0 bytes 163..204 origin Source(AstNodeId(27))
  %v20 = load i64, ptr %p5
  call void @nova_format_padded(ptr %part.3.3.0, ptr %digits.0, i64 %v20, i32 0, i32 2)
  %v21 = extractvalue %String { ptr @nova_str_2, i64 2, ptr null }, 2
  call void @nova_string_retain(ptr %v21)
  store %String { ptr @nova_str_2, i64 2, ptr null }, ptr %part.3.3.1
  %v22 = load %String, ptr %p4
  %v23 = extractvalue %String %v22, 2
  call void @nova_string_retain(ptr %v23)
  store %String %v22, ptr %part.3.3.2
  %v24 = extractvalue %String { ptr @nova_str_3, i64 2, ptr null }, 2
  call void @nova_string_retain(ptr %v24)
  store %String { ptr @nova_str_3, i64 2, ptr null }, ptr %part.3.3.3
  %v25 = load %String, ptr %p6
  %v26 = extractvalue %String %v25, 2
  call void @nova_string_retain(ptr %v26)
  store %String %v25, ptr %part.3.3.4
  call void @nova_string_element_release(ptr %p7)
  call void @nova_concat(ptr %p7, ptr %parts.3.3, i64 5, i32 0, i32 163, i32 204)
  ; hir 28 file 0 bytes 155..205 origin Source(AstNodeId(28))
  %v27 = load %String, ptr %p7
  %v28 = extractvalue %String %v27, 0
  %v29 = extractvalue %String %v27, 1
  call void @nova_output(ptr %v28, i64 %v29, i32 1, i32 0, i32 155, i32 205)
  store {} zeroinitializer, ptr %p8
  br label %bb4
bb4:
  ; hir 30 file 0 bytes 110..207 origin Source(AstNodeId(30))
  call void @nova_string_element_release(ptr %p7)
  store %String zeroinitializer, ptr %p7
  ; hir 30 file 0 bytes 110..207 origin Source(AstNodeId(30))
  call void @nova_string_element_release(ptr %p6)
  store %String zeroinitializer, ptr %p6
  ; hir 30 file 0 bytes 110..207 origin Source(AstNodeId(30))
  call void @nova_string_element_release(ptr %p4)
  store %String zeroinitializer, ptr %p4
  ; hir 30 file 0 bytes 110..207 origin Source(AstNodeId(30))
  call void @nova_string_element_release(ptr %p3)
  store %String zeroinitializer, ptr %p3
  ; hir 32 file 0 bytes 70..207 origin Source(AstNodeId(31))
  call void @nova_release_product_1(ptr %p1)
  store %nova_struct_1 zeroinitializer, ptr %p1
  ; hir 32 file 0 bytes 70..207 origin Source(AstNodeId(31))
  ret void
}
define internal fastcc void @nova_fn_2() {
entry:
  %p0 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p0
  %p1 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p1
  %p2 = alloca %Array
  store %Array zeroinitializer, ptr %p2
  %p3 = alloca %Array
  store %Array zeroinitializer, ptr %p3
  %p4 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p4
  %p5 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p5
  %p6 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p6
  %p7 = alloca ptr
  %p8 = alloca {}
  %visit.cursor.0.10 = alloca i64
  %visit.key.0.10 = alloca ptr
  %visit.value.0.10 = alloca ptr
  br label %bb0
bb0:
  ; hir 36 file 0 bytes 239..259 origin Source(AstNodeId(35))
  %v30 = insertvalue %nova_struct_1 zeroinitializer, %String { ptr @nova_str_4, i64 5, ptr null }, 0
  %v31 = insertvalue %nova_struct_1 %v30, i1 false, 1
  call void @nova_release_product_1(ptr %p0)
  store %nova_struct_1 %v31, ptr %p0
  ; hir 40 file 0 bytes 261..282 origin Source(AstNodeId(39))
  %v32 = insertvalue %nova_struct_1 zeroinitializer, %String { ptr @nova_str_5, i64 6, ptr null }, 0
  %v33 = insertvalue %nova_struct_1 %v32, i1 false, 1
  call void @nova_release_product_1(ptr %p1)
  store %nova_struct_1 %v33, ptr %p1
  ; hir 41 file 0 bytes 238..283 origin Source(AstNodeId(40))
  %v34 = call ptr @nova_array_new_owned(i64 2, i64 ptrtoint (ptr getelementptr (%nova_struct_1, ptr null, i64 1) to i64), ptr @nova_retain_product_1, ptr @nova_release_product_1, i32 0, i32 238, i32 283)
  %v35 = call ptr @nova_array_data(ptr %v34)
  %v36 = load %nova_struct_1, ptr %p0
  store %nova_struct_1 zeroinitializer, ptr %p0
  %v37 = getelementptr %nova_struct_1, ptr %v35, i64 0
  store %nova_struct_1 %v36, ptr %v37
  %v38 = load %nova_struct_1, ptr %p1
  store %nova_struct_1 zeroinitializer, ptr %p1
  %v39 = getelementptr %nova_struct_1, ptr %v35, i64 1
  store %nova_struct_1 %v38, ptr %v39
  call void @nova_array_set_initialized(ptr %v34, i64 2)
  %v40 = insertvalue %Array zeroinitializer, ptr %v34, 0
  %v41 = insertvalue %Array %v40, i64 2, 1
  %v42 = insertvalue %Array %v41, i64 2, 2
  call void @nova_array_element_release(ptr %p2)
  store %Array %v42, ptr %p2
  ; hir 42 file 0 bytes 226..283 origin Source(AstNodeId(41))
  %v43 = load %Array, ptr %p2
  %v44 = extractvalue %Array %v43, 0
  call void @nova_array_retain(ptr %v44)
  call void @nova_array_element_release(ptr %p3)
  store %Array %v43, ptr %p3
  ; hir 46 file 0 bytes 288..301 origin Source(AstNodeId(45))
  %v45 = load %Array, ptr %p3
  %v46 = sext i32 0 to i64
  %v47 = extractvalue %Array %v45, 1
  %v48 = icmp uge i64 %v46, %v47
  br i1 %v48, label %panic.v49, label %ok.v49
panic.v49:
  call void @nova_panic(i32 5, i32 0, i32 288, i32 296)
  unreachable
ok.v49:
  %v50 = extractvalue %Array %v45, 1
  %v51 = extractvalue %Array %v45, 2
  %v52 = extractvalue %Array %v45, 0
  %v53 = call ptr @nova_array_prepare_write(ptr %v52, i64 %v50, i64 %v51, i64 %v51, i64 ptrtoint (ptr getelementptr (%nova_struct_1, ptr null, i64 1) to i64), ptr @nova_retain_product_1, ptr @nova_release_product_1, i32 0, i32 288, i32 296)
  %v54 = insertvalue %Array %v45, ptr %v53, 0
  store %Array %v54, ptr %p3
  %v55 = call ptr @nova_array_data(ptr %v53)
  %v56 = getelementptr %nova_struct_1, ptr %v55, i64 %v46
  %v57 = getelementptr %nova_struct_1, ptr %v56, i32 0, i32 1
  store i1 true, ptr %v57
  ; hir 52 file 0 bytes 324..346 origin Source(AstNodeId(51))
  %v58 = insertvalue %nova_struct_1 zeroinitializer, %String { ptr @nova_str_6, i64 7, ptr null }, 0
  %v59 = insertvalue %nova_struct_1 %v58, i1 false, 1
  call void @nova_release_product_1(ptr %p4)
  store %nova_struct_1 %v59, ptr %p4
  ; hir 53 file 0 bytes 313..346 origin Source(AstNodeId(52))
  %v60 = load %nova_struct_1, ptr %p4
  %v61 = extractvalue %nova_struct_1 %v60, 0
  %v62 = extractvalue %String %v61, 2
  call void @nova_string_retain(ptr %v62)
  call void @nova_release_product_1(ptr %p5)
  store %nova_struct_1 %v60, ptr %p5
  ; hir 57 file 0 bytes 362..371 origin Source(AstNodeId(56))
  %v63 = load %nova_struct_1, ptr %p5
  store %nova_struct_1 zeroinitializer, ptr %p5
  call void @nova_release_product_1(ptr %p6)
  store %nova_struct_1 %v63, ptr %p6
  ; hir 58 file 0 bytes 351..372 origin Source(AstNodeId(57))
  %v64 = load %Array, ptr %p3
  %v65 = load %nova_struct_1, ptr %p6
  %v66 = extractvalue %Array %v64, 1
  %v67 = extractvalue %Array %v64, 2
  %v68 = add i64 %v66, 1
  %v69 = icmp ugt i64 %v68, 9223372036854775807
  br i1 %v69, label %panic.v70, label %ok.v70
panic.v70:
  call void @nova_panic(i32 6, i32 0, i32 351, i32 372)
  unreachable
ok.v70:
  %v71 = icmp eq i64 %v66, %v67
  %v72 = icmp eq i64 %v67, 0
  %v73 = mul i64 %v67, 2
  %v74 = icmp ugt i64 %v73, 9223372036854775807
  %v75 = select i1 %v74, i64 9223372036854775807, i64 %v73
  %v76 = select i1 %v72, i64 1, i64 %v75
  %v77 = select i1 %v71, i64 %v76, i64 %v67
  %v78 = extractvalue %Array %v64, 0
  %v79 = call ptr @nova_array_prepare_write(ptr %v78, i64 %v66, i64 %v67, i64 %v77, i64 ptrtoint (ptr getelementptr (%nova_struct_1, ptr null, i64 1) to i64), ptr @nova_retain_product_1, ptr @nova_release_product_1, i32 0, i32 351, i32 372)
  %v80 = call ptr @nova_array_data(ptr %v79)
  %v81 = getelementptr %nova_struct_1, ptr %v80, i64 %v66
  store %nova_struct_1 zeroinitializer, ptr %p6
  store %nova_struct_1 %v65, ptr %v81
  call void @nova_array_set_initialized(ptr %v79, i64 %v68)
  %v82 = insertvalue %Array %v64, ptr %v79, 0
  %v83 = insertvalue %Array %v82, i64 %v68, 1
  %v84 = insertvalue %Array %v83, i64 %v77, 2
  store %Array %v84, ptr %p3
  ; hir 62 file 0 bytes 391..395 origin Source(AstNodeId(61))
  store ptr @nova_fn_1, ptr %p7
  ; hir 63 file 0 bytes 377..396 origin Source(AstNodeId(62))
  %v85 = load %Array, ptr %p3
  %v86 = load ptr, ptr %p7
  store i64 0, ptr %visit.cursor.0.10
  br label %visit.next.0.10
visit.next.0.10:
  %v87 = extractvalue %Array %v85, 1
  %v88 = load i64, ptr %visit.cursor.0.10
  %v89 = icmp ult i64 %v88, %v87
  br i1 %v89, label %visit.entry.0.10, label %visit.done.0.10
visit.entry.0.10:
  %v90 = extractvalue %Array %v85, 0
  %v91 = call ptr @nova_array_data(ptr %v90)
  %v92 = getelementptr %nova_struct_1, ptr %v91, i64 %v88
  %v93 = add i64 %v88, 1
  store i64 %v93, ptr %visit.cursor.0.10
  call fastcc void %v86(i64 %v88, ptr %v92)
  br label %visit.next.0.10
visit.done.0.10:
  store {} zeroinitializer, ptr %p8
  ; hir 65 file 0 bytes 220..398 origin Source(AstNodeId(64))
  call void @nova_release_product_1(ptr %p6)
  store %nova_struct_1 zeroinitializer, ptr %p6
  ; hir 65 file 0 bytes 220..398 origin Source(AstNodeId(64))
  call void @nova_release_product_1(ptr %p5)
  store %nova_struct_1 zeroinitializer, ptr %p5
  ; hir 65 file 0 bytes 220..398 origin Source(AstNodeId(64))
  call void @nova_release_product_1(ptr %p4)
  store %nova_struct_1 zeroinitializer, ptr %p4
  ; hir 65 file 0 bytes 220..398 origin Source(AstNodeId(64))
  %v94 = load %Array, ptr %p3
  %v95 = extractvalue %Array %v94, 0
  call void @nova_array_release(ptr %v95)
  store %Array zeroinitializer, ptr %p3
  ; hir 65 file 0 bytes 220..398 origin Source(AstNodeId(64))
  %v96 = load %Array, ptr %p2
  %v97 = extractvalue %Array %v96, 0
  call void @nova_array_release(ptr %v97)
  store %Array zeroinitializer, ptr %p2
  ; hir 65 file 0 bytes 220..398 origin Source(AstNodeId(64))
  call void @nova_release_product_1(ptr %p1)
  store %nova_struct_1 zeroinitializer, ptr %p1
  ; hir 65 file 0 bytes 220..398 origin Source(AstNodeId(64))
  call void @nova_release_product_1(ptr %p0)
  store %nova_struct_1 zeroinitializer, ptr %p0
  ; hir 67 file 0 bytes 208..398 origin Source(AstNodeId(65))
  ret void
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_2()
  ret void
}
@nova_str_0 = private unnamed_addr constant [1 x i8] c"\78", align 1
@nova_str_1 = private unnamed_addr constant [1 x i8] c"\20", align 1
@nova_str_2 = private unnamed_addr constant [2 x i8] c"\20\5B", align 1
@nova_str_3 = private unnamed_addr constant [2 x i8] c"\5D\20", align 1
@nova_str_4 = private unnamed_addr constant [5 x i8] c"\62\75\69\6C\64", align 1
@nova_str_5 = private unnamed_addr constant [6 x i8] c"\72\65\76\69\65\77", align 1
@nova_str_6 = private unnamed_addr constant [7 x i8] c"\70\75\62\6C\69\73\68", align 1
