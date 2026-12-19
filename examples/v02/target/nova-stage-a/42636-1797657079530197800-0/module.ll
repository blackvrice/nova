; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
%nova_enum_9 = type { i32, [1 x i32] }
%nova_variant_9_0 = type { i32 }
%nova_variant_9_1 = type {  }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
define internal fastcc void @nova_fn_1(ptr %out, i32 %arg0, i32 %arg1) {
entry:
  %enum.tmp.9 = alloca %nova_enum_9
  %p0 = alloca i32
  %p1 = alloca i32
  %p2 = alloca i1
  %p3 = alloca i32
  %p4 = alloca %nova_enum_9
  store i32 %arg0, ptr %p0
  store i32 %arg1, ptr %p1
  br label %bb0
bb0:
  ; hir 8 file 0 bytes 60..66 origin Source(AstNodeId(8))
  %v0 = load i32, ptr %p1
  %v1 = icmp eq i32 %v0, 0
  store i1 %v1, ptr %p2
  ; hir 12 file 0 bytes 57..94 origin Source(AstNodeId(12))
  %v2 = load i1, ptr %p2
  br i1 %v2, label %bb1, label %bb2
bb1:
  ; hir 10 file 0 bytes 77..88 origin Source(AstNodeId(10))
  %v3 = insertvalue %nova_enum_9 zeroinitializer, i32 1, 0
  store %nova_enum_9 %v3, ptr %out
  ret void
bb2:
  ; hir 12 file 0 bytes 57..94 origin Source(AstNodeId(12))
  br label %bb3
bb3:
  ; hir 16 file 0 bytes 119..124 origin Source(AstNodeId(16))
  %v4 = load i32, ptr %p0
  %v5 = load i32, ptr %p1
  %v6 = icmp eq i32 %v5, 0
  br i1 %v6, label %panic.v7, label %ok.v7
panic.v7:
  call void @nova_panic(i32 2, i32 0, i32 119, i32 124)
  unreachable
ok.v7:
  %v8 = icmp eq i32 %v4, -2147483648
  %v9 = icmp eq i32 %v5, -1
  %v10 = and i1 %v8, %v9
  br i1 %v10, label %panic.v11, label %ok.v11
panic.v11:
  call void @nova_panic(i32 1, i32 0, i32 119, i32 124)
  unreachable
ok.v11:
  %v12 = sdiv i32 %v4, %v5
  store i32 %v12, ptr %p3
  ; hir 17 file 0 bytes 106..125 origin Source(AstNodeId(17))
  %v13 = load i32, ptr %p3
  store %nova_enum_9 zeroinitializer, ptr %enum.tmp.9
  %v14 = getelementptr %nova_enum_9, ptr %enum.tmp.9, i32 0, i32 0
  store i32 0, ptr %v14
  %v15 = getelementptr %nova_enum_9, ptr %enum.tmp.9, i32 0, i32 1
  %v16 = getelementptr %nova_variant_9_0, ptr %v15, i32 0, i32 0
  store i32 %v13, ptr %v16
  %v17 = load %nova_enum_9, ptr %enum.tmp.9
  store %nova_enum_9 %v17, ptr %p4
  ; hir 18 file 0 bytes 99..125 origin Source(AstNodeId(18))
  %v18 = load %nova_enum_9, ptr %p4
  store %nova_enum_9 %v18, ptr %out
  ret void
}
define internal fastcc void @nova_fn_2() {
entry:
  %enum.tmp.9 = alloca %nova_enum_9
  %p0 = alloca i32
  %p1 = alloca i32
  %p2 = alloca i32
  %p3 = alloca i32
  %p4 = alloca %nova_enum_9
  %p5 = alloca %nova_enum_9
  %p6 = alloca i32
  %p7 = alloca i32
  %p8 = alloca %String
  store %String zeroinitializer, ptr %p8
  %p9 = alloca {}
  %p10 = alloca %nova_enum_9
  %p11 = alloca %nova_enum_9
  %p12 = alloca {}
  %p13 = alloca i32
  %p14 = alloca %String
  store %String zeroinitializer, ptr %p14
  %p15 = alloca {}
  %parts.2.1 = alloca [4 x %String]
  %digits.0 = alloca [64 x i8]
  %digits.1 = alloca [64 x i8]
  %part.2.1.0 = getelementptr [4 x %String], ptr %parts.2.1, i32 0, i32 0
  %part.2.1.1 = getelementptr [4 x %String], ptr %parts.2.1, i32 0, i32 1
  %part.2.1.2 = getelementptr [4 x %String], ptr %parts.2.1, i32 0, i32 2
  %part.2.1.3 = getelementptr [4 x %String], ptr %parts.2.1, i32 0, i32 3
  %parts.9.1 = alloca [1 x %String]
  %part.9.1.0 = getelementptr [1 x %String], ptr %parts.9.1, i32 0, i32 0
  br label %bb0
bb0:
  ; hir 23 file 0 bytes 157..163 origin Source(AstNodeId(23))
  %v19 = icmp slt i32 2, 0
  br i1 %v19, label %panic.v20, label %ok.v20
panic.v20:
  call void @nova_panic(i32 10, i32 0, i32 157, i32 163)
  unreachable
ok.v20:
  br label %v21.start
  v21.start:
  br label %v21.loop
  v21.loop:
  %v21.n = phi i32 [ 2, %v21.start ], [ %v21.n.next, %v21.latch ]
  %v21.base = phi i32 [ 3, %v21.start ], [ %v30, %v21.latch ]
  %v21.acc = phi i32 [ 1, %v21.start ], [ %v25, %v21.latch ]
  %v22 = trunc i32 %v21.n to i1
  %v23 = select i1 %v22, i32 %v21.base, i32 1
  %v24 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v21.acc, i32 %v23)
  %v25 = extractvalue { i32, i1 } %v24, 0
  %v26 = extractvalue { i32, i1 } %v24, 1
  br i1 %v26, label %panic.v27, label %ok.v27
panic.v27:
  call void @nova_panic(i32 1, i32 0, i32 157, i32 163)
  unreachable
ok.v27:
  %v21.n.next = lshr i32 %v21.n, 1
  %v28 = icmp eq i32 %v21.n.next, 0
  br i1 %v28, label %v21.exit, label %v21.square
  v21.square:
  %v29 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v21.base, i32 %v21.base)
  %v30 = extractvalue { i32, i1 } %v29, 0
  %v31 = extractvalue { i32, i1 } %v29, 1
  br i1 %v31, label %panic.v32, label %ok.v32
panic.v32:
  call void @nova_panic(i32 1, i32 0, i32 157, i32 163)
  unreachable
ok.v32:
  br label %v21.latch
  v21.latch:
  br label %v21.loop
  v21.exit:
  store i32 %v25, ptr %p0
  ; hir 26 file 0 bytes 166..172 origin Source(AstNodeId(26))
  %v33 = icmp slt i32 2, 0
  br i1 %v33, label %panic.v34, label %ok.v34
panic.v34:
  call void @nova_panic(i32 10, i32 0, i32 166, i32 172)
  unreachable
ok.v34:
  br label %v35.start
  v35.start:
  br label %v35.loop
  v35.loop:
  %v35.n = phi i32 [ 2, %v35.start ], [ %v35.n.next, %v35.latch ]
  %v35.base = phi i32 [ 4, %v35.start ], [ %v44, %v35.latch ]
  %v35.acc = phi i32 [ 1, %v35.start ], [ %v39, %v35.latch ]
  %v36 = trunc i32 %v35.n to i1
  %v37 = select i1 %v36, i32 %v35.base, i32 1
  %v38 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v35.acc, i32 %v37)
  %v39 = extractvalue { i32, i1 } %v38, 0
  %v40 = extractvalue { i32, i1 } %v38, 1
  br i1 %v40, label %panic.v41, label %ok.v41
panic.v41:
  call void @nova_panic(i32 1, i32 0, i32 166, i32 172)
  unreachable
ok.v41:
  %v35.n.next = lshr i32 %v35.n, 1
  %v42 = icmp eq i32 %v35.n.next, 0
  br i1 %v42, label %v35.exit, label %v35.square
  v35.square:
  %v43 = call { i32, i1 } @llvm.smul.with.overflow.i32(i32 %v35.base, i32 %v35.base)
  %v44 = extractvalue { i32, i1 } %v43, 0
  %v45 = extractvalue { i32, i1 } %v43, 1
  br i1 %v45, label %panic.v46, label %ok.v46
panic.v46:
  call void @nova_panic(i32 1, i32 0, i32 166, i32 172)
  unreachable
ok.v46:
  br label %v35.latch
  v35.latch:
  br label %v35.loop
  v35.exit:
  store i32 %v39, ptr %p1
  ; hir 27 file 0 bytes 157..172 origin Source(AstNodeId(27))
  %v47 = load i32, ptr %p0
  %v48 = load i32, ptr %p1
  %v49 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v47, i32 %v48)
  %v50 = extractvalue { i32, i1 } %v49, 0
  %v51 = extractvalue { i32, i1 } %v49, 1
  br i1 %v51, label %panic.v52, label %ok.v52
panic.v52:
  call void @nova_panic(i32 1, i32 0, i32 157, i32 172)
  unreachable
ok.v52:
  store i32 %v50, ptr %p2
  ; hir 28 file 0 bytes 146..172 origin Source(AstNodeId(28))
  %v53 = load i32, ptr %p2
  store i32 %v53, ptr %p3
  ; hir 32 file 0 bytes 189..206 origin Source(AstNodeId(32))
  %v54 = load i32, ptr %p3
  call fastcc void @nova_fn_1(ptr %p4, i32 %v54, i32 5)
  br label %bb1
bb1:
  ; hir 32 file 0 bytes 189..206 origin Source(AstNodeId(32))
  %v55 = load %nova_enum_9, ptr %p4
  store %nova_enum_9 %v55, ptr %p5
  ; hir 34 file 0 bytes 189..211 origin Source(AstNodeId(34))
  %v56 = load %nova_enum_9, ptr %p5
  %v57 = extractvalue %nova_enum_9 %v56, 0
  switch i32 %v57, label %match.invalid.1 [
    i32 0, label %bb4
    i32 1, label %bb3
  ]
match.invalid.1:
  unreachable
bb2:
  ; hir 35 file 0 bytes 177..211 origin Source(AstNodeId(35))
  %v58 = load i32, ptr %p6
  store i32 %v58, ptr %p7
  ; hir 43 file 0 bytes 224..255 origin Source(AstNodeId(43))
  %v59 = extractvalue %String { ptr @nova_str_0, i64 5, ptr null }, 2
  call void @nova_string_retain(ptr %v59)
  store %String { ptr @nova_str_0, i64 5, ptr null }, ptr %part.2.1.0
  %v60 = load i32, ptr %p3
  %v61 = sext i32 %v60 to i64
  call void @nova_format_padded(ptr %part.2.1.1, ptr %digits.0, i64 %v61, i32 1, i32 1)
  %v62 = extractvalue %String { ptr @nova_str_1, i64 7, ptr null }, 2
  call void @nova_string_retain(ptr %v62)
  store %String { ptr @nova_str_1, i64 7, ptr null }, ptr %part.2.1.2
  %v63 = load i32, ptr %p7
  %v64 = sext i32 %v63 to i64
  call void @nova_format_padded(ptr %part.2.1.3, ptr %digits.1, i64 %v64, i32 1, i32 2)
  call void @nova_string_element_release(ptr %p8)
  call void @nova_concat(ptr %p8, ptr %parts.2.1, i64 4, i32 0, i32 224, i32 255)
  ; hir 44 file 0 bytes 216..256 origin Source(AstNodeId(44))
  %v65 = load %String, ptr %p8
  %v66 = extractvalue %String %v65, 0
  %v67 = extractvalue %String %v65, 1
  call void @nova_output(ptr %v66, i64 %v67, i32 1, i32 0, i32 216, i32 256)
  store {} zeroinitializer, ptr %p9
  br label %bb5
bb3:
  ; hir 33 file 0 bytes 210..211 origin Source(AstNodeId(33))
  store i32 0, ptr %p6
  ; hir 33 file 0 bytes 210..211 origin Source(AstNodeId(33))
  br label %bb2
bb4:
  ; hir 34 file 0 bytes 189..211 origin Source(AstNodeId(34))
  %v68 = load %nova_enum_9, ptr %p5
  store %nova_enum_9 %v68, ptr %enum.tmp.9
  %v69 = getelementptr %nova_enum_9, ptr %enum.tmp.9, i32 0, i32 1
  %v70 = getelementptr %nova_variant_9_0, ptr %v69, i32 0, i32 0
  %v71 = load i32, ptr %v70
  store i32 %v71, ptr %p6
  ; hir 34 file 0 bytes 189..211 origin Source(AstNodeId(34))
  br label %bb2
bb5:
  ; hir 49 file 0 bytes 267..284 origin Source(AstNodeId(49))
  %v72 = load i32, ptr %p3
  call fastcc void @nova_fn_1(ptr %p10, i32 %v72, i32 0)
  br label %bb6
bb6:
  ; hir 49 file 0 bytes 267..284 origin Source(AstNodeId(49))
  %v73 = load %nova_enum_9, ptr %p10
  store %nova_enum_9 %v73, ptr %p11
  ; hir 65 file 0 bytes 261..422 origin Source(AstNodeId(65))
  %v74 = load %nova_enum_9, ptr %p11
  %v75 = extractvalue %nova_enum_9 %v74, 0
  switch i32 %v75, label %match.invalid.6 [
    i32 0, label %bb9
    i32 1, label %bb8
  ]
match.invalid.6:
  unreachable
bb7:
  ; hir 66 file 0 bytes 140..424 origin Source(AstNodeId(66))
  call void @nova_string_element_release(ptr %p8)
  store %String zeroinitializer, ptr %p8
  ; hir 68 file 0 bytes 128..424 origin Source(AstNodeId(67))
  ret void
bb8:
  ; hir 53 file 0 bytes 317..344 origin Source(AstNodeId(53))
  %v76 = extractvalue %String { ptr @nova_str_2, i64 16, ptr null }, 0
  %v77 = extractvalue %String { ptr @nova_str_2, i64 16, ptr null }, 1
  call void @nova_output(ptr %v76, i64 %v77, i32 1, i32 0, i32 317, i32 344)
  store {} zeroinitializer, ptr %p12
  br label %bb10
bb9:
  ; hir 57 file 0 bytes 376..377 origin Source(AstNodeId(57))
  %v78 = load %nova_enum_9, ptr %p11
  store %nova_enum_9 %v78, ptr %enum.tmp.9
  %v79 = getelementptr %nova_enum_9, ptr %enum.tmp.9, i32 0, i32 1
  %v80 = getelementptr %nova_variant_9_0, ptr %v79, i32 0, i32 0
  %v81 = load i32, ptr %v80
  store i32 %v81, ptr %p13
  ; hir 61 file 0 bytes 396..406 origin Source(AstNodeId(61))
  %v82 = load i32, ptr %p13
  call void @nova_format_int(ptr %part.9.1.0, i32 %v82, i32 0, i32 396, i32 406)
  call void @nova_string_element_release(ptr %p14)
  call void @nova_concat(ptr %p14, ptr %parts.9.1, i64 1, i32 0, i32 396, i32 406)
  ; hir 61 file 0 bytes 396..406 origin Source(AstNodeId(61))
  %v83 = load %String, ptr %p14
  %v84 = extractvalue %String %v83, 0
  %v85 = extractvalue %String %v83, 1
  call void @nova_output(ptr %v84, i64 %v85, i32 1, i32 0, i32 396, i32 406)
  store {} zeroinitializer, ptr %p15
  br label %bb11
bb10:
  ; hir 56 file 0 bytes 295..354 origin Source(AstNodeId(56))
  br label %bb7
bb11:
  ; hir 63 file 0 bytes 382..416 origin Source(AstNodeId(63))
  call void @nova_string_element_release(ptr %p14)
  store %String zeroinitializer, ptr %p14
  ; hir 64 file 0 bytes 363..416 origin Source(AstNodeId(64))
  br label %bb7
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_2()
  ret void
}
@nova_str_0 = private unnamed_addr constant [5 x i8] c"\61\72\65\61\3D", align 1
@nova_str_1 = private unnamed_addr constant [7 x i8] c"\20\73\68\61\72\65\3D", align 1
@nova_str_2 = private unnamed_addr constant [16 x i8] c"\64\69\76\69\73\69\6F\6E\20\62\79\20\7A\65\72\6F", align 1
