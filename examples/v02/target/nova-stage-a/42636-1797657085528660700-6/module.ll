; Nova Stage A / P03 / LLVM 21.1.8
source_filename = "nova-stage-a"
target triple = "x86_64-pc-windows-msvc"
%String = type { ptr, i64, ptr }
declare void @nova_runtime_abi_v2()
declare void @nova_string_retain(ptr)
declare void @nova_string_element_retain(ptr)
declare void @nova_string_element_release(ptr)
declare ptr @nova_class_new(i64, i64, ptr, i32, i32, i32)
declare void @nova_class_retain(ptr)
declare void @nova_class_release(ptr)
declare void @nova_output(ptr, i64, i32, i32, i32, i32)
%nova_struct_1 = type { ptr }
%nova_object_1 = type { i32 }
declare void @nova_panic(i32, i32, i32, i32) noreturn
declare void @nova_print(ptr, i64, i32, i32, i32)
declare void @nova_format_int(ptr, i32, i32, i32, i32)
declare void @nova_format_padded(ptr, ptr, i64, i32, i32)
declare void @nova_format_bool(ptr, i32)
declare void @nova_concat(ptr, ptr, i64, i32, i32, i32)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
define internal void @nova_retain_product_1(ptr %slot) {
entry:
  %object = load ptr, ptr %slot
  call void @nova_class_retain(ptr %object)
  ret void
}
define internal void @nova_release_product_1(ptr %slot) {
entry:
  %object = load ptr, ptr %slot
  call void @nova_class_release(ptr %object)
  ret void
}
define internal void @nova_class_finalize_1(ptr %object) {
entry:
  ret void
}
define internal fastcc void @nova_fn_2(ptr %out, i32 %arg0) {
entry:
  %p0 = alloca i32
  %p1 = alloca i32
  %p2 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p2
  %p3 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p3
  store i32 %arg0, ptr %p0
  br label %bb0
bb0:
  ; hir 7 file 0 bytes 83..105 origin Source(AstNodeId(7))
  %v0 = load i32, ptr %p0
  store i32 %v0, ptr %p1
  ; hir 8 file 0 bytes 73..111 origin Source(AstNodeId(8))
  %v1 = call ptr @nova_class_new(i64 ptrtoint (ptr getelementptr (%nova_object_1, ptr null, i64 1) to i64), i64 ptrtoint (ptr getelementptr ({ i8, %nova_object_1 }, ptr null, i32 0, i32 1) to i64), ptr @nova_class_finalize_1, i32 0, i32 73, i32 111)
  %v2 = load i32, ptr %p1
  %v3 = getelementptr %nova_object_1, ptr %v1, i32 0, i32 0
  store i32 %v2, ptr %v3
  %v4 = insertvalue %nova_struct_1 zeroinitializer, ptr %v1, 0
  call void @nova_release_product_1(ptr %p2)
  store %nova_struct_1 %v4, ptr %p2
  ; hir 8 file 0 bytes 73..111 origin Source(AstNodeId(8))
  %v5 = load %nova_struct_1, ptr %p2
  store %nova_struct_1 zeroinitializer, ptr %p2
  call void @nova_release_product_1(ptr %p3)
  store %nova_struct_1 %v5, ptr %p3
  ; hir 8 file 0 bytes 73..111 origin Source(AstNodeId(8))
  call void @nova_release_product_1(ptr %p2)
  store %nova_struct_1 zeroinitializer, ptr %p2
  ; hir 8 file 0 bytes 73..111 origin Source(AstNodeId(8))
  %v6 = load %nova_struct_1, ptr %p3
  store %nova_struct_1 %v6, ptr %out
  ret void
}
define internal fastcc void @nova_fn_3(ptr %arg0, i32 %arg1) {
entry:
  %p0 = getelementptr i8, ptr %arg0, i64 0
  %p1 = alloca i32
  %p2 = alloca i1
  %p3 = alloca i32
  %p4 = alloca i32
  store i32 %arg1, ptr %p1
  br label %bb0
bb0:
  ; hir 17 file 0 bytes 163..168 origin Source(AstNodeId(15))
  %v7 = load i32, ptr %p1
  %v8 = icmp sgt i32 %v7, 0
  store i1 %v8, ptr %p2
  ; hir 23 file 0 bytes 160..210 origin Source(AstNodeId(21))
  %v9 = load i1, ptr %p2
  br i1 %v9, label %bb1, label %bb2
bb1:
  ; hir 19 file 0 bytes 183..195 origin Source(AstNodeId(17))
  %v10 = load %nova_struct_1, ptr %p0
  %v11 = extractvalue %nova_struct_1 %v10, 0
  %v12 = getelementptr %nova_object_1, ptr %v11, i32 0, i32 0
  %v13 = load i32, ptr %v12
  store i32 %v13, ptr %p3
  ; hir 21 file 0 bytes 183..200 origin Source(AstNodeId(19))
  %v14 = load i32, ptr %p3
  %v15 = load i32, ptr %p1
  %v16 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %v14, i32 %v15)
  %v17 = extractvalue { i32, i1 } %v16, 0
  %v18 = extractvalue { i32, i1 } %v16, 1
  br i1 %v18, label %panic.v19, label %ok.v19
panic.v19:
  call void @nova_panic(i32 1, i32 0, i32 183, i32 200)
  unreachable
ok.v19:
  store i32 %v17, ptr %p4
  ; hir 21 file 0 bytes 183..200 origin Source(AstNodeId(19))
  %v20 = load i32, ptr %p4
  %v21 = load ptr, ptr %p0
  %v22 = getelementptr %nova_object_1, ptr %v21, i32 0, i32 0
  store i32 %v20, ptr %v22
  ; hir 23 file 0 bytes 160..210 origin Source(AstNodeId(21))
  br label %bb3
bb2:
  ; hir 23 file 0 bytes 160..210 origin Source(AstNodeId(21))
  br label %bb3
bb3:
  ; hir 26 file 0 bytes 116..216 origin Source(AstNodeId(23))
  ret void
}
define internal fastcc i32 @nova_fn_4(ptr readonly %arg0) {
entry:
  %p0 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p0
  %p1 = alloca i32
  %v23 = load %nova_struct_1, ptr %arg0
  %v24 = extractvalue %nova_struct_1 %v23, 0
  call void @nova_class_retain(ptr %v24)
  store %nova_struct_1 %v23, ptr %p0
  br label %bb0
bb0:
  ; hir 30 file 0 bytes 261..273 origin Source(AstNodeId(27))
  %v25 = load %nova_struct_1, ptr %p0
  %v26 = extractvalue %nova_struct_1 %v25, 0
  %v27 = getelementptr %nova_object_1, ptr %v26, i32 0, i32 0
  %v28 = load i32, ptr %v27
  store i32 %v28, ptr %p1
  ; hir 31 file 0 bytes 254..273 origin Source(AstNodeId(28))
  call void @nova_release_product_1(ptr %p0)
  store %nova_struct_1 zeroinitializer, ptr %p0
  ; hir 31 file 0 bytes 254..273 origin Source(AstNodeId(28))
  %v29 = load i32, ptr %p1
  ret i32 %v29
}
define internal fastcc void @nova_fn_1() {
entry:
  %p0 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p0
  %p1 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p1
  %p2 = alloca ptr
  %p3 = alloca i32
  %p4 = alloca {}
  %p5 = alloca ptr
  %p6 = alloca i32
  %p7 = alloca {}
  %p8 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p8
  %p9 = alloca %nova_struct_1
  store %nova_struct_1 zeroinitializer, ptr %p9
  %p10 = alloca i32
  %p11 = alloca %String
  store %String zeroinitializer, ptr %p11
  %p12 = alloca {}
  %call.3.0 = alloca %nova_struct_1
  %parts.4.2 = alloca [2 x %String]
  %digits.0 = alloca [64 x i8]
  %part.4.2.0 = getelementptr [2 x %String], ptr %parts.4.2, i32 0, i32 0
  %part.4.2.1 = getelementptr [2 x %String], ptr %parts.4.2, i32 0, i32 1
  br label %bb0
bb0:
  ; hir 37 file 0 bytes 314..326 origin Source(AstNodeId(34))
  call void @nova_release_product_1(ptr %p0)
  call fastcc void @nova_fn_2(ptr %p0, i32 100)
  br label %bb1
bb1:
  ; hir 38 file 0 bytes 300..326 origin Source(AstNodeId(35))
  %v30 = load %nova_struct_1, ptr %p0
  store %nova_struct_1 zeroinitializer, ptr %p0
  call void @nova_release_product_1(ptr %p1)
  store %nova_struct_1 %v30, ptr %p1
  ; hir 38 file 0 bytes 300..326 origin Source(AstNodeId(35))
  call void @nova_release_product_1(ptr %p0)
  store %nova_struct_1 zeroinitializer, ptr %p0
  ; hir 39 file 0 bytes 331..338 origin Source(AstNodeId(36))
  store ptr %p1, ptr %p2
  ; hir 41 file 0 bytes 347..349 origin Source(AstNodeId(38))
  store i32 25, ptr %p3
  ; hir 42 file 0 bytes 331..350 origin Source(AstNodeId(39))
  %v31 = load ptr, ptr %p2
  %v32 = load i32, ptr %p3
  call fastcc void @nova_fn_3(ptr %v31, i32 %v32)
  store {} zeroinitializer, ptr %p4
  br label %bb2
bb2:
  ; hir 44 file 0 bytes 355..362 origin Source(AstNodeId(41))
  store ptr %p1, ptr %p5
  ; hir 47 file 0 bytes 371..374 origin Source(AstNodeId(44))
  store i32 -50, ptr %p6
  ; hir 48 file 0 bytes 355..375 origin Source(AstNodeId(45))
  %v33 = load ptr, ptr %p5
  %v34 = load i32, ptr %p6
  call fastcc void @nova_fn_3(ptr %v33, i32 %v34)
  store {} zeroinitializer, ptr %p7
  br label %bb3
bb3:
  ; hir 52 file 0 bytes 399..406 origin Source(AstNodeId(49))
  %v35 = load %nova_struct_1, ptr %p1
  %v36 = extractvalue %nova_struct_1 %v35, 0
  call void @nova_class_retain(ptr %v36)
  call void @nova_release_product_1(ptr %p8)
  store %nova_struct_1 %v35, ptr %p8
  ; hir 52 file 0 bytes 399..406 origin Source(AstNodeId(49))
  %v37 = load %nova_struct_1, ptr %p8
  %v38 = extractvalue %nova_struct_1 %v37, 0
  call void @nova_class_retain(ptr %v38)
  call void @nova_release_product_1(ptr %p9)
  store %nova_struct_1 %v37, ptr %p9
  ; hir 54 file 0 bytes 399..413 origin Source(AstNodeId(51))
  %v39 = load %nova_struct_1, ptr %p9
  store %nova_struct_1 %v39, ptr %call.3.0
  %v40 = call fastcc i32 @nova_fn_4(ptr %call.3.0)
  store i32 %v40, ptr %p10
  br label %bb4
bb4:
  ; hir 54 file 0 bytes 399..413 origin Source(AstNodeId(51))
  call void @nova_release_product_1(ptr %p9)
  store %nova_struct_1 zeroinitializer, ptr %p9
  ; hir 54 file 0 bytes 399..413 origin Source(AstNodeId(51))
  call void @nova_release_product_1(ptr %p8)
  store %nova_struct_1 zeroinitializer, ptr %p8
  ; hir 56 file 0 bytes 388..415 origin Source(AstNodeId(53))
  %v41 = extractvalue %String { ptr @nova_str_0, i64 8, ptr null }, 2
  call void @nova_string_retain(ptr %v41)
  store %String { ptr @nova_str_0, i64 8, ptr null }, ptr %part.4.2.0
  %v42 = load i32, ptr %p10
  %v43 = sext i32 %v42 to i64
  call void @nova_format_padded(ptr %part.4.2.1, ptr %digits.0, i64 %v43, i32 1, i32 1)
  call void @nova_string_element_release(ptr %p11)
  call void @nova_concat(ptr %p11, ptr %parts.4.2, i64 2, i32 0, i32 388, i32 415)
  ; hir 57 file 0 bytes 380..416 origin Source(AstNodeId(54))
  %v44 = load %String, ptr %p11
  %v45 = extractvalue %String %v44, 0
  %v46 = extractvalue %String %v44, 1
  call void @nova_output(ptr %v45, i64 %v46, i32 1, i32 0, i32 380, i32 416)
  store {} zeroinitializer, ptr %p12
  br label %bb5
bb5:
  ; hir 59 file 0 bytes 294..418 origin Source(AstNodeId(56))
  call void @nova_string_element_release(ptr %p11)
  store %String zeroinitializer, ptr %p11
  ; hir 59 file 0 bytes 294..418 origin Source(AstNodeId(56))
  call void @nova_release_product_1(ptr %p1)
  store %nova_struct_1 zeroinitializer, ptr %p1
  ; hir 61 file 0 bytes 282..418 origin Source(AstNodeId(57))
  ret void
}
define void @nova_stage_a_entry() {
entry:
  call void @nova_runtime_abi_v2()
  call fastcc void @nova_fn_1()
  ret void
}
@nova_str_0 = private unnamed_addr constant [8 x i8] c"\62\61\6C\61\6E\63\65\3D", align 1
