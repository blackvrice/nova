; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare ptr @nova_map_new(i64, i64, ptr, ptr, ptr, ptr, i32, i32, i32)
declare i32 @nova_map_next(ptr, ptr, ptr, ptr)
declare i64 @nova_map_length(ptr)
declare i32 @nova_map_insert(ptr, ptr, ptr, ptr)
declare i32 @nova_map_remove(ptr, ptr, ptr)
declare void @nova_map_retain(ptr)
declare void @nova_map_element_retain(ptr)
declare void @nova_map_element_release(ptr)
declare i64 @nova_map_hash_bool(ptr)
declare i32 @nova_map_equal_bool(ptr, ptr)
declare i64 @nova_map_hash_i8(ptr)
declare i32 @nova_map_equal_i8(ptr, ptr)
declare i64 @nova_map_hash_i16(ptr)
declare i32 @nova_map_equal_i16(ptr, ptr)
declare i64 @nova_map_hash_i32(ptr)
declare i32 @nova_map_equal_i32(ptr, ptr)
declare i64 @nova_map_hash_i64(ptr)
declare i32 @nova_map_equal_i64(ptr, ptr)
declare i64 @nova_map_hash_string(ptr)
declare i32 @nova_map_equal_string(ptr, ptr)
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
%nova_enum_11 = type { i32, [1 x i32] }
%nova_variant_11_0 = type { i32 }
%nova_variant_11_1 = type {  }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
define internal fastcc void @nova_fn_1() {
entry:
  %enum.tmp.11 = alloca %nova_enum_11
  %p0 = alloca ptr
  store ptr zeroinitializer, ptr %p0
  %p1 = alloca ptr
  store ptr zeroinitializer, ptr %p1
  %p2 = alloca %Array
  store %Array zeroinitializer, ptr %p2
  %p3 = alloca %Array
  store %Array zeroinitializer, ptr %p3
  %p4 = alloca i32
  %p5 = alloca i32
  %p6 = alloca i1
  %p7 = alloca i32
  %p8 = alloca i32
  %p9 = alloca i32
  %p10 = alloca %nova_enum_11
  %p11 = alloca %nova_enum_11
  %p12 = alloca i32
  %p13 = alloca i32
  %p14 = alloca i32
  %p15 = alloca i32
  %p16 = alloca %nova_enum_11
  %p17 = alloca %nova_enum_11
  %p18 = alloca i32
  %p19 = alloca i32
  %p20 = alloca i1
  %p21 = alloca i32
  %p22 = alloca %nova_enum_11
  %p23 = alloca %nova_enum_11
  %p24 = alloca i32
  %p25 = alloca i32
  %p26 = alloca %String
  store %String zeroinitializer, ptr %p26
  %p27 = alloca {}
  %p28 = alloca i1
  %map.key.2.3 = alloca i32
  %map.old.2.3 = alloca i32
  %map.key.5.3 = alloca i32
  %map.old.5.3 = alloca i32
  %map.value.5.3 = alloca i32
  %map.key.9.1 = alloca i32
  %map.old.9.1 = alloca i32
  %parts.12.1 = alloca [3 x %String]
  %digits.0 = alloca [64 x i8]
  %digits.1 = alloca [64 x i8]
  %part.12.1.0 = getelementptr [3 x %String], ptr %parts.12.1, i32 0, i32 0
  %part.12.1.1 = getelementptr [3 x %String], ptr %parts.12.1, i32 0, i32 1
  %part.12.1.2 = getelementptr [3 x %String], ptr %parts.12.1, i32 0, i32 2
  br label %bb0
bb0:
  ; hir 4 file 0 bytes 62..72 origin Source(AstNodeId(4))
  %v0 = call ptr @nova_map_new(i64 ptrtoint (ptr getelementptr (i32, ptr null, i64 1) to i64), i64 ptrtoint (ptr getelementptr (i32, ptr null, i64 1) to i64), ptr @nova_map_hash_i32, ptr @nova_map_equal_i32, ptr null, ptr null, i32 0, i32 62, i32 72)
  call void @nova_map_element_release(ptr %p0)
  store ptr %v0, ptr %p0
  ; hir 5 file 0 bytes 31..72 origin Source(AstNodeId(5))
  %v1 = load ptr, ptr %p0
  store ptr zeroinitializer, ptr %p0
  call void @nova_map_element_release(ptr %p1)
  store ptr %v1, ptr %p1
  ; hir 11 file 0 bytes 89..104 origin Source(AstNodeId(11))
  %v2 = call ptr @nova_array_new(i64 5, i64 ptrtoint (ptr getelementptr (i32, ptr null, i64 1) to i64), i32 0, i32 89, i32 104)
  %v3 = call ptr @nova_array_data(ptr %v2)
  %v4 = getelementptr i32, ptr %v3, i64 0
  store i32 2, ptr %v4
  %v5 = getelementptr i32, ptr %v3, i64 1
  store i32 4, ptr %v5
  %v6 = getelementptr i32, ptr %v3, i64 2
  store i32 2, ptr %v6
  %v7 = getelementptr i32, ptr %v3, i64 3
  store i32 2, ptr %v7
  %v8 = getelementptr i32, ptr %v3, i64 4
  store i32 4, ptr %v8
  %v9 = insertvalue %Array zeroinitializer, ptr %v2, 0
  %v10 = insertvalue %Array %v9, i64 5, 1
  %v11 = insertvalue %Array %v10, i64 5, 2
  call void @nova_array_element_release(ptr %p2)
  store %Array %v11, ptr %p2
  ; hir 12 file 0 bytes 77..104 origin Source(AstNodeId(12))
  %v12 = load %Array, ptr %p2
  %v13 = extractvalue %Array %v12, 0
  call void @nova_array_retain(ptr %v13)
  call void @nova_array_element_release(ptr %p3)
  store %Array %v12, ptr %p3
  ; hir 14 file 0 bytes 118..119 origin Source(AstNodeId(14))
  store i32 0, ptr %p4
  ; hir 15 file 0 bytes 126..127 origin Source(AstNodeId(15))
  store i32 5, ptr %p5
  ; hir 36 file 0 bytes 109..270 origin Source(AstNodeId(36))
  br label %bb2
bb1:
  ; hir 36 file 0 bytes 109..270 origin Source(AstNodeId(36))
  %v14 = load i32, ptr %p4
  %v15 = load i32, ptr %p5
  %v16 = icmp slt i32 %v14, %v15
  store i1 %v16, ptr %p6
  ; hir 36 file 0 bytes 109..270 origin Source(AstNodeId(36))
  %v17 = load i1, ptr %p6
  br i1 %v17, label %bb2, label %bb4
bb2:
  ; hir 13 file 0 bytes 113..114 origin Source(AstNodeId(13))
  %v18 = load i32, ptr %p4
  store i32 %v18, ptr %p7
  ; hir 18 file 0 bytes 149..157 origin Source(AstNodeId(18))
  %v19 = load %Array, ptr %p3
  %v20 = load i32, ptr %p7
  %v21 = sext i32 %v20 to i64
  %v22 = extractvalue %Array %v19, 1
  %v23 = icmp uge i64 %v21, %v22
  br i1 %v23, label %panic.v24, label %ok.v24
panic.v24:
  call void @nova_panic(i32 5, i32 0, i32 149, i32 157)
  unreachable
ok.v24:
  %v25 = extractvalue %Array %v19, 0
  %v26 = call ptr @nova_array_data(ptr %v25)
  %v27 = getelementptr i32, ptr %v26, i64 %v21
  %v28 = load i32, ptr %v27
  store i32 %v28, ptr %p8
  ; hir 19 file 0 bytes 138..157 origin Source(AstNodeId(19))
  %v29 = load i32, ptr %p8
  store i32 %v29, ptr %p9
  ; hir 23 file 0 bytes 179..201 origin Source(AstNodeId(23))
  %v30 = load ptr, ptr %p1
  %v31 = load i32, ptr %p9
  store i32 %v31, ptr %map.key.2.3
  store i32 zeroinitializer, ptr %map.old.2.3
  %v32 = call i32 @nova_map_remove(ptr %v30, ptr %map.key.2.3, ptr %map.old.2.3)
  %v33 = icmp ne i32 %v32, 0
  %v34 = load i32, ptr %map.old.2.3
  store %nova_enum_11 zeroinitializer, ptr %enum.tmp.11
  %v35 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 0
  store i32 0, ptr %v35
  %v36 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 1
  %v37 = getelementptr %nova_variant_11_0, ptr %v36, i32 0, i32 0
  store i32 %v34, ptr %v37
  %v38 = load %nova_enum_11, ptr %enum.tmp.11
  %v39 = insertvalue %nova_enum_11 zeroinitializer, i32 1, 0
  %v40 = select i1 %v33, %nova_enum_11 %v38, %nova_enum_11 %v39
  store %nova_enum_11 %v40, ptr %p10
  ; hir 23 file 0 bytes 179..201 origin Source(AstNodeId(23))
  %v41 = load %nova_enum_11, ptr %p10
  store %nova_enum_11 %v41, ptr %p11
  ; hir 25 file 0 bytes 179..206 origin Source(AstNodeId(25))
  %v42 = load %nova_enum_11, ptr %p11
  %v43 = extractvalue %nova_enum_11 %v42, 0
  switch i32 %v43, label %match.invalid.2 [
    i32 0, label %bb7
    i32 1, label %bb6
  ]
match.invalid.2:
  unreachable
bb3:
  ; hir 36 file 0 bytes 109..270 origin Source(AstNodeId(36))
  %v44 = load i32, ptr %p4
  %v45 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v44, i32 1)
  %v46 = extractvalue { i32, i1 } %v45, 0
  %v47 = extractvalue { i32, i1 } %v45, 1
  br i1 %v47, label %panic.v48, label %ok.v48
panic.v48:
  call void @nova_panic(i32 1, i32 0, i32 109, i32 270)
  unreachable
ok.v48:
  store i32 %v46, ptr %p4
  ; hir 36 file 0 bytes 109..270 origin Source(AstNodeId(36))
  br label %bb1
bb4:
  ; hir 38 file 0 bytes 287..288 origin Source(AstNodeId(38))
  store i32 1, ptr %p18
  ; hir 39 file 0 bytes 297..298 origin Source(AstNodeId(39))
  store i32 4, ptr %p19
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  br label %bb9
bb5:
  ; hir 26 file 0 bytes 166..206 origin Source(AstNodeId(26))
  %v49 = load i32, ptr %p12
  store i32 %v49, ptr %p13
  ; hir 29 file 0 bytes 247..251 origin Source(AstNodeId(29))
  %v50 = load i32, ptr %p9
  store i32 %v50, ptr %p14
  ; hir 32 file 0 bytes 253..263 origin Source(AstNodeId(32))
  %v51 = load i32, ptr %p13
  %v52 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v51, i32 1)
  %v53 = extractvalue { i32, i1 } %v52, 0
  %v54 = extractvalue { i32, i1 } %v52, 1
  br i1 %v54, label %panic.v55, label %ok.v55
panic.v55:
  call void @nova_panic(i32 1, i32 0, i32 253, i32 263)
  unreachable
ok.v55:
  store i32 %v53, ptr %p15
  ; hir 33 file 0 bytes 230..264 origin Source(AstNodeId(33))
  %v56 = load ptr, ptr %p1
  %v57 = load i32, ptr %p14
  store i32 %v57, ptr %map.key.5.3
  store i32 zeroinitializer, ptr %map.old.5.3
  %v58 = load i32, ptr %p15
  store i32 %v58, ptr %map.value.5.3
  %v59 = call i32 @nova_map_insert(ptr %v56, ptr %map.key.5.3, ptr %map.value.5.3, ptr %map.old.5.3)
  %v60 = icmp ne i32 %v59, 0
  %v61 = load i32, ptr %map.old.5.3
  store %nova_enum_11 zeroinitializer, ptr %enum.tmp.11
  %v62 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 0
  store i32 0, ptr %v62
  %v63 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 1
  %v64 = getelementptr %nova_variant_11_0, ptr %v63, i32 0, i32 0
  store i32 %v61, ptr %v64
  %v65 = load %nova_enum_11, ptr %enum.tmp.11
  %v66 = insertvalue %nova_enum_11 zeroinitializer, i32 1, 0
  %v67 = select i1 %v60, %nova_enum_11 %v65, %nova_enum_11 %v66
  store %nova_enum_11 %v67, ptr %p16
  ; hir 34 file 0 bytes 215..264 origin Source(AstNodeId(34))
  %v68 = load %nova_enum_11, ptr %p16
  store %nova_enum_11 %v68, ptr %p17
  ; hir 36 file 0 bytes 109..270 origin Source(AstNodeId(36))
  br label %bb3
bb6:
  ; hir 24 file 0 bytes 205..206 origin Source(AstNodeId(24))
  store i32 0, ptr %p12
  ; hir 24 file 0 bytes 205..206 origin Source(AstNodeId(24))
  br label %bb5
bb7:
  ; hir 25 file 0 bytes 179..206 origin Source(AstNodeId(25))
  %v69 = load %nova_enum_11, ptr %p11
  store %nova_enum_11 %v69, ptr %enum.tmp.11
  %v70 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 1
  %v71 = getelementptr %nova_variant_11_0, ptr %v70, i32 0, i32 0
  %v72 = load i32, ptr %v71
  store i32 %v72, ptr %p12
  ; hir 25 file 0 bytes 179..206 origin Source(AstNodeId(25))
  br label %bb5
bb8:
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  %v73 = load i32, ptr %p18
  %v74 = load i32, ptr %p19
  %v75 = icmp sle i32 %v73, %v74
  store i1 %v75, ptr %p20
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  %v76 = load i1, ptr %p20
  br i1 %v76, label %bb9, label %bb11
bb9:
  ; hir 37 file 0 bytes 279..283 origin Source(AstNodeId(37))
  %v77 = load i32, ptr %p18
  store i32 %v77, ptr %p21
  ; hir 43 file 0 bytes 321..343 origin Source(AstNodeId(43))
  %v78 = load ptr, ptr %p1
  %v79 = load i32, ptr %p21
  store i32 %v79, ptr %map.key.9.1
  store i32 zeroinitializer, ptr %map.old.9.1
  %v80 = call i32 @nova_map_remove(ptr %v78, ptr %map.key.9.1, ptr %map.old.9.1)
  %v81 = icmp ne i32 %v80, 0
  %v82 = load i32, ptr %map.old.9.1
  store %nova_enum_11 zeroinitializer, ptr %enum.tmp.11
  %v83 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 0
  store i32 0, ptr %v83
  %v84 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 1
  %v85 = getelementptr %nova_variant_11_0, ptr %v84, i32 0, i32 0
  store i32 %v82, ptr %v85
  %v86 = load %nova_enum_11, ptr %enum.tmp.11
  %v87 = insertvalue %nova_enum_11 zeroinitializer, i32 1, 0
  %v88 = select i1 %v81, %nova_enum_11 %v86, %nova_enum_11 %v87
  store %nova_enum_11 %v88, ptr %p22
  ; hir 43 file 0 bytes 321..343 origin Source(AstNodeId(43))
  %v89 = load %nova_enum_11, ptr %p22
  store %nova_enum_11 %v89, ptr %p23
  ; hir 45 file 0 bytes 321..348 origin Source(AstNodeId(45))
  %v90 = load %nova_enum_11, ptr %p23
  %v91 = extractvalue %nova_enum_11 %v90, 0
  switch i32 %v91, label %match.invalid.9 [
    i32 0, label %bb14
    i32 1, label %bb13
  ]
match.invalid.9:
  unreachable
bb10:
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  %v92 = load i32, ptr %p18
  %v93 = load i32, ptr %p19
  %v94 = icmp eq i32 %v92, %v93
  store i1 %v94, ptr %p28
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  %v95 = load i1, ptr %p28
  br i1 %v95, label %bb11, label %bb16
bb11:
  ; hir 58 file 0 bytes 25..392 origin Source(AstNodeId(58))
  %v96 = load %Array, ptr %p3
  %v97 = extractvalue %Array %v96, 0
  call void @nova_array_release(ptr %v97)
  store %Array zeroinitializer, ptr %p3
  ; hir 58 file 0 bytes 25..392 origin Source(AstNodeId(58))
  %v98 = load %Array, ptr %p2
  %v99 = extractvalue %Array %v98, 0
  call void @nova_array_release(ptr %v99)
  store %Array zeroinitializer, ptr %p2
  ; hir 58 file 0 bytes 25..392 origin Source(AstNodeId(58))
  call void @nova_map_element_release(ptr %p1)
  store ptr zeroinitializer, ptr %p1
  ; hir 58 file 0 bytes 25..392 origin Source(AstNodeId(58))
  call void @nova_map_element_release(ptr %p0)
  store ptr zeroinitializer, ptr %p0
  ; hir 60 file 0 bytes 13..392 origin Source(AstNodeId(59))
  ret void
bb12:
  ; hir 46 file 0 bytes 309..348 origin Source(AstNodeId(46))
  %v100 = load i32, ptr %p24
  store i32 %v100, ptr %p25
  ; hir 53 file 0 bytes 365..383 origin Source(AstNodeId(53))
  %v101 = load i32, ptr %p21
  %v102 = sext i32 %v101 to i64
  call void @nova_format_padded(ptr %part.12.1.0, ptr %digits.0, i64 %v102, i32 1, i32 1)
  %v103 = extractvalue %String { ptr @nova_str_0, i64 2, ptr null }, 2
  call void @nova_string_retain(ptr %v103)
  store %String { ptr @nova_str_0, i64 2, ptr null }, ptr %part.12.1.1
  %v104 = load i32, ptr %p25
  %v105 = sext i32 %v104 to i64
  call void @nova_format_padded(ptr %part.12.1.2, ptr %digits.1, i64 %v105, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p26)
  call void @nova_concat(ptr %p26, ptr %parts.12.1, i64 3, i32 0, i32 365, i32 383)
  ; hir 54 file 0 bytes 357..384 origin Source(AstNodeId(54))
  %v106 = load %String, ptr %p26
  %v107 = extractvalue %String %v106, 0
  %v108 = extractvalue %String %v106, 1
  call void @nova_output(ptr %v107, i64 %v108, i32 1, i32 0, i32 357, i32 384)
  store {} zeroinitializer, ptr %p27
  br label %bb15
bb13:
  ; hir 44 file 0 bytes 347..348 origin Source(AstNodeId(44))
  store i32 0, ptr %p24
  ; hir 44 file 0 bytes 347..348 origin Source(AstNodeId(44))
  br label %bb12
bb14:
  ; hir 45 file 0 bytes 321..348 origin Source(AstNodeId(45))
  %v109 = load %nova_enum_11, ptr %p23
  store %nova_enum_11 %v109, ptr %enum.tmp.11
  %v110 = getelementptr %nova_enum_11, ptr %enum.tmp.11, i32 0, i32 1
  %v111 = getelementptr %nova_variant_11_0, ptr %v110, i32 0, i32 0
  %v112 = load i32, ptr %v111
  store i32 %v112, ptr %p24
  ; hir 45 file 0 bytes 321..348 origin Source(AstNodeId(45))
  br label %bb12
bb15:
  ; hir 56 file 0 bytes 299..390 origin Source(AstNodeId(56))
  call void @nova_string_element_release(ptr %p26)
  store %String zeroinitializer, ptr %p26
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  br label %bb10
bb16:
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  %v113 = load i32, ptr %p18
  %v114 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v113, i32 1)
  %v115 = extractvalue { i32, i1 } %v114, 0
  %v116 = extractvalue { i32, i1 } %v114, 1
  br i1 %v116, label %panic.v117, label %ok.v117
panic.v117:
  call void @nova_panic(i32 1, i32 0, i32 275, i32 390)
  unreachable
ok.v117:
  store i32 %v115, ptr %p18
  ; hir 57 file 0 bytes 275..390 origin Source(AstNodeId(57))
  br label %bb8
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_1()
  ret void
}
@nova_str_0 = private unnamed_addr constant [2 x i8] c"\3A\20", align 1
