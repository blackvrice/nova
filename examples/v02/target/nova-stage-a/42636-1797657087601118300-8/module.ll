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
%nova_struct_2 = type { i32, i32, i32 }
%nova_struct_3 = type { i32, i32, i32, i32 }
%nova_struct_4 = type { %nova_struct_2 }
%nova_struct_6 = type { i32 }
%nova_struct_7 = type { i32 }
%nova_struct_8 = type { i32, i32, %nova_struct_4 }
%nova_struct_9 = type { %Array }
%nova_struct_10 = type { i32 }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
define internal void @nova_retain_product_9(ptr %slot) {
entry:
  %v0 = getelementptr %nova_struct_9, ptr %slot, i32 0, i32 0
  call void @nova_array_element_retain(ptr %v0)
  ret void
}
define internal void @nova_release_product_9(ptr %slot) {
entry:
  %v1 = getelementptr %nova_struct_9, ptr %slot, i32 0, i32 0
  call void @nova_array_element_release(ptr %v1)
  ret void
}
define internal fastcc void @nova_fn_5(ptr %arg0, ptr readonly %arg1, ptr readonly %arg2) {
entry:
  %p0 = getelementptr i8, ptr %arg0, i64 0
  %p1 = alloca %nova_struct_3
  %p2 = alloca %nova_struct_1
  %p3 = alloca %nova_struct_2
  %p4 = alloca %nova_struct_2
  %p5 = alloca i32
  %p6 = alloca i32
  %p7 = alloca i32
  %p8 = alloca i32
  %p9 = alloca i32
  %p10 = alloca i32
  %p11 = alloca i32
  %p12 = alloca i32
  %p13 = alloca i32
  %p14 = alloca i32
  %p15 = alloca i32
  %p16 = alloca i32
  %p17 = alloca i32
  %p18 = alloca i32
  %p19 = alloca i32
  %p20 = alloca i32
  %p21 = alloca i32
  %p22 = alloca i32
  %p23 = alloca i32
  %p24 = alloca %nova_struct_2
  %v2 = load %nova_struct_3, ptr %arg1
  store %nova_struct_3 %v2, ptr %p1
  %v3 = load %nova_struct_1, ptr %arg2
  store %nova_struct_1 %v3, ptr %p2
  br label %bb0
bb0:
  ; hir 29 file 0 bytes 330..343 origin Source(AstNodeId(29))
  %v4 = load %nova_struct_4, ptr %p0
  %v5 = extractvalue %nova_struct_4 %v4, 0
  store %nova_struct_2 %v5, ptr %p3
  ; hir 30 file 0 bytes 322..343 origin Source(AstNodeId(30))
  %v6 = load %nova_struct_2, ptr %p3
  store %nova_struct_2 %v6, ptr %p4
  ; hir 35 file 0 bytes 376..379 origin Source(AstNodeId(35))
  %v7 = load %nova_struct_2, ptr %p4
  %v8 = extractvalue %nova_struct_2 %v7, 0
  store i32 %v8, ptr %p5
  ; hir 37 file 0 bytes 382..385 origin Source(AstNodeId(37))
  %v9 = load %nova_struct_3, ptr %p1
  %v10 = extractvalue %nova_struct_3 %v9, 0
  store i32 %v10, ptr %p6
  ; hir 39 file 0 bytes 388..398 origin Source(AstNodeId(39))
  %v11 = load %nova_struct_1, ptr %p2
  %v12 = extractvalue %nova_struct_1 %v11, 0
  store i32 %v12, ptr %p7
  ; hir 40 file 0 bytes 382..398 origin Source(AstNodeId(40))
  %v13 = load i32, ptr %p6
  %v14 = load i32, ptr %p7
  %v15 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v13, i32 %v14)
  %v16 = extractvalue { i32, i1 } %v15, 0
  %v17 = extractvalue { i32, i1 } %v15, 1
  br i1 %v17, label %panic.v18, label %ok.v18
panic.v18:
  call void @nova_panic(i32 1, i32 0, i32 382, i32 398)
  unreachable
ok.v18:
  store i32 %v16, ptr %p8
  ; hir 41 file 0 bytes 376..398 origin Source(AstNodeId(41))
  %v19 = load i32, ptr %p5
  %v20 = load i32, ptr %p8
  %v21 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v19, i32 %v20)
  %v22 = extractvalue { i32, i1 } %v21, 0
  %v23 = extractvalue { i32, i1 } %v21, 1
  br i1 %v23, label %panic.v24, label %ok.v24
panic.v24:
  call void @nova_panic(i32 1, i32 0, i32 376, i32 398)
  unreachable
ok.v24:
  store i32 %v22, ptr %p9
  ; hir 43 file 0 bytes 401..404 origin Source(AstNodeId(43))
  %v25 = load %nova_struct_3, ptr %p1
  %v26 = extractvalue %nova_struct_3 %v25, 1
  store i32 %v26, ptr %p10
  ; hir 45 file 0 bytes 407..417 origin Source(AstNodeId(45))
  %v27 = load %nova_struct_1, ptr %p2
  %v28 = extractvalue %nova_struct_1 %v27, 1
  store i32 %v28, ptr %p11
  ; hir 46 file 0 bytes 401..417 origin Source(AstNodeId(46))
  %v29 = load i32, ptr %p10
  %v30 = load i32, ptr %p11
  %v31 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v29, i32 %v30)
  %v32 = extractvalue { i32, i1 } %v31, 0
  %v33 = extractvalue { i32, i1 } %v31, 1
  br i1 %v33, label %panic.v34, label %ok.v34
panic.v34:
  call void @nova_panic(i32 1, i32 0, i32 401, i32 417)
  unreachable
ok.v34:
  store i32 %v32, ptr %p12
  ; hir 47 file 0 bytes 376..417 origin Source(AstNodeId(47))
  %v35 = load i32, ptr %p9
  %v36 = load i32, ptr %p12
  %v37 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v35, i32 %v36)
  %v38 = extractvalue { i32, i1 } %v37, 0
  %v39 = extractvalue { i32, i1 } %v37, 1
  br i1 %v39, label %panic.v40, label %ok.v40
panic.v40:
  call void @nova_panic(i32 1, i32 0, i32 376, i32 417)
  unreachable
ok.v40:
  store i32 %v38, ptr %p13
  ; hir 49 file 0 bytes 419..422 origin Source(AstNodeId(49))
  %v41 = load %nova_struct_2, ptr %p4
  %v42 = extractvalue %nova_struct_2 %v41, 1
  store i32 %v42, ptr %p14
  ; hir 51 file 0 bytes 425..428 origin Source(AstNodeId(51))
  %v43 = load %nova_struct_3, ptr %p1
  %v44 = extractvalue %nova_struct_3 %v43, 2
  store i32 %v44, ptr %p15
  ; hir 53 file 0 bytes 431..441 origin Source(AstNodeId(53))
  %v45 = load %nova_struct_1, ptr %p2
  %v46 = extractvalue %nova_struct_1 %v45, 0
  store i32 %v46, ptr %p16
  ; hir 54 file 0 bytes 425..441 origin Source(AstNodeId(54))
  %v47 = load i32, ptr %p15
  %v48 = load i32, ptr %p16
  %v49 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v47, i32 %v48)
  %v50 = extractvalue { i32, i1 } %v49, 0
  %v51 = extractvalue { i32, i1 } %v49, 1
  br i1 %v51, label %panic.v52, label %ok.v52
panic.v52:
  call void @nova_panic(i32 1, i32 0, i32 425, i32 441)
  unreachable
ok.v52:
  store i32 %v50, ptr %p17
  ; hir 55 file 0 bytes 419..441 origin Source(AstNodeId(55))
  %v53 = load i32, ptr %p14
  %v54 = load i32, ptr %p17
  %v55 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v53, i32 %v54)
  %v56 = extractvalue { i32, i1 } %v55, 0
  %v57 = extractvalue { i32, i1 } %v55, 1
  br i1 %v57, label %panic.v58, label %ok.v58
panic.v58:
  call void @nova_panic(i32 1, i32 0, i32 419, i32 441)
  unreachable
ok.v58:
  store i32 %v56, ptr %p18
  ; hir 57 file 0 bytes 456..459 origin Source(AstNodeId(57))
  %v59 = load %nova_struct_3, ptr %p1
  %v60 = extractvalue %nova_struct_3 %v59, 3
  store i32 %v60, ptr %p19
  ; hir 59 file 0 bytes 462..472 origin Source(AstNodeId(59))
  %v61 = load %nova_struct_1, ptr %p2
  %v62 = extractvalue %nova_struct_1 %v61, 1
  store i32 %v62, ptr %p20
  ; hir 60 file 0 bytes 456..472 origin Source(AstNodeId(60))
  %v63 = load i32, ptr %p19
  %v64 = load i32, ptr %p20
  %v65 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v63, i32 %v64)
  %v66 = extractvalue { i32, i1 } %v65, 0
  %v67 = extractvalue { i32, i1 } %v65, 1
  br i1 %v67, label %panic.v68, label %ok.v68
panic.v68:
  call void @nova_panic(i32 1, i32 0, i32 456, i32 472)
  unreachable
ok.v68:
  store i32 %v66, ptr %p21
  ; hir 61 file 0 bytes 419..472 origin Source(AstNodeId(61))
  %v69 = load i32, ptr %p18
  %v70 = load i32, ptr %p21
  %v71 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v69, i32 %v70)
  %v72 = extractvalue { i32, i1 } %v71, 0
  %v73 = extractvalue { i32, i1 } %v71, 1
  br i1 %v73, label %panic.v74, label %ok.v74
panic.v74:
  call void @nova_panic(i32 1, i32 0, i32 419, i32 472)
  unreachable
ok.v74:
  store i32 %v72, ptr %p22
  ; hir 63 file 0 bytes 474..477 origin Source(AstNodeId(63))
  %v75 = load %nova_struct_2, ptr %p4
  %v76 = extractvalue %nova_struct_2 %v75, 2
  store i32 %v76, ptr %p23
  ; hir 64 file 0 bytes 368..478 origin Source(AstNodeId(64))
  %v77 = load i32, ptr %p13
  %v78 = insertvalue %nova_struct_2 zeroinitializer, i32 %v77, 0
  %v79 = load i32, ptr %p22
  %v80 = insertvalue %nova_struct_2 %v78, i32 %v79, 1
  %v81 = load i32, ptr %p23
  %v82 = insertvalue %nova_struct_2 %v80, i32 %v81, 2
  store %nova_struct_2 %v82, ptr %p24
  ; hir 65 file 0 bytes 352..478 origin Source(AstNodeId(65))
  %v83 = load %nova_struct_4, ptr %p0
  %v84 = load %nova_struct_2, ptr %p24
  %v85 = insertvalue %nova_struct_4 %v83, %nova_struct_2 %v84, 0
  store %nova_struct_4 %v85, ptr %p0
  ; hir 68 file 0 bytes 259..484 origin Source(AstNodeId(67))
  ret void
}
define internal fastcc i32 @nova_fn_6(ptr readonly %arg0) {
entry:
  %p0 = alloca %nova_struct_6
  %p1 = alloca i32
  %v86 = load %nova_struct_6, ptr %arg0
  store %nova_struct_6 %v86, ptr %p0
  br label %bb0
bb0:
  ; hir 81 file 0 bytes 639..648 origin Source(AstNodeId(80))
  %v87 = load %nova_struct_6, ptr %p0
  %v88 = extractvalue %nova_struct_6 %v87, 0
  store i32 %v88, ptr %p1
  ; hir 82 file 0 bytes 632..648 origin Source(AstNodeId(81))
  %v89 = load i32, ptr %p1
  ret i32 %v89
}
define internal fastcc i32 @nova_fn_7(ptr readonly %arg0) {
entry:
  %p0 = alloca %nova_struct_7
  %p1 = alloca i32
  %v90 = load %nova_struct_7, ptr %arg0
  store %nova_struct_7 %v90, ptr %p0
  br label %bb0
bb0:
  ; hir 93 file 0 bytes 757..767 origin Source(AstNodeId(92))
  %v91 = load %nova_struct_7, ptr %p0
  %v92 = extractvalue %nova_struct_7 %v91, 0
  store i32 %v92, ptr %p1
  ; hir 94 file 0 bytes 750..767 origin Source(AstNodeId(93))
  %v93 = load i32, ptr %p1
  ret i32 %v93
}
define internal fastcc void @nova_fn_8(ptr readonly %arg0, ptr %arg1, i32 %arg2) {
entry:
  %p0 = alloca %nova_struct_10
  %p1 = getelementptr i8, ptr %arg1, i64 0
  %p2 = alloca i32
  %p3 = alloca i32
  %p4 = alloca i1
  %p5 = alloca i32
  %p6 = alloca i32
  %p7 = alloca i32
  %p8 = alloca i32
  %p9 = alloca i1
  %p10 = alloca i32
  %p11 = alloca i32
  %p12 = alloca i32
  %v94 = load %nova_struct_10, ptr %arg0
  store %nova_struct_10 %v94, ptr %p0
  store i32 %arg2, ptr %p2
  br label %bb0
bb0:
  ; hir 118 file 0 bytes 1036..1048 origin Source(AstNodeId(117))
  %v95 = load %nova_struct_10, ptr %p0
  %v96 = extractvalue %nova_struct_10 %v95, 0
  store i32 %v96, ptr %p3
  ; hir 119 file 0 bytes 1027..1048 origin Source(AstNodeId(118))
  %v97 = load i32, ptr %p2
  %v98 = load i32, ptr %p3
  %v99 = icmp slt i32 %v97, %v98
  store i1 %v99, ptr %p4
  ; hir 123 file 0 bytes 1027..1072 origin Source(AstNodeId(122))
  %v100 = load i1, ptr %p4
  br i1 %v100, label %bb1, label %bb2
bb1:
  ; hir 121 file 0 bytes 1051..1063 origin Source(AstNodeId(120))
  %v101 = load %nova_struct_10, ptr %p0
  %v102 = extractvalue %nova_struct_10 %v101, 0
  store i32 %v102, ptr %p6
  ; hir 121 file 0 bytes 1051..1063 origin Source(AstNodeId(120))
  %v103 = load i32, ptr %p6
  store i32 %v103, ptr %p5
  ; hir 121 file 0 bytes 1051..1063 origin Source(AstNodeId(120))
  br label %bb3
bb2:
  ; hir 122 file 0 bytes 1066..1072 origin Source(AstNodeId(121))
  %v104 = load i32, ptr %p2
  store i32 %v104, ptr %p5
  ; hir 122 file 0 bytes 1066..1072 origin Source(AstNodeId(121))
  br label %bb3
bb3:
  ; hir 124 file 0 bytes 1014..1072 origin Source(AstNodeId(123))
  %v105 = load i32, ptr %p5
  store i32 %v105, ptr %p7
  ; hir 129 file 0 bytes 1103..1112 origin Source(AstNodeId(128))
  %v106 = load %nova_struct_8, ptr %p1
  %v107 = extractvalue %nova_struct_8 %v106, 1
  store i32 %v107, ptr %p8
  ; hir 130 file 0 bytes 1093..1112 origin Source(AstNodeId(129))
  %v108 = load i32, ptr %p7
  %v109 = load i32, ptr %p8
  %v110 = icmp sge i32 %v108, %v109
  store i1 %v110, ptr %p9
  ; hir 136 file 0 bytes 1093..1137 origin Source(AstNodeId(135))
  %v111 = load i1, ptr %p9
  br i1 %v111, label %bb4, label %bb5
bb4:
  ; hir 131 file 0 bytes 1115..1116 origin Source(AstNodeId(130))
  store i32 0, ptr %p10
  ; hir 131 file 0 bytes 1115..1116 origin Source(AstNodeId(130))
  br label %bb6
bb5:
  ; hir 133 file 0 bytes 1119..1128 origin Source(AstNodeId(132))
  %v112 = load %nova_struct_8, ptr %p1
  %v113 = extractvalue %nova_struct_8 %v112, 1
  store i32 %v113, ptr %p11
  ; hir 135 file 0 bytes 1119..1137 origin Source(AstNodeId(134))
  %v114 = load i32, ptr %p11
  %v115 = load i32, ptr %p7
  %v116 = call { i32, i1 } @llvm.ssub.with.overflow.i32(i32 %v114, i32 %v115)
  %v117 = extractvalue { i32, i1 } %v116, 0
  %v118 = extractvalue { i32, i1 } %v116, 1
  br i1 %v118, label %panic.v119, label %ok.v119
panic.v119:
  call void @nova_panic(i32 1, i32 0, i32 1119, i32 1137)
  unreachable
ok.v119:
  store i32 %v117, ptr %p12
  ; hir 135 file 0 bytes 1119..1137 origin Source(AstNodeId(134))
  %v120 = load i32, ptr %p12
  store i32 %v120, ptr %p10
  ; hir 135 file 0 bytes 1119..1137 origin Source(AstNodeId(134))
  br label %bb6
bb6:
  ; hir 137 file 0 bytes 1081..1137 origin Source(AstNodeId(136))
  %v121 = load %nova_struct_8, ptr %p1
  %v122 = load i32, ptr %p10
  %v123 = insertvalue %nova_struct_8 %v121, i32 %v122, 1
  store %nova_struct_8 %v123, ptr %p1
  ; hir 140 file 0 bytes 951..1143 origin Source(AstNodeId(138))
  ret void
}
define internal fastcc void @nova_fn_1(ptr %out, ptr readonly %arg0) {
entry:
  %p0 = alloca %Array
  store %Array zeroinitializer, ptr %p0
  %p1 = alloca %Array
  store %Array zeroinitializer, ptr %p1
  %p2 = alloca %nova_struct_9
  store %nova_struct_9 zeroinitializer, ptr %p2
  %p3 = alloca %nova_struct_9
  store %nova_struct_9 zeroinitializer, ptr %p3
  %v124 = load %Array, ptr %arg0
  store %Array %v124, ptr %p0
  br label %bb0
bb0:
  ; hir 161 file 0 bytes 1301..1311 origin Source(AstNodeId(159))
  %v125 = load %Array, ptr %p0
  store %Array zeroinitializer, ptr %p0
  call void @nova_array_element_release(ptr %p1)
  store %Array %v125, ptr %p1
  ; hir 162 file 0 bytes 1291..1312 origin Source(AstNodeId(160))
  %v126 = load %Array, ptr %p1
  store %Array zeroinitializer, ptr %p1
  %v127 = insertvalue %nova_struct_9 zeroinitializer, %Array %v126, 0
  call void @nova_release_product_9(ptr %p2)
  store %nova_struct_9 %v127, ptr %p2
  ; hir 163 file 0 bytes 1284..1312 origin Source(AstNodeId(161))
  %v128 = load %nova_struct_9, ptr %p2
  store %nova_struct_9 zeroinitializer, ptr %p2
  call void @nova_release_product_9(ptr %p3)
  store %nova_struct_9 %v128, ptr %p3
  ; hir 163 file 0 bytes 1284..1312 origin Source(AstNodeId(161))
  call void @nova_release_product_9(ptr %p2)
  store %nova_struct_9 zeroinitializer, ptr %p2
  ; hir 163 file 0 bytes 1284..1312 origin Source(AstNodeId(161))
  %v129 = load %Array, ptr %p1
  %v130 = extractvalue %Array %v129, 0
  call void @nova_array_release(ptr %v130)
  store %Array zeroinitializer, ptr %p1
  ; hir 163 file 0 bytes 1284..1312 origin Source(AstNodeId(161))
  %v131 = load %Array, ptr %p0
  %v132 = extractvalue %Array %v131, 0
  call void @nova_array_release(ptr %v132)
  store %Array zeroinitializer, ptr %p0
  ; hir 163 file 0 bytes 1284..1312 origin Source(AstNodeId(161))
  %v133 = load %nova_struct_9, ptr %p3
  store %nova_struct_9 %v133, ptr %out
  ret void
}
define internal fastcc void @nova_fn_2() {
entry:
  %p0 = alloca %Array
  store %Array zeroinitializer, ptr %p0
  %p1 = alloca %Array
  store %Array zeroinitializer, ptr %p1
  %p2 = alloca %Array
  store %Array zeroinitializer, ptr %p2
  %p3 = alloca %nova_struct_9
  store %nova_struct_9 zeroinitializer, ptr %p3
  %p4 = alloca %nova_struct_9
  store %nova_struct_9 zeroinitializer, ptr %p4
  %p5 = alloca %nova_struct_6
  %p6 = alloca %nova_struct_6
  %p7 = alloca %nova_struct_7
  %p8 = alloca %nova_struct_7
  %p9 = alloca %nova_struct_2
  %p10 = alloca %nova_struct_4
  %p11 = alloca %nova_struct_8
  %p12 = alloca %nova_struct_8
  %p13 = alloca %nova_struct_10
  %p14 = alloca %nova_struct_10
  %p15 = alloca %nova_struct_3
  %p16 = alloca %nova_struct_3
  %p17 = alloca i32
  %p18 = alloca i32
  %p19 = alloca i1
  %p20 = alloca i32
  %p21 = alloca ptr
  %p22 = alloca %nova_struct_3
  %p23 = alloca %nova_struct_1
  %p24 = alloca %nova_struct_1
  %p25 = alloca {}
  %p26 = alloca i32
  %p27 = alloca %Array
  store %Array zeroinitializer, ptr %p27
  %p28 = alloca i32
  %p29 = alloca i32
  %p30 = alloca i32
  %p31 = alloca i32
  %p32 = alloca i32
  %p33 = alloca %nova_struct_10
  %p34 = alloca ptr
  %p35 = alloca i32
  %p36 = alloca {}
  %p37 = alloca %nova_struct_8
  %p38 = alloca i32
  %p39 = alloca %nova_struct_8
  %p40 = alloca %nova_struct_4
  %p41 = alloca %nova_struct_2
  %p42 = alloca i32
  %p43 = alloca %nova_struct_8
  %p44 = alloca i32
  %p45 = alloca %String
  store %String zeroinitializer, ptr %p45
  %p46 = alloca {}
  %p47 = alloca %nova_struct_8
  %p48 = alloca i32
  %p49 = alloca i1
  %call.0.0 = alloca %Array
  %call.3.1 = alloca %nova_struct_3
  %call.3.2 = alloca %nova_struct_1
  %call.6.0 = alloca %nova_struct_6
  %call.7.0 = alloca %nova_struct_7
  %call.8.0 = alloca %nova_struct_10
  %parts.9.8 = alloca [8 x %String]
  %digits.0 = alloca [64 x i8]
  %digits.1 = alloca [64 x i8]
  %digits.2 = alloca [64 x i8]
  %digits.3 = alloca [64 x i8]
  %part.9.8.0 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 0
  %part.9.8.1 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 1
  %part.9.8.2 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 2
  %part.9.8.3 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 3
  %part.9.8.4 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 4
  %part.9.8.5 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 5
  %part.9.8.6 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 6
  %part.9.8.7 = getelementptr [8 x %String], ptr %parts.9.8, i32 0, i32 7
  br label %bb0
bb0:
  ; hir 169 file 0 bytes 1345..1354 origin Source(AstNodeId(167))
  %v134 = call ptr @nova_array_new(i64 3, i64 ptrtoint (ptr getelementptr (i32, ptr null, i64 1) to i64), i32 0, i32 1345, i32 1354)
  %v135 = call ptr @nova_array_data(ptr %v134)
  %v136 = getelementptr i32, ptr %v135, i64 0
  store i32 2, ptr %v136
  %v137 = getelementptr i32, ptr %v135, i64 1
  store i32 3, ptr %v137
  %v138 = getelementptr i32, ptr %v135, i64 2
  store i32 5, ptr %v138
  %v139 = insertvalue %Array zeroinitializer, ptr %v134, 0
  %v140 = insertvalue %Array %v139, i64 3, 1
  %v141 = insertvalue %Array %v140, i64 3, 2
  call void @nova_array_element_release(ptr %p0)
  store %Array %v141, ptr %p0
  ; hir 170 file 0 bytes 1333..1354 origin Source(AstNodeId(168))
  %v142 = load %Array, ptr %p0
  %v143 = extractvalue %Array %v142, 0
  call void @nova_array_retain(ptr %v143)
  call void @nova_array_element_release(ptr %p1)
  store %Array %v142, ptr %p1
  ; hir 173 file 0 bytes 1375..1385 origin Source(AstNodeId(171))
  %v144 = load %Array, ptr %p1
  store %Array zeroinitializer, ptr %p1
  call void @nova_array_element_release(ptr %p2)
  store %Array %v144, ptr %p2
  ; hir 174 file 0 bytes 1369..1386 origin Source(AstNodeId(172))
  %v145 = load %Array, ptr %p2
  store %Array zeroinitializer, ptr %p2
  call void @nova_release_product_9(ptr %p3)
  store %Array %v145, ptr %call.0.0
  call fastcc void @nova_fn_1(ptr %p3, ptr %call.0.0)
  br label %bb1
bb1:
  ; hir 175 file 0 bytes 1359..1386 origin Source(AstNodeId(173))
  %v146 = load %nova_struct_9, ptr %p3
  %v147 = extractvalue %nova_struct_9 %v146, 0
  %v148 = extractvalue %Array %v147, 0
  call void @nova_array_retain(ptr %v148)
  call void @nova_release_product_9(ptr %p4)
  store %nova_struct_9 %v146, ptr %p4
  ; hir 178 file 0 bytes 1404..1413 origin Source(AstNodeId(176))
  %v149 = insertvalue %nova_struct_6 zeroinitializer, i32 8, 0
  store %nova_struct_6 %v149, ptr %p5
  ; hir 179 file 0 bytes 1391..1413 origin Source(AstNodeId(177))
  %v150 = load %nova_struct_6, ptr %p5
  store %nova_struct_6 %v150, ptr %p6
  ; hir 182 file 0 bytes 1430..1438 origin Source(AstNodeId(180))
  %v151 = insertvalue %nova_struct_7 zeroinitializer, i32 3, 0
  store %nova_struct_7 %v151, ptr %p7
  ; hir 183 file 0 bytes 1418..1438 origin Source(AstNodeId(181))
  %v152 = load %nova_struct_7, ptr %p7
  store %nova_struct_7 %v152, ptr %p8
  ; hir 192 file 0 bytes 1479..1495 origin Source(AstNodeId(190))
  %v153 = insertvalue %nova_struct_2 zeroinitializer, i32 1, 0
  %v154 = insertvalue %nova_struct_2 %v153, i32 0, 1
  %v155 = insertvalue %nova_struct_2 %v154, i32 4, 2
  store %nova_struct_2 %v155, ptr %p9
  ; hir 193 file 0 bytes 1469..1496 origin Source(AstNodeId(191))
  %v156 = load %nova_struct_2, ptr %p9
  %v157 = insertvalue %nova_struct_4 zeroinitializer, %nova_struct_2 %v156, 0
  store %nova_struct_4 %v157, ptr %p10
  ; hir 194 file 0 bytes 1454..1497 origin Source(AstNodeId(192))
  %v158 = insertvalue %nova_struct_8 zeroinitializer, i32 42, 0
  %v159 = insertvalue %nova_struct_8 %v158, i32 22, 1
  %v160 = load %nova_struct_4, ptr %p10
  %v161 = insertvalue %nova_struct_8 %v159, %nova_struct_4 %v160, 2
  store %nova_struct_8 %v161, ptr %p11
  ; hir 195 file 0 bytes 1443..1497 origin Source(AstNodeId(193))
  %v162 = load %nova_struct_8, ptr %p11
  store %nova_struct_8 %v162, ptr %p12
  ; hir 198 file 0 bytes 1515..1530 origin Source(AstNodeId(196))
  %v163 = insertvalue %nova_struct_10 zeroinitializer, i32 1, 0
  store %nova_struct_10 %v163, ptr %p13
  ; hir 199 file 0 bytes 1502..1530 origin Source(AstNodeId(197))
  %v164 = load %nova_struct_10, ptr %p13
  store %nova_struct_10 %v164, ptr %p14
  ; hir 206 file 0 bytes 1546..1565 origin Source(AstNodeId(204))
  %v165 = insertvalue %nova_struct_3 zeroinitializer, i32 0, 0
  %v166 = insertvalue %nova_struct_3 %v165, i32 -1, 1
  %v167 = insertvalue %nova_struct_3 %v166, i32 1, 2
  %v168 = insertvalue %nova_struct_3 %v167, i32 0, 3
  store %nova_struct_3 %v168, ptr %p15
  ; hir 207 file 0 bytes 1535..1565 origin Source(AstNodeId(205))
  %v169 = load %nova_struct_3, ptr %p15
  store %nova_struct_3 %v169, ptr %p16
  ; hir 209 file 0 bytes 1582..1583 origin Source(AstNodeId(207))
  store i32 0, ptr %p17
  ; hir 210 file 0 bytes 1590..1591 origin Source(AstNodeId(208))
  store i32 3, ptr %p18
  ; hir 270 file 0 bytes 1570..1913 origin Source(AstNodeId(268))
  br label %bb3
bb2:
  ; hir 270 file 0 bytes 1570..1913 origin Source(AstNodeId(268))
  %v170 = load i32, ptr %p17
  %v171 = load i32, ptr %p18
  %v172 = icmp slt i32 %v170, %v171
  store i1 %v172, ptr %p19
  ; hir 270 file 0 bytes 1570..1913 origin Source(AstNodeId(268))
  %v173 = load i1, ptr %p19
  br i1 %v173, label %bb3, label %bb5
bb3:
  ; hir 208 file 0 bytes 1574..1578 origin Source(AstNodeId(206))
  %v174 = load i32, ptr %p17
  store i32 %v174, ptr %p20
  ; hir 212 file 0 bytes 1602..1616 origin Source(AstNodeId(210))
  %v175 = getelementptr %nova_struct_8, ptr %p12, i32 0, i32 2
  store ptr %v175, ptr %p21
  ; hir 214 file 0 bytes 1622..1626 origin Source(AstNodeId(212))
  %v176 = load %nova_struct_3, ptr %p16
  store %nova_struct_3 %v176, ptr %p22
  ; hir 218 file 0 bytes 1628..1641 origin Source(AstNodeId(216))
  %v177 = insertvalue %nova_struct_1 zeroinitializer, i32 1, 0
  %v178 = insertvalue %nova_struct_1 %v177, i32 0, 1
  store %nova_struct_1 %v178, ptr %p23
  ; hir 218 file 0 bytes 1628..1641 origin Source(AstNodeId(216))
  %v179 = load %nova_struct_1, ptr %p23
  store %nova_struct_1 %v179, ptr %p24
  ; hir 219 file 0 bytes 1602..1642 origin Source(AstNodeId(217))
  %v180 = load ptr, ptr %p21
  %v181 = load %nova_struct_3, ptr %p22
  %v182 = load %nova_struct_1, ptr %p24
  store %nova_struct_3 %v181, ptr %call.3.1
  store %nova_struct_1 %v182, ptr %call.3.2
  call fastcc void @nova_fn_5(ptr %v180, ptr %call.3.1, ptr %call.3.2)
  store {} zeroinitializer, ptr %p25
  br label %bb6
bb4:
  ; hir 270 file 0 bytes 1570..1913 origin Source(AstNodeId(268))
  %v183 = load i32, ptr %p17
  %v184 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v183, i32 1)
  %v185 = extractvalue { i32, i1 } %v184, 0
  %v186 = extractvalue { i32, i1 } %v184, 1
  br i1 %v186, label %panic.v187, label %ok.v187
panic.v187:
  call void @nova_panic(i32 1, i32 0, i32 1570, i32 1913)
  unreachable
ok.v187:
  store i32 %v185, ptr %p17
  ; hir 270 file 0 bytes 1570..1913 origin Source(AstNodeId(268))
  br label %bb2
bb5:
  ; hir 271 file 0 bytes 1327..1915 origin Source(AstNodeId(269))
  call void @nova_release_product_9(ptr %p4)
  store %nova_struct_9 zeroinitializer, ptr %p4
  ; hir 271 file 0 bytes 1327..1915 origin Source(AstNodeId(269))
  call void @nova_release_product_9(ptr %p3)
  store %nova_struct_9 zeroinitializer, ptr %p3
  ; hir 271 file 0 bytes 1327..1915 origin Source(AstNodeId(269))
  %v188 = load %Array, ptr %p2
  %v189 = extractvalue %Array %v188, 0
  call void @nova_array_release(ptr %v189)
  store %Array zeroinitializer, ptr %p2
  ; hir 271 file 0 bytes 1327..1915 origin Source(AstNodeId(269))
  %v190 = load %Array, ptr %p1
  %v191 = extractvalue %Array %v190, 0
  call void @nova_array_release(ptr %v191)
  store %Array zeroinitializer, ptr %p1
  ; hir 271 file 0 bytes 1327..1915 origin Source(AstNodeId(269))
  %v192 = load %Array, ptr %p0
  %v193 = extractvalue %Array %v192, 0
  call void @nova_array_release(ptr %v193)
  store %Array zeroinitializer, ptr %p0
  ; hir 273 file 0 bytes 1315..1915 origin Source(AstNodeId(270))
  ret void
bb6:
  ; hir 223 file 0 bytes 1664..1680 origin Source(AstNodeId(221))
  %v194 = load %nova_struct_6, ptr %p6
  store %nova_struct_6 %v194, ptr %call.6.0
  %v195 = call fastcc i32 @nova_fn_3(ptr %call.6.0)
  store i32 %v195, ptr %p26
  br label %bb7
bb7:
  ; hir 225 file 0 bytes 1683..1692 origin Source(AstNodeId(223))
  %v196 = load %nova_struct_9, ptr %p4
  %v197 = extractvalue %nova_struct_9 %v196, 0
  %v198 = extractvalue %Array %v197, 0
  call void @nova_array_retain(ptr %v198)
  call void @nova_array_element_release(ptr %p27)
  store %Array %v197, ptr %p27
  ; hir 227 file 0 bytes 1683..1698 origin Source(AstNodeId(225))
  %v199 = load %Array, ptr %p27
  %v200 = load i32, ptr %p20
  %v201 = sext i32 %v200 to i64
  %v202 = extractvalue %Array %v199, 1
  %v203 = icmp uge i64 %v201, %v202
  br i1 %v203, label %panic.v204, label %ok.v204
panic.v204:
  call void @nova_panic(i32 5, i32 0, i32 1683, i32 1698)
  unreachable
ok.v204:
  %v205 = extractvalue %Array %v199, 0
  %v206 = call ptr @nova_array_data(ptr %v205)
  %v207 = getelementptr i32, ptr %v206, i64 %v201
  %v208 = load i32, ptr %v207
  store i32 %v208, ptr %p28
  ; hir 228 file 0 bytes 1664..1698 origin Source(AstNodeId(226))
  %v209 = load i32, ptr %p26
  %v210 = load i32, ptr %p28
  %v211 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v209, i32 %v210)
  %v212 = extractvalue { i32, i1 } %v211, 0
  %v213 = extractvalue { i32, i1 } %v211, 1
  br i1 %v213, label %panic.v214, label %ok.v214
panic.v214:
  call void @nova_panic(i32 1, i32 0, i32 1664, i32 1698)
  unreachable
ok.v214:
  store i32 %v212, ptr %p29
  ; hir 231 file 0 bytes 1701..1716 origin Source(AstNodeId(229))
  %v215 = load %nova_struct_7, ptr %p8
  store %nova_struct_7 %v215, ptr %call.7.0
  %v216 = call fastcc i32 @nova_fn_4(ptr %call.7.0)
  store i32 %v216, ptr %p30
  br label %bb8
bb8:
  ; hir 232 file 0 bytes 1664..1716 origin Source(AstNodeId(230))
  %v217 = load i32, ptr %p29
  %v218 = load i32, ptr %p30
  %v219 = call { i32, i1 } @llvm.ssub.with.overflow.i32(i32 %v217, i32 %v218)
  %v220 = extractvalue { i32, i1 } %v219, 0
  %v221 = extractvalue { i32, i1 } %v219, 1
  br i1 %v221, label %panic.v222, label %ok.v222
panic.v222:
  call void @nova_panic(i32 1, i32 0, i32 1664, i32 1716)
  unreachable
ok.v222:
  store i32 %v220, ptr %p31
  ; hir 233 file 0 bytes 1651..1716 origin Source(AstNodeId(231))
  %v223 = load i32, ptr %p31
  store i32 %v223, ptr %p32
  ; hir 234 file 0 bytes 1725..1731 origin Source(AstNodeId(232))
  %v224 = load %nova_struct_10, ptr %p14
  store %nova_struct_10 %v224, ptr %p33
  ; hir 237 file 0 bytes 1738..1749 origin Source(AstNodeId(235))
  store ptr %p12, ptr %p34
  ; hir 238 file 0 bytes 1751..1757 origin Source(AstNodeId(236))
  %v225 = load i32, ptr %p32
  store i32 %v225, ptr %p35
  ; hir 239 file 0 bytes 1725..1758 origin Source(AstNodeId(237))
  %v226 = load %nova_struct_10, ptr %p33
  %v227 = load ptr, ptr %p34
  %v228 = load i32, ptr %p35
  store %nova_struct_10 %v226, ptr %call.8.0
  call fastcc void @nova_fn_8(ptr %call.8.0, ptr %v227, i32 %v228)
  store {} zeroinitializer, ptr %p36
  br label %bb9
bb9:
  ; hir 246 file 0 bytes 1800..1804 origin Source(AstNodeId(244))
  %v229 = load %nova_struct_8, ptr %p12
  store %nova_struct_8 %v229, ptr %p37
  ; hir 247 file 0 bytes 1800..1807 origin Source(AstNodeId(245))
  %v230 = load %nova_struct_8, ptr %p37
  %v231 = extractvalue %nova_struct_8 %v230, 0
  store i32 %v231, ptr %p38
  ; hir 250 file 0 bytes 1812..1816 origin Source(AstNodeId(248))
  %v232 = load %nova_struct_8, ptr %p12
  store %nova_struct_8 %v232, ptr %p39
  ; hir 251 file 0 bytes 1812..1826 origin Source(AstNodeId(249))
  %v233 = load %nova_struct_8, ptr %p39
  %v234 = extractvalue %nova_struct_8 %v233, 2
  store %nova_struct_4 %v234, ptr %p40
  ; hir 252 file 0 bytes 1812..1835 origin Source(AstNodeId(250))
  %v235 = load %nova_struct_4, ptr %p40
  %v236 = extractvalue %nova_struct_4 %v235, 0
  store %nova_struct_2 %v236, ptr %p41
  ; hir 253 file 0 bytes 1812..1837 origin Source(AstNodeId(251))
  %v237 = load %nova_struct_2, ptr %p41
  %v238 = extractvalue %nova_struct_2 %v237, 1
  store i32 %v238, ptr %p42
  ; hir 256 file 0 bytes 1843..1847 origin Source(AstNodeId(254))
  %v239 = load %nova_struct_8, ptr %p12
  store %nova_struct_8 %v239, ptr %p43
  ; hir 257 file 0 bytes 1843..1850 origin Source(AstNodeId(255))
  %v240 = load %nova_struct_8, ptr %p43
  %v241 = extractvalue %nova_struct_8 %v240, 1
  store i32 %v241, ptr %p44
  ; hir 259 file 0 bytes 1775..1852 origin Source(AstNodeId(257))
  %v242 = extractvalue %String { ptr @nova_str_0, i64 5, ptr null }, 2
  call void @nova_string_retain(ptr %v242)
  store %String { ptr @nova_str_0, i64 5, ptr null }, ptr %part.9.8.0
  %v243 = load i32, ptr %p20
  %v244 = sext i32 %v243 to i64
  call void @nova_format_padded(ptr %part.9.8.1, ptr %digits.0, i64 %v244, i32 1, i32 2)
  %v245 = extractvalue %String { ptr @nova_str_1, i64 8, ptr null }, 2
  call void @nova_string_retain(ptr %v245)
  store %String { ptr @nova_str_1, i64 8, ptr null }, ptr %part.9.8.2
  %v246 = load i32, ptr %p38
  %v247 = sext i32 %v246 to i64
  call void @nova_format_padded(ptr %part.9.8.3, ptr %digits.1, i64 %v247, i32 1, i32 1)
  %v248 = extractvalue %String { ptr @nova_str_2, i64 3, ptr null }, 2
  call void @nova_string_retain(ptr %v248)
  store %String { ptr @nova_str_2, i64 3, ptr null }, ptr %part.9.8.4
  %v249 = load i32, ptr %p42
  %v250 = sext i32 %v249 to i64
  call void @nova_format_padded(ptr %part.9.8.5, ptr %digits.2, i64 %v250, i32 1, i32 1)
  %v251 = extractvalue %String { ptr @nova_str_3, i64 4, ptr null }, 2
  call void @nova_string_retain(ptr %v251)
  store %String { ptr @nova_str_3, i64 4, ptr null }, ptr %part.9.8.6
  %v252 = load i32, ptr %p44
  %v253 = sext i32 %v252 to i64
  call void @nova_format_padded(ptr %part.9.8.7, ptr %digits.3, i64 %v253, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p45)
  call void @nova_concat(ptr %p45, ptr %parts.9.8, i64 8, i32 0, i32 1775, i32 1852)
  ; hir 260 file 0 bytes 1767..1853 origin Source(AstNodeId(258))
  %v254 = load %String, ptr %p45
  %v255 = extractvalue %String %v254, 0
  %v256 = extractvalue %String %v254, 1
  call void @nova_output(ptr %v255, i64 %v256, i32 1, i32 0, i32 1767, i32 1853)
  store {} zeroinitializer, ptr %p46
  br label %bb10
bb10:
  ; hir 262 file 0 bytes 1865..1869 origin Source(AstNodeId(260))
  %v257 = load %nova_struct_8, ptr %p12
  store %nova_struct_8 %v257, ptr %p47
  ; hir 263 file 0 bytes 1865..1872 origin Source(AstNodeId(261))
  %v258 = load %nova_struct_8, ptr %p47
  %v259 = extractvalue %nova_struct_8 %v258, 1
  store i32 %v259, ptr %p48
  ; hir 265 file 0 bytes 1865..1877 origin Source(AstNodeId(263))
  %v260 = load i32, ptr %p48
  %v261 = icmp eq i32 %v260, 0
  store i1 %v261, ptr %p49
  ; hir 268 file 0 bytes 1862..1907 origin Source(AstNodeId(266))
  %v262 = load i1, ptr %p49
  br i1 %v262, label %bb11, label %bb12
bb11:
  ; hir 266 file 0 bytes 1892..1897 origin Source(AstNodeId(264))
  call void @nova_string_element_release(ptr %p45)
  store %String zeroinitializer, ptr %p45
  ; hir 266 file 0 bytes 1892..1897 origin Source(AstNodeId(264))
  %v263 = load %Array, ptr %p27
  %v264 = extractvalue %Array %v263, 0
  call void @nova_array_release(ptr %v264)
  store %Array zeroinitializer, ptr %p27
  ; hir 266 file 0 bytes 1892..1897 origin Source(AstNodeId(264))
  br label %bb5
bb12:
  ; hir 268 file 0 bytes 1862..1907 origin Source(AstNodeId(266))
  br label %bb13
bb13:
  ; hir 269 file 0 bytes 1592..1913 origin Source(AstNodeId(267))
  call void @nova_string_element_release(ptr %p45)
  store %String zeroinitializer, ptr %p45
  ; hir 269 file 0 bytes 1592..1913 origin Source(AstNodeId(267))
  %v265 = load %Array, ptr %p27
  %v266 = extractvalue %Array %v265, 0
  call void @nova_array_release(ptr %v266)
  store %Array zeroinitializer, ptr %p27
  ; hir 270 file 0 bytes 1570..1913 origin Source(AstNodeId(268))
  br label %bb4
}
define internal fastcc i32 @nova_fn_3(ptr readonly %arg0) {
entry:
  %p0 = alloca %nova_struct_6
  %p1 = alloca %nova_struct_6
  %p2 = alloca i32
  %call.0.0 = alloca %nova_struct_6
  %v267 = load %nova_struct_6, ptr %arg0
  store %nova_struct_6 %v267, ptr %p0
  br label %bb0
bb0:
  ; hir 278 file 0 bytes 1218..1219 origin Source(AstNodeId(147))
  %v268 = load %nova_struct_6, ptr %p0
  store %nova_struct_6 %v268, ptr %p1
  ; hir 280 file 0 bytes 1218..1227 origin Source(AstNodeId(149))
  %v269 = load %nova_struct_6, ptr %p1
  store %nova_struct_6 %v269, ptr %call.0.0
  %v270 = call fastcc i32 @nova_fn_6(ptr %call.0.0)
  store i32 %v270, ptr %p2
  br label %bb1
bb1:
  ; hir 281 file 0 bytes 1211..1227 origin Source(AstNodeId(150))
  %v271 = load i32, ptr %p2
  ret i32 %v271
}
define internal fastcc i32 @nova_fn_4(ptr readonly %arg0) {
entry:
  %p0 = alloca %nova_struct_7
  %p1 = alloca %nova_struct_7
  %p2 = alloca i32
  %call.0.0 = alloca %nova_struct_7
  %v272 = load %nova_struct_7, ptr %arg0
  store %nova_struct_7 %v272, ptr %p0
  br label %bb0
bb0:
  ; hir 287 file 0 bytes 1218..1219 origin Source(AstNodeId(147))
  %v273 = load %nova_struct_7, ptr %p0
  store %nova_struct_7 %v273, ptr %p1
  ; hir 289 file 0 bytes 1218..1227 origin Source(AstNodeId(149))
  %v274 = load %nova_struct_7, ptr %p1
  store %nova_struct_7 %v274, ptr %call.0.0
  %v275 = call fastcc i32 @nova_fn_7(ptr %call.0.0)
  store i32 %v275, ptr %p2
  br label %bb1
bb1:
  ; hir 290 file 0 bytes 1211..1227 origin Source(AstNodeId(150))
  %v276 = load i32, ptr %p2
  ret i32 %v276
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_2()
  ret void
}
@nova_str_0 = private unnamed_addr constant [5 x i8] c"\74\69\63\6B\20", align 1
@nova_str_1 = private unnamed_addr constant [8 x i8] c"\20\65\6E\74\69\74\79\3D", align 1
@nova_str_2 = private unnamed_addr constant [3 x i8] c"\20\79\3D", align 1
@nova_str_3 = private unnamed_addr constant [4 x i8] c"\20\68\70\3D", align 1
