; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
%nova_struct_1 = type { i32, i32 }
%nova_struct_2 = type { i32, i32, i32 }
%nova_struct_3 = type { i32, i32, i32, i32 }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
define internal fastcc void @nova_fn_1(ptr %out, ptr readonly %arg0, ptr readonly %arg1) {
entry:
  %p0 = alloca %nova_struct_3
  %p1 = alloca %nova_struct_1
  %p2 = alloca i32
  %p3 = alloca i32
  %p4 = alloca i32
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
  %p16 = alloca %nova_struct_1
  %v0 = load %nova_struct_3, ptr %arg0
  store %nova_struct_3 %v0, ptr %p0
  %v1 = load %nova_struct_1, ptr %arg1
  store %nova_struct_1 %v1, ptr %p1
  br label %bb0
bb0:
  ; hir 28 file 0 bytes 277..280 origin Source(AstNodeId(28))
  %v2 = load %nova_struct_3, ptr %p0
  %v3 = extractvalue %nova_struct_3 %v2, 0
  store i32 %v3, ptr %p2
  ; hir 30 file 0 bytes 283..286 origin Source(AstNodeId(30))
  %v4 = load %nova_struct_1, ptr %p1
  %v5 = extractvalue %nova_struct_1 %v4, 0
  store i32 %v5, ptr %p3
  ; hir 31 file 0 bytes 277..286 origin Source(AstNodeId(31))
  %v6 = load i32, ptr %p2
  %v7 = load i32, ptr %p3
  %v8 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v6, i32 %v7)
  %v9 = extractvalue { i32, i1 } %v8, 0
  %v10 = extractvalue { i32, i1 } %v8, 1
  br i1 %v10, label %panic.v11, label %ok.v11
panic.v11:
  call void @nova_panic(i32 1, i32 0, i32 277, i32 286)
  unreachable
ok.v11:
  store i32 %v9, ptr %p4
  ; hir 33 file 0 bytes 289..292 origin Source(AstNodeId(33))
  %v12 = load %nova_struct_3, ptr %p0
  %v13 = extractvalue %nova_struct_3 %v12, 1
  store i32 %v13, ptr %p5
  ; hir 35 file 0 bytes 295..298 origin Source(AstNodeId(35))
  %v14 = load %nova_struct_1, ptr %p1
  %v15 = extractvalue %nova_struct_1 %v14, 1
  store i32 %v15, ptr %p6
  ; hir 36 file 0 bytes 289..298 origin Source(AstNodeId(36))
  %v16 = load i32, ptr %p5
  %v17 = load i32, ptr %p6
  %v18 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v16, i32 %v17)
  %v19 = extractvalue { i32, i1 } %v18, 0
  %v20 = extractvalue { i32, i1 } %v18, 1
  br i1 %v20, label %panic.v21, label %ok.v21
panic.v21:
  call void @nova_panic(i32 1, i32 0, i32 289, i32 298)
  unreachable
ok.v21:
  store i32 %v19, ptr %p7
  ; hir 37 file 0 bytes 277..298 origin Source(AstNodeId(37))
  %v22 = load i32, ptr %p4
  %v23 = load i32, ptr %p7
  %v24 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v22, i32 %v23)
  %v25 = extractvalue { i32, i1 } %v24, 0
  %v26 = extractvalue { i32, i1 } %v24, 1
  br i1 %v26, label %panic.v27, label %ok.v27
panic.v27:
  call void @nova_panic(i32 1, i32 0, i32 277, i32 298)
  unreachable
ok.v27:
  store i32 %v25, ptr %p8
  ; hir 39 file 0 bytes 300..303 origin Source(AstNodeId(39))
  %v28 = load %nova_struct_3, ptr %p0
  %v29 = extractvalue %nova_struct_3 %v28, 2
  store i32 %v29, ptr %p9
  ; hir 41 file 0 bytes 306..309 origin Source(AstNodeId(41))
  %v30 = load %nova_struct_1, ptr %p1
  %v31 = extractvalue %nova_struct_1 %v30, 0
  store i32 %v31, ptr %p10
  ; hir 42 file 0 bytes 300..309 origin Source(AstNodeId(42))
  %v32 = load i32, ptr %p9
  %v33 = load i32, ptr %p10
  %v34 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v32, i32 %v33)
  %v35 = extractvalue { i32, i1 } %v34, 0
  %v36 = extractvalue { i32, i1 } %v34, 1
  br i1 %v36, label %panic.v37, label %ok.v37
panic.v37:
  call void @nova_panic(i32 1, i32 0, i32 300, i32 309)
  unreachable
ok.v37:
  store i32 %v35, ptr %p11
  ; hir 44 file 0 bytes 312..315 origin Source(AstNodeId(44))
  %v38 = load %nova_struct_3, ptr %p0
  %v39 = extractvalue %nova_struct_3 %v38, 3
  store i32 %v39, ptr %p12
  ; hir 46 file 0 bytes 318..321 origin Source(AstNodeId(46))
  %v40 = load %nova_struct_1, ptr %p1
  %v41 = extractvalue %nova_struct_1 %v40, 1
  store i32 %v41, ptr %p13
  ; hir 47 file 0 bytes 312..321 origin Source(AstNodeId(47))
  %v42 = load i32, ptr %p12
  %v43 = load i32, ptr %p13
  %v44 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v42, i32 %v43)
  %v45 = extractvalue { i32, i1 } %v44, 0
  %v46 = extractvalue { i32, i1 } %v44, 1
  br i1 %v46, label %panic.v47, label %ok.v47
panic.v47:
  call void @nova_panic(i32 1, i32 0, i32 312, i32 321)
  unreachable
ok.v47:
  store i32 %v45, ptr %p14
  ; hir 48 file 0 bytes 300..321 origin Source(AstNodeId(48))
  %v48 = load i32, ptr %p11
  %v49 = load i32, ptr %p14
  %v50 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v48, i32 %v49)
  %v51 = extractvalue { i32, i1 } %v50, 0
  %v52 = extractvalue { i32, i1 } %v50, 1
  br i1 %v52, label %panic.v53, label %ok.v53
panic.v53:
  call void @nova_panic(i32 1, i32 0, i32 300, i32 321)
  unreachable
ok.v53:
  store i32 %v51, ptr %p15
  ; hir 49 file 0 bytes 269..322 origin Source(AstNodeId(49))
  %v54 = load i32, ptr %p8
  %v55 = insertvalue %nova_struct_1 zeroinitializer, i32 %v54, 0
  %v56 = load i32, ptr %p15
  %v57 = insertvalue %nova_struct_1 %v55, i32 %v56, 1
  store %nova_struct_1 %v57, ptr %p16
  ; hir 50 file 0 bytes 262..322 origin Source(AstNodeId(50))
  %v58 = load %nova_struct_1, ptr %p16
  store %nova_struct_1 %v58, ptr %out
  ret void
}
define internal fastcc i32 @nova_fn_2(ptr readonly %arg0, ptr readonly %arg1) {
entry:
  %p0 = alloca %nova_struct_2
  %p1 = alloca %nova_struct_2
  %p2 = alloca i32
  %p3 = alloca i32
  %p4 = alloca i32
  %p5 = alloca i32
  %p6 = alloca i32
  %p7 = alloca i32
  %p8 = alloca i32
  %p9 = alloca i32
  %p10 = alloca i32
  %p11 = alloca i32
  %p12 = alloca i32
  %v59 = load %nova_struct_2, ptr %arg0
  store %nova_struct_2 %v59, ptr %p0
  %v60 = load %nova_struct_2, ptr %arg1
  store %nova_struct_2 %v60, ptr %p1
  br label %bb0
bb0:
  ; hir 59 file 0 bytes 378..381 origin Source(AstNodeId(59))
  %v61 = load %nova_struct_2, ptr %p0
  %v62 = extractvalue %nova_struct_2 %v61, 0
  store i32 %v62, ptr %p2
  ; hir 61 file 0 bytes 384..387 origin Source(AstNodeId(61))
  %v63 = load %nova_struct_2, ptr %p1
  %v64 = extractvalue %nova_struct_2 %v63, 0
  store i32 %v64, ptr %p3
  ; hir 62 file 0 bytes 378..387 origin Source(AstNodeId(62))
  %v65 = load i32, ptr %p2
  %v66 = load i32, ptr %p3
  %v67 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v65, i32 %v66)
  %v68 = extractvalue { i32, i1 } %v67, 0
  %v69 = extractvalue { i32, i1 } %v67, 1
  br i1 %v69, label %panic.v70, label %ok.v70
panic.v70:
  call void @nova_panic(i32 1, i32 0, i32 378, i32 387)
  unreachable
ok.v70:
  store i32 %v68, ptr %p4
  ; hir 64 file 0 bytes 390..393 origin Source(AstNodeId(64))
  %v71 = load %nova_struct_2, ptr %p0
  %v72 = extractvalue %nova_struct_2 %v71, 1
  store i32 %v72, ptr %p5
  ; hir 66 file 0 bytes 396..399 origin Source(AstNodeId(66))
  %v73 = load %nova_struct_2, ptr %p1
  %v74 = extractvalue %nova_struct_2 %v73, 1
  store i32 %v74, ptr %p6
  ; hir 67 file 0 bytes 390..399 origin Source(AstNodeId(67))
  %v75 = load i32, ptr %p5
  %v76 = load i32, ptr %p6
  %v77 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v75, i32 %v76)
  %v78 = extractvalue { i32, i1 } %v77, 0
  %v79 = extractvalue { i32, i1 } %v77, 1
  br i1 %v79, label %panic.v80, label %ok.v80
panic.v80:
  call void @nova_panic(i32 1, i32 0, i32 390, i32 399)
  unreachable
ok.v80:
  store i32 %v78, ptr %p7
  ; hir 68 file 0 bytes 378..399 origin Source(AstNodeId(68))
  %v81 = load i32, ptr %p4
  %v82 = load i32, ptr %p7
  %v83 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v81, i32 %v82)
  %v84 = extractvalue { i32, i1 } %v83, 0
  %v85 = extractvalue { i32, i1 } %v83, 1
  br i1 %v85, label %panic.v86, label %ok.v86
panic.v86:
  call void @nova_panic(i32 1, i32 0, i32 378, i32 399)
  unreachable
ok.v86:
  store i32 %v84, ptr %p8
  ; hir 70 file 0 bytes 402..405 origin Source(AstNodeId(70))
  %v87 = load %nova_struct_2, ptr %p0
  %v88 = extractvalue %nova_struct_2 %v87, 2
  store i32 %v88, ptr %p9
  ; hir 72 file 0 bytes 408..411 origin Source(AstNodeId(72))
  %v89 = load %nova_struct_2, ptr %p1
  %v90 = extractvalue %nova_struct_2 %v89, 2
  store i32 %v90, ptr %p10
  ; hir 73 file 0 bytes 402..411 origin Source(AstNodeId(73))
  %v91 = load i32, ptr %p9
  %v92 = load i32, ptr %p10
  %v93 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v91, i32 %v92)
  %v94 = extractvalue { i32, i1 } %v93, 0
  %v95 = extractvalue { i32, i1 } %v93, 1
  br i1 %v95, label %panic.v96, label %ok.v96
panic.v96:
  call void @nova_panic(i32 1, i32 0, i32 402, i32 411)
  unreachable
ok.v96:
  store i32 %v94, ptr %p11
  ; hir 74 file 0 bytes 378..411 origin Source(AstNodeId(74))
  %v97 = load i32, ptr %p8
  %v98 = load i32, ptr %p11
  %v99 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v97, i32 %v98)
  %v100 = extractvalue { i32, i1 } %v99, 0
  %v101 = extractvalue { i32, i1 } %v99, 1
  br i1 %v101, label %panic.v102, label %ok.v102
panic.v102:
  call void @nova_panic(i32 1, i32 0, i32 378, i32 411)
  unreachable
ok.v102:
  store i32 %v100, ptr %p12
  ; hir 75 file 0 bytes 371..411 origin Source(AstNodeId(75))
  %v103 = load i32, ptr %p12
  ret i32 %v103
}
define internal fastcc void @nova_fn_3() {
entry:
  %p0 = alloca %nova_struct_3
  %p1 = alloca %nova_struct_3
  %p2 = alloca %nova_struct_1
  %p3 = alloca %nova_struct_1
  %p4 = alloca %nova_struct_1
  %p5 = alloca i32
  %p6 = alloca i32
  %p7 = alloca %nova_struct_2
  %p8 = alloca %nova_struct_2
  %p9 = alloca i32
  %p10 = alloca i32
  %p11 = alloca i32
  %p12 = alloca i32
  %p13 = alloca %String
  store %String zeroinitializer, ptr %p13
  %p14 = alloca {}
  %call.0.0 = alloca %nova_struct_3
  %call.0.1 = alloca %nova_struct_1
  %call.1.0 = alloca %nova_struct_2
  %call.1.1 = alloca %nova_struct_2
  %parts.2.3 = alloca [6 x %String]
  %digits.0 = alloca [64 x i8]
  %digits.1 = alloca [64 x i8]
  %digits.2 = alloca [64 x i8]
  %part.2.3.0 = getelementptr [6 x %String], ptr %parts.2.3, i32 0, i32 0
  %part.2.3.1 = getelementptr [6 x %String], ptr %parts.2.3, i32 0, i32 1
  %part.2.3.2 = getelementptr [6 x %String], ptr %parts.2.3, i32 0, i32 2
  %part.2.3.3 = getelementptr [6 x %String], ptr %parts.2.3, i32 0, i32 3
  %part.2.3.4 = getelementptr [6 x %String], ptr %parts.2.3, i32 0, i32 4
  %part.2.3.5 = getelementptr [6 x %String], ptr %parts.2.3, i32 0, i32 5
  br label %bb0
bb0:
  ; hir 84 file 0 bytes 446..465 origin Source(AstNodeId(84))
  %v104 = insertvalue %nova_struct_3 zeroinitializer, i32 0, 0
  %v105 = insertvalue %nova_struct_3 %v104, i32 -1, 1
  %v106 = insertvalue %nova_struct_3 %v105, i32 1, 2
  %v107 = insertvalue %nova_struct_3 %v106, i32 0, 3
  store %nova_struct_3 %v107, ptr %p0
  ; hir 85 file 0 bytes 432..465 origin Source(AstNodeId(85))
  %v108 = load %nova_struct_3, ptr %p0
  store %nova_struct_3 %v108, ptr %p1
  ; hir 91 file 0 bytes 494..507 origin Source(AstNodeId(91))
  %v109 = insertvalue %nova_struct_1 zeroinitializer, i32 3, 0
  %v110 = insertvalue %nova_struct_1 %v109, i32 4, 1
  store %nova_struct_1 %v110, ptr %p2
  ; hir 92 file 0 bytes 478..508 origin Source(AstNodeId(92))
  %v111 = load %nova_struct_3, ptr %p1
  %v112 = load %nova_struct_1, ptr %p2
  store %nova_struct_3 %v111, ptr %call.0.0
  store %nova_struct_1 %v112, ptr %call.0.1
  call fastcc void @nova_fn_1(ptr %p3, ptr %call.0.0, ptr %call.0.1)
  br label %bb1
bb1:
  ; hir 93 file 0 bytes 470..508 origin Source(AstNodeId(93))
  %v113 = load %nova_struct_1, ptr %p3
  store %nova_struct_1 %v113, ptr %p4
  ; hir 97 file 0 bytes 541..544 origin Source(AstNodeId(97))
  %v114 = load %nova_struct_1, ptr %p4
  %v115 = extractvalue %nova_struct_1 %v114, 0
  store i32 %v115, ptr %p5
  ; hir 99 file 0 bytes 546..549 origin Source(AstNodeId(99))
  %v116 = load %nova_struct_1, ptr %p4
  %v117 = extractvalue %nova_struct_1 %v116, 1
  store i32 %v117, ptr %p6
  ; hir 101 file 0 bytes 533..553 origin Source(AstNodeId(101))
  %v118 = load i32, ptr %p5
  %v119 = insertvalue %nova_struct_2 zeroinitializer, i32 %v118, 0
  %v120 = load i32, ptr %p6
  %v121 = insertvalue %nova_struct_2 %v119, i32 %v120, 1
  %v122 = insertvalue %nova_struct_2 %v121, i32 2, 2
  store %nova_struct_2 %v122, ptr %p7
  ; hir 106 file 0 bytes 555..571 origin Source(AstNodeId(106))
  %v123 = insertvalue %nova_struct_2 zeroinitializer, i32 1, 0
  %v124 = insertvalue %nova_struct_2 %v123, i32 2, 1
  %v125 = insertvalue %nova_struct_2 %v124, i32 3, 2
  store %nova_struct_2 %v125, ptr %p8
  ; hir 107 file 0 bytes 529..572 origin Source(AstNodeId(107))
  %v126 = load %nova_struct_2, ptr %p7
  %v127 = load %nova_struct_2, ptr %p8
  store %nova_struct_2 %v126, ptr %call.1.0
  store %nova_struct_2 %v127, ptr %call.1.1
  %v128 = call fastcc i32 @nova_fn_2(ptr %call.1.0, ptr %call.1.1)
  store i32 %v128, ptr %p9
  br label %bb2
bb2:
  ; hir 108 file 0 bytes 513..572 origin Source(AstNodeId(108))
  %v129 = load i32, ptr %p9
  store i32 %v129, ptr %p10
  ; hir 112 file 0 bytes 597..600 origin Source(AstNodeId(112))
  %v130 = load %nova_struct_1, ptr %p4
  %v131 = extractvalue %nova_struct_1 %v130, 0
  store i32 %v131, ptr %p11
  ; hir 116 file 0 bytes 603..606 origin Source(AstNodeId(116))
  %v132 = load %nova_struct_1, ptr %p4
  %v133 = extractvalue %nova_struct_1 %v132, 1
  store i32 %v133, ptr %p12
  ; hir 121 file 0 bytes 585..625 origin Source(AstNodeId(121))
  %v134 = extractvalue %String { ptr @nova_str_0, i64 9, ptr null }, 2
  call void @nova_string_retain(ptr %v134)
  store %String { ptr @nova_str_0, i64 9, ptr null }, ptr %part.2.3.0
  %v135 = load i32, ptr %p11
  %v136 = sext i32 %v135 to i64
  call void @nova_format_padded(ptr %part.2.3.1, ptr %digits.0, i64 %v136, i32 1, i32 1)
  %v137 = extractvalue %String { ptr @nova_str_1, i64 1, ptr null }, 2
  call void @nova_string_retain(ptr %v137)
  store %String { ptr @nova_str_1, i64 1, ptr null }, ptr %part.2.3.2
  %v138 = load i32, ptr %p12
  %v139 = sext i32 %v138 to i64
  call void @nova_format_padded(ptr %part.2.3.3, ptr %digits.1, i64 %v139, i32 1, i32 1)
  %v140 = extractvalue %String { ptr @nova_str_2, i64 6, ptr null }, 2
  call void @nova_string_retain(ptr %v140)
  store %String { ptr @nova_str_2, i64 6, ptr null }, ptr %part.2.3.4
  %v141 = load i32, ptr %p10
  %v142 = sext i32 %v141 to i64
  call void @nova_format_padded(ptr %part.2.3.5, ptr %digits.2, i64 %v142, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p13)
  call void @nova_concat(ptr %p13, ptr %parts.2.3, i64 6, i32 0, i32 585, i32 625)
  ; hir 122 file 0 bytes 577..626 origin Source(AstNodeId(122))
  %v143 = load %String, ptr %p13
  %v144 = extractvalue %String %v143, 0
  %v145 = extractvalue %String %v143, 1
  call void @nova_output(ptr %v144, i64 %v145, i32 1, i32 0, i32 577, i32 626)
  store {} zeroinitializer, ptr %p14
  br label %bb3
bb3:
  ; hir 124 file 0 bytes 426..628 origin Source(AstNodeId(124))
  call void @nova_string_element_release(ptr %p13)
  store %String zeroinitializer, ptr %p13
  ; hir 126 file 0 bytes 414..628 origin Source(AstNodeId(125))
  ret void
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_3()
  ret void
}
@nova_str_0 = private unnamed_addr constant [9 x i8] c"\72\6F\74\61\74\65\64\3D\28", align 1
@nova_str_1 = private unnamed_addr constant [1 x i8] c"\2C", align 1
@nova_str_2 = private unnamed_addr constant [6 x i8] c"\29\20\64\6F\74\3D", align 1
