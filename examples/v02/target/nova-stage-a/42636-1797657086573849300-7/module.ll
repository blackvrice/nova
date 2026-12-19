; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
%nova_struct_2 = type { i32, i32 }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
define internal fastcc i32 @nova_fn_3(ptr readonly %arg0) {
entry:
  %p0 = alloca %nova_struct_2
  %p1 = alloca i32
  %p2 = alloca i32
  %p3 = alloca i32
  %p4 = alloca i32
  %v0 = load %nova_struct_2, ptr %arg0
  store %nova_struct_2 %v0, ptr %p0
  br label %bb0
bb0:
  ; hir 13 file 0 bytes 176..185 origin Source(AstNodeId(13))
  %v1 = load %nova_struct_2, ptr %p0
  %v2 = extractvalue %nova_struct_2 %v1, 0
  store i32 %v2, ptr %p1
  ; hir 15 file 0 bytes 176..189 origin Source(AstNodeId(15))
  %v3 = load i32, ptr %p1
  %v4 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v3, i32 3)
  %v5 = extractvalue { i32, i1 } %v4, 0
  %v6 = extractvalue { i32, i1 } %v4, 1
  br i1 %v6, label %panic.v7, label %ok.v7
panic.v7:
  call void @nova_panic(i32 1, i32 0, i32 176, i32 189)
  unreachable
ok.v7:
  store i32 %v5, ptr %p2
  ; hir 17 file 0 bytes 192..202 origin Source(AstNodeId(17))
  %v8 = load %nova_struct_2, ptr %p0
  %v9 = extractvalue %nova_struct_2 %v8, 1
  store i32 %v9, ptr %p3
  ; hir 18 file 0 bytes 176..202 origin Source(AstNodeId(18))
  %v10 = load i32, ptr %p2
  %v11 = load i32, ptr %p3
  %v12 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v10, i32 %v11)
  %v13 = extractvalue { i32, i1 } %v12, 0
  %v14 = extractvalue { i32, i1 } %v12, 1
  br i1 %v14, label %panic.v15, label %ok.v15
panic.v15:
  call void @nova_panic(i32 1, i32 0, i32 176, i32 202)
  unreachable
ok.v15:
  store i32 %v13, ptr %p4
  ; hir 19 file 0 bytes 169..202 origin Source(AstNodeId(19))
  %v16 = load i32, ptr %p4
  ret i32 %v16
}
define internal fastcc void @nova_fn_1() {
entry:
  %p0 = alloca %nova_struct_2
  %p1 = alloca %nova_struct_2
  %p2 = alloca %nova_struct_2
  %p3 = alloca %nova_struct_2
  %p4 = alloca i1
  %p5 = alloca %String
  store %String zeroinitializer, ptr %p5
  %p6 = alloca %String
  store %String zeroinitializer, ptr %p6
  %p7 = alloca %nova_struct_2
  %p8 = alloca i32
  %p9 = alloca %nova_struct_2
  %p10 = alloca i32
  %p11 = alloca %String
  store %String zeroinitializer, ptr %p11
  %p12 = alloca {}
  %call.0.0 = alloca %nova_struct_2
  %call.0.1 = alloca %nova_struct_2
  %call.4.0 = alloca %nova_struct_2
  %call.5.0 = alloca %nova_struct_2
  %parts.6.0 = alloca [5 x %String]
  %digits.0 = alloca [64 x i8]
  %digits.1 = alloca [64 x i8]
  %part.6.0.0 = getelementptr [5 x %String], ptr %parts.6.0, i32 0, i32 0
  %part.6.0.1 = getelementptr [5 x %String], ptr %parts.6.0, i32 0, i32 1
  %part.6.0.2 = getelementptr [5 x %String], ptr %parts.6.0, i32 0, i32 2
  %part.6.0.3 = getelementptr [5 x %String], ptr %parts.6.0, i32 0, i32 3
  %part.6.0.4 = getelementptr [5 x %String], ptr %parts.6.0, i32 0, i32 4
  br label %bb0
bb0:
  ; hir 45 file 0 bytes 350..359 origin Source(AstNodeId(45))
  %v17 = insertvalue %nova_struct_2 zeroinitializer, i32 3, 0
  %v18 = insertvalue %nova_struct_2 %v17, i32 0, 1
  store %nova_struct_2 %v18, ptr %p0
  ; hir 46 file 0 bytes 339..359 origin Source(AstNodeId(46))
  %v19 = load %nova_struct_2, ptr %p0
  store %nova_struct_2 %v19, ptr %p1
  ; hir 50 file 0 bytes 375..384 origin Source(AstNodeId(50))
  %v20 = insertvalue %nova_struct_2 zeroinitializer, i32 2, 0
  %v21 = insertvalue %nova_struct_2 %v20, i32 2, 1
  store %nova_struct_2 %v21, ptr %p2
  ; hir 51 file 0 bytes 364..384 origin Source(AstNodeId(51))
  %v22 = load %nova_struct_2, ptr %p2
  store %nova_struct_2 %v22, ptr %p3
  ; hir 55 file 0 bytes 402..418 origin Source(AstNodeId(55))
  %v23 = load %nova_struct_2, ptr %p1
  %v24 = load %nova_struct_2, ptr %p3
  store %nova_struct_2 %v23, ptr %call.0.0
  store %nova_struct_2 %v24, ptr %call.0.1
  %v25 = call fastcc i1 @nova_fn_2(ptr %call.0.0, ptr %call.0.1)
  store i1 %v25, ptr %p4
  br label %bb1
bb1:
  ; hir 58 file 0 bytes 402..436 origin Source(AstNodeId(58))
  %v26 = load i1, ptr %p4
  br i1 %v26, label %bb2, label %bb3
bb2:
  ; hir 56 file 0 bytes 421..427 origin Source(AstNodeId(56))
  %v27 = extractvalue %String { ptr @nova_str_0, i64 4, ptr null }, 2
  call void @nova_string_retain(ptr %v27)
  call void @nova_string_element_release(ptr %p5)
  store %String { ptr @nova_str_0, i64 4, ptr null }, ptr %p5
  ; hir 56 file 0 bytes 421..427 origin Source(AstNodeId(56))
  br label %bb4
bb3:
  ; hir 57 file 0 bytes 430..436 origin Source(AstNodeId(57))
  %v28 = extractvalue %String { ptr @nova_str_1, i64 4, ptr null }, 2
  call void @nova_string_retain(ptr %v28)
  call void @nova_string_element_release(ptr %p5)
  store %String { ptr @nova_str_1, i64 4, ptr null }, ptr %p5
  ; hir 57 file 0 bytes 430..436 origin Source(AstNodeId(57))
  br label %bb4
bb4:
  ; hir 59 file 0 bytes 389..436 origin Source(AstNodeId(59))
  %v29 = load %String, ptr %p5
  %v30 = extractvalue %String %v29, 2
  call void @nova_string_retain(ptr %v30)
  call void @nova_string_element_release(ptr %p6)
  store %String %v29, ptr %p6
  ; hir 64 file 0 bytes 461..465 origin Source(AstNodeId(64))
  %v31 = load %nova_struct_2, ptr %p1
  store %nova_struct_2 %v31, ptr %p7
  ; hir 66 file 0 bytes 461..473 origin Source(AstNodeId(66))
  %v32 = load %nova_struct_2, ptr %p7
  store %nova_struct_2 %v32, ptr %call.4.0
  %v33 = call fastcc i32 @nova_fn_3(ptr %call.4.0)
  store i32 %v33, ptr %p8
  br label %bb5
bb5:
  ; hir 69 file 0 bytes 476..480 origin Source(AstNodeId(69))
  %v34 = load %nova_struct_2, ptr %p3
  store %nova_struct_2 %v34, ptr %p9
  ; hir 71 file 0 bytes 476..488 origin Source(AstNodeId(71))
  %v35 = load %nova_struct_2, ptr %p9
  store %nova_struct_2 %v35, ptr %call.5.0
  %v36 = call fastcc i32 @nova_fn_3(ptr %call.5.0)
  store i32 %v36, ptr %p10
  br label %bb6
bb6:
  ; hir 73 file 0 bytes 449..490 origin Source(AstNodeId(73))
  %v37 = load %String, ptr %p6
  %v38 = extractvalue %String %v37, 2
  call void @nova_string_retain(ptr %v38)
  store %String %v37, ptr %part.6.0.0
  %v39 = extractvalue %String { ptr @nova_str_2, i64 1, ptr null }, 2
  call void @nova_string_retain(ptr %v39)
  store %String { ptr @nova_str_2, i64 1, ptr null }, ptr %part.6.0.1
  %v40 = load i32, ptr %p8
  %v41 = sext i32 %v40 to i64
  call void @nova_format_padded(ptr %part.6.0.2, ptr %digits.0, i64 %v41, i32 1, i32 1)
  %v42 = extractvalue %String { ptr @nova_str_3, i64 1, ptr null }, 2
  call void @nova_string_retain(ptr %v42)
  store %String { ptr @nova_str_3, i64 1, ptr null }, ptr %part.6.0.3
  %v43 = load i32, ptr %p10
  %v44 = sext i32 %v43 to i64
  call void @nova_format_padded(ptr %part.6.0.4, ptr %digits.1, i64 %v44, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p11)
  call void @nova_concat(ptr %p11, ptr %parts.6.0, i64 5, i32 0, i32 449, i32 490)
  ; hir 74 file 0 bytes 441..491 origin Source(AstNodeId(74))
  %v45 = load %String, ptr %p11
  %v46 = extractvalue %String %v45, 0
  %v47 = extractvalue %String %v45, 1
  call void @nova_output(ptr %v46, i64 %v47, i32 1, i32 0, i32 441, i32 491)
  store {} zeroinitializer, ptr %p12
  br label %bb7
bb7:
  ; hir 76 file 0 bytes 333..493 origin Source(AstNodeId(76))
  call void @nova_string_element_release(ptr %p11)
  store %String zeroinitializer, ptr %p11
  ; hir 76 file 0 bytes 333..493 origin Source(AstNodeId(76))
  call void @nova_string_element_release(ptr %p6)
  store %String zeroinitializer, ptr %p6
  ; hir 76 file 0 bytes 333..493 origin Source(AstNodeId(76))
  call void @nova_string_element_release(ptr %p5)
  store %String zeroinitializer, ptr %p5
  ; hir 78 file 0 bytes 321..493 origin Source(AstNodeId(77))
  ret void
}
define internal fastcc i1 @nova_fn_2(ptr readonly %arg0, ptr readonly %arg1) {
entry:
  %p0 = alloca %nova_struct_2
  %p1 = alloca %nova_struct_2
  %p2 = alloca %nova_struct_2
  %p3 = alloca i32
  %p4 = alloca %nova_struct_2
  %p5 = alloca i32
  %p6 = alloca i1
  %call.0.0 = alloca %nova_struct_2
  %call.1.0 = alloca %nova_struct_2
  %v48 = load %nova_struct_2, ptr %arg0
  store %nova_struct_2 %v48, ptr %p0
  %v49 = load %nova_struct_2, ptr %arg1
  store %nova_struct_2 %v49, ptr %p1
  br label %bb0
bb0:
  ; hir 85 file 0 bytes 290..294 origin Source(AstNodeId(32))
  %v50 = load %nova_struct_2, ptr %p0
  store %nova_struct_2 %v50, ptr %p2
  ; hir 87 file 0 bytes 290..302 origin Source(AstNodeId(34))
  %v51 = load %nova_struct_2, ptr %p2
  store %nova_struct_2 %v51, ptr %call.0.0
  %v52 = call fastcc i32 @nova_fn_3(ptr %call.0.0)
  store i32 %v52, ptr %p3
  br label %bb1
bb1:
  ; hir 88 file 0 bytes 305..310 origin Source(AstNodeId(35))
  %v53 = load %nova_struct_2, ptr %p1
  store %nova_struct_2 %v53, ptr %p4
  ; hir 90 file 0 bytes 305..318 origin Source(AstNodeId(37))
  %v54 = load %nova_struct_2, ptr %p4
  store %nova_struct_2 %v54, ptr %call.1.0
  %v55 = call fastcc i32 @nova_fn_3(ptr %call.1.0)
  store i32 %v55, ptr %p5
  br label %bb2
bb2:
  ; hir 91 file 0 bytes 290..318 origin Source(AstNodeId(38))
  %v56 = load i32, ptr %p3
  %v57 = load i32, ptr %p5
  %v58 = icmp sgt i32 %v56, %v57
  store i1 %v58, ptr %p6
  ; hir 92 file 0 bytes 283..318 origin Source(AstNodeId(39))
  %v59 = load i1, ptr %p6
  ret i1 %v59
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_1()
  ret void
}
@nova_str_0 = private unnamed_addr constant [4 x i8] c"\68\6F\6D\65", align 1
@nova_str_1 = private unnamed_addr constant [4 x i8] c"\61\77\61\79", align 1
@nova_str_2 = private unnamed_addr constant [1 x i8] c"\20", align 1
@nova_str_3 = private unnamed_addr constant [1 x i8] c"\2D", align 1
