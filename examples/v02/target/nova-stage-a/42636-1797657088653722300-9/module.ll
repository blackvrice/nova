; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare void @nova_file_retain(ptr)
declare void @nova_file_element_retain(ptr)
declare void @nova_file_element_release(ptr)
declare i64 @nova_file_open(ptr, ptr, i64, i32, i32, i32, i32)
declare i64 @nova_file_close(ptr)
declare i64 @nova_file_read(ptr, ptr, ptr, i64, i32, i32, i32)
declare i64 @nova_file_write(ptr, ptr, ptr, i64, i32, i32, i32)
declare i64 @nova_file_flush(ptr)
%Span = type { ptr, i64 }
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
declare void @nova_process_args(ptr, i32, i32, i32)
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
%nova_enum_14 = type { i32, [2 x i64] }
%nova_variant_14_0 = type { i64 }
%nova_variant_14_1 = type { %nova_enum_18446744073709551604 }
%nova_enum_15 = type { i32, [2 x i64] }
%nova_variant_15_0 = type { ptr }
%nova_variant_15_1 = type { %nova_enum_18446744073709551604 }
%nova_enum_16 = type { i32, [3 x i32] }
%nova_variant_16_0 = type { {} }
%nova_variant_16_1 = type { %nova_enum_18446744073709551604 }
%nova_enum_18446744073709551604 = type { i32, [2 x i32] }
%nova_variant_18446744073709551604_0 = type { %nova_enum_18446744073709551605, i32 }
%nova_variant_18446744073709551604_1 = type { %nova_enum_18446744073709551605, i32 }
%nova_variant_18446744073709551604_2 = type { %nova_enum_18446744073709551605, i32 }
%nova_variant_18446744073709551604_3 = type { %nova_enum_18446744073709551605, i32 }
%nova_variant_18446744073709551604_4 = type { %nova_enum_18446744073709551605, i32 }
%nova_enum_18446744073709551605 = type { i32, [0 x i8] }
%nova_variant_18446744073709551605_0 = type {  }
%nova_variant_18446744073709551605_1 = type {  }
%nova_variant_18446744073709551605_2 = type {  }
%nova_variant_18446744073709551605_3 = type {  }
%nova_variant_18446744073709551605_4 = type {  }
%nova_variant_18446744073709551605_5 = type {  }
%nova_variant_18446744073709551605_6 = type {  }
%nova_enum_18446744073709551606 = type { i32, [0 x i8] }
%nova_variant_18446744073709551606_0 = type {  }
%nova_variant_18446744073709551606_1 = type {  }
%nova_variant_18446744073709551606_2 = type {  }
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
define internal void @nova_retain_enum_15(ptr %slot) {
entry:
  %v0 = load i32, ptr %slot
  switch i32 %v0, label %done [
    i32 0, label %variant.0
  ]
variant.0:
  %v1 = getelementptr %nova_enum_15, ptr %slot, i32 0, i32 1
  %v2 = getelementptr %nova_variant_15_0, ptr %v1, i32 0, i32 0
  call void @nova_file_element_retain(ptr %v2)
  br label %done
done:
  ret void
}
define internal void @nova_release_enum_15(ptr %slot) {
entry:
  %v3 = load i32, ptr %slot
  switch i32 %v3, label %done [
    i32 0, label %variant.0
  ]
variant.0:
  %v4 = getelementptr %nova_enum_15, ptr %slot, i32 0, i32 1
  %v5 = getelementptr %nova_variant_15_0, ptr %v4, i32 0, i32 0
  call void @nova_file_element_release(ptr %v5)
  br label %done
done:
  ret void
}
define internal fastcc void @nova_fn_1(ptr %out, %String %arg0) {
entry:
  %enum.tmp.14 = alloca %nova_enum_14
  %enum.tmp.15 = alloca %nova_enum_15
  %enum.tmp.16 = alloca %nova_enum_16
  %enum.tmp.18446744073709551604 = alloca %nova_enum_18446744073709551604
  %enum.tmp.18446744073709551605 = alloca %nova_enum_18446744073709551605
  %p0 = alloca %String
  store %String zeroinitializer, ptr %p0
  %p1 = alloca %nova_enum_15
  store %nova_enum_15 zeroinitializer, ptr %p1
  %p2 = alloca %nova_enum_15
  store %nova_enum_15 zeroinitializer, ptr %p2
  %p3 = alloca %nova_enum_18446744073709551604
  %p4 = alloca %nova_enum_14
  %p5 = alloca ptr
  store ptr zeroinitializer, ptr %p5
  %p6 = alloca ptr
  store ptr zeroinitializer, ptr %p6
  %p7 = alloca %Array
  store %Array zeroinitializer, ptr %p7
  %p8 = alloca %Array
  store %Array zeroinitializer, ptr %p8
  %p9 = alloca i64
  %p10 = alloca %Span
  %p11 = alloca %Span
  %p12 = alloca ptr
  store ptr zeroinitializer, ptr %p12
  %p13 = alloca %nova_enum_14
  %p14 = alloca %nova_enum_14
  %p15 = alloca %nova_enum_18446744073709551604
  %p16 = alloca %nova_enum_14
  %p17 = alloca i64
  %p18 = alloca i64
  %p19 = alloca i1
  %p20 = alloca i64
  %p21 = alloca ptr
  store ptr zeroinitializer, ptr %p21
  %p22 = alloca %nova_enum_16
  %p23 = alloca %nova_enum_16
  %p24 = alloca %nova_enum_18446744073709551604
  %p25 = alloca %nova_enum_14
  %p26 = alloca {}
  %p27 = alloca %nova_enum_14
  %file.open.0.0 = alloca ptr
  %io.count.4.3 = alloca i64
  %v6 = extractvalue %String %arg0, 2
  call void @nova_string_retain(ptr %v6)
  store %String %arg0, ptr %p0
  br label %bb0
bb0:
  ; hir 8 file 0 bytes 86..118 origin Source(AstNodeId(8))
  %v7 = load %String, ptr %p0
  %v8 = insertvalue %nova_enum_18446744073709551606 zeroinitializer, i32 0, 0
  %v9 = extractvalue %nova_enum_18446744073709551606 %v8, 0
  %v10 = extractvalue %String %v7, 0
  %v11 = extractvalue %String %v7, 1
  store ptr null, ptr %file.open.0.0
  %v12 = call i64 @nova_file_open(ptr %file.open.0.0, ptr %v10, i64 %v11, i32 %v9, i32 0, i32 86, i32 118)
  %v13 = load ptr, ptr %file.open.0.0
  %v14 = icmp eq i64 %v12, 0
  %v15 = trunc i64 %v12 to i32
  %v16 = sub i32 %v15, 1
  %v17 = select i1 %v14, i32 0, i32 %v16
  %v18 = insertvalue %nova_enum_18446744073709551605 zeroinitializer, i32 %v17, 0
  %v19 = lshr i64 %v12, 32
  %v20 = trunc i64 %v19 to i32
  store %nova_enum_18446744073709551604 zeroinitializer, ptr %enum.tmp.18446744073709551604
  %v21 = getelementptr %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604, i32 0, i32 0
  store i32 0, ptr %v21
  %v22 = getelementptr %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604, i32 0, i32 1
  %v23 = getelementptr %nova_variant_18446744073709551604_0, ptr %v22, i32 0, i32 0
  store %nova_enum_18446744073709551605 %v18, ptr %v23
  %v24 = getelementptr %nova_variant_18446744073709551604_0, ptr %v22, i32 0, i32 1
  store i32 %v20, ptr %v24
  %v25 = load %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604
  store %nova_enum_15 zeroinitializer, ptr %enum.tmp.15
  %v26 = getelementptr %nova_enum_15, ptr %enum.tmp.15, i32 0, i32 0
  store i32 0, ptr %v26
  %v27 = getelementptr %nova_enum_15, ptr %enum.tmp.15, i32 0, i32 1
  %v28 = getelementptr %nova_variant_15_0, ptr %v27, i32 0, i32 0
  store ptr %v13, ptr %v28
  %v29 = load %nova_enum_15, ptr %enum.tmp.15
  store %nova_enum_15 zeroinitializer, ptr %enum.tmp.15
  %v30 = getelementptr %nova_enum_15, ptr %enum.tmp.15, i32 0, i32 0
  store i32 1, ptr %v30
  %v31 = getelementptr %nova_enum_15, ptr %enum.tmp.15, i32 0, i32 1
  %v32 = getelementptr %nova_variant_15_1, ptr %v31, i32 0, i32 0
  store %nova_enum_18446744073709551604 %v25, ptr %v32
  %v33 = load %nova_enum_15, ptr %enum.tmp.15
  %v34 = select i1 %v14, %nova_enum_15 %v29, %nova_enum_15 %v33
  call void @nova_release_enum_15(ptr %p1)
  store %nova_enum_15 %v34, ptr %p1
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  %v35 = load %nova_enum_15, ptr %p1
  store %nova_enum_15 zeroinitializer, ptr %p1
  call void @nova_release_enum_15(ptr %p2)
  store %nova_enum_15 %v35, ptr %p2
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  %v36 = load %nova_enum_15, ptr %p2
  %v37 = extractvalue %nova_enum_15 %v36, 0
  switch i32 %v37, label %try.invalid.0 [
    i32 0, label %bb1
    i32 1, label %bb2
  ]
try.invalid.0:
  unreachable
bb1:
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  %v38 = getelementptr %nova_enum_15, ptr %p2, i32 0, i32 1
  %v39 = getelementptr %nova_variant_15_0, ptr %v38, i32 0, i32 0
  %v40 = load ptr, ptr %v39
  store ptr zeroinitializer, ptr %v39
  call void @nova_file_element_release(ptr %p5)
  store ptr %v40, ptr %p5
  ; hir 10 file 0 bytes 71..118 origin Source(AstNodeId(10))
  %v41 = load ptr, ptr %p5
  store ptr zeroinitializer, ptr %p5
  call void @nova_file_element_release(ptr %p6)
  store ptr %v41, ptr %p6
  ; hir 21 file 0 bytes 148..172 origin Source(AstNodeId(21))
  %v42 = call ptr @nova_array_new(i64 8, i64 ptrtoint (ptr getelementptr (i8, ptr null, i64 1) to i64), i32 0, i32 148, i32 172)
  %v43 = call ptr @nova_array_data(ptr %v42)
  %v44 = getelementptr i8, ptr %v43, i64 0
  store i8 0, ptr %v44
  %v45 = getelementptr i8, ptr %v43, i64 1
  store i8 0, ptr %v45
  %v46 = getelementptr i8, ptr %v43, i64 2
  store i8 0, ptr %v46
  %v47 = getelementptr i8, ptr %v43, i64 3
  store i8 0, ptr %v47
  %v48 = getelementptr i8, ptr %v43, i64 4
  store i8 0, ptr %v48
  %v49 = getelementptr i8, ptr %v43, i64 5
  store i8 0, ptr %v49
  %v50 = getelementptr i8, ptr %v43, i64 6
  store i8 0, ptr %v50
  %v51 = getelementptr i8, ptr %v43, i64 7
  store i8 0, ptr %v51
  %v52 = insertvalue %Array zeroinitializer, ptr %v42, 0
  %v53 = insertvalue %Array %v52, i64 8, 1
  %v54 = insertvalue %Array %v53, i64 8, 2
  call void @nova_array_element_release(ptr %p7)
  store %Array %v54, ptr %p7
  ; hir 22 file 0 bytes 123..172 origin Source(AstNodeId(22))
  %v55 = load %Array, ptr %p7
  %v56 = extractvalue %Array %v55, 0
  call void @nova_array_retain(ptr %v56)
  call void @nova_array_element_release(ptr %p8)
  store %Array %v55, ptr %p8
  ; hir 25 file 0 bytes 177..198 origin Source(AstNodeId(25))
  store i64 0, ptr %p9
  ; hir 47 file 0 bytes 203..359 origin Source(AstNodeId(47))
  br label %bb3
bb2:
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  %v57 = load %nova_enum_15, ptr %p2
  store %nova_enum_15 %v57, ptr %enum.tmp.15
  %v58 = getelementptr %nova_enum_15, ptr %enum.tmp.15, i32 0, i32 1
  %v59 = getelementptr %nova_variant_15_1, ptr %v58, i32 0, i32 0
  %v60 = load %nova_enum_18446744073709551604, ptr %v59
  store %nova_enum_18446744073709551604 %v60, ptr %p3
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  %v61 = load %nova_enum_18446744073709551604, ptr %p3
  store %nova_enum_14 zeroinitializer, ptr %enum.tmp.14
  %v62 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 0
  store i32 1, ptr %v62
  %v63 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v64 = getelementptr %nova_variant_14_1, ptr %v63, i32 0, i32 0
  store %nova_enum_18446744073709551604 %v61, ptr %v64
  %v65 = load %nova_enum_14, ptr %enum.tmp.14
  store %nova_enum_14 %v65, ptr %p4
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  call void @nova_release_enum_15(ptr %p2)
  store %nova_enum_15 zeroinitializer, ptr %p2
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  call void @nova_release_enum_15(ptr %p1)
  store %nova_enum_15 zeroinitializer, ptr %p1
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  call void @nova_string_element_release(ptr %p0)
  store %String zeroinitializer, ptr %p0
  ; hir 9 file 0 bytes 82..118 origin Source(AstNodeId(9))
  %v66 = load %nova_enum_14, ptr %p4
  store %nova_enum_14 %v66, ptr %out
  ret void
bb3:
  ; hir 47 file 0 bytes 203..359 origin Source(AstNodeId(47))
  br i1 true, label %bb4, label %bb5
bb4:
  ; hir 29 file 0 bytes 236..249 origin Source(AstNodeId(29))
  %v67 = load %Array, ptr %p8
  %v68 = extractvalue %Array %v67, 1
  %v69 = extractvalue %Array %v67, 2
  %v70 = extractvalue %Array %v67, 0
  %v71 = call ptr @nova_array_prepare_write(ptr %v70, i64 %v68, i64 %v69, i64 %v69, i64 ptrtoint (ptr getelementptr (i8, ptr null, i64 1) to i64), ptr null, ptr null, i32 0, i32 236, i32 249)
  %v72 = insertvalue %Array %v67, ptr %v71, 0
  store %Array %v72, ptr %p8
  %v73 = call ptr @nova_array_data(ptr %v71)
  %v74 = insertvalue %Span zeroinitializer, ptr %v73, 0
  %v75 = insertvalue %Span %v74, i64 %v68, 1
  store %Span %v75, ptr %p10
  ; hir 30 file 0 bytes 224..249 origin Source(AstNodeId(30))
  %v76 = load %Span, ptr %p10
  store %Span %v76, ptr %p11
  ; hir 31 file 0 bytes 270..274 origin Source(AstNodeId(31))
  %v77 = load ptr, ptr %p6
  call void @nova_file_retain(ptr %v77)
  call void @nova_file_element_release(ptr %p12)
  store ptr %v77, ptr %p12
  ; hir 34 file 0 bytes 270..286 origin Source(AstNodeId(34))
  %v78 = load ptr, ptr %p12
  %v79 = load %Span, ptr %p11
  %v80 = extractvalue %Span %v79, 0
  %v81 = extractvalue %Span %v79, 1
  store i64 0, ptr %io.count.4.3
  %v82 = call i64 @nova_file_read(ptr %io.count.4.3, ptr %v78, ptr %v80, i64 %v81, i32 0, i32 270, i32 286)
  %v83 = load i64, ptr %io.count.4.3
  %v84 = icmp eq i64 %v82, 0
  %v85 = trunc i64 %v82 to i32
  %v86 = sub i32 %v85, 1
  %v87 = select i1 %v84, i32 0, i32 %v86
  %v88 = insertvalue %nova_enum_18446744073709551605 zeroinitializer, i32 %v87, 0
  %v89 = lshr i64 %v82, 32
  %v90 = trunc i64 %v89 to i32
  store %nova_enum_18446744073709551604 zeroinitializer, ptr %enum.tmp.18446744073709551604
  %v91 = getelementptr %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604, i32 0, i32 0
  store i32 2, ptr %v91
  %v92 = getelementptr %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604, i32 0, i32 1
  %v93 = getelementptr %nova_variant_18446744073709551604_2, ptr %v92, i32 0, i32 0
  store %nova_enum_18446744073709551605 %v88, ptr %v93
  %v94 = getelementptr %nova_variant_18446744073709551604_2, ptr %v92, i32 0, i32 1
  store i32 %v90, ptr %v94
  %v95 = load %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604
  store %nova_enum_14 zeroinitializer, ptr %enum.tmp.14
  %v96 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 0
  store i32 0, ptr %v96
  %v97 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v98 = getelementptr %nova_variant_14_0, ptr %v97, i32 0, i32 0
  store i64 %v83, ptr %v98
  %v99 = load %nova_enum_14, ptr %enum.tmp.14
  store %nova_enum_14 zeroinitializer, ptr %enum.tmp.14
  %v100 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 0
  store i32 1, ptr %v100
  %v101 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v102 = getelementptr %nova_variant_14_1, ptr %v101, i32 0, i32 0
  store %nova_enum_18446744073709551604 %v95, ptr %v102
  %v103 = load %nova_enum_14, ptr %enum.tmp.14
  %v104 = select i1 %v84, %nova_enum_14 %v99, %nova_enum_14 %v103
  store %nova_enum_14 %v104, ptr %p13
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v105 = load %nova_enum_14, ptr %p13
  store %nova_enum_14 %v105, ptr %p14
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v106 = load %nova_enum_14, ptr %p14
  %v107 = extractvalue %nova_enum_14 %v106, 0
  switch i32 %v107, label %try.invalid.4 [
    i32 0, label %bb6
    i32 1, label %bb7
  ]
try.invalid.4:
  unreachable
bb5:
  ; hir 50 file 0 bytes 380..389 origin Source(AstNodeId(50))
  %v108 = load ptr, ptr %p6
  store ptr zeroinitializer, ptr %p6
  call void @nova_file_element_release(ptr %p21)
  store ptr %v108, ptr %p21
  ; hir 51 file 0 bytes 368..390 origin Source(AstNodeId(51))
  %v109 = load ptr, ptr %p21
  store ptr zeroinitializer, ptr %p21
  %v110 = call i64 @nova_file_close(ptr %v109)
  %v111 = icmp eq i64 %v110, 0
  %v112 = trunc i64 %v110 to i32
  %v113 = sub i32 %v112, 1
  %v114 = select i1 %v111, i32 0, i32 %v113
  %v115 = insertvalue %nova_enum_18446744073709551605 zeroinitializer, i32 %v114, 0
  %v116 = lshr i64 %v110, 32
  %v117 = trunc i64 %v116 to i32
  store %nova_enum_18446744073709551604 zeroinitializer, ptr %enum.tmp.18446744073709551604
  %v118 = getelementptr %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604, i32 0, i32 0
  store i32 1, ptr %v118
  %v119 = getelementptr %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604, i32 0, i32 1
  %v120 = getelementptr %nova_variant_18446744073709551604_1, ptr %v119, i32 0, i32 0
  store %nova_enum_18446744073709551605 %v115, ptr %v120
  %v121 = getelementptr %nova_variant_18446744073709551604_1, ptr %v119, i32 0, i32 1
  store i32 %v117, ptr %v121
  %v122 = load %nova_enum_18446744073709551604, ptr %enum.tmp.18446744073709551604
  store %nova_enum_16 zeroinitializer, ptr %enum.tmp.16
  %v123 = getelementptr %nova_enum_16, ptr %enum.tmp.16, i32 0, i32 0
  store i32 0, ptr %v123
  %v124 = getelementptr %nova_enum_16, ptr %enum.tmp.16, i32 0, i32 1
  %v125 = getelementptr %nova_variant_16_0, ptr %v124, i32 0, i32 0
  store {} zeroinitializer, ptr %v125
  %v126 = load %nova_enum_16, ptr %enum.tmp.16
  store %nova_enum_16 zeroinitializer, ptr %enum.tmp.16
  %v127 = getelementptr %nova_enum_16, ptr %enum.tmp.16, i32 0, i32 0
  store i32 1, ptr %v127
  %v128 = getelementptr %nova_enum_16, ptr %enum.tmp.16, i32 0, i32 1
  %v129 = getelementptr %nova_variant_16_1, ptr %v128, i32 0, i32 0
  store %nova_enum_18446744073709551604 %v122, ptr %v129
  %v130 = load %nova_enum_16, ptr %enum.tmp.16
  %v131 = select i1 %v111, %nova_enum_16 %v126, %nova_enum_16 %v130
  store %nova_enum_16 %v131, ptr %p22
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v132 = load %nova_enum_16, ptr %p22
  store %nova_enum_16 %v132, ptr %p23
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v133 = load %nova_enum_16, ptr %p23
  %v134 = extractvalue %nova_enum_16 %v133, 0
  switch i32 %v134, label %try.invalid.5 [
    i32 0, label %bb11
    i32 1, label %bb12
  ]
try.invalid.5:
  unreachable
bb6:
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v135 = load %nova_enum_14, ptr %p14
  store %nova_enum_14 %v135, ptr %enum.tmp.14
  %v136 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v137 = getelementptr %nova_variant_14_0, ptr %v136, i32 0, i32 0
  %v138 = load i64, ptr %v137
  store i64 %v138, ptr %p17
  ; hir 36 file 0 bytes 258..286 origin Source(AstNodeId(36))
  %v139 = load i64, ptr %p17
  store i64 %v139, ptr %p18
  ; hir 39 file 0 bytes 298..304 origin Source(AstNodeId(39))
  %v140 = load i64, ptr %p18
  %v141 = icmp eq i64 %v140, 0
  store i1 %v141, ptr %p19
  ; hir 42 file 0 bytes 295..334 origin Source(AstNodeId(42))
  %v142 = load i1, ptr %p19
  br i1 %v142, label %bb8, label %bb9
bb7:
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v143 = load %nova_enum_14, ptr %p14
  store %nova_enum_14 %v143, ptr %enum.tmp.14
  %v144 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v145 = getelementptr %nova_variant_14_1, ptr %v144, i32 0, i32 0
  %v146 = load %nova_enum_18446744073709551604, ptr %v145
  store %nova_enum_18446744073709551604 %v146, ptr %p15
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v147 = load %nova_enum_18446744073709551604, ptr %p15
  store %nova_enum_14 zeroinitializer, ptr %enum.tmp.14
  %v148 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 0
  store i32 1, ptr %v148
  %v149 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v150 = getelementptr %nova_variant_14_1, ptr %v149, i32 0, i32 0
  store %nova_enum_18446744073709551604 %v147, ptr %v150
  %v151 = load %nova_enum_14, ptr %enum.tmp.14
  store %nova_enum_14 %v151, ptr %p16
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  call void @nova_file_element_release(ptr %p12)
  store ptr zeroinitializer, ptr %p12
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v152 = load %Array, ptr %p8
  %v153 = extractvalue %Array %v152, 0
  call void @nova_array_release(ptr %v153)
  store %Array zeroinitializer, ptr %p8
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v154 = load %Array, ptr %p7
  %v155 = extractvalue %Array %v154, 0
  call void @nova_array_release(ptr %v155)
  store %Array zeroinitializer, ptr %p7
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  call void @nova_file_element_release(ptr %p6)
  store ptr zeroinitializer, ptr %p6
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  call void @nova_file_element_release(ptr %p5)
  store ptr zeroinitializer, ptr %p5
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  call void @nova_release_enum_15(ptr %p2)
  store %nova_enum_15 zeroinitializer, ptr %p2
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  call void @nova_release_enum_15(ptr %p1)
  store %nova_enum_15 zeroinitializer, ptr %p1
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  call void @nova_string_element_release(ptr %p0)
  store %String zeroinitializer, ptr %p0
  ; hir 35 file 0 bytes 266..286 origin Source(AstNodeId(35))
  %v156 = load %nova_enum_14, ptr %p16
  store %nova_enum_14 %v156, ptr %out
  ret void
bb8:
  ; hir 40 file 0 bytes 319..324 origin Source(AstNodeId(40))
  call void @nova_file_element_release(ptr %p12)
  store ptr zeroinitializer, ptr %p12
  ; hir 40 file 0 bytes 319..324 origin Source(AstNodeId(40))
  br label %bb5
bb9:
  ; hir 42 file 0 bytes 295..334 origin Source(AstNodeId(42))
  br label %bb10
bb10:
  ; hir 45 file 0 bytes 343..353 origin Source(AstNodeId(45))
  %v157 = load i64, ptr %p9
  %v158 = load i64, ptr %p18
  %v159 = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %v157, i64 %v158)
  %v160 = extractvalue { i64, i1 } %v159, 0
  %v161 = extractvalue { i64, i1 } %v159, 1
  br i1 %v161, label %panic.v162, label %ok.v162
panic.v162:
  call void @nova_panic(i32 3, i32 0, i32 343, i32 353)
  unreachable
ok.v162:
  store i64 %v160, ptr %p20
  ; hir 45 file 0 bytes 343..353 origin Source(AstNodeId(45))
  %v163 = load i64, ptr %p20
  store i64 %v163, ptr %p9
  ; hir 46 file 0 bytes 214..359 origin Source(AstNodeId(46))
  call void @nova_file_element_release(ptr %p12)
  store ptr zeroinitializer, ptr %p12
  ; hir 47 file 0 bytes 203..359 origin Source(AstNodeId(47))
  br label %bb3
bb11:
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v164 = load %nova_enum_16, ptr %p23
  store %nova_enum_16 %v164, ptr %enum.tmp.16
  %v165 = getelementptr %nova_enum_16, ptr %enum.tmp.16, i32 0, i32 1
  %v166 = getelementptr %nova_variant_16_0, ptr %v165, i32 0, i32 0
  %v167 = load {}, ptr %v166
  store {} %v167, ptr %p26
  ; hir 56 file 0 bytes 402..424 origin Source(AstNodeId(56))
  %v168 = load i64, ptr %p9
  store %nova_enum_14 zeroinitializer, ptr %enum.tmp.14
  %v169 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 0
  store i32 0, ptr %v169
  %v170 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v171 = getelementptr %nova_variant_14_0, ptr %v170, i32 0, i32 0
  store i64 %v168, ptr %v171
  %v172 = load %nova_enum_14, ptr %enum.tmp.14
  store %nova_enum_14 %v172, ptr %p27
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  call void @nova_file_element_release(ptr %p21)
  store ptr zeroinitializer, ptr %p21
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  %v173 = load %Array, ptr %p8
  %v174 = extractvalue %Array %v173, 0
  call void @nova_array_release(ptr %v174)
  store %Array zeroinitializer, ptr %p8
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  %v175 = load %Array, ptr %p7
  %v176 = extractvalue %Array %v175, 0
  call void @nova_array_release(ptr %v176)
  store %Array zeroinitializer, ptr %p7
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  call void @nova_file_element_release(ptr %p6)
  store ptr zeroinitializer, ptr %p6
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  call void @nova_file_element_release(ptr %p5)
  store ptr zeroinitializer, ptr %p5
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  call void @nova_release_enum_15(ptr %p2)
  store %nova_enum_15 zeroinitializer, ptr %p2
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  call void @nova_release_enum_15(ptr %p1)
  store %nova_enum_15 zeroinitializer, ptr %p1
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  call void @nova_string_element_release(ptr %p0)
  store %String zeroinitializer, ptr %p0
  ; hir 57 file 0 bytes 395..424 origin Source(AstNodeId(57))
  %v177 = load %nova_enum_14, ptr %p27
  store %nova_enum_14 %v177, ptr %out
  ret void
bb12:
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v178 = load %nova_enum_16, ptr %p23
  store %nova_enum_16 %v178, ptr %enum.tmp.16
  %v179 = getelementptr %nova_enum_16, ptr %enum.tmp.16, i32 0, i32 1
  %v180 = getelementptr %nova_variant_16_1, ptr %v179, i32 0, i32 0
  %v181 = load %nova_enum_18446744073709551604, ptr %v180
  store %nova_enum_18446744073709551604 %v181, ptr %p24
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v182 = load %nova_enum_18446744073709551604, ptr %p24
  store %nova_enum_14 zeroinitializer, ptr %enum.tmp.14
  %v183 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 0
  store i32 1, ptr %v183
  %v184 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v185 = getelementptr %nova_variant_14_1, ptr %v184, i32 0, i32 0
  store %nova_enum_18446744073709551604 %v182, ptr %v185
  %v186 = load %nova_enum_14, ptr %enum.tmp.14
  store %nova_enum_14 %v186, ptr %p25
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  call void @nova_file_element_release(ptr %p21)
  store ptr zeroinitializer, ptr %p21
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v187 = load %Array, ptr %p8
  %v188 = extractvalue %Array %v187, 0
  call void @nova_array_release(ptr %v188)
  store %Array zeroinitializer, ptr %p8
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v189 = load %Array, ptr %p7
  %v190 = extractvalue %Array %v189, 0
  call void @nova_array_release(ptr %v190)
  store %Array zeroinitializer, ptr %p7
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  call void @nova_file_element_release(ptr %p6)
  store ptr zeroinitializer, ptr %p6
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  call void @nova_file_element_release(ptr %p5)
  store ptr zeroinitializer, ptr %p5
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  call void @nova_release_enum_15(ptr %p2)
  store %nova_enum_15 zeroinitializer, ptr %p2
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  call void @nova_release_enum_15(ptr %p1)
  store %nova_enum_15 zeroinitializer, ptr %p1
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  call void @nova_string_element_release(ptr %p0)
  store %String zeroinitializer, ptr %p0
  ; hir 52 file 0 bytes 364..390 origin Source(AstNodeId(52))
  %v191 = load %nova_enum_14, ptr %p25
  store %nova_enum_14 %v191, ptr %out
  ret void
}
define internal fastcc void @nova_fn_2() {
entry:
  %enum.tmp.14 = alloca %nova_enum_14
  %enum.tmp.18446744073709551604 = alloca %nova_enum_18446744073709551604
  %enum.tmp.18446744073709551605 = alloca %nova_enum_18446744073709551605
  %p0 = alloca %Array
  store %Array zeroinitializer, ptr %p0
  %p1 = alloca %Array
  store %Array zeroinitializer, ptr %p1
  %p2 = alloca i64
  %p3 = alloca i1
  %p4 = alloca {}
  %p5 = alloca %String
  store %String zeroinitializer, ptr %p5
  %p6 = alloca %nova_enum_14
  %p7 = alloca %nova_enum_14
  %p8 = alloca i64
  %p9 = alloca %String
  store %String zeroinitializer, ptr %p9
  %p10 = alloca {}
  %p11 = alloca {}
  %parts.8.1 = alloca [2 x %String]
  %digits.0 = alloca [64 x i8]
  %part.8.1.0 = getelementptr [2 x %String], ptr %parts.8.1, i32 0, i32 0
  %part.8.1.1 = getelementptr [2 x %String], ptr %parts.8.1, i32 0, i32 1
  br label %bb0
bb0:
  ; hir 61 file 0 bytes 457..463 origin Source(AstNodeId(61))
  call void @nova_array_element_release(ptr %p0)
  call void @nova_process_args(ptr %p0, i32 0, i32 457, i32 463)
  br label %bb1
bb1:
  ; hir 62 file 0 bytes 445..463 origin Source(AstNodeId(62))
  %v192 = load %Array, ptr %p0
  %v193 = extractvalue %Array %v192, 0
  call void @nova_array_retain(ptr %v193)
  call void @nova_array_element_release(ptr %p1)
  store %Array %v192, ptr %p1
  ; hir 65 file 0 bytes 471..485 origin Source(AstNodeId(65))
  %v194 = load %Array, ptr %p1
  %v195 = extractvalue %Array %v194, 1
  store i64 %v195, ptr %p2
  ; hir 67 file 0 bytes 471..490 origin Source(AstNodeId(67))
  %v196 = load i64, ptr %p2
  %v197 = icmp eq i64 %v196, 0
  store i1 %v197, ptr %p3
  ; hir 74 file 0 bytes 468..548 origin Source(AstNodeId(74))
  %v198 = load i1, ptr %p3
  br i1 %v198, label %bb2, label %bb3
bb2:
  ; hir 70 file 0 bytes 501..526 origin Source(AstNodeId(70))
  %v199 = extractvalue %String { ptr @nova_str_0, i64 14, ptr null }, 0
  %v200 = extractvalue %String { ptr @nova_str_0, i64 14, ptr null }, 1
  call void @nova_output(ptr %v199, i64 %v200, i32 1, i32 0, i32 501, i32 526)
  store {} zeroinitializer, ptr %p4
  br label %bb5
bb3:
  ; hir 74 file 0 bytes 468..548 origin Source(AstNodeId(74))
  br label %bb4
bb4:
  ; hir 78 file 0 bytes 565..573 origin Source(AstNodeId(78))
  %v201 = load %Array, ptr %p1
  %v202 = sext i32 0 to i64
  %v203 = extractvalue %Array %v201, 1
  %v204 = icmp uge i64 %v202, %v203
  br i1 %v204, label %panic.v205, label %ok.v205
panic.v205:
  call void @nova_panic(i32 5, i32 0, i32 565, i32 573)
  unreachable
ok.v205:
  %v206 = extractvalue %Array %v201, 0
  %v207 = call ptr @nova_array_data(ptr %v206)
  %v208 = getelementptr %String, ptr %v207, i64 %v202
  %v209 = load %String, ptr %v208
  %v210 = extractvalue %String %v209, 2
  call void @nova_string_retain(ptr %v210)
  call void @nova_string_element_release(ptr %p5)
  store %String %v209, ptr %p5
  ; hir 79 file 0 bytes 559..574 origin Source(AstNodeId(79))
  %v211 = load %String, ptr %p5
  call fastcc void @nova_fn_1(ptr %p6, %String %v211)
  br label %bb6
bb5:
  ; hir 72 file 0 bytes 536..542 origin Source(AstNodeId(72))
  %v212 = load %Array, ptr %p1
  %v213 = extractvalue %Array %v212, 0
  call void @nova_array_release(ptr %v213)
  store %Array zeroinitializer, ptr %p1
  ; hir 72 file 0 bytes 536..542 origin Source(AstNodeId(72))
  %v214 = load %Array, ptr %p0
  %v215 = extractvalue %Array %v214, 0
  call void @nova_array_release(ptr %v215)
  store %Array zeroinitializer, ptr %p0
  ; hir 72 file 0 bytes 536..542 origin Source(AstNodeId(72))
  ret void
bb6:
  ; hir 79 file 0 bytes 559..574 origin Source(AstNodeId(79))
  %v216 = load %nova_enum_14, ptr %p6
  store %nova_enum_14 %v216, ptr %p7
  ; hir 99 file 0 bytes 553..734 origin Source(AstNodeId(99))
  %v217 = load %nova_enum_14, ptr %p7
  %v218 = extractvalue %nova_enum_14 %v217, 0
  switch i32 %v218, label %match.invalid.6 [
    i32 0, label %bb8
    i32 1, label %bb9
  ]
match.invalid.6:
  unreachable
bb7:
  ; hir 99 file 0 bytes 553..734 origin Source(AstNodeId(99))
  call void @nova_string_element_release(ptr %p5)
  store %String zeroinitializer, ptr %p5
  ; hir 100 file 0 bytes 439..736 origin Source(AstNodeId(100))
  %v219 = load %Array, ptr %p1
  %v220 = extractvalue %Array %v219, 0
  call void @nova_array_release(ptr %v220)
  store %Array zeroinitializer, ptr %p1
  ; hir 100 file 0 bytes 439..736 origin Source(AstNodeId(100))
  %v221 = load %Array, ptr %p0
  %v222 = extractvalue %Array %v221, 0
  call void @nova_array_release(ptr %v222)
  store %Array zeroinitializer, ptr %p0
  ; hir 102 file 0 bytes 427..736 origin Source(AstNodeId(101))
  ret void
bb8:
  ; hir 80 file 0 bytes 601..602 origin Source(AstNodeId(80))
  %v223 = load %nova_enum_14, ptr %p7
  store %nova_enum_14 %v223, ptr %enum.tmp.14
  %v224 = getelementptr %nova_enum_14, ptr %enum.tmp.14, i32 0, i32 1
  %v225 = getelementptr %nova_variant_14_0, ptr %v224, i32 0, i32 0
  %v226 = load i64, ptr %v225
  store i64 %v226, ptr %p8
  ; hir 86 file 0 bytes 629..641 origin Source(AstNodeId(86))
  %v227 = extractvalue %String { ptr @nova_str_1, i64 6, ptr null }, 2
  call void @nova_string_retain(ptr %v227)
  store %String { ptr @nova_str_1, i64 6, ptr null }, ptr %part.8.1.0
  %v228 = load i64, ptr %p8
  call void @nova_format_padded(ptr %part.8.1.1, ptr %digits.0, i64 %v228, i32 0, i32 1)
  call void @nova_string_element_release(ptr %p9)
  call void @nova_concat(ptr %p9, ptr %parts.8.1, i64 2, i32 0, i32 629, i32 641)
  ; hir 87 file 0 bytes 621..642 origin Source(AstNodeId(87))
  %v229 = load %String, ptr %p9
  %v230 = extractvalue %String %v229, 0
  %v231 = extractvalue %String %v229, 1
  call void @nova_output(ptr %v230, i64 %v231, i32 1, i32 0, i32 621, i32 642)
  store {} zeroinitializer, ptr %p10
  br label %bb10
bb9:
  ; hir 95 file 0 bytes 695..718 origin Source(AstNodeId(95))
  %v232 = extractvalue %String { ptr @nova_str_2, i64 11, ptr null }, 0
  %v233 = extractvalue %String { ptr @nova_str_2, i64 11, ptr null }, 1
  call void @nova_output(ptr %v232, i64 %v233, i32 3, i32 0, i32 695, i32 718)
  store {} zeroinitializer, ptr %p11
  br label %bb11
bb10:
  ; hir 89 file 0 bytes 607..652 origin Source(AstNodeId(89))
  call void @nova_string_element_release(ptr %p9)
  store %String zeroinitializer, ptr %p9
  ; hir 90 file 0 bytes 585..652 origin Source(AstNodeId(90))
  br label %bb7
bb11:
  ; hir 98 file 0 bytes 661..728 origin Source(AstNodeId(98))
  br label %bb7
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_2()
  ret void
}
@nova_str_0 = private unnamed_addr constant [14 x i8] c"\70\72\6F\76\69\64\65\20\61\20\70\61\74\68", align 1
@nova_str_1 = private unnamed_addr constant [6 x i8] c"\62\79\74\65\73\3D", align 1
@nova_str_2 = private unnamed_addr constant [11 x i8] c"\72\65\61\64\20\66\61\69\6C\65\64", align 1
