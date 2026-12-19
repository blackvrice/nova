; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
%nova_enum_10 = type { i32, [1 x i32] }
%nova_variant_10_0 = type { i32 }
%nova_variant_10_1 = type {  }
%nova_struct_1 = type { i32, i32 }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
define internal fastcc void @nova_fn_2(ptr %out, ptr %arg0, i32 %arg1) {
entry:
  %enum.tmp.10 = alloca %nova_enum_10
  %p0 = getelementptr i8, ptr %arg0, i64 0
  %p1 = alloca i32
  %p2 = alloca i1
  %p3 = alloca i1
  %p4 = alloca i32
  %p5 = alloca i1
  %p6 = alloca i32
  %p7 = alloca i32
  %p8 = alloca i32
  %p9 = alloca i32
  %p10 = alloca %nova_enum_10
  store i32 %arg1, ptr %p1
  br label %bb0
bb0:
  ; hir 11 file 0 bytes 123..129 origin Source(AstNodeId(11))
  %v0 = load i32, ptr %p1
  %v1 = icmp sle i32 %v0, 0
  store i1 %v1, ptr %p2
  ; hir 16 file 0 bytes 123..147 origin Source(AstNodeId(16))
  %v2 = load i1, ptr %p2
  br i1 %v2, label %bb2, label %bb1
bb1:
  ; hir 14 file 0 bytes 137..147 origin Source(AstNodeId(14))
  %v3 = load %nova_struct_1, ptr %p0
  %v4 = extractvalue %nova_struct_1 %v3, 0
  store i32 %v4, ptr %p4
  ; hir 15 file 0 bytes 133..147 origin Source(AstNodeId(15))
  %v5 = load i32, ptr %p1
  %v6 = load i32, ptr %p4
  %v7 = icmp sgt i32 %v5, %v6
  store i1 %v7, ptr %p5
  ; hir 16 file 0 bytes 123..147 origin Source(AstNodeId(16))
  %v8 = load i1, ptr %p5
  store i1 %v8, ptr %p3
  ; hir 16 file 0 bytes 123..147 origin Source(AstNodeId(16))
  br label %bb3
bb2:
  ; hir 16 file 0 bytes 123..147 origin Source(AstNodeId(16))
  store i1 true, ptr %p3
  ; hir 16 file 0 bytes 123..147 origin Source(AstNodeId(16))
  br label %bb3
bb3:
  ; hir 20 file 0 bytes 120..183 origin Source(AstNodeId(20))
  %v9 = load i1, ptr %p3
  br i1 %v9, label %bb4, label %bb5
bb4:
  ; hir 18 file 0 bytes 162..173 origin Source(AstNodeId(18))
  %v10 = insertvalue %nova_enum_10 zeroinitializer, i32 1, 0
  store %nova_enum_10 %v10, ptr %out
  ret void
bb5:
  ; hir 20 file 0 bytes 120..183 origin Source(AstNodeId(20))
  br label %bb6
bb6:
  ; hir 22 file 0 bytes 192..202 origin Source(AstNodeId(22))
  %v11 = load %nova_struct_1, ptr %p0
  %v12 = extractvalue %nova_struct_1 %v11, 0
  store i32 %v12, ptr %p6
  ; hir 24 file 0 bytes 192..207 origin Source(AstNodeId(24))
  %v13 = load i32, ptr %p6
  %v14 = load i32, ptr %p1
  %v15 = call { i32, i1 } @llvm.ssub.with.overflow.i32(i32 %v13, i32 %v14)
  %v16 = extractvalue { i32, i1 } %v15, 0
  %v17 = extractvalue { i32, i1 } %v15, 1
  br i1 %v17, label %panic.v18, label %ok.v18
panic.v18:
  call void @nova_panic(i32 1, i32 0, i32 192, i32 207)
  unreachable
ok.v18:
  store i32 %v16, ptr %p7
  ; hir 24 file 0 bytes 192..207 origin Source(AstNodeId(24))
  %v19 = load %nova_struct_1, ptr %p0
  %v20 = load i32, ptr %p7
  %v21 = insertvalue %nova_struct_1 %v19, i32 %v20, 0
  store %nova_struct_1 %v21, ptr %p0
  ; hir 28 file 0 bytes 240..250 origin Source(AstNodeId(28))
  %v22 = load %nova_struct_1, ptr %p0
  %v23 = extractvalue %nova_struct_1 %v22, 1
  store i32 %v23, ptr %p8
  ; hir 29 file 0 bytes 236..250 origin Source(AstNodeId(29))
  %v24 = load i32, ptr %p1
  %v25 = load i32, ptr %p8
  %v26 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v24, i32 %v25)
  %v27 = extractvalue { i32, i1 } %v26, 0
  %v28 = extractvalue { i32, i1 } %v26, 1
  br i1 %v28, label %panic.v29, label %ok.v29
panic.v29:
  call void @nova_panic(i32 1, i32 0, i32 236, i32 250)
  unreachable
ok.v29:
  store i32 %v27, ptr %p9
  ; hir 30 file 0 bytes 223..251 origin Source(AstNodeId(30))
  %v30 = load i32, ptr %p9
  store %nova_enum_10 zeroinitializer, ptr %enum.tmp.10
  %v31 = getelementptr %nova_enum_10, ptr %enum.tmp.10, i32 0, i32 0
  store i32 0, ptr %v31
  %v32 = getelementptr %nova_enum_10, ptr %enum.tmp.10, i32 0, i32 1
  %v33 = getelementptr %nova_variant_10_0, ptr %v32, i32 0, i32 0
  store i32 %v30, ptr %v33
  %v34 = load %nova_enum_10, ptr %enum.tmp.10
  store %nova_enum_10 %v34, ptr %p10
  ; hir 31 file 0 bytes 216..251 origin Source(AstNodeId(31))
  %v35 = load %nova_enum_10, ptr %p10
  store %nova_enum_10 %v35, ptr %out
  ret void
}
define internal fastcc void @nova_fn_1() {
entry:
  %enum.tmp.10 = alloca %nova_enum_10
  %p0 = alloca %nova_struct_1
  %p1 = alloca %nova_struct_1
  %p2 = alloca ptr
  %p3 = alloca i32
  %p4 = alloca %nova_enum_10
  %p5 = alloca %nova_enum_10
  %p6 = alloca i32
  %p7 = alloca i32
  %p8 = alloca ptr
  %p9 = alloca i32
  %p10 = alloca %nova_enum_10
  %p11 = alloca %nova_enum_10
  %p12 = alloca i32
  %p13 = alloca i32
  %p14 = alloca %nova_struct_1
  %p15 = alloca i32
  %p16 = alloca %String
  store %String zeroinitializer, ptr %p16
  %p17 = alloca {}
  %parts.6.3 = alloca [6 x %String]
  %digits.0 = alloca [64 x i8]
  %digits.1 = alloca [64 x i8]
  %digits.2 = alloca [64 x i8]
  %part.6.3.0 = getelementptr [6 x %String], ptr %parts.6.3, i32 0, i32 0
  %part.6.3.1 = getelementptr [6 x %String], ptr %parts.6.3, i32 0, i32 1
  %part.6.3.2 = getelementptr [6 x %String], ptr %parts.6.3, i32 0, i32 2
  %part.6.3.3 = getelementptr [6 x %String], ptr %parts.6.3, i32 0, i32 3
  %part.6.3.4 = getelementptr [6 x %String], ptr %parts.6.3, i32 0, i32 4
  %part.6.3.5 = getelementptr [6 x %String], ptr %parts.6.3, i32 0, i32 5
  br label %bb0
bb0:
  ; hir 38 file 0 bytes 289..301 origin Source(AstNodeId(38))
  %v36 = insertvalue %nova_struct_1 zeroinitializer, i32 5, 0
  %v37 = insertvalue %nova_struct_1 %v36, i32 30, 1
  store %nova_struct_1 %v37, ptr %p0
  ; hir 39 file 0 bytes 278..301 origin Source(AstNodeId(39))
  %v38 = load %nova_struct_1, ptr %p0
  store %nova_struct_1 %v38, ptr %p1
  ; hir 40 file 0 bytes 317..321 origin Source(AstNodeId(40))
  store ptr %p1, ptr %p2
  ; hir 42 file 0 bytes 327..328 origin Source(AstNodeId(42))
  store i32 3, ptr %p3
  ; hir 43 file 0 bytes 317..329 origin Source(AstNodeId(43))
  %v39 = load ptr, ptr %p2
  %v40 = load i32, ptr %p3
  call fastcc void @nova_fn_2(ptr %p4, ptr %v39, i32 %v40)
  br label %bb1
bb1:
  ; hir 43 file 0 bytes 317..329 origin Source(AstNodeId(43))
  %v41 = load %nova_enum_10, ptr %p4
  store %nova_enum_10 %v41, ptr %p5
  ; hir 45 file 0 bytes 317..334 origin Source(AstNodeId(45))
  %v42 = load %nova_enum_10, ptr %p5
  %v43 = extractvalue %nova_enum_10 %v42, 0
  switch i32 %v43, label %match.invalid.1 [
    i32 0, label %bb4
    i32 1, label %bb3
  ]
match.invalid.1:
  unreachable
bb2:
  ; hir 46 file 0 bytes 306..334 origin Source(AstNodeId(46))
  %v44 = load i32, ptr %p6
  store i32 %v44, ptr %p7
  ; hir 47 file 0 bytes 354..358 origin Source(AstNodeId(47))
  store ptr %p1, ptr %p8
  ; hir 49 file 0 bytes 364..365 origin Source(AstNodeId(49))
  store i32 4, ptr %p9
  ; hir 50 file 0 bytes 354..366 origin Source(AstNodeId(50))
  %v45 = load ptr, ptr %p8
  %v46 = load i32, ptr %p9
  call fastcc void @nova_fn_2(ptr %p10, ptr %v45, i32 %v46)
  br label %bb5
bb3:
  ; hir 44 file 0 bytes 333..334 origin Source(AstNodeId(44))
  store i32 0, ptr %p6
  ; hir 44 file 0 bytes 333..334 origin Source(AstNodeId(44))
  br label %bb2
bb4:
  ; hir 45 file 0 bytes 317..334 origin Source(AstNodeId(45))
  %v47 = load %nova_enum_10, ptr %p5
  store %nova_enum_10 %v47, ptr %enum.tmp.10
  %v48 = getelementptr %nova_enum_10, ptr %enum.tmp.10, i32 0, i32 1
  %v49 = getelementptr %nova_variant_10_0, ptr %v48, i32 0, i32 0
  %v50 = load i32, ptr %v49
  store i32 %v50, ptr %p6
  ; hir 45 file 0 bytes 317..334 origin Source(AstNodeId(45))
  br label %bb2
bb5:
  ; hir 50 file 0 bytes 354..366 origin Source(AstNodeId(50))
  %v51 = load %nova_enum_10, ptr %p10
  store %nova_enum_10 %v51, ptr %p11
  ; hir 52 file 0 bytes 354..371 origin Source(AstNodeId(52))
  %v52 = load %nova_enum_10, ptr %p11
  %v53 = extractvalue %nova_enum_10 %v52, 0
  switch i32 %v53, label %match.invalid.5 [
    i32 0, label %bb8
    i32 1, label %bb7
  ]
match.invalid.5:
  unreachable
bb6:
  ; hir 53 file 0 bytes 339..371 origin Source(AstNodeId(53))
  %v54 = load i32, ptr %p12
  store i32 %v54, ptr %p13
  ; hir 62 file 0 bytes 424..428 origin Source(AstNodeId(62))
  %v55 = load %nova_struct_1, ptr %p1
  store %nova_struct_1 %v55, ptr %p14
  ; hir 63 file 0 bytes 424..434 origin Source(AstNodeId(63))
  %v56 = load %nova_struct_1, ptr %p14
  %v57 = extractvalue %nova_struct_1 %v56, 0
  store i32 %v57, ptr %p15
  ; hir 65 file 0 bytes 384..436 origin Source(AstNodeId(65))
  %v58 = extractvalue %String { ptr @nova_str_0, i64 5, ptr null }, 2
  call void @nova_string_retain(ptr %v58)
  store %String { ptr @nova_str_0, i64 5, ptr null }, ptr %part.6.3.0
  %v59 = load i32, ptr %p7
  %v60 = sext i32 %v59 to i64
  call void @nova_format_padded(ptr %part.6.3.1, ptr %digits.0, i64 %v60, i32 1, i32 1)
  %v61 = extractvalue %String { ptr @nova_str_1, i64 10, ptr null }, 2
  call void @nova_string_retain(ptr %v61)
  store %String { ptr @nova_str_1, i64 10, ptr null }, ptr %part.6.3.2
  %v62 = load i32, ptr %p13
  %v63 = sext i32 %v62 to i64
  call void @nova_format_padded(ptr %part.6.3.3, ptr %digits.1, i64 %v63, i32 1, i32 1)
  %v64 = extractvalue %String { ptr @nova_str_2, i64 6, ptr null }, 2
  call void @nova_string_retain(ptr %v64)
  store %String { ptr @nova_str_2, i64 6, ptr null }, ptr %part.6.3.4
  %v65 = load i32, ptr %p15
  %v66 = sext i32 %v65 to i64
  call void @nova_format_padded(ptr %part.6.3.5, ptr %digits.2, i64 %v66, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p16)
  call void @nova_concat(ptr %p16, ptr %parts.6.3, i64 6, i32 0, i32 384, i32 436)
  ; hir 66 file 0 bytes 376..437 origin Source(AstNodeId(66))
  %v67 = load %String, ptr %p16
  %v68 = extractvalue %String %v67, 0
  %v69 = extractvalue %String %v67, 1
  call void @nova_output(ptr %v68, i64 %v69, i32 1, i32 0, i32 376, i32 437)
  store {} zeroinitializer, ptr %p17
  br label %bb9
bb7:
  ; hir 51 file 0 bytes 370..371 origin Source(AstNodeId(51))
  store i32 0, ptr %p12
  ; hir 51 file 0 bytes 370..371 origin Source(AstNodeId(51))
  br label %bb6
bb8:
  ; hir 52 file 0 bytes 354..371 origin Source(AstNodeId(52))
  %v70 = load %nova_enum_10, ptr %p11
  store %nova_enum_10 %v70, ptr %enum.tmp.10
  %v71 = getelementptr %nova_enum_10, ptr %enum.tmp.10, i32 0, i32 1
  %v72 = getelementptr %nova_variant_10_0, ptr %v71, i32 0, i32 0
  %v73 = load i32, ptr %v72
  store i32 %v73, ptr %p12
  ; hir 52 file 0 bytes 354..371 origin Source(AstNodeId(52))
  br label %bb6
bb9:
  ; hir 68 file 0 bytes 272..439 origin Source(AstNodeId(68))
  call void @nova_string_element_release(ptr %p16)
  store %String zeroinitializer, ptr %p16
  ; hir 70 file 0 bytes 260..439 origin Source(AstNodeId(69))
  ret void
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_1()
  ret void
}
@nova_str_0 = private unnamed_addr constant [5 x i8] c"\70\61\69\64\3D", align 1
@nova_str_1 = private unnamed_addr constant [10 x i8] c"\20\72\65\6A\65\63\74\65\64\3D", align 1
@nova_str_2 = private unnamed_addr constant [6 x i8] c"\20\6C\65\66\74\3D", align 1
