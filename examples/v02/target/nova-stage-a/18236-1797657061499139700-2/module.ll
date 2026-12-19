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
define internal fastcc void @nova_fn_1() {
entry:
  %p0 = alloca %nova_struct_1
  %p1 = alloca %nova_struct_1
  %p2 = alloca %nova_struct_1
  %p3 = alloca %Array
  store %Array zeroinitializer, ptr %p3
  %p4 = alloca %Array
  store %Array zeroinitializer, ptr %p4
  %p5 = alloca i32
  %p6 = alloca i32
  %p7 = alloca i32
  %p8 = alloca i32
  %p9 = alloca i1
  %p10 = alloca i32
  %p11 = alloca %nova_struct_1
  %p12 = alloca %nova_struct_1
  %p13 = alloca i32
  %p14 = alloca i1
  %p15 = alloca %String
  store %String zeroinitializer, ptr %p15
  %p16 = alloca %String
  store %String zeroinitializer, ptr %p16
  %p17 = alloca i32
  %p18 = alloca i1
  %p19 = alloca i32
  %p20 = alloca i32
  %p21 = alloca i32
  %p22 = alloca i32
  %p23 = alloca i32
  %p24 = alloca %String
  store %String zeroinitializer, ptr %p24
  %p25 = alloca {}
  %p26 = alloca i32
  %p27 = alloca i32
  %p28 = alloca %String
  store %String zeroinitializer, ptr %p28
  %p29 = alloca {}
  %parts.4.2 = alloca [4 x %String]
  %digits.0 = alloca [64 x i8]
  %digits.1 = alloca [64 x i8]
  %part.4.2.0 = getelementptr [4 x %String], ptr %parts.4.2, i32 0, i32 0
  %part.4.2.1 = getelementptr [4 x %String], ptr %parts.4.2, i32 0, i32 1
  %part.4.2.2 = getelementptr [4 x %String], ptr %parts.4.2, i32 0, i32 2
  %part.4.2.3 = getelementptr [4 x %String], ptr %parts.4.2, i32 0, i32 3
  %parts.10.4 = alloca [4 x %String]
  %part.10.4.0 = getelementptr [4 x %String], ptr %parts.10.4, i32 0, i32 0
  %part.10.4.1 = getelementptr [4 x %String], ptr %parts.10.4, i32 0, i32 1
  %part.10.4.2 = getelementptr [4 x %String], ptr %parts.10.4, i32 0, i32 2
  %part.10.4.3 = getelementptr [4 x %String], ptr %parts.10.4, i32 0, i32 3
  br label %bb0
bb0:
  ; hir 8 file 0 bytes 100..114 origin Source(AstNodeId(8))
  %v0 = insertvalue %nova_struct_1 zeroinitializer, i32 7, 0
  %v1 = insertvalue %nova_struct_1 %v0, i32 91, 1
  store %nova_struct_1 %v1, ptr %p0
  ; hir 12 file 0 bytes 116..131 origin Source(AstNodeId(12))
  %v2 = insertvalue %nova_struct_1 zeroinitializer, i32 12, 0
  %v3 = insertvalue %nova_struct_1 %v2, i32 62, 1
  store %nova_struct_1 %v3, ptr %p1
  ; hir 16 file 0 bytes 133..148 origin Source(AstNodeId(16))
  %v4 = insertvalue %nova_struct_1 zeroinitializer, i32 28, 0
  %v5 = insertvalue %nova_struct_1 %v4, i32 84, 1
  store %nova_struct_1 %v5, ptr %p2
  ; hir 17 file 0 bytes 99..149 origin Source(AstNodeId(17))
  %v6 = call ptr @nova_array_new(i64 3, i64 ptrtoint (ptr getelementptr (%nova_struct_1, ptr null, i64 1) to i64), i32 0, i32 99, i32 149)
  %v7 = call ptr @nova_array_data(ptr %v6)
  %v8 = load %nova_struct_1, ptr %p0
  %v9 = getelementptr %nova_struct_1, ptr %v7, i64 0
  store %nova_struct_1 %v8, ptr %v9
  %v10 = load %nova_struct_1, ptr %p1
  %v11 = getelementptr %nova_struct_1, ptr %v7, i64 1
  store %nova_struct_1 %v10, ptr %v11
  %v12 = load %nova_struct_1, ptr %p2
  %v13 = getelementptr %nova_struct_1, ptr %v7, i64 2
  store %nova_struct_1 %v12, ptr %v13
  %v14 = insertvalue %Array zeroinitializer, ptr %v6, 0
  %v15 = insertvalue %Array %v14, i64 3, 1
  %v16 = insertvalue %Array %v15, i64 3, 2
  call void @nova_array_element_release(ptr %p3)
  store %Array %v16, ptr %p3
  ; hir 18 file 0 bytes 86..149 origin Source(AstNodeId(18))
  %v17 = load %Array, ptr %p3
  %v18 = extractvalue %Array %v17, 0
  call void @nova_array_retain(ptr %v18)
  call void @nova_array_element_release(ptr %p4)
  store %Array %v17, ptr %p4
  ; hir 20 file 0 bytes 154..167 origin Source(AstNodeId(20))
  store i32 0, ptr %p5
  ; hir 22 file 0 bytes 172..186 origin Source(AstNodeId(22))
  store i32 0, ptr %p6
  ; hir 24 file 0 bytes 200..201 origin Source(AstNodeId(24))
  store i32 0, ptr %p7
  ; hir 25 file 0 bytes 208..209 origin Source(AstNodeId(25))
  store i32 3, ptr %p8
  ; hir 63 file 0 bytes 191..418 origin Source(AstNodeId(63))
  br label %bb2
bb1:
  ; hir 63 file 0 bytes 191..418 origin Source(AstNodeId(63))
  %v19 = load i32, ptr %p7
  %v20 = load i32, ptr %p8
  %v21 = icmp slt i32 %v19, %v20
  store i1 %v21, ptr %p9
  ; hir 63 file 0 bytes 191..418 origin Source(AstNodeId(63))
  %v22 = load i1, ptr %p9
  br i1 %v22, label %bb2, label %bb4
bb2:
  ; hir 23 file 0 bytes 195..196 origin Source(AstNodeId(23))
  %v23 = load i32, ptr %p7
  store i32 %v23, ptr %p10
  ; hir 28 file 0 bytes 228..237 origin Source(AstNodeId(28))
  %v24 = load %Array, ptr %p4
  %v25 = load i32, ptr %p10
  %v26 = sext i32 %v25 to i64
  %v27 = extractvalue %Array %v24, 1
  %v28 = icmp uge i64 %v26, %v27
  br i1 %v28, label %panic.v29, label %ok.v29
panic.v29:
  call void @nova_panic(i32 5, i32 0, i32 228, i32 237)
  unreachable
ok.v29:
  %v30 = extractvalue %Array %v24, 0
  %v31 = call ptr @nova_array_data(ptr %v30)
  %v32 = getelementptr %nova_struct_1, ptr %v31, i64 %v26
  %v33 = load %nova_struct_1, ptr %v32
  store %nova_struct_1 %v33, ptr %p11
  ; hir 29 file 0 bytes 220..237 origin Source(AstNodeId(29))
  %v34 = load %nova_struct_1, ptr %p11
  store %nova_struct_1 %v34, ptr %p12
  ; hir 31 file 0 bytes 258..265 origin Source(AstNodeId(31))
  %v35 = load %nova_struct_1, ptr %p12
  %v36 = extractvalue %nova_struct_1 %v35, 1
  store i32 %v36, ptr %p13
  ; hir 33 file 0 bytes 258..271 origin Source(AstNodeId(33))
  %v37 = load i32, ptr %p13
  %v38 = icmp sge i32 %v37, 70
  store i1 %v38, ptr %p14
  ; hir 36 file 0 bytes 258..290 origin Source(AstNodeId(36))
  %v39 = load i1, ptr %p14
  br i1 %v39, label %bb5, label %bb6
bb3:
  ; hir 63 file 0 bytes 191..418 origin Source(AstNodeId(63))
  %v40 = load i32, ptr %p7
  %v41 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v40, i32 1)
  %v42 = extractvalue { i32, i1 } %v41, 0
  %v43 = extractvalue { i32, i1 } %v41, 1
  br i1 %v43, label %panic.v44, label %ok.v44
panic.v44:
  call void @nova_panic(i32 1, i32 0, i32 191, i32 418)
  unreachable
ok.v44:
  store i32 %v42, ptr %p7
  ; hir 63 file 0 bytes 191..418 origin Source(AstNodeId(63))
  br label %bb1
bb4:
  ; hir 68 file 0 bytes 442..449 origin Source(AstNodeId(68))
  %v45 = load i32, ptr %p5
  %v46 = icmp eq i32 3, 0
  br i1 %v46, label %panic.v47, label %ok.v47
panic.v47:
  call void @nova_panic(i32 2, i32 0, i32 442, i32 449)
  unreachable
ok.v47:
  %v48 = icmp eq i32 %v45, -2147483648
  %v49 = icmp eq i32 3, -1
  %v50 = and i1 %v48, %v49
  br i1 %v50, label %panic.v51, label %ok.v51
panic.v51:
  call void @nova_panic(i32 1, i32 0, i32 442, i32 449)
  unreachable
ok.v51:
  %v52 = sdiv i32 %v45, 3
  store i32 %v52, ptr %p26
  ; hir 71 file 0 bytes 459..465 origin Source(AstNodeId(71))
  %v53 = load i32, ptr %p6
  store i32 %v53, ptr %p27
  ; hir 73 file 0 bytes 431..467 origin Source(AstNodeId(73))
  %v54 = extractvalue %String { ptr @nova_str_0, i64 8, ptr null }, 2
  call void @nova_string_retain(ptr %v54)
  store %String { ptr @nova_str_0, i64 8, ptr null }, ptr %part.4.2.0
  %v55 = load i32, ptr %p26
  %v56 = sext i32 %v55 to i64
  call void @nova_format_padded(ptr %part.4.2.1, ptr %digits.0, i64 %v56, i32 1, i32 1)
  %v57 = extractvalue %String { ptr @nova_str_1, i64 8, ptr null }, 2
  call void @nova_string_retain(ptr %v57)
  store %String { ptr @nova_str_1, i64 8, ptr null }, ptr %part.4.2.2
  %v58 = load i32, ptr %p27
  %v59 = sext i32 %v58 to i64
  call void @nova_format_padded(ptr %part.4.2.3, ptr %digits.1, i64 %v59, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p28)
  call void @nova_concat(ptr %p28, ptr %parts.4.2, i64 4, i32 0, i32 431, i32 467)
  ; hir 74 file 0 bytes 423..468 origin Source(AstNodeId(74))
  %v60 = load %String, ptr %p28
  %v61 = extractvalue %String %v60, 0
  %v62 = extractvalue %String %v60, 1
  call void @nova_output(ptr %v61, i64 %v62, i32 1, i32 0, i32 423, i32 468)
  store {} zeroinitializer, ptr %p29
  br label %bb12
bb5:
  ; hir 34 file 0 bytes 274..280 origin Source(AstNodeId(34))
  %v63 = extractvalue %String { ptr @nova_str_2, i64 4, ptr null }, 2
  call void @nova_string_retain(ptr %v63)
  call void @nova_string_element_release(ptr %p15)
  store %String { ptr @nova_str_2, i64 4, ptr null }, ptr %p15
  ; hir 34 file 0 bytes 274..280 origin Source(AstNodeId(34))
  br label %bb7
bb6:
  ; hir 35 file 0 bytes 283..290 origin Source(AstNodeId(35))
  %v64 = extractvalue %String { ptr @nova_str_3, i64 5, ptr null }, 2
  call void @nova_string_retain(ptr %v64)
  call void @nova_string_element_release(ptr %p15)
  store %String { ptr @nova_str_3, i64 5, ptr null }, ptr %p15
  ; hir 35 file 0 bytes 283..290 origin Source(AstNodeId(35))
  br label %bb7
bb7:
  ; hir 37 file 0 bytes 246..290 origin Source(AstNodeId(37))
  %v65 = load %String, ptr %p15
  %v66 = extractvalue %String %v65, 2
  call void @nova_string_retain(ptr %v66)
  call void @nova_string_element_release(ptr %p16)
  store %String %v65, ptr %p16
  ; hir 39 file 0 bytes 302..309 origin Source(AstNodeId(39))
  %v67 = load %nova_struct_1, ptr %p12
  %v68 = extractvalue %nova_struct_1 %v67, 1
  store i32 %v68, ptr %p17
  ; hir 41 file 0 bytes 302..315 origin Source(AstNodeId(41))
  %v69 = load i32, ptr %p17
  %v70 = icmp sge i32 %v69, 70
  store i1 %v70, ptr %p18
  ; hir 46 file 0 bytes 299..348 origin Source(AstNodeId(46))
  %v71 = load i1, ptr %p18
  br i1 %v71, label %bb8, label %bb9
bb8:
  ; hir 42 file 0 bytes 330..336 origin Source(AstNodeId(42))
  %v72 = load i32, ptr %p6
  store i32 %v72, ptr %p19
  ; hir 43 file 0 bytes 330..338 origin Source(AstNodeId(43))
  %v73 = load i32, ptr %p19
  %v74 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v73, i32 1)
  %v75 = extractvalue { i32, i1 } %v74, 0
  %v76 = extractvalue { i32, i1 } %v74, 1
  br i1 %v76, label %panic.v77, label %ok.v77
panic.v77:
  call void @nova_panic(i32 1, i32 0, i32 330, i32 338)
  unreachable
ok.v77:
  store i32 %v75, ptr %p20
  ; hir 43 file 0 bytes 330..338 origin Source(AstNodeId(43))
  %v78 = load i32, ptr %p20
  store i32 %v78, ptr %p6
  ; hir 46 file 0 bytes 299..348 origin Source(AstNodeId(46))
  br label %bb10
bb9:
  ; hir 46 file 0 bytes 299..348 origin Source(AstNodeId(46))
  br label %bb10
bb10:
  ; hir 49 file 0 bytes 366..373 origin Source(AstNodeId(49))
  %v79 = load %nova_struct_1, ptr %p12
  %v80 = extractvalue %nova_struct_1 %v79, 1
  store i32 %v80, ptr %p21
  ; hir 50 file 0 bytes 357..373 origin Source(AstNodeId(50))
  %v81 = load i32, ptr %p5
  %v82 = load i32, ptr %p21
  %v83 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v81, i32 %v82)
  %v84 = extractvalue { i32, i1 } %v83, 0
  %v85 = extractvalue { i32, i1 } %v83, 1
  br i1 %v85, label %panic.v86, label %ok.v86
panic.v86:
  call void @nova_panic(i32 1, i32 0, i32 357, i32 373)
  unreachable
ok.v86:
  store i32 %v84, ptr %p22
  ; hir 50 file 0 bytes 357..373 origin Source(AstNodeId(50))
  %v87 = load i32, ptr %p22
  store i32 %v87, ptr %p5
  ; hir 54 file 0 bytes 394..398 origin Source(AstNodeId(54))
  %v88 = load %nova_struct_1, ptr %p12
  %v89 = extractvalue %nova_struct_1 %v88, 0
  store i32 %v89, ptr %p23
  ; hir 59 file 0 bytes 390..411 origin Source(AstNodeId(59))
  %v90 = extractvalue %String { ptr @nova_str_4, i64 1, ptr null }, 2
  call void @nova_string_retain(ptr %v90)
  store %String { ptr @nova_str_4, i64 1, ptr null }, ptr %part.10.4.0
  %v91 = load i32, ptr %p23
  %v92 = sext i32 %v91 to i64
  call void @nova_format_padded(ptr %part.10.4.1, ptr %digits.0, i64 %v92, i32 1, i32 3)
  %v93 = extractvalue %String { ptr @nova_str_5, i64 1, ptr null }, 2
  call void @nova_string_retain(ptr %v93)
  store %String { ptr @nova_str_5, i64 1, ptr null }, ptr %part.10.4.2
  %v94 = load %String, ptr %p16
  %v95 = extractvalue %String %v94, 2
  call void @nova_string_retain(ptr %v95)
  store %String %v94, ptr %part.10.4.3
  call void @nova_string_element_release(ptr %p24)
  call void @nova_concat(ptr %p24, ptr %parts.10.4, i64 4, i32 0, i32 390, i32 411)
  ; hir 60 file 0 bytes 382..412 origin Source(AstNodeId(60))
  %v96 = load %String, ptr %p24
  %v97 = extractvalue %String %v96, 0
  %v98 = extractvalue %String %v96, 1
  call void @nova_output(ptr %v97, i64 %v98, i32 1, i32 0, i32 382, i32 412)
  store {} zeroinitializer, ptr %p25
  br label %bb11
bb11:
  ; hir 62 file 0 bytes 210..418 origin Source(AstNodeId(62))
  call void @nova_string_element_release(ptr %p24)
  store %String zeroinitializer, ptr %p24
  ; hir 62 file 0 bytes 210..418 origin Source(AstNodeId(62))
  call void @nova_string_element_release(ptr %p16)
  store %String zeroinitializer, ptr %p16
  ; hir 62 file 0 bytes 210..418 origin Source(AstNodeId(62))
  call void @nova_string_element_release(ptr %p15)
  store %String zeroinitializer, ptr %p15
  ; hir 63 file 0 bytes 191..418 origin Source(AstNodeId(63))
  br label %bb3
bb12:
  ; hir 76 file 0 bytes 80..470 origin Source(AstNodeId(76))
  call void @nova_string_element_release(ptr %p28)
  store %String zeroinitializer, ptr %p28
  ; hir 76 file 0 bytes 80..470 origin Source(AstNodeId(76))
  %v99 = load %Array, ptr %p4
  %v100 = extractvalue %Array %v99, 0
  call void @nova_array_release(ptr %v100)
  store %Array zeroinitializer, ptr %p4
  ; hir 76 file 0 bytes 80..470 origin Source(AstNodeId(76))
  %v101 = load %Array, ptr %p3
  %v102 = extractvalue %Array %v101, 0
  call void @nova_array_release(ptr %v102)
  store %Array zeroinitializer, ptr %p3
  ; hir 78 file 0 bytes 68..470 origin Source(AstNodeId(77))
  ret void
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_1()
  ret void
}
@nova_str_0 = private unnamed_addr constant [8 x i8] c"\61\76\65\72\61\67\65\3D", align 1
@nova_str_1 = private unnamed_addr constant [8 x i8] c"\20\70\61\73\73\65\64\3D", align 1
@nova_str_2 = private unnamed_addr constant [4 x i8] c"\70\61\73\73", align 1
@nova_str_3 = private unnamed_addr constant [5 x i8] c"\72\65\74\72\79", align 1
@nova_str_4 = private unnamed_addr constant [1 x i8] c"\23", align 1
@nova_str_5 = private unnamed_addr constant [1 x i8] c"\20", align 1
