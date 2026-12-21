//! Opt-in real LLVM/MSVC Native evidence. Run with NOVA_CLANG and --ignored.
#![cfg(all(target_os = "windows", target_arch = "x86_64"))]
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn module_program(main: &str, lib: &str, profile: &str) -> std::process::Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-module-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::create_dir(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/main.nova"), main).unwrap();
    std::fs::write(root.join("lib.nova"), lib).unwrap();
    Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("run")
        .arg(root.join("bin/main.nova"))
        .arg("--source-root")
        .arg(&root)
        .args(["--profile", profile])
        .current_dir(root)
        .output()
        .unwrap()
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn manifest_test_runs_fixtures_with_separate_streams_exit_codes_and_deadlines() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-test-suite")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&root).unwrap();
    let mut manifest =
        "schema-version = 1\n[package]\nname = \"suite\"\nversion = \"0.1.0\"\nedition = \"0.1\"\n"
            .to_owned();
    for (name, source) in [
        ("timeout", "func main() { while true {} }"),
        ("first", "func main() { print(\"안녕\") }"),
        ("second", "func main() { print(\"second\") }"),
    ] {
        std::fs::write(root.join(format!("{name}.nova")), source).unwrap();
        manifest.push_str(&format!(
            "[[target]]\nname = \"{name}\"\nkind = \"test\"\npath = \"{name}.nova\"\n"
        ));
    }
    std::fs::write(root.join("nova.toml"), manifest).unwrap();
    std::fs::write(root.join("first.stdout.txt"), "안녕\n").unwrap();
    std::fs::write(root.join("first.exit.txt"), "0\n").unwrap();
    std::fs::write(root.join("second.stdout.txt"), "second\n").unwrap();
    let test = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .arg("test")
            .args(args)
            .output()
            .unwrap()
    };
    let suite = test(&[
        "--manifest-path",
        "nova.toml",
        "--timeout-ms",
        "1500",
        "--jobs",
        "2",
    ]);
    assert_eq!(suite.status.code(), Some(1), "{suite:?}");
    let report = String::from_utf8_lossy(&suite.stdout);
    assert!(
        report.starts_with("FAILED timeout")
            && report.contains("ok first")
            && report.contains("ok second")
            && report.contains("timeout after 1500 ms")
            && report.contains("2 passed, 1 failed"),
        "{suite:?}"
    );
    let direct = test(&["first.nova", "second.nova", "--profile", "release"]);
    assert!(
        direct.status.success() && direct.stderr.is_empty(),
        "{direct:?}"
    );
    std::fs::write(root.join("first.stderr.txt"), "안녕\n").unwrap();
    std::fs::write(root.join("first.stdout.txt"), "안녕!\n").unwrap();
    std::fs::write(root.join("first.exit.txt"), "7").unwrap();
    let failed = test(&["--manifest-path", "nova.toml", "--package-target", "first"]);
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
    let report = String::from_utf8_lossy(&failed.stdout);
    assert!(
        report.contains("stdout differs")
            && report.contains("stderr differs")
            && report.contains("exit expected 7")
            && report.contains("0 passed, 1 failed"),
        "{failed:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_native_values_and_bounds_in_both_profiles() {
    for profile in ["debug", "release"] {
        let result = program_profile(include_str!("../../../examples/arrays.nova"), profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"4/20/8\n10/11/42\n");
        for expression in ["a[-1]", "a[1]", "a[max]", "empty[0]"] {
            let source = format!(
                "func main(){{let a=[3];let empty:Array<int>=[];let max:uint64=18446744073709551615;let x={expression};print(\"after\")}}"
            );
            let result = program_profile(&source, profile);
            assert!(!result.status.success());
            assert!(result.stdout.is_empty());
            let start = source.find(expression).unwrap();
            let end = start + expression.len();
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(
                stderr.contains(&format!(
                    "Nova panic: Array index out of bounds at file#0:{start}..{end}"
                )),
                "{stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_take_native_preserves_prior_arguments_and_reinitialized_values() {
    for profile in ["debug", "release"] {
        let result = program_profile(include_str!("../../../examples/array_take.nova"), profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"14/9/3\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn string_moves_preserve_previous_arguments_and_reinitialized_values() {
    for profile in ["debug", "release"] {
        let result = program_profile(
            r#"func pair(left:string,right:string){print("{left}/{right}")}
func forward(message:string)->string{return (message)}
func main(){
    var message="first"
    pair(message,take message)
    message="second"
    var moved="unused"
    moved=(message)
    moved=moved
    message="third"
    pair(forward(moved),message)
}"#,
            profile,
        );
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"first/first\nsecond/third\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_option_native_cleans_payloads_and_transfers_calls() {
    let source = r#"
func wrap(take row:Array<int>)->Array<int>?{return Option::Some(row)}
func forward(take item:Array<int>?)->Array<int>?{return item}
func value(item:Array<int>?)->int{
    match item {Option::Some(row)=>{return row[0]};none=>{return -1}}
}
func main(){
    let row=[7]
    var opt=wrap(take row)
    print("{value(opt)}")
    let moved=forward(item:take opt)
    print("{value(moved)}")
    opt=none
    print("{value(opt)}")
    var i=0
    while i<3 {
        let next=[i]
        opt=wrap(take next)
        i=i+1
    }
    print("{value(opt)}")
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"7\n7\n-1\n2\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_nested_collections_survive_moves_and_drop_in_both_profiles() {
    let source = r#"func collect(take inner:Array<int>)->Array<Array<int>> {
    let empty:Array<int>=[]
    return [inner.clone(),inner,empty]
}
func main(){
    let inner=[1,2]
    let outer=collect(take inner)
    let snapshot=outer.clone()
    if true {
        let deep=[outer,snapshot.clone()]
        print("{deep.length()}")
    }
    print("{snapshot.length()}/{snapshot[0].length()}/{snapshot[1].capacity()}/{snapshot[1][0]}")
    var retained:Array<int>=[]
    if true {
        let inner=[7,8]
        let deep=[[inner]]
        retained=(deep[0][0]).clone()
    }
    print("{retained[0]}/{retained[1]}")
    var changed=[[5],[6]]
    let previous=changed.clone()
    changed.reserve(5)
    let replacement=[9]
    changed[0]=(replacement)
    changed[1]=[10]
    changed[0][0]=11
    var deeper=[changed.clone()]
    let deeper_snapshot=deeper.clone()
    deeper[0][1][0]=12
    print("{changed[0][0]}/{changed[1][0]}/{previous[0][0]}/{previous[1][0]}/{deeper[0][1][0]}/{deeper_snapshot[0][1][0]}")
    var empty:Array<Array<int>>=[]
    empty.reserve(4)
    print("{changed.capacity()}/{previous.capacity()}/{empty.length()}/{empty.capacity()}")
    let first=[21]
    empty.push(take first)
    let copy=empty.clone()
    let second=[22]
    empty.push(take second)
    var grown:Array<Array<int>>=[]
    let a=[31]
    grown.push(take a)
    let b=[32]
    grown.push(take b)
    print("{empty[1][0]}/{copy[0][0]}/{copy.length()}/{grown[0][0]}/{grown[1][0]}")
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            b"2\n3/2/2/1\n7/8\n11/10/5/6/12/10\n7/2/0/4\n22/21/1/31/32\n"
        );
        assert!(result.stderr.is_empty());
        for (expression, failed_index) in [("a[1][0]", "a[1]"), ("a[0][1]", "a[0][1]")] {
            let source = format!("func main(){{let a=[[4]];let n={expression};print(\"after\")}}");
            let result = program_profile(&source, profile);
            assert!(!result.status.success(), "{result:?}");
            assert!(result.stdout.is_empty(), "{result:?}");
            let start = source.find(failed_index).unwrap();
            let end = start + failed_index.len();
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(
                stderr.contains(&format!(
                    "Array index out of bounds at file#0:{start}..{end}"
                )),
                "{stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_scope_exits_preserve_transferred_and_returned_values() {
    let source = r#"func samples()->Array<int>{
    var value=[0]
    var i=0
    while i<4 {
        i=i+1
        var local=[i]
        value=(local)
        if i==1 {continue}
        if i==3 {break}
    }
    if value[0]==3 {let result=[9];return result}
    return value
}
func failure()->Result<int,int>{return Result::Error(8)}
func early(values:Array<int>)->Result<int,int>{
    let local=[3]
    let n=try failure()
    return Result::Success(values[0]+local[0]+n)
}
func transfer(take values:Array<int>)->Array<int>{return values}
func main(){
    let original=samples()
    let input=original.clone()
    let forwarded=transfer(take input)
    let moved=forwarded
    let result=transfer(values:(take ((moved))))
    match early(result){
        Result::Success(n)=>{print("unexpected {n}")}
        Result::Error(n)=>{print("{original[0]}/{result[0]}/{n}")}
    }
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"9/9/8\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_result_propagates_errors_and_keeps_the_active_payload() {
    let source = r#"
func choose(ok:bool)->Result<Array<int>,int>{
    if ok {let values=[10,11];return Result::Success(values)}
    return Result::Error(192)
}
func read(ok:bool)->Result<int,int>{
    let scratch=[7]
    let values=try choose(ok)
    return Result::Success(values[1]+scratch[0])
}
func prepare(ok:bool)->Result<int,Array<int>>{
    if ok {return Result::Success(77)}
    return Result::Error([22,23])
}
func hop(take input:Result<int,Array<int>>)->Result<Array<int>,Array<int>>{
    let scratch=[2]
    let n=try take input
    return Result::Success([n+scratch[0]])
}
func inspect(r:Result<Array<int>,Array<int>>){
    match r {
        Result::Success(values)=>{print("success {values[0]}")}
        Result::Error(values)=>{print("error {values[0]}")}
    }
}
func main(){
    match read(true){
        Result::Success(n)=>{print("{n}")}
        Result::Error(n)=>{print("unexpected {n}")}
    }
    match read(false){
        Result::Success(n)=>{print("unexpected {n}")}
        Result::Error(n)=>{print("{n}")}
    }
    let ready=prepare(true)
    var r=hop(take ready)
    inspect(r)
    let failed=prepare(false)
    r=hop(take failed)
    inspect(r)
    inspect(r)
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"18\n192\nsuccess 79\nerror 22\nerror 22\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_products_transfer_release_and_read_through_nested_fields() {
    let source = r#"
struct Bucket{let id:int;var values:Array<int>;let saved:Option<Array<int>>}
struct Frame{let bucket:Bucket;let extra:(Array<int>,int)}
func relay(take value:Frame)->Frame{return value}
func inspect(input:Frame)->int{
    return input.bucket.values[1]+input.bucket.id+input.extra.0[0]+input.extra.1
}
func through_loop()->Bucket{
    var bucket=Bucket(1,[10,20],none)
    for i in 0 through 2 {
        let next=Bucket(i,[i,i+1],Option::Some([i+50]))
        if i==0 {continue}
        bucket=next
        if i==1 {break}
    }
    return bucket
}
func select(ok:bool)->Result<int,int>{
    if ok {return Result::Success(8)}
    return Result::Error(63)
}
func construct(ok:bool)->Result<int,int>{
    let values=[1,2]
    let bucket=Bucket(values:values,id:try select(ok),saved:none)
    return Result::Success(bucket.values[1]+bucket.id)
}
func main(){
    let numbers=[11,22]
    var bucket=Bucket(saved:none,values:numbers,id:9)
    let alias=bucket.values.clone()
    let replacement=[33,44]
    bucket.values=replacement
    var frame=Frame(bucket,([31],7))
    let forwarded=relay(value:take frame)
    print("{inspect(forwarded)}/{alias[1]}")
    frame=Frame(through_loop(),([2],3))
    print("{inspect(frame)}/{frame.bucket.saved exists}")
    match construct(true){
        Result::Success(n)=>{print("{n}")}
        Result::Error(n)=>{print("unexpected {n}")}
    }
    match construct(false){
        Result::Success(n)=>{print("unexpected {n}")}
        Result::Error(n)=>{print("{n}")}
    }
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"91/22\n8/true\n10\n63\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn user_enum_owned_payloads_survive_guard_fallback_and_array_transfer() {
    let source = r#"
struct Row{let values:Array<int>}
enum Packet{Data(int,Array<int>,Row);Number(int);Nested(Option<Row>);Empty}
enum Only{Content(Array<int>)}
func inspect(value:Packet)->int{
    match value{
        Packet::Data(id,..)=>{return id}
        Packet::Number(id)=>{return id}
        _=>{return 0}
    }
}
func sum(take value:Packet)->int{
    match take value{
        Packet::Data(_,items,_) if items[0]<0=>{return -99}
        Packet::Data(id,items,row)=>{return id+items[0]+row.values[0]}
        Packet::Nested(Option::Some(row))=>{return row.values[0]}
        Packet::Number(n)=>{return n}
        _=>{return 0}
    }
}
func make()->Only{return Only::Content([73])}
func main(){
    let a=[9]
    let b=Row([20])
    var packet=Packet::Data(5,a,b)
    let id=inspect(packet)
    let total=sum(take packet)
    packet=Packet::Nested(Option::Some(Row([44])))
    print("{id}/{total}/{sum(take packet)}")
    var packets=[Packet::Number(97),Packet::Data(3,[8],Row([22]))]
    let saved=packets.clone()
    match packets.pop(){
        Option::Some(Packet::Data(_,items,row))=>{print("{items[0]+row.values[0]}")}
        _=>{print("missing")}
    }
    print("{saved.length()}/{packets.length()}")
    let single=make()
    let Only::Content(last)=take single
    print("{last[0]}")
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"5/34/44\n30\n2/1\n73\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_owned_elements_detach_grow_replace_and_transfer_active_payloads() {
    let source = r#"
struct Row{let id:int;let data:Array<int>;let held:Option<Array<int>>}
func make(id:int)->Row{return Row(id,[id+1],Option::Some([id+2]))}
func choose(ok:bool)->Result<int,Row>{
    if ok {return Result::Success(70)}
    return Result::Error(make(80))
}
func relay(ok:bool)->Result<Row,Row>{let id=try choose(ok);return Result::Success(make(id))}
func main(){
    var rows:Array<Row>=[]
    rows.reserve(4)
    let first=make(10)
    rows.push(take first)
    let second=make(20)
    rows.push(take second)
    let original=rows.clone()
    let new=make(30)
    rows[0]=new
    rows.reserve(8)
    print("{original[0].data[0]}/{rows[0].data[0]}/{rows[0].held exists}")
    match rows.pop(){
        Option::Some(row)=>{print("{row.id}/{row.data[0]}")}
        Option::None=>{print("missing")}
    }
    print("{original.length()}/{rows.length()}/{original[1].data[0]}")
    var tuples:Array<(int,Array<int>)>=[]
    let pair=(50,[51])
    tuples.push(take pair)
    match tuples.pop(){
        Option::Some(item)=>{print("{item.0}/{item.1[0]}")}
        Option::None=>{print("missing")}
    }
    var outcomes:Array<Result<Row,int>>=[Result::Error(63),Result::Success(make(60))]
    let copy=outcomes.clone()
    match outcomes.pop(){
        Option::Some(Result::Success(row))=>{print("{row.data[0]}")}
        Option::Some(Result::Error(n))=>{print("unexpected {n}")}
        Option::None=>{print("missing")}
    }
    match outcomes.pop(){
        Option::Some(Result::Error(n))=>{print("{n}")}
        Option::Some(Result::Success(_))=>{print("unexpected")}
        Option::None=>{print("missing")}
    }
    print("{outcomes.length()}/{copy.length()}")
    var nested=[[make(90)]]
    let snapshot=nested.clone()
    nested[0][0]=make(100)
    print("{snapshot[0][0].data[0]}/{nested[0][0].data[0]}")
    match relay(true){
        Result::Success(row)=>{print("{row.data[0]}")}
        Result::Error(_)=>{print("unexpected")}
    }
    match relay(false){
        Result::Error(row)=>{print("{row.data[0]}")}
        Result::Success(_)=>{print("unexpected")}
    }
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            b"11/31/true\n20/21\n2/1/21\n50/51\n61\n63\n0/2\n91/101\n71\n81\n"
        );
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn string_owners_survive_arrays_payloads_interpolation_and_scope_exits() {
    let source = r#"
struct Parcel{var label:string;let extra:Option<string>}
enum Message{Data(Parcel,string);Empty}
func word(prefix:string,n:int)->string{return "{prefix}{n}"}
func relay(message:string)->string{return message}
func join(take left:string,right:string)->string{return "{left}/{right}"}
func failure(take text:string)->Result<int,string>{return Result::Error(text)}
func report()->Result<int,string>{
    let message=word("error",8)
    let scratch=word("scratch",19)
    let n=try failure(take message)
    return Result::Success(n)
}
func main(){
    let a=word("old",1)
    var words=[a,word("keep",2)]
    let replacement=word("new",3)
    var original=words.clone()
    words[0]=replacement
    words.reserve(10)
    let suffix=word("last",4)
    words.push(take suffix)
    match words.pop(){Option::Some(s)=>{print(s)},Option::None=>{print("missing")}}
    match original.pop(){Option::Some(s)=>{print(s)},Option::None=>{print("missing")}}
    match original.pop(){Option::Some(s)=>{print(s)},Option::None=>{print("missing")}}
    let label=relay(word("label",5))
    var parcel=Parcel(label,Option::Some(word("note",6)))
    parcel.label=word("changed",7)
    let packet=Message::Data(parcel,word("tail",9))
    match take packet {
        Message::Data(p,t)=>{let copy=relay(t);print(join(take t,"{p.label}/{p.extra exists}/{copy}"))}
        Message::Empty=>{print("missing")}
    }
    match report(){Result::Error(s)=>{print(s)},Result::Success(_)=>{print("missing")}}
    var loopText=word("first",0)
    for i in 1 through 3 {
        let local=word("next",i)
        loopText="{loopText},{local}"
        if i==2 {continue}
    }
    print(loopText)
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            b"last4\nkeep2\nold1\ntail9/changed7/true/tail9\nerror8\nfirst0,next1,next2,next3\n"
        );
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_mutable_span_detaches_clones_and_writes_through_to_its_owner() {
    let source = r#"func main(){
        var a=[10,20]
        let snapshot=a.clone()
        let s=a.asSpan()
        s[1]=s[0]+25
        print("{s.length()}/{s[1]}")
        print("{a[1]}/{snapshot[1]}")
        a.push(40)
        let second=a.asSpan()
        second[2]=41
        print("{a[2]}")
        let parent=a.asSpan()
        let child=parent.slice(1,3)
        let grandchild=child.slice(1,2)
        grandchild[0]=42
        child[0]=36
        parent[0]=11
        print("{a[0]}/{a[1]}/{a[2]}")
        var empty:Array<int>=[]
        let z=empty.asSpan()
        print("{z.length()}")
    }"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"2/35\n35/20\n41\n11/36/42\n0\n");
        let invalid = r#"func main(){var a=[1];let s=a.asSpan();s[1]=2}"#;
        let result = program_profile(invalid, profile);
        assert!(!result.status.success(), "{result:?}");
        assert!(String::from_utf8(result.stderr)
            .unwrap()
            .contains("Array index out of bounds"));
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_span_returns_reborrow_the_source_parameter() {
    let source = r#"
func tail(s:Span<int>,index:int)->Span<int>{return s.slice(index,s.length())}
func first(s:Span<int>)->ReadOnlySpan<int>{return s.readAt(0)}
func relay(s:ReadOnlySpan<int>)->ReadOnlySpan<int>{return s}
func main(){
    var a=[11,22,33]
    let whole=a.asSpan()
    let end=tail(index:1,s:whole)
    end[0]=24
    let head=first(whole)
    print("{relay(head)[0]}/{head.length()}")
    whole[0]=12
    print("{a[0]}/{a[1]}/{a[2]}")
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"11/1\n12/24/33\n");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_span_calls_reborrow_disjoint_halves_in_named_order() {
    let source = r#"
func put(left:Span<int>,right:Span<int>){left[0]=11;right[0]=22}
func read(input:ReadOnlySpan<int>)->int{return input[0]}
func main(){
    var a=[1,2]
    let parent:Span<int>=a.asSpan()
    let (left,right)=parent.splitAt(1)
    put(right:right,left:left)
    parent[1]=23
    let r:ReadOnlySpan<int>=a.asReadOnlySpan()
    print("{read(r)}/{r[1]}")
    a[0]=10
    print("{read(a.asReadOnlySpan())}")
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"11/23\n10\n");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_element_views_access_one_slot_and_trap_outside_it() {
    let source = r#"func main(){
        var a=[10,20,30]
        let old=a.clone()
        let second=a.changeAt(1)
        second[0]=25
        let one= a.readAt(1)
        print("{one.length()}/{one[0]}/{old[1]}")
        let s=a.asSpan()
        let last=s.changeAt(2)
        last[0]=35
        let first=s.readAt(0)
        print("{first[0]}/{a[2]}")
    }"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"1/25/20\n10/35\n");
        for body in ["let n=a.readAt(-1)[0]", "let cell=a.changeAt(0);cell[1]=2"] {
            let source = format!("func main(){{var a=[1,2];{body}}}");
            let result = program_profile(&source, profile);
            assert!(!result.status.success(), "{result:?}");
            assert!(String::from_utf8(result.stderr)
                .unwrap()
                .contains("Array index out of bounds"));
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_span_split_supports_disjoint_writes_and_endpoints() {
    let source = include_str!("../../../tools/tests/fixtures/stage-c/views.nova");
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            include_bytes!("../../../tools/tests/fixtures/stage-c/views.stdout.txt")
        );
        assert!(result.stderr.is_empty());
        for index in ["-1", "3"] {
            let source =
                format!("func main(){{var a=[1,2];let s=a.asSpan();let (l,r)=s.splitAt({index})}}");
            let result = program_profile(&source, profile);
            assert!(!result.status.success(), "{result:?}");
            assert!(String::from_utf8(result.stderr)
                .unwrap()
                .contains("Span split out of bounds"));
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_span_slice_checks_ranges_and_uses_the_selected_offset() {
    let source = r#"func main(){
        var a=[10,20,30,40]
        let full=a.asReadOnlySpan()
        let tail=full.slice(1,full.length())
        let selection=tail.slice(1,3)
        let empty=full.slice(4,4)
        print("{selection.length()}/{selection[0]}/{selection[1]}/{empty.length()}")
        a[2]=90
        print("{a[2]}")
        let emptyArray:Array<int>=[]
        print("{emptyArray.asReadOnlySpan().slice(0,0).length()}")
    }"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"2/30/40/0\n90\n0\n");
        for bounds in ["-1,0", "2,1", "0,4"] {
            let expression = format!("a.asReadOnlySpan().slice({bounds})");
            let program = format!("func main(){{let a=[1,2,3];let s={expression}}}");
            let result = program_profile(&program, profile);
            assert!(!result.status.success(), "{result:?}");
            let start = program.find(&expression).unwrap();
            let end = start + expression.len();
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(
                stderr.contains(&format!(
                    "Span slice out of bounds at file#0:{start}..{end}"
                )),
                "{stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_read_only_span_checks_bounds_and_ends_after_last_use() {
    for profile in ["debug", "release"] {
        let source = r#"func main(){
            var a=[10,20]
            let snapshot=a.clone()
            let span=a.asReadOnlySpan()
            print("{span.length()}/{span[1]}")
            a[1]=30
            print("{a.asReadOnlySpan()[1]}/{snapshot[1]}")
            let empty:Array<int>=[]
            print("{empty.asReadOnlySpan().length()}")
        }"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"2/20\n30/20\n0\n");
        let out_of_bounds =
            r#"func main(){let a:Array<int>=[];let s=a.asReadOnlySpan();let n=s[0]}"#;
        let result = program_profile(out_of_bounds, profile);
        assert!(!result.status.success(), "{result:?}");
        assert!(String::from_utf8(result.stderr)
            .unwrap()
            .contains("Array index out of bounds"));
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_nested_pop_transfers_payload_and_preserves_outer_aliases() {
    let source = r#"
func last(take rows:Array<Array<int>>)->Array<int>?{
    var owned=rows
    return owned.pop()
}
func value(item:Array<int>?)->int{
    match item {Option::Some(row)=>{return row[0]};none=>{return -1}}
}
func main(){
    var rows=[[11],[22],[33]]
    rows.reserve(5)
    let previous=rows.clone()
    var result:Array<int>?=none
    var i=0
    while i<4 {
        result=rows.pop()
        print("{value(result)}/{rows.length()}")
        i=i+1
    }
    let extra=[44]
    rows.push(take extra)
    print("{previous[2][0]}/{rows[0][0]}")
    let detached=last(take rows)
    print("{value(detached)}")
    var guarded=[[70],[71]]
    match guarded.pop() {
        Option::Some(rejected) if rejected[0]<0=>{print("unexpected guard")}
        Option::Some(row) if row.length()==1=>{print("{row[0]}")}
        Option::Some(_)=>{print("unexpected fallback")}
        none=>{print("unexpected empty")}
    }
    print("{guarded[0][0]}")
}"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            b"33/2\n22/1\n11/0\n-1/0\n33/44\n44\n71\n70\n"
        );
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_pop_native_preserves_aliases_and_handles_empty_arrays() {
    for profile in ["debug", "release"] {
        let result = program_profile(include_str!("../../../examples/array_pop.nova"), profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"8\n8/9/2\nempty\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_reserve_native_preserves_values_and_checks_overflow() {
    for profile in ["debug", "release"] {
        let result = program_profile(
            include_str!("../../../examples/array_reserve.nova"),
            profile,
        );
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"0/0\n1/1/7\n2/6/7/8\n");
        assert!(result.stderr.is_empty());
        for (count, reason) in [
            ("18446744073709551615", "Array capacity overflow"),
            ("4611686018427387904", "Array allocation size overflow"),
        ] {
            let call = format!("values.reserve({count})");
            let source = format!("func main(){{var values=[7];{call};print(\"after\")}}");
            let start = source.find(&call).unwrap();
            let end = start + call.len();
            let result = program_profile(&source, profile);
            assert!(!result.status.success());
            assert!(result.stdout.is_empty());
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(
                stderr.contains(&format!("Nova panic: {reason} at file#0:{start}..{end}")),
                "{stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn mutex_native_guards_release_on_early_return_and_protect_shared_values() {
    check_stage_d_profiles(
        include_str!("../../../examples/mutex.nova"),
        include_bytes!("../../../examples/mutex.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn thread_native_spawns_and_joins_owned_and_empty_closures() {
    check_stage_d_profiles(
        include_str!("../../../examples/threads.nova"),
        include_bytes!("../../../examples/threads.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn overloads_preserve_modes_defaults_and_named_widening() {
    check_stage_d_profiles(
        include_str!("../../../examples/overloads.nova"),
        include_bytes!("../../../examples/overloads.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn iterable_visits_borrowed_entries_through_generic_callbacks() {
    check_stage_d_profiles(
        include_str!("../../../examples/iterable.nova"),
        include_bytes!("../../../examples/iterable.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn map_transfers_keys_values_and_releases_remaining_entries() {
    check_stage_d_profiles(
        include_str!("../../../examples/map.nova"),
        include_bytes!("../../../examples/map.stdout.txt"),
    );
    check_stage_d_profiles(
        include_str!("../../../examples/map_keys.nova"),
        include_bytes!("../../../examples/map_keys.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_get_preserves_views_and_drops_only_the_owner() {
    check_stage_d_profiles(
        include_str!("../../../examples/array_get.nova"),
        include_bytes!("../../../examples/array_get.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_new_native_supports_generic_context_nested_owners_and_units() {
    check_stage_d_profiles(
        include_str!("../../../examples/array_new.nova"),
        include_bytes!("../../../examples/array_new.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_growth_native_preserves_prior_values_and_initialized_elements() {
    for profile in ["debug", "release"] {
        let result = program_profile(include_str!("../../../examples/array_growth.nova"), profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"0/0\n3/4/8\n5/8/13/21\n1/1\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn array_update_native_checks_the_target_and_evaluates_index_before_value() {
    let source = r#"func position()->int{print("index");return -1}
func replacement()->int{print("value");return 9}
func main(){var a=[3];a[position()]=replacement();print("after")}"#;
    let target = "a[position()]";
    let start = source.find(target).unwrap();
    let end = start + target.len();
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(!result.status.success());
        assert_eq!(result.stdout, b"index\nvalue\n");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(&format!(
                "Nova panic: Array index out of bounds at file#0:{start}..{end}"
            )),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn indexed_field_updates_detach_shared_arrays_and_preserve_evaluation_order() {
    let source = r#"
struct Row{var items:Array<int>;var label:string}
struct Table{var rows:Array<Row>}
func outer()->int{print("outer");return 0}
func inner()->int{print("inner");return 1}
func replacement()->int{print("value");return 33}
func label(n:int)->string{return "new{n}"}
func main(){
    var table=Table([Row([1,2],label(0))])
    let before=table.rows.clone()
    let items=table.rows[0].items.clone()
    table.rows[outer()].items[inner()]=replacement()
    table.rows[0].label=label(1)
    var pair=([4],5)
    pair.0[0]=6
    var pairs=[(7,8)]
    let old=pairs.clone()
    pairs[0].1=9
    print("{table.rows[0].items[1]}/{before[0].items[1]}/{items[1]}/{table.rows[0].label}/{before[0].label}/{pair.0[0]}/{pairs[0].1}/{old[0].1}")
}
"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            result.stdout,
            b"outer\ninner\nvalue\n33/2/2/new1/new0/6/9/8\n"
        );
        assert!(result.stderr.is_empty());
        for (target, failed_index) in [
            ("table.rows[1].items[0]", "table.rows[1]"),
            ("table.rows[0].items[1]", "table.rows[0].items[1]"),
        ] {
            let source = format!(
                "struct Row{{var items:Array<int>}}struct Table{{var rows:Array<Row>}}func main(){{var table=Table([Row([1])]);{target}=2;print(\"after\")}}"
            );
            let result = program_profile(&source, profile);
            assert_eq!(result.status.code(), Some(1), "{result:?}");
            assert!(result.stdout.is_empty(), "{result:?}");
            let start = source.find(failed_index).unwrap();
            let end = start + failed_index.len();
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(
                stderr.contains(&format!(
                    "Nova panic: Array index out of bounds at file#0:{start}..{end}"
                )),
                "{stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn change_arguments_update_caller_storage_in_source_order() {
    let source = r#"
struct Row{var values:Array<int>;var label:string}
struct Table{var rows:Array<Row>;var count:int}
func position()->int{print("index");return 0}
func amount()->int{print("amount");return 5}
func next_position(change index:int)->int{index=1;return 1}
func adjust(change n:int)->int{n=n+1;return 9}
func bump(change n:int,by:int=1){n=n+by}
func reset(change xs:Array<int>){xs=[7,8]}
func update(change left:int,change right:int){bump(change left,2);bump(change right)}
func rename(change s:string,n:int){s="value{n}"}
func main(){
    var table=Table([Row([2,3],"value{0}")],0)
    let snapshot=table.rows.clone()
    bump(n:change table.rows[position()].values[0],by:amount())
    update(change table.rows[0].values[1],change table.count)
    var row=0
    bump(change table.rows[row].values[next_position(change row)],3)
    table.rows[0].values[0]=adjust(change table.count)
    rename(change table.rows[0].label,table.count)
    var data=[4]
    reset(change data)
    print("{table.rows[0].values[0]}/{table.rows[0].values[1]}/{table.count}/{table.rows[0].label}/{snapshot[0].values[0]}/{snapshot[0].label}/{data[1]}")
}
"#;
    let invalid = r#"
func position()->int{print("index");return -1}
func amount()->int{print("amount");return 5}
func bump(change n:int,by:int){n=n+by}
func main(){var a=[2];bump(change a[position()],amount())}
"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, b"index\namount\n9/8/2/value2/2/value0/8\n");
        assert!(result.stderr.is_empty());

        let result = program_profile(invalid, profile);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert_eq!(result.stdout, b"index\n");
        let target = "a[position()]";
        let start = invalid.find(target).unwrap();
        let end = start + target.len();
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(&format!(
                "Nova panic: Array index out of bounds at file#0:{start}..{end}"
            )),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn method_receiver_modes_preserve_caller_storage_and_transfer_owned_values() {
    let source = r#"
struct Item{
    var text:string
    var values:Array<int>
    func set(change self,n:int=7){self.values[0]=n;self.text="label{n}"}
    func relay(change self,n:int){self.set(n:n)}
    func read(self)->string{return "{self.text}/{self.values[0]}"}
    func into(take self,extra:int=0)->Item{
        var result=self
        result.values[0]=result.values[0]+extra
        return result
    }
}
struct Small{let n:int;func value(take self)->int{return self.n}}
func position()->int{print("receiver");return 0}
func replacement()->int{print("argument");return 4}
func main(){
    var rows=[Item("label{1}",[1])]
    let copy=rows.clone()
    rows[position()].relay(n:replacement())
    print(rows[0].read())
    print(copy[0].read())
    var owned=Item("label{2}",[2])
    let moved=owned.into(extra:3)
    owned=Item("label{3}",[3])
    print(moved.read())
    print(owned.read())
    print(Item("label{4}",[4]).into().read())
    let small=Small(8)
    let n=small.value()
    print("{n}/{small.n}")
}
"#;
    let invalid = source.replacen("return 0}", "return -1}", 1);
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            result.stdout,
            b"receiver\nargument\nlabel4/4\nlabel1/1\nlabel2/5\nlabel3/3\nlabel4/4\n8/8\n"
        );
        assert!(result.stderr.is_empty());
        let result = program_profile(&invalid, profile);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert_eq!(result.stdout, b"receiver\n");
        let target = "rows[position()]";
        let start = invalid.find(target).unwrap();
        let end = start + target.len();
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(&format!(
                "Nova panic: Array index out of bounds at file#0:{start}..{end}"
            )),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn user_drop_runs_once_in_ownership_and_reverse_field_order() {
    let source = include_str!("../../../tools/tests/fixtures/stage-c/drop-order.nova");
    let recursive = "struct D{drop{let next=D()}}func main(){let value=D()}";
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            result.stdout,
            include_bytes!("../../../tools/tests/fixtures/stage-c/drop-order.stdout.txt")
        );
        assert!(result.stderr.is_empty());

        let result = program_profile(recursive, profile);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        let start = recursive.find("drop").unwrap();
        let end = recursive.find("}}").unwrap() + 1;
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(&format!(
                "Nova panic: user drop recursion limit exceeded at file#0:{start}..{end}"
            )),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn drop_payloads_transfer_on_try_and_after_successful_guards() {
    let source = r#"
struct Item{let id:int;drop{print("drop{self.id}")}}
enum Holder{Envelope(Option<Item>);Pair(Item,Item);Empty}
enum Single{Held(Item)}
func acquire(ok:bool)->Result<Item,Item>{
    if ok{return Result::Success(Item(1))}
    return Result::Error(Item(2))
}
func forward(ok:bool)->Result<int,Item>{
    let before=Item(0)
    let outcome=acquire(ok)
    let item=try outcome
    print("ok{item.id}")
    return Result::Success(item.id)
}
func reject(item:Item)->bool{print("guard{item.id}");return false}
func accept(item:Item)->bool{print("guard{item.id}");return true}
func main(){
    let success=forward(true)
    print("success")
    let failure=forward(false)
    match take failure{
        Result::Success(n)=>{print("unexpected{n}")},
        Result::Error(item)=>{print("error{item.id}")}
    }
    let envelope=Holder::Envelope(Option::Some(Item(3)))
    match take envelope{
        Holder::Envelope(Option::Some(item)) if reject(item)=>{print("unexpected")},
        Holder::Envelope(Option::Some(item)) if accept(item)=>{print("arm{item.id}")},
        _=>{}
    }
    match Holder::Pair(Item(4),Item(5)){
        Holder::Pair(item,_)=>{print("kept{item.id}")},
        _=>{}
    }
    if true{
        let Single::Held(item)=Single::Held(Item(6))
        print("bind{item.id}")
    }
    match Item(7){item=>{print("whole{item.id}")}}
    print("done")
}
"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, b"ok1\ndrop1\ndrop0\nsuccess\ndrop0\nerror2\ndrop2\nguard3\nguard3\narm3\ndrop3\nkept4\ndrop4\ndrop5\nbind6\ndrop6\nwhole7\ndrop7\ndone\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn arrays_transfer_and_drop_user_owned_elements_with_retained_read_snapshots() {
    let source = include_str!("../../../tools/tests/fixtures/stage-c/owned-arrays.nova");
    let deep = "struct Node{let children:Array<Node>;drop{}}func main(){var root=Node([]);var n=0;while n<70{let previous=take root;root=Node([previous]);n=n+1}}";
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            result.stdout,
            include_bytes!("../../../tools/tests/fixtures/stage-c/owned-arrays.stdout.txt")
        );
        assert!(result.stderr.is_empty());

        let result = program_profile(deep, profile);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        let start = deep.find("drop{}").unwrap();
        let end = start + "drop{}".len();
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(&format!(
                "Nova panic: user drop recursion limit exceeded at file#0:{start}..{end}"
            )),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn owned_array_views_read_elements_without_running_their_destructors() {
    let source = include_str!("../../../tools/tests/fixtures/stage-c/owned-views.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-c/owned-views.stdout.txt");
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, expected, "{profile}");
        assert!(result.stderr.is_empty(), "{result:?}");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn explicit_initializers_drop_only_completed_fields_on_failure() {
    let source = include_str!("../../../tools/tests/fixtures/stage-c/initializers.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-c/initializers.stdout.txt");
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, expected, "{profile}");
        assert!(result.stderr.is_empty(), "{result:?}");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn generic_functions_use_concrete_abis_and_preserve_owned_arguments() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/generics.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-d/generics.stdout.txt");
    check_stage_d_profiles(source, expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn generic_structs_specialize_fields_methods_initializers_and_cleanup() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/generic-structs.nova");
    let expected =
        include_bytes!("../../../tools/tests/fixtures/stage-d/generic-structs.stdout.txt");
    check_stage_d_profiles(source, expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn generic_enums_infer_payloads_match_and_clean_up_once() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/generic-enums.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-d/generic-enums.stdout.txt");
    check_stage_d_profiles(source, expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn pure_functions_keep_local_updates_and_recursive_calls() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/pure.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-d/pure.stdout.txt");
    check_stage_d_profiles(source, expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn lambda_calls_use_typed_parameters_and_transfer_ownership() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/lambdas.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-d/lambdas.stdout.txt");
    check_stage_d_profiles(source, expected);
    check_stage_d_profiles(
        include_str!("../../../tools/tests/fixtures/stage-d/closure-choices.nova"),
        include_bytes!("../../../tools/tests/fixtures/stage-d/closure-choices.stdout.txt"),
    );
    check_stage_d_profiles(
        include_str!("../../../tools/tests/fixtures/stage-d/function-values.nova"),
        include_bytes!("../../../tools/tests/fixtures/stage-d/function-values.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn shared_handles_observe_exact_payload_lifetimes() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/shared.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-d/shared.stdout.txt");
    check_stage_d_profiles(source, expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn class_handles_move_mutate_and_finalize_fields_in_reverse() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/classes.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-d/classes.stdout.txt");
    check_stage_d_profiles(source, expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn manifest_path_dependencies_run_with_aliases_and_transitive_modules() {
    for profile in ["debug", "release"] {
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args([
                "run",
                "--manifest-path",
                "examples/packages/app/nova.toml",
                "--locked",
                "--offline",
                "--profile",
                profile,
            ])
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, b"result42\n");
        assert!(result.stderr.is_empty(), "{result:?}");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn manifest_object_cache_rebuilds_corruption_and_invalidates_transitive_inputs() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-object-cache")
        .join(format!(
            "{}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/packages");
    for name in ["app", "arithmetic", "values"] {
        let package = dir.join(name);
        std::fs::create_dir_all(package.join("src")).unwrap();
        let source = examples.join(name);
        std::fs::copy(source.join("nova.toml"), package.join("nova.toml")).unwrap();
        for entry in std::fs::read_dir(source.join("src")).unwrap() {
            let entry = entry.unwrap();
            std::fs::copy(entry.path(), package.join("src").join(entry.file_name())).unwrap();
        }
    }
    let cache = dir.join("cache");
    std::fs::create_dir(&cache).unwrap();
    let cache = cache.canonicalize().unwrap();
    let run_with_pin = |flags: &[&str], state: &str, expected: &[u8], pin: Option<&str>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nova"));
        command.env_remove("NOVA_OBJECT_CACHE_PIN");
        if let Some(value) = pin {
            command.env("NOVA_OBJECT_CACHE_PIN", value);
        }
        let result = command
            .current_dir(&dir)
            .env("NOVA_OBJECT_CACHE", &cache)
            .args(["run", "--manifest-path", "app/nova.toml", "--offline", "-v"])
            .args(flags)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, expected);
        assert_eq!(
            String::from_utf8_lossy(&result.stderr).trim(),
            format!("object cache: {state}")
        );
    };
    let run =
        |flags: &[&str], state: &str, expected: &[u8]| run_with_pin(flags, state, expected, None);
    run(&[], "miss", b"result42\n");
    run(&[], "hit", b"result42\n");
    run(&["--no-cache"], "disabled", b"result42\n");
    let path = std::fs::read_dir(cache.join("nova-objects-v1"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut record = std::fs::read(&path).unwrap();
    let end = record.iter().position(|&b| b == b'\n').unwrap() + 1;
    let pin = nova_driver::package::artifact::hash(&record[..end]);
    run_with_pin(&[], "hit", b"result42\n", Some(&pin));
    run_with_pin(&[], "miss", b"result42\n", Some(""));
    *record.last_mut().unwrap() ^= 1;
    std::fs::write(&path, &record).unwrap();
    run_with_pin(&[], "miss", b"result42\n", Some(&pin));
    assert_eq!(std::fs::read(&path).unwrap(), record);
    run(&[], "miss", b"result42\n");
    let rebuilt = std::fs::read(&path).unwrap();
    let metadata_end = rebuilt.iter().position(|&byte| byte == b'\n').unwrap() + 1;
    let (metadata, object) = rebuilt.split_at(metadata_end);
    let truncated = &object[..2];
    let hash = nova_driver::package::artifact::hash;
    let mut record = std::str::from_utf8(metadata)
        .unwrap()
        .replace(&hash(object), &hash(truncated))
        .into_bytes();
    record.extend_from_slice(truncated);
    std::fs::write(&path, record).unwrap();
    run(&[], "miss", b"result42\n");
    run(&[], "hit", b"result42\n");
    run(&["--profile", "release"], "miss", b"result42\n");
    run(&["--profile", "release"], "hit", b"result42\n");
    std::fs::write(
        dir.join("values/src/lib.nova"),
        "public func twenty()->int{return 21}",
    )
    .unwrap();
    run(&["--profile", "release"], "miss", b"result44\n");
    run(&["--profile", "release"], "hit", b"result44\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn run_arguments_preserve_os_boundaries_and_owned_strings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/argv-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(root.join("src")).unwrap();
    let source = root.join("src/main.nova");
    std::fs::write(&source, include_str!("../../../examples/arguments.nova")).unwrap();
    std::fs::write(
        root.join("nova.toml"),
        include_str!("../../../examples/packages/app/nova.toml")
            .split("[dependencies]")
            .next()
            .unwrap(),
    )
    .unwrap();
    let args = [
        "한글 🙂",
        "two words",
        "",
        "--profile",
        "--",
        "--help",
        "a\"b",
        "a b\\",
        "&|>owned",
        "%PATH%",
        "first\nsecond",
    ];
    for (input, profile) in [
        (&["src/main.nova"][..], "debug"),
        (&["--manifest-path", "nova.toml"][..], "release"),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .arg("run")
            .args(input)
            .args(["--profile", profile, "--"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success() && result.stderr.is_empty(),
            "{result:?}"
        );
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            format!("{}\n{}\n", args.len(), args.join("\n"))
        );
        assert!(!root.join("owned").exists());
    }
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .current_dir(&root)
        .args(["run", "src/main.nova", "--"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, b"0\n");
    std::fs::write(
        &source,
        r#"func first()->string{return args()[0]}
func main(){
    var a=args()
    let before=a[0]
    a[0]="changed"
    let saved=first()
    print("{before}/{a[0]}/{saved}")
}"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .current_dir(&root)
        .args(["run", "src/main.nova", "--", "original"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, b"original/changed/original\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn manifest_clean_preserves_explicit_outputs_lock_and_modified_builds() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-clean")
        .join(format!(
            "{}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let package = root.join("패키지 test");
    std::fs::create_dir_all(package.join("src")).unwrap();
    for (path, bytes) in [
        (
            "nova.toml",
            include_str!("../../../examples/hello-package/nova.toml"),
        ),
        (
            "nova.lock",
            include_str!("../../../examples/hello-package/nova.lock"),
        ),
        (
            "src/main.nova",
            include_str!("../../../examples/hello-package/src/main.nova"),
        ),
        (
            "src/greeting.nova",
            include_str!("../../../examples/hello-package/src/greeting.nova"),
        ),
    ] {
        std::fs::write(package.join(path), bytes).unwrap();
    }
    let invoke = |command: &str, flags: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args([command, "--manifest-path"])
            .arg(package.join("nova.toml"))
            .args(flags)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        String::from_utf8(result.stdout).unwrap()
    };
    let exe = PathBuf::from(invoke("build", &["--locked", "--offline"]).trim());
    assert!(exe.starts_with(package.canonicalize().unwrap().join("target/nova-build-v1")));
    let modified = exe.parent().unwrap().join("runtime.rs");
    std::fs::write(&modified, "my changes").unwrap();
    invoke("build", &["-o", "keep.exe", "--offline", "--locked"]);
    let builds = package.join("target/nova-build-v1");
    assert!(invoke("clean", &["--dry-run"]).contains("would remove 1"));
    assert_eq!(std::fs::read_dir(&builds).unwrap().count(), 2);
    assert!(invoke("clean", &[]).contains("removed 1"));
    assert_eq!(std::fs::read_dir(&builds).unwrap().count(), 1);
    assert_eq!(std::fs::read_to_string(modified).unwrap(), "my changes");
    assert!(exe.is_file());
    assert!(invoke("clean", &[]).contains("removed 0"));
    let run = Command::new(root.join("keep.exe")).output().unwrap();
    assert!(run.status.success());
    assert_eq!(run.stdout, b"Hello from Nova!\n");
    invoke(
        "check",
        &["--locked", "--offline", "--package-target", "hello"],
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn manifest_run_selects_the_only_binary_in_both_profiles() {
    let manifest =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello-package/nova.toml");
    for profile in ["debug", "release"] {
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args(["run", "--manifest-path"])
            .arg(&manifest)
            .args(["--profile", profile])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stdout, b"Hello from Nova!\n");
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}

#[test]
#[ignore = "requires real Clang and the Windows x64 MSVC linker"]
fn foreign_c_round_trip_preserves_scalars_pointers_and_ownership() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-c-bridge")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(
        root.join("api.nova"),
        include_str!("../../../tools/tests/fixtures/stage-e/bridge.nova"),
    )
    .unwrap();
    std::fs::write(
        root.join("bridge.c"),
        include_str!("../../../tools/tests/fixtures/stage-e/bridge.c"),
    )
    .unwrap();
    std::fs::write(
        root.join("bridge.cpp"),
        include_str!("../../../tools/tests/fixtures/stage-e/bridge.cpp"),
    )
    .unwrap();
    let host = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/tests/fixtures/stage-e/bridge.rs");
    let run = |command: &mut Command| {
        let result = command.current_dir(&root).output().unwrap();
        assert!(result.status.success(), "{command:?}: {result:?}");
    };
    run(Command::new(env!("CARGO_BIN_EXE_nova")).args(["emit-ir", "api.nova", "-o", "api.ll"]));
    for level in ["-O0", "-O2"] {
        let clang = std::env::var_os("NOVA_CLANG").unwrap();
        run(Command::new(&clang).args([
            level,
            "-Werror",
            "-Wno-override-module",
            "-c",
            "api.ll",
            "-o",
            "api.obj",
        ]));
        run(Command::new(&clang).args([
            level,
            "-Werror",
            "-std=c11",
            "-c",
            "bridge.c",
            "-o",
            "bridge.obj",
        ]));
        run(Command::new(&clang).args([
            level,
            "-Werror",
            "-std=c++17",
            "-fexceptions",
            "-fcxx-exceptions",
            "-c",
            "bridge.cpp",
            "-o",
            "shim.obj",
        ]));
        run(
            Command::new(std::env::var_os("NOVA_RUSTC").unwrap_or_else(|| "rustc".into()))
                .arg(&host)
                .arg(format!("-Copt-level={}", &level[2..]))
                .args([
                    "--edition=2021",
                    "-C",
                    "panic=abort",
                    "-C",
                    "link-arg=bridge.obj",
                    "-C",
                    "link-arg=shim.obj",
                    "-C",
                    "link-arg=api.obj",
                    "-o",
                    "host.exe",
                ]),
        );
        run(&mut Command::new(root.join("host.exe")));
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn foreign_c_imports_link_and_run_in_both_profiles() {
    check_stage_d_profiles(
        include_str!("../../../tools/tests/fixtures/stage-e/foreign-math.nova"),
        include_bytes!("../../../tools/tests/fixtures/stage-e/foreign-math.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn utf8_methods_read_scalars_without_consuming_string_owners() {
    check_stage_d_profiles(
        include_str!("../../../examples/graphemes.nova"),
        include_bytes!("../../../examples/graphemes.stdout.txt"),
    );
    check_stage_d_profiles(
        include_str!("../../../examples/utf8.nova"),
        include_bytes!("../../../examples/utf8.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn primitive_methods_match_wrapping_and_checked_integer_boundaries() {
    check_stage_d_profiles(
        include_str!("../../../examples/primitives.nova"),
        include_bytes!("../../../examples/primitives.stdout.txt"),
    );
    let mut source = String::new();
    let mut calls = String::new();
    let mut expected = String::new();
    for width in [8, 16, 32, 64] {
        for signed in [true, false] {
            let name = if signed {
                format!("int{width}")
            } else {
                format!("uint{width}")
            };
            let modulus = 1i128 << width;
            let min = if signed { -modulus / 2 } else { 0 };
            let max = min + modulus - 1;
            source.push_str(&format!("func test{name}() {{\n"));
            for (n, (left, op, right, answer)) in [
                (max, "Add", 1, max + 1),
                (min, "Sub", 1, min - 1),
                (max, "Mul", 2, max * 2),
                (min, "Add", 1, min + 1),
                (max, "Sub", 1, max - 1),
                (min, "Mul", 1, min),
            ]
            .into_iter()
            .enumerate()
            {
                source.push_str(&format!("let a{n}:{name}={left}\nprint(a{n}.wrapping{op}({right}).toString())\nmatch a{n}.checked{op}({right}) {{ Option::Some(v)=>{{print(v.toString())}}, none=>{{print(\"none\")}} }}\n"));
                let wrapped = min + (answer - min).rem_euclid(modulus);
                expected.push_str(&format!("{wrapped}\n"));
                if (min..=max).contains(&answer) {
                    expected.push_str(&format!("{answer}\n"));
                } else {
                    expected.push_str("none\n");
                }
            }
            source.push_str("}\n");
            calls.push_str(&format!("test{name}()\n"));
        }
    }
    source.push_str(&format!("func main(){{\n{calls}}}"));
    check_stage_d_profiles(&source, expected.as_bytes());
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn sum_queries_keep_owned_payloads_live() {
    check_stage_d_profiles(
        include_str!("../../../examples/sums.nova"),
        include_bytes!("../../../examples/sums.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn integer_parse_distinguishes_invalid_input_and_out_of_range() {
    check_stage_d_profiles(
        include_str!("../../../examples/integer_parse.nova"),
        include_bytes!("../../../examples/integer_parse.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn string_bytes_reads_borrowed_utf8_in_both_profiles() {
    check_stage_d_profiles(
        include_str!("../../../examples/string_bytes.nova"),
        include_bytes!("../../../examples/string_bytes.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn string_slice_bytes_checks_boundaries_and_owns_success_payloads() {
    check_stage_d_profiles(
        include_str!("../../../examples/string_slice.nova"),
        include_bytes!("../../../examples/string_slice.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn string_from_utf8_releases_or_returns_the_input_array() {
    check_stage_d_profiles(
        include_str!("../../../examples/string_from_utf8.nova"),
        include_bytes!("../../../examples/string_from_utf8.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
#[cfg(windows)]
fn environment_get_distinguishes_missing_empty_and_invalid_values() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    for profile in ["debug", "release"] {
        let output = program_profile_with(
            include_str!("../../../examples/environment.nova"),
            profile,
            |command| {
                command
                    .env("NOVA_TEST_ENV_PRESENT", "한🙂")
                    .env("NOVA_TEST_ENV_EMPTY", "")
                    .env_remove("NOVA_TEST_ENV_UNSET")
                    .env("NOVA_TEST_ENV_NONUNICODE", OsString::from_wide(&[0xd800]));
            },
        );
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        assert_eq!(
            output.stdout,
            include_bytes!("../../../examples/environment.stdout.txt")
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn clock_measures_non_decreasing_elapsed_time_in_both_profiles() {
    check_stage_d_profiles(
        include_str!("../../../examples/clock.nova"),
        include_bytes!("../../../examples/clock.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn secure_random_fills_only_its_view_in_both_profiles() {
    check_stage_d_profiles(
        include_str!("../../../examples/random_secure.nova"),
        include_bytes!("../../../examples/random_secure.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn seeded_random_matches_golden_sequences_in_both_profiles() {
    check_stage_d_profiles(
        include_str!("../../../examples/random_seeded.nova"),
        include_bytes!("../../../examples/random_seeded.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn file_handles_open_unicode_paths_and_close_in_both_profiles() {
    for profile in ["debug", "release"] {
        let output = program_profile_with(
            include_str!("../../../examples/file_lifecycle.nova"),
            profile,
            |command| {
                command.args(["--", "한글 파일.txt"]);
            },
        );
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        assert_eq!(
            output.stdout,
            include_bytes!("../../../examples/file_lifecycle.stdout.txt")
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn atomics_observe_widths_ordering_errors_and_exchange_results() {
    check_stage_d_profiles(
        include_str!("../../../examples/atomics.nova"),
        include_bytes!("../../../examples/atomics.stdout.txt"),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn file_transfers_preserve_binary_data_and_observe_eof() {
    for profile in ["debug", "release"] {
        let output = program_profile_with(
            include_str!("../../../examples/file_transfer.nova"),
            profile,
            |command| {
                command.args(["--", "한글 바이너리.bin"]);
            },
        );
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        assert_eq!(
            output.stdout,
            include_bytes!("../../../examples/file_transfer.stdout.txt")
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn process_streams_preserve_input_bytes_and_separate_outputs() {
    for profile in ["debug", "release"] {
        let output = program_profile_with(
            include_str!("../../../examples/streams.nova"),
            profile,
            |command| {
                let path = command.get_current_dir().unwrap().join("stdin.bin");
                std::fs::write(&path, "A\0한\n".as_bytes()).unwrap();
                command.stdin(std::fs::File::open(path).unwrap());
            },
        );
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            output.stdout,
            include_bytes!("../../../examples/streams.stdout.txt")
        );
        assert_eq!(
            output.stderr,
            include_bytes!("../../../examples/streams.stderr.txt")
        );
    }
}

fn check_stage_d_profiles(source: &str, expected: &[u8]) {
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, expected, "{profile}");
        assert!(result.stderr.is_empty(), "{result:?}");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn interfaces_statically_dispatch_roots_and_preserve_receiver_modes() {
    let source = include_str!("../../../tools/tests/fixtures/stage-d/interfaces.nova");
    let expected = include_bytes!("../../../tools/tests/fixtures/stage-d/interfaces.stdout.txt");
    check_stage_d_profiles(source, expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn integer_range_patterns_run_at_inclusive_bounds() {
    for profile in ["debug", "release"] {
        let result = program_profile(
            include_str!("../../../examples/integer_range_patterns.nova"),
            profile,
        );
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"1/1/2/2/3/3\nnested\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn nullary_constructors_produce_values_in_const_and_runtime_contexts() {
    for profile in ["debug", "release"] {
        let result = program_profile(
            include_str!("../../../examples/nullary_variant_patterns.nova"),
            profile,
        );
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"idle\nnone\ndata=7\nnone\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p11_native_fixture_cycles_recursion_effect_order_string_lifetime_and_entry() {
    for profile in ["debug", "release"] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/native-module-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        for (name, text) in [
            (
                "main.nova",
                include_str!("../../../docs/development-v0.1/module-proposal-fixtures/main.nova"),
            ),
            (
                "math.nova",
                include_str!("../../../docs/development-v0.1/module-proposal-fixtures/math.nova"),
            ),
        ] {
            std::fs::write(root.join(name), text).unwrap();
        }
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(root.join("main.nova"))
            .args(["--profile", profile])
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"value=42\n");
        assert!(result.stderr.is_empty());
        let main = r#"use lib::left;use lib::right;use lib::rec;use lib::echo;use lib::main as peer
use lib::values;use lib::F;use lib::C;use lib::B;use lib::U
func twice(n:int)->int{return n+n}
func main(){let x=left()+right();var s="before";let saved=echo(s);s="after";print("{x} {rec(4)} {saved} {s} {peer(3)}");print(values(F,C,B,U))}"#;
        let lib = r#"use bin::main::twice
func left()->int{print("left");return 1}
func right()->int{print("right");return 2}
func rec(n:int)->int{if n==0{return 0}else{return 1+rec(n-1)}}
func echo(s:string)->string{return "{s}"}
func main(n:int)->int{return twice(n)}
const F:double=7 as double;const C='🙂';const B=true;const U=()
func values(x:double,c:char,b:bool,u:())->string{return "{x} {c} {b}"}"#;
        let result = module_program(main, lib, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "left\nright\n3 4 before after 6\n7 🙂 true\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p11_cross_file_checked_arithmetic_and_cast_abort_keep_exact_file_and_utf8_span() {
    for (expression, body, reason) in [
        (
            "a+b",
            "let a:int8=127;let b:int8=1;let x=a+b",
            "integer overflow",
        ),
        (
            "a as uint8",
            "let a:int=300;let x=a as uint8",
            "numeric cast out of range",
        ),
    ] {
        let lib = format!("// 한글 🙂\r\npublic func fail(){{{body};print(\"unreachable\")}}\r\n");
        let start = lib.find(expression).unwrap();
        for profile in ["debug", "release"] {
            let result = module_program(
                "use lib::fail;func main(){fail();print(\"unreachable\")}",
                &lib,
                profile,
            );
            assert!(!result.status.success());
            assert!(result.stdout.is_empty());
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert_eq!(
                stderr.lines().next(),
                Some(
                    format!(
                        "Nova panic: {reason} at file#1:{start}..{}",
                        start + expression.len()
                    )
                    .as_str()
                ),
                "{stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p09_float_native_example_and_rational_operation_oracle_in_o0_o2() {
    for profile in ["debug", "release"] {
        for (source,expected) in [
            (include_str!("../../../examples/floats.nova"),"value=0.75, mixed=2.75, total=3.75\ninf=inf, nan=NaN, negzero=-0, eq=false, ne=true\n"),
            ("const A=0.1;const B:double=-0.0;func main(){print(\"{A} {B}\")}","0.1 -0\n"),
            (include_str!("../../../tools/tests/fixtures/float-native.nova"),include_str!("../../../tools/tests/fixtures/float-native.stdout.txt")),
        ] {
            let result=program_profile(source,profile);
            assert!(result.status.success(),"{profile}: {}",String::from_utf8_lossy(&result.stderr));
            assert_eq!(result.stdout,expected.as_bytes(),"{profile}");
            assert!(result.stderr.is_empty());
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p09_float_native_ieee_abi_order_mutation_and_no_contraction() {
    let source = r#"
func f(a:float)->float{return a}
func d(a:double)->double{return a}
func left()->float{print("left");return 1.0}
func right()->double{print("right");return 2.0}
func main(){
let z=f(0.0);let nz=f(-0.0);let n=z/z;let inf=f(1.0)/z
print("{n} {-n} {inf} {f(1.0)/nz} {n==n} {n!=n} {n<z} {n<=z} {n>z} {n>=z} {z==nz}")
let sub=f(1e-45);print("{sub*f(1.0)} {f(3.4028235e38)*f(2.0)}")
let a=f(16777216.0);let b=f(1.0);let c=f(-16777216.0);print("{(a+b)+c} {a+(b+c)}")
let x=f(1.00000011920928955078125);let y=f(0.99999988079071044921875);let neg=f(-1.0);print("{x*y+neg}")
let aa=d(9007199254740992.0);let bb=d(1.0);let cc=d(-9007199254740992.0);print("{(aa+bb)+cc} {aa+(bb+cc)}")
let dx=d(1.0000000000000002220446049250313080847263336181640625);let dy=d(0.9999999999999997779553950749686919152736663818359375);print("{dx*dy+d(-1.0)}")
let order=left()+right();print("{order}")
var value:float=0.5;let saved="{value}";while value<1.0{value=value+0.25;continue};print("{saved} {value}")
let i:int16=-2;let u:uint32=4294967295;let mix:double=value+i+u;print("{mix}")
print("{f(2097152.25)} {d(562949953421312.25)}")
}

"#;
    let expected="NaN NaN inf -inf false true false false false false true\n0.000000000000000000000000000000000000000000001 inf\n0 1\n0\n0 1\n0\nleft\nright\n3\n0.5 1\n4294967294\n2097152.2 562949953421312.2\n";
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, expected.as_bytes(), "{profile}");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires Windows x64 MSVC Rust linker"]
fn p09_runtime_bits_formatter_oracle_and_host_initialization_o0_o2() {
    let runtime = include_str!(concat!(env!("OUT_DIR"), "/runtime.rs"))
        .lines()
        .filter(|line| !line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/tests/fixtures/float-format.tsv")
        .canonicalize()
        .unwrap();
    let fixture = fixture.to_string_lossy().replace('\\', "/");
    let source = format!(
        r#"
#[allow(dead_code)]mod runtime{{
{runtime}
pub unsafe fn print_value(v:NovaString){{unsafe{{nova_print(v.ptr,v.len,7,11,19);}}}}
}}
#[no_mangle]pub extern "C" fn nova_stage_a_entry(){{}}
fn main(){{
let bad=0xffc0u32;unsafe{{std::arch::asm!("ldmxcsr [{{p}}]",p=in(reg)&bad,options(nostack));}}
runtime::initialize_float_environment();
let mut actual=0u32;unsafe{{std::arch::asm!("stmxcsr [{{p}}]",p=in(reg)&mut actual,options(nostack));}}
assert_eq!(actual,0x1f80);
for row in include_str!("{fixture}").lines(){{
let row:Vec<_>=row.split('\t').collect();let bits=u64::from_str_radix(row[1],16).unwrap();
let mut out=std::mem::MaybeUninit::<runtime::NovaString>::uninit();
unsafe{{if row[0]=="32"{{runtime::nova_format_f32(out.as_mut_ptr(),bits as u32,7,11,19);}}
else{{runtime::nova_format_f64(out.as_mut_ptr(),bits,7,11,19);}}runtime::print_value(out.assume_init());}}
}}
}}
"#
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/runtime-float-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("harness.rs");
    std::fs::write(&path, source).unwrap();
    let expected = include_str!("../../../tools/tests/fixtures/float-format.tsv")
        .lines()
        .map(|row| row.split('\t').nth(2).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    for level in ["0", "2"] {
        let executable = root.join(format!("float-o{level}.exe"));
        let compiler =
            Command::new(std::env::var_os("NOVA_RUSTC").unwrap_or_else(|| "rustc".into()))
                .arg(&path)
                .args([
                    "--edition=2021",
                    "-Cpanic=abort",
                    "-C",
                    &format!("opt-level={level}"),
                    "-o",
                ])
                .arg(&executable)
                .output()
                .unwrap();
        assert!(
            compiler.status.success(),
            "{}",
            String::from_utf8_lossy(&compiler.stderr)
        );
        let result = Command::new(executable).output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, expected.as_bytes());
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p08_char_example_and_global_only_formatter_match_in_both_profiles() {
    for profile in ["debug", "release"] {
        for (source, expected) in [
            (
                include_str!("../../../examples/characters.nova"),
                "letter=가, face=🙂, brace={, ordered=true\n",
            ),
            ("const C='🙂';func main(){print(\"{C}\")}", "🙂\n"),
        ] {
            let result = program_profile(source, profile);
            assert!(
                result.status.success(),
                "{profile}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(result.stdout, expected.as_bytes());
            assert!(result.stderr.is_empty());
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p08_char_utf8_controls_comparison_abi_order_and_string_lifetimes_are_native() {
    let mut source = String::from("func echo(x:char)->char{return x} func left()->char{print(\"left\");return 'a'} func right()->char{print(\"right\");return 'b'} func main(){");
    let mut expected = Vec::new();
    for (i, value) in [
        0u32, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x10ffff, 0x378, 10, 13,
        9, 39, 34, 92, 123, 125,
    ]
    .iter()
    .enumerate()
    {
        source.push_str(&format!("const c{i}:char='\\u{{{value:X}}}';var v{i}:char=echo(c{i});let old{i}=\"{{v{i}}}\";v{i}='x';print(old{i});print(\"{{v{i}}}\");"));
        let scalar = char::from_u32(*value).unwrap();
        expected.extend_from_slice(scalar.encode_utf8(&mut [0; 4]).as_bytes());
        expected.extend_from_slice(b"\nx\n");
    }
    for (i, op) in ["==", "!=", "<", "<=", ">", ">="].iter().enumerate() {
        for (j, (a, b)) in [
            (0x61u32, 0x61u32),
            (0x61, 0x62),
            (0xd7ff, 0xe000),
            (0x10ffff, 0),
        ]
        .iter()
        .enumerate()
        {
            source.push_str(&format!("const c{i}_{j}='\\u{{{a:X}}}'{op}'\\u{{{b:X}}}';let a{i}_{j}=echo('\\u{{{a:X}}}');let b{i}_{j}=echo('\\u{{{b:X}}}');let r{i}_{j}=a{i}_{j}{op}b{i}_{j};print(\"{{c{i}_{j}}} {{r{i}_{j}}}\");"));
            let value = match *op {
                "==" => a == b,
                "!=" => a != b,
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => unreachable!(),
            };
            expected.extend_from_slice(format!("{value} {value}\n").as_bytes());
        }
    }
    source.push_str("let ordered=left()<right();print(\"{ordered}\");var ch='a';while ch<'z'{ch='z';continue};print(\"{ch}\")}");
    expected.extend_from_slice(b"left\nright\ntrue\nz\n");
    for profile in ["debug", "release"] {
        let result = program_profile(&source, profile);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, expected);
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires Windows x64 MSVC Rust linker"]
fn p08_private_runtime_invalid_scalar_aborts_with_source_in_o0_o2() {
    // Compile the actual runtime inside a module; the test supplies its link bridge.
    // This exercises invalid ABI values without introducing a Nova source cast.
    let runtime = include_str!(concat!(env!("OUT_DIR"), "/runtime.rs"))
        .lines()
        .filter(|line| !line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!(
        r#"
#[allow(dead_code)] mod runtime {{
{runtime}
pub unsafe fn print_value(value:NovaString) {{ unsafe {{nova_print(value.ptr,value.len,7,11,19)}} }}
}}
#[no_mangle] pub extern "C" fn nova_stage_a_entry() {{}}
fn main() {{
    let value:u32=std::env::args().nth(1).unwrap().parse().unwrap();
    let mut out=std::mem::MaybeUninit::<runtime::NovaString>::uninit();
    unsafe {{runtime::nova_format_char(out.as_mut_ptr(),value,7,11,19);runtime::print_value(out.assume_init());}}
}}
"#
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/runtime-char-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("harness.rs");
    std::fs::write(&path, source).unwrap();
    for level in ["0", "2"] {
        let executable = root.join(format!("char-o{level}.exe"));
        let compiler =
            Command::new(std::env::var_os("NOVA_RUSTC").unwrap_or_else(|| "rustc".into()))
                .arg(&path)
                .args([
                    "--edition=2021",
                    "-Cpanic=abort",
                    "-C",
                    &format!("opt-level={level}"),
                    "-o",
                ])
                .arg(&executable)
                .output()
                .unwrap();
        assert!(
            compiler.status.success(),
            "{}",
            String::from_utf8_lossy(&compiler.stderr)
        );
        for value in [
            0u32, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x10ffff,
        ] {
            let result = Command::new(&executable)
                .arg(value.to_string())
                .output()
                .unwrap();
            assert!(result.status.success());
            let mut expected = char::from_u32(value).unwrap().to_string().into_bytes();
            expected.push(b'\n');
            assert_eq!(result.stdout, expected);
            assert!(result.stderr.is_empty());
        }
        for value in [0xd800u32, 0xdfff, 0x110000, u32::MAX] {
            let result = Command::new(&executable)
                .arg(value.to_string())
                .output()
                .unwrap();
            assert!(!result.status.success());
            assert!(result.stdout.is_empty());
            assert_eq!(
                result.stderr,
                b"Nova panic: invalid char scalar at file#7:11..19\n"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p07_example_and_all_width_arithmetic_abi_formatting_match_const_in_both_profiles() {
    let mut source = String::new();
    let cases = [
        ("int8", -128i128, 127i128),
        ("uint8", 0, 255),
        ("int16", -32768, 32767),
        ("uint16", 0, 65535),
        ("int32", -2147483648, 2147483647),
        ("uint32", 0, 4294967295),
        ("int64", -9223372036854775808, 9223372036854775807),
        ("uint64", 0, 18446744073709551615),
    ];
    for (i, (ty, _, _)) in cases.iter().enumerate() {
        source.push_str(&format!("func f{i}(x:{ty})->{ty}{{return x}} "));
    }
    source.push_str("func main(){");
    let mut expected = String::new();
    for (i, (ty, min, max)) in cases.iter().enumerate() {
        source.push_str(&format!("let min{i}:{ty}={min};let max{i}:{ty}=f{i}({max});let a{i}:{ty}=7;let b{i}:{ty}=3;const c{i}:{ty}=7+3;let add{i}=a{i}+b{i};let sub{i}=a{i}-b{i};let mul{i}=a{i}*b{i};let div{i}=a{i}/b{i};let rem{i}=a{i}%b{i};let cmp{i}=max{i}>0;print(\"{{min{i}}} {{max{i}}} {{add{i}}} {{sub{i}}} {{mul{i}}} {{div{i}}} {{rem{i}}} {{cmp{i}}} {{c{i}}}\");"));
        expected.push_str(&format!("{min} {max} 10 4 21 2 1 true 10\n"));
        if *min < 0 {
            source.push_str(&format!("let n{i}=-a{i};let q{i}=n{i}/b{i};let r{i}=n{i}%b{i};print(\"{{n{i}}} {{q{i}}} {{r{i}}}\");"));
            expected.push_str("-7 -2 -1\n");
        }
    }
    source.push('}');
    for profile in ["debug", "release"] {
        for (source, expected) in [
            (
                include_str!("../../../examples/integers.nova"),
                "mixed=254, wide=253, min=-9223372036854775808, max=18446744073709551615\n",
            ),
            (source.as_str(), expected.as_str()),
            (
                "const X:uint64=18446744073709551615;func main(){print(\"{X}\")}",
                "18446744073709551615\n",
            ),
        ] {
            let result = program_profile(source, profile);
            assert!(
                result.status.success(),
                "{profile}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(result.stdout, expected.as_bytes());
            assert!(result.stderr.is_empty());
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p07_all_width_abort_boundaries_have_exact_source_in_both_profiles() {
    for (ty, min, max) in [
        ("int8", -128i128, 127i128),
        ("uint8", 0, 255),
        ("int16", -32768, 32767),
        ("uint16", 0, 65535),
        ("int32", -2147483648, 2147483647),
        ("uint32", 0, 4294967295),
        ("int64", -9223372036854775808, 9223372036854775807),
        ("uint64", 0, 18446744073709551615),
    ] {
        let mut cases = vec![
            (max, 1, "a+b"),
            (min, 1, "a-b"),
            (max, 2, "a*b"),
            (1, 0, "a/b"),
            (1, 0, "a%b"),
        ];
        if min < 0 {
            cases.extend([(min, -1, "a/b"), (min, -1, "a%b"), (min, 0, "-a")]);
        }
        for (a, b, expr) in cases {
            let source = format!(
                "func main(){{let a:{ty}={a};let b:{ty}={b};let x={expr};print(\"unreachable\")}}"
            );
            let start = source.find(&format!("={expr};")).unwrap() + 1;
            let zero = b == 0 && matches!(expr, "a/b" | "a%b");
            let reason = if zero {
                "division or remainder by zero"
            } else if ty == "int32" {
                "Int32 overflow"
            } else {
                "integer overflow"
            };
            for profile in ["debug", "release"] {
                let result = program_profile(&source, profile);
                assert!(!result.status.success(), "{ty} {expr} {profile}");
                assert!(result.stdout.is_empty());
                let stderr = String::from_utf8(result.stderr).unwrap();
                assert!(
                    stderr.starts_with("Nova panic:"),
                    "{ty} {expr} {profile}: {stderr}"
                );
                let mut lines = stderr.lines();
                assert_eq!(
                    lines.next(),
                    Some(
                        format!(
                            "Nova panic: {reason} at file#0:{start}..{}",
                            start + expr.len()
                        )
                        .as_str()
                    )
                );
                // P03 CLI also reports Windows abort status when it cannot fit u8.
                assert!(
                    lines.all(|line| line.starts_with("Native process terminated: Some(")),
                    "{stderr}"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p07_result_widening_preserves_operation_width_and_operand_source_order() {
    for profile in ["debug", "release"] {
        let result=program_profile("func f(x:int64)->int64{return x} func g(x:uint64)->uint64{return x} func main(){let a:byte=255;let s:int8=-128;var r:int64=0;r=s;print(\"{f(s)} {g(a)} {r}\")}",profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"-128 255 -128\n");
        let result=program_profile("func a()->int8{print(\"left\");return 100} func b()->uint8{print(\"right\");return 200} func main(){let x:int64=a()+b();print(\"{x}\")}",profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"left\nright\n300\n");
        let result = program_profile(
            "func main(){let a:int8=127;let b:int8=1;let x:int64=a+b}",
            profile,
        );
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("integer overflow"));
        let result = program_profile(
            "func main(){let a:int8=127;let x:int64=a+1;print(\"{x}\")}",
            profile,
        );
        assert!(result.status.success());
        assert_eq!(result.stdout, b"128\n");
    }
}
fn program(source: &str) -> std::process::Output {
    program_profile(source, "debug")
}
fn program_profile(source: &str, profile: &str) -> std::process::Output {
    program_profile_with(source, profile, |_| {})
}

fn program_profile_with(
    source: &str,
    profile: &str,
    configure: impl FnOnce(&mut Command),
) -> std::process::Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let path = root.join("한글 프로그램.nova");
    std::fs::write(&path, source).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_nova"));
    command
        .arg("run")
        .arg(path)
        .args(["--profile", profile])
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure(&mut command);
    let mut child = command.spawn().unwrap();
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > std::time::Duration::from_secs(40) {
            // Kill the test-owned CLI and its native child if a loop regresses.
            let _ = Command::new("taskkill")
                .args(["/PID", &child.id().to_string(), "/T", "/F"])
                .output();
            let _ = child.kill();
            let result = child.wait_with_output().unwrap();
            panic!(
                "Native test timed out: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    child.wait_with_output().unwrap()
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn hello_is_exact_utf8_lf_and_exit_zero() {
    let result = program("func main(){print(\"Hello, Nova\")}");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout, b"Hello, Nova\n");
    assert!(result.stderr.is_empty());
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn global_const_example_is_exact_in_both_native_profiles() {
    for profile in ["debug", "release"] {
        let result = program_profile(
            include_str!("../../../examples/global_constants.nova"),
            profile,
        );
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, "합계: 15, skipped=false\n".as_bytes());
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn global_boundaries_unicode_unit_shadowing_and_runtime_arithmetic_are_native() {
    let source = "func unit(u:()){print(\"unit\")} func get()->int{return MAX} func main(){const MIN=MIN;var MAX=MAX;MAX=MAX-1;print(\"{MIN} {MAX} {DIV} {REM} {SAFE} {get()}\");print(TEXT);unit(U)} const MIN=-2147483648;const MAX=2147483647;const DIV=-7/3;const REM=-7%3;const SAFE=true||(1/0==0);const TEXT=ALIAS;const ALIAS=\"한글\\0🙂\";const U=()";
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "-2147483648 2147483646 -2 -1 true 2147483647\n한글\0🙂\nunit\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn loops_mutable_places_and_nested_jumps_match_in_both_profiles() {
    let nested = "func main(){var i=0;var sum=0;while i<3 {i=i+1;var j=0;while j<4 {j=j+1;if j==2 {continue} if j==3 {break} sum=sum+1} sum=sum+10} print(\"{sum} {i}\")}";
    for profile in ["debug", "release"] {
        for (source, stdout) in [
            (
                include_str!("../../../examples/loops.nova"),
                b"sum=8, index=5\n".as_slice(),
            ),
            (nested, b"33 3\n".as_slice()),
        ] {
            let result = program_profile(source, profile);
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(result.stdout, stdout);
            assert!(result.stderr.is_empty());
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn loop_condition_initializer_and_unreachable_effect_counts_are_native() {
    let source = "func cond(i:int)->bool{print(\"cond {i}\");return i<3} func make(i:int)->int{print(\"init {i}\");return i} func f()->int{var i=0;while cond(i) {let x=make(i);i=i+1;if x<2 {continue}else{return i};print(\"never\")} return 9} func main(){while false {print(\"never\")} print(\"return={f()}\")}";
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            b"cond 0\ninit 0\ncond 1\ninit 1\ncond 2\ninit 2\nreturn=3\n"
        );
        let result = program_profile("func cond(i:int)->bool{print(\"cond\");return i<2} func main(){var i=0;while cond(i) {i=i+1;continue} print(\"{i}\")}", profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"cond\ncond\ncond\n2\n");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn bool_string_unit_mutation_shadowing_and_previous_strings_are_preserved() {
    let source = "func main(){var run=true;var text=\"초기{0}\\0\";let old=text;var unit:()=();var i=0;while run {var text=\"내부 {i}\";print(text);i=i+1;run=i<2;unit=()} text=\"끝 {i}\";print(\"{old}|{text}|{run}\");print(\"done\")}";
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "내부 0\n내부 1\n초기0\0|끝 2|false\ndone\n".as_bytes()
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn runtime_abort_does_not_unwind_live_nova_owners() {
    let source = r#"
        struct Guard { drop { print("unexpected cleanup") } }
        func fail(index: int) {
            let nested = Guard()
            let array = [1]
            print("before")
            let invalid = array[index]
            print("unexpected continuation")
        }
        func main() { let outer = Guard(); fail(1) }
    "#;
    let start = source.find("array[index]").unwrap();
    let end = start + "array[index]".len();
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(!result.status.success(), "{result:?}");
        assert_eq!(result.stdout, b"before\n", "{result:?}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(&format!(
                "Nova panic: Array index out of bounds at file#0:{start}..{end}"
            )),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn repeated_checked_failure_aborts_before_following_effects() {
    for profile in ["debug", "release"] {
        for source in [
            "func main(){var i=2147483646;while true {print(\"{i}\");i=i+1} print(\"never\")}",
            "func main(){var i=1;while 1/i==1 {print(\"body\");i=0} print(\"never\")}",
        ] {
            let result = program_profile(source, profile);
            assert!(!result.status.success());
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(stderr.contains("file#0:"), "{stderr}");
            assert_eq!(
                result.stdout,
                if source.contains("2147483646") {
                    b"2147483646\n2147483647\n".as_slice()
                } else {
                    b"body\n".as_slice()
                }
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn const_example_executes_identically_in_both_profiles() {
    for profile in ["debug", "release"] {
        let result = program_profile(include_str!("../../../examples/constants.nova"), profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, "합계: 15, skipped=false\n".as_bytes());
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn const_boundaries_signed_arithmetic_strings_unit_and_shadowing_are_native() {
    let source = "func value()->int{const base=7;const q=-base/3;const r=-base%3;return q*10+r} func keep(x:()){return x} func main(){const min=-2147483648;const max=2147483647;const text=\"한글\\0\";const alias=(text);const empty=();const skipped=true||(1/0==0);keep(empty);var i=0;while i<2 {const shadow=3;if i==0 {const shadow=shadow+1;print(\"{shadow}\")} i=i+1} print(\"{alias}|{min}|{max}|{value()}|{skipped}\")}";
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "4\n한글\0|-2147483648|2147483647|-21|true\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn interpolation_unicode_nul_and_int_boundaries_are_exact() {
    let result = program(
        "func main(){print(\"한글 A\\0B {-2147483648} {2147483647} {true} {false}\");print(\"\")}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        result.stdout,
        "한글 A\0B -2147483648 2147483647 true false\n\n".as_bytes()
    );
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn call_order_short_circuit_recursion_and_branches_are_native() {
    let result=program("func a()->int{print(\"a\");return 1} func b()->int{print(\"b\");return 2} func sum(x:int,y:int)->int{return x+y} func rhs()->bool{print(\"rhs\");return true} func r(x:int)->int{if x==0{return 0}else{return r(x-1)+1}} func main(){print(\"{sum(a(),b())}\");let x=false&&rhs();let y=true||rhs();print(\"{x} {y} {r(3)}\")}");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout, b"a\nb\n3\nfalse true 3\n");
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn signed_division_remainder_and_safe_edges_are_native() {
    let result=program("func main(){let m=-2147483648;print(\"{-7/3} {-7%3} {7/-3} {7%-3} {m/1} {2147483646+1} {m+1} {2*3} {2-3}\")}");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        result.stdout,
        b"-2 -1 -2 1 -2147483648 2147483647 -2147483647 6 -1\n"
    );
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn all_checked_arithmetic_failures_abort_with_source() {
    for profile in ["debug", "release"] {
        for expression in [
            "2147483647+1",
            "-2147483648-1",
            "2147483647*2",
            "1/0",
            "1%0",
            "-2147483648/-1",
            "-2147483648%-1",
            "-(-2147483648)",
        ] {
            let result = program_profile(
                &format!("func main(){{let x={expression};print(\"must not run\")}}"),
                profile,
            );
            assert!(!result.status.success(), "{expression}");
            assert!(result.stdout.is_empty(), "{expression}");
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(
                stderr.contains("Nova panic:") && stderr.contains("file#0:"),
                "{expression}: {stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn optimized_execution_matches_debug_for_control_and_strings() {
    let source="func b(x:bool)->bool{print(\"rhs\");return !x} func text(x:int)->string{return \"한글 {x}\"} func main(){let x=true||b(false);let y=false&&b(true);print(\"{text(2147483647)} {x} {y} {-7%3}\")} ";
    let debug = program_profile(source, "debug");
    let optimized = program_profile(source, "release");
    assert!(
        debug.status.success(),
        "{}",
        String::from_utf8_lossy(&debug.stderr)
    );
    assert!(
        optimized.status.success(),
        "{}",
        String::from_utf8_lossy(&optimized.stderr)
    );
    assert_eq!(debug.stdout, optimized.stdout);
    assert_eq!(debug.stdout, "한글 2147483647 true false -1\n".as_bytes());
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn repeated_builds_are_deterministic_and_existing_outputs_are_preserved() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-build-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&directory).unwrap();
    let directory = directory.canonicalize().unwrap();
    let source = directory.join("한글 소스.nova");
    std::fs::write(&source, "func main(){print(\"Hello, Nova\")}").unwrap();
    let build = |path: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(path)
            .current_dir(&directory)
            .output()
            .unwrap()
    };
    let first = directory.join("first.exe");
    let second = directory.join("second.exe");
    for path in [&first, &second] {
        let result = build(path);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    assert_eq!(
        std::fs::read(&first).unwrap(),
        std::fs::read(&second).unwrap()
    );
    let before = std::fs::read(&first).unwrap();
    let result = build(&first);
    assert_eq!(result.status.code(), Some(3));
    assert_eq!(std::fs::read(&first).unwrap(), before);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn stdout_io_failure_aborts_with_the_call_span() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-io-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&directory).unwrap();
    let directory = directory.canonicalize().unwrap();
    let source = directory.join("source.nova");
    std::fs::write(&source, "func main(){print(\"hello\")}").unwrap();
    let executable = directory.join("program.exe");
    let built = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&executable)
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let sink = directory.join("readonly.txt");
    std::fs::write(&sink, b"sentinel").unwrap();
    let file = std::fs::File::open(&sink).unwrap();
    let result = Command::new(executable).stdout(file).output().unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("stdout write failed") && stderr.contains("file#0:12..26"),
        "{stderr}"
    );
    assert_eq!(std::fs::read(&sink).unwrap(), b"sentinel");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p10_cast_native_example_and_exact_rational_const_runtime_oracle_o0_o2() {
    for profile in ["debug", "release"] {
        for (source,expected) in [
            (include_str!("../../../examples/casts.nova"),"small=127, whole=127, zero=0, skipped=false\nrounded=16777216, value=2.25, back=2\n"),
            (include_str!("../../../tools/tests/fixtures/cast-native.nova"),include_str!("../../../tools/tests/fixtures/cast-native.stdout.txt")),
            ("func value()->double{print(\"once\");return 127.9}func main(){var x=value() as int8;print(\"{x}\");x=(x as int16+1) as int8}","once\n127\n"),
        ] {
            let result=program_profile(source,profile);
            if source.contains("var x=value()") { assert!(!result.status.success());assert!(String::from_utf8_lossy(&result.stderr).contains("numeric cast out of range")); }
            else {assert!(result.status.success(),"{profile}: {}",String::from_utf8_lossy(&result.stderr));assert!(result.stderr.is_empty());}
            assert_eq!(result.stdout,expected.as_bytes(),"{profile}");
        }
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p10_cast_native_abort_boundaries_nan_infinity_and_full_unicode_span_o0_o2() {
    let mut cases = vec![
        ("int", "int8", "128"),
        ("int", "uint8", "-1"),
        ("uint64", "int64", "18446744073709551615"),
        ("double", "float", "1e100"),
        ("double", "float", "-1e100"),
        ("double", "int64", "1.0/0.0"),
        ("double", "uint64", "-1.0/0.0"),
        ("float", "int64", "1.0/0.0"),
        ("float", "uint64", "-1.0/0.0"),
        ("double", "int64", "9223372036854775808.0"),
        ("double", "uint64", "18446744073709551616.0"),
        ("double", "int8", "128.0"),
        ("double", "int8", "-129.0"),
        ("double", "uint8", "-1.0"),
    ];
    for s in ["float", "double"] {
        for d in [
            "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64",
        ] {
            cases.push((s, d, "0.0/0.0"));
        }
    }
    for profile in ["debug", "release"] {
        for (s, d, value) in &cases {
            let source=format!("func get()->{s}{{print(\"한번🙂\");return {value}}}func main(){{let 실패=get() as {d};print(\"after\")}}");
            let cast = format!("get() as {d}");
            let start = source.find(&cast).unwrap();
            let end = start + cast.len();
            let result = program_profile(&source, profile);
            assert!(!result.status.success());
            assert_eq!(result.stdout, "한번🙂\n".as_bytes());
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert_eq!(
                stderr.lines().next().unwrap(),
                format!("Nova panic: numeric cast out of range at file#0:{start}..{end}"),
                "{profile} {s}->{d} {value}: {stderr}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p10_cast_native_truncation_signed_zero_subnormal_nan_infinity_and_chain_o0_o2() {
    let source = r#"
func d(x:double)->double{return x}
func u(x:uint64)->uint64{return x}
func main(){
let a=d(127.9) as int8;let b=d(-128.9) as int8;let c=d(-0.9) as uint8
let z=d(-0.0) as float;let t=d(-7e-46) as float;let sub=d(1.401298464324817e-45) as float
let inf=d(1.0)/d(0.0);let ni=d(-1.0)/d(0.0);let n=d(0.0)/d(0.0)
print("{a} {b} {c} {z} {t} {sub>0.0} {inf as float} {ni as float} {n as float}")
let i=d(9223372036854774784.0) as int64;let j=d(18446744073709549568.0) as uint64
let k=u(18446744073709551615) as double;let chain=(d(127.9) as int8) as double
let less=d(127.9) as int<128
let skipped=false&&((128 as int8)==0)
print("{i} {j} {k} {chain} {d(-0.0) as int} {less} {skipped}")
}
"#;
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.stderr.is_empty());
        assert_eq!(result.stdout,b"127 -128 0 -0 -0 true inf -inf NaN\n9223372036854774784 18446744073709549568 18446744073709552000 127 0 true false\n");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p12_copy_struct_native_fixture_and_effect_order_o0_o2() {
    for profile in ["debug", "release"] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/native-struct-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        for (name, source) in [
            (
                "main.nova",
                include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/main.nova"),
            ),
            (
                "geometry.nova",
                include_str!(
                    "../../../docs/development-v0.1/struct-proposal-fixtures/geometry.nova"
                ),
            ),
        ] {
            std::fs::write(root.join(name), source).unwrap();
        }
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(root.join("main.nova"))
            .args(["--profile", profile])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "original=21, snapshot=20, shifted=21, tag=🙂\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
        let source = r#"struct Empty{} struct P{var x:int;var y:double;let c:char;let b:bool;let u:();let e:Empty}
func first()->int{print("first");return 1} func second()->double{print("second");return 2.5}
func copy(p:P)->P{return p} func empty()->Empty{return Empty()}
func main(){var p=P(first(),second(),'🙂',true,(),empty());let old=copy(p);while p.x<4{p.x=p.x+1};p.y=3.5;print("{old.x} {p.x} {old.y} {p.y} {old.c} {old.b}")}"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "first\nsecond\n1 4 2.5 3.5 🙂 true\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
        let source = r#"struct Widths{let a:int8;let b:uint8;let c:int16;let d:uint16;let e:int;let f:uint;let g:int64;let h:uint64;let i:float;let j:double}
const C=Widths(-128,255,-32768,65535,-2147483648,4294967295,-9223372036854775808,18446744073709551615,0.5,-0.0)
func echo(v:Widths)->Widths{return v} func main(){let v=echo(C);print("{v.a} {v.b} {v.c} {v.d} {v.e} {v.f} {v.g} {v.h} {v.i} {v.j}")}"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout,b"-128 255 -32768 65535 -2147483648 4294967295 -9223372036854775808 18446744073709551615 0.5 -0\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p12_struct_field_checked_failure_has_exact_utf8_source_o0_o2() {
    let source="// 한글 🙂\nstruct P{let x:int8} func main(){let p=P(127);let n=p.x+1;print(\"unreachable\")}";
    let start = source.find("p.x+1").unwrap();
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert_eq!(
            stderr.lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#0:{start}..{}",
                    start + 5
                )
                .as_str()
            ),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p13_copy_tuple_native_fixture_and_effect_order_o0_o2() {
    for profile in ["debug", "release"] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/native-tuple-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        for (name, source) in [
            (
                "main.nova",
                include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/main.nova"),
            ),
            (
                "tuples.nova",
                include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/tuples.nova"),
            ),
        ] {
            std::fs::write(root.join(name), source).unwrap();
        }
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(root.join("main.nova"))
            .args(["--profile", profile])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "original=21, snapshot=20, shifted=21, one=7, tag=🙂\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
        let source = r#"struct Empty{} struct P{var x:int8;let b:bool}
func first()->int8{print("first");return 1} func second()->double{print("second");return 2.5}
func echo(v:((P,double),Empty,(),char))->((P,double),Empty,(),char){return v}
func main(){var t=echo(((P(first(),true),second()),Empty(),(),'🙂'));let old=t;while t.0.0.x<4{t.0.0.x=t.0.0.x+1};t.0.1=3.5;print("{old.0.0.x} {t.0.0.x} {old.0.1} {t.0.1} {old.3} {old.0.0.b}")}"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "first\nsecond\n1 4 2.5 3.5 🙂 true\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
        let source = r#"const C:(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double)=(-128,255,-32768,65535,-2147483648,4294967295,-9223372036854775808,18446744073709551615,0.5,-0.0)
func echo(v:(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double))->(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double){return v}
func main(){let v=echo(C);print("{v.0} {v.1} {v.2} {v.3} {v.4} {v.5} {v.6} {v.7} {v.8} {v.9}")}"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout,b"-128 255 -32768 65535 -2147483648 4294967295 -9223372036854775808 18446744073709551615 0.5 -0\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p13_tuple_element_checked_failure_has_exact_utf8_source_o0_o2() {
    let source = "// 한글 🙂\nfunc main(){let t:(int8,)=(127,);let n=t.0+1;print(\"unreachable\")}";
    let start = source.find("t.0+1").unwrap();
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert_eq!(
            stderr.lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#0:{start}..{}",
                    start + 5
                )
                .as_str()
            ),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p14_copy_enum_native_fixture_and_effect_order_o0_o2() {
    for profile in ["debug", "release"] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/native-enum-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        for (name, source) in [
            (
                "main.nova",
                include_str!("../../../docs/development-v0.1/enum-proposal-fixtures/main.nova"),
            ),
            (
                "events.nova",
                include_str!("../../../docs/development-v0.1/enum-proposal-fixtures/events.nova"),
            ),
        ] {
            std::fs::write(root.join(name), source).unwrap();
        }
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(root.join("main.nova"))
            .args(["--profile", profile])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            "make\nsum=30, code=7, flag=true\noriginal=empty\nok\n".as_bytes()
        );
        assert!(result.stderr.is_empty());
        let source = r#"struct Z{} enum E{Empty;Data(int8,int16,double,char,(),Z);}
func first()->int8{print("first");return 1}func second()->int16{print("second");return 2}func echo(v:E)->E{return v}
func main(){var holder=(echo(E::Data(first(),second(),2.5,'🙂',(),Z())),);let snapshot=holder;holder.0=E::Empty;var sum=0;
match snapshot.0{E::Empty=>{print("bad")},E::Data(a,b,d,c,_,_)=>{let old=a;holder.0=E::Data(9,9,9.0,'x',(),Z());sum=a+b;print("{old} {sum} {d} {c}")}}
while sum<5{sum=sum+1;match sum==4{true=>{continue},false=>{match holder.0{E::Empty=>{},E::Data(_,_,_,_,_,_)=>{break}}}}}print("{sum}")}"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, "first\nsecond\n1 3 2.5 🙂\n5\n".as_bytes());
        assert!(result.stderr.is_empty());
        let source = r#"enum Widths{Empty;Data(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double,bool,char);}
const C=Widths::Data(-128,255,-32768,65535,-2147483648,4294967295,-9223372036854775808,18446744073709551615,0.5,-0.0,true,'🙂')
func echo(v:Widths)->Widths{return v}func main(){match echo(C){Widths::Empty=>{},Widths::Data(a,b,c,d,e,f,g,h,i,j,k,l)=>{print("{a} {b} {c} {d} {e} {f} {g} {h} {i} {j} {k} {l}")}}}"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout,"-128 255 -32768 65535 -2147483648 4294967295 -9223372036854775808 18446744073709551615 0.5 -0 true 🙂\n".as_bytes());
        assert!(result.stderr.is_empty());
        // Payload-free enums, Unit-only payload, two nested nominal sums and
        // all-return arms verify default tag alignment and return CFG joins.
        let source = r#"enum Inner{A;B;}enum Outer{No;Yes(Inner,());}func score(v:Outer)->int{match v{Outer::No=>{return 0},Outer::Yes(i,_)=>{match i{Inner::A=>{return 1},Inner::B=>{return 2}}}}}func main(){print("{score(Outer::Yes(Inner::B,()))} {score(Outer::No)}")}"#;
        let result = program_profile(source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"2 0\n");
        assert!(result.stderr.is_empty());
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p14_enum_payload_checked_failure_has_exact_utf8_source_o0_o2() {
    let source = "// 한글 🙂\nenum E{A(int8);B;}func main(){match E::A(127){E::A(x)=>{let n=x+1;print(\"unreachable\")},E::B=>{}}}";
    let start = source.find("x+1").unwrap();
    for profile in ["debug", "release"] {
        let result = program_profile(source, profile);
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert_eq!(
            stderr.lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#0:{start}..{}",
                    start + 3
                )
                .as_str()
            ),
            "{stderr}"
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p15_copy_option_result_fixture_numeric_payloads_effect_order_and_snapshot_o0_o2() {
    for profile in ["debug", "release"] {
        let main = include_str!(
            "../../../docs/development-v0.1/option-result-proposal-fixtures/main.nova"
        )
        .replace("values::", "lib::");
        let r = module_program(
            &main,
            include_str!(
                "../../../docs/development-v0.1/option-result-proposal-fixtures/values.nova"
            ),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stderr.is_empty());
        assert_eq!(r.stdout,b"maybe\nsome=7\noriginal=none\nsuccess=8, flag=true\nerror=-1\nnested=none\nprivate=9\nunit=success\n");
        let source = r#"struct H{var v:Result<int8,bool>}func value()->int8{print("value");return 7}func echo(v:Result<int8,bool>)->Result<int8,bool>{return v}
func score(v:int??)->int{match v{none=>{return 0},Option::Some(inner)=>{match inner{none=>{return 1},Option::Some(x)=>{return x}}}}}
func main(){var p=(H(echo(Result::Success(value()))),);let old=p;p.0.v=Result::Error(true);match old.0.v{Result::Success(x)=>{p.0.v=Result::Success(9);print("{x}")},Result::Error(_)=>{}}var n=0;while n<3{n=n+1;match p.0.v{Result::Success(_)=>{if n==2{continue}if n==3{break}},Result::Error(_)=>{break}}}print("{n} {score(Option::Some(none))} {score(none)} {score(Option::Some(Option::Some(8)))}");let u:Result<(),uint64>=Result::Error(18446744073709551615);match u{Result::Success(_)=>{},Result::Error(e)=>{print("{e}")}}}"#;
        let r = program_profile(source, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"value\n7\n3 1 0 8\n18446744073709551615\n");
        assert!(r.stderr.is_empty());
        let source = r#"const C:Option<(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double,bool,char)>=Option::Some((-128,255,-32768,65535,-2147483648,4294967295,-9223372036854775808,18446744073709551615,0.5,-0.0,true,'🙂'))
func echo(v:Option<(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double,bool,char)>)->Option<(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double,bool,char)>{return v}
func main(){match echo(C){none=>{},Option::Some(t)=>{print("{t.0} {t.1} {t.2} {t.3} {t.4} {t.5} {t.6} {t.7} {t.8} {t.9} {t.10} {t.11}")}}}"#;
        let r = program_profile(source, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout,"-128 255 -32768 65535 -2147483648 4294967295 -9223372036854775808 18446744073709551615 0.5 -0 true 🙂\n".as_bytes());
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p15_option_payload_checked_failure_has_exact_utf8_source_o0_o2() {
    let source="// 한글 🙂\nfunc main(){let x:int8?=Option::Some(127);match x{none=>{},Option::Some(y)=>{let n=y+1;print(\"unreachable\")}}}";
    let start = source.find("y+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert!(!r.status.success());
        assert!(r.stdout.is_empty());
        let stderr = String::from_utf8(r.stderr).unwrap();
        assert_eq!(
            stderr.lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#0:{start}..{}",
                    start + 3
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p16_native_try_fixture_scalar_mixed_payloads_effects_and_string_arena_o0_o2() {
    for profile in ["debug", "release"] {
        let main = include_str!("../../../docs/development-v0.1/try-proposal-fixtures/main.nova")
            .replace("effects::", "lib::");
        let r = module_program(
            &main,
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/effects.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stderr.is_empty());
        assert_eq!(r.stdout,b"start\nleaf\nsecond\nafter\nok=8\nstart\nleaf\nerror=-1\nleaf\nnested=7\nleaf\nnested-error=-1\nping\nunit=success\nsnapshot=9\nshort=false\nleaf\nleaf\nloop=7\n");
        let source = r#"const C:Result<(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double,bool,char),()>=Result::Success((-128,255,-32768,65535,-2147483648,4294967295,-9223372036854775808,18446744073709551615,0.5,-0.0,true,'🙂'))
func peel(r:Result<(int8,uint8,int16,uint16,int,uint,int64,uint64,float,double,bool,char),()>)->Result<bool,()>{let t=try r;print("{t.0} {t.1} {t.2} {t.3} {t.4} {t.5} {t.6} {t.7} {t.8} {t.9} {t.10} {t.11}");return Result::Success(t.10)}
func unit(r:Result<(),()>)->Result<(),()>{try r;return Result::Success(())}
func saved()->string{print("saved");return "kept"}
func later()->int16{print("later");return 1}
func combine(a:int16,b:int16)->int16{return a+b}
func fail(s:string,r:Result<int8,char>)->Result<int16,char>{print("before={s}");let n:int16=try r;print("after={s}");return Result::Success(n)}
func relay(s:string)->Result<int16,char>{let n=combine(try fail("{s}",Result::Error('🙂')),later());return Result::Success(n)}
func main(){match peel(C){Result::Success(b)=>{print("ok={b}")},Result::Error(_)=>{}}match unit(Result::Error(())){Result::Success(_)=>{},Result::Error(_)=>{print("unit=error")}}let s=saved();match relay(s){Result::Success(_)=>{},Result::Error(c)=>{print("error={c}, saved={s}")}}}"#;
        let r = program_profile(source, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stderr.is_empty());
        assert_eq!(r.stdout,"-128 255 -32768 65535 -2147483648 4294967295 -9223372036854775808 18446744073709551615 0.5 -0 true 🙂\nok=true\nunit=error\nsaved\nbefore=kept\nerror=🙂, saved=kept\n".as_bytes());
        let main = r#"use lib::get;func f(flag:bool)->Result<int8,bool>{let n=try get(flag);return Result::Success(n)}func main(){match f(false){Result::Success(_)=>{},Result::Error(b)=>{print("{b}")}}match f(true){Result::Success(n)=>{print("{n}")},Result::Error(_)=>{}}}"#;
        let lib = r#"private struct Hidden{let n:int8}public func get(flag:bool)->Result<int8,bool>{let h=Hidden(9);if flag{return Result::Success(h.n)}else{return Result::Error(true)}}"#;
        let r = module_program(main, lib, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"true\n9\n");
        assert!(r.stderr.is_empty());
        let main = r#"use lib::get;use lib::describe;func main(){match get(false){Result::Success(_)=>{},Result::Error(e)=>{print(describe(e))}}match get(true){Result::Success(n)=>{print("{n}")},Result::Error(_)=>{}}}"#;
        let lib = r#"private struct Hidden{let n:int8;let tag:char}private func inner(flag:bool)->Result<bool,Hidden>{if flag{return Result::Success(true)}else{return Result::Error(Hidden(-9,'🙂'))}}public func get(flag:bool)->Result<int8,Hidden>{let b=try inner(flag);return Result::Success(9)}public func describe(h:Hidden)->string{return "hidden={h.n} {h.tag}"}"#;
        let r = module_program(main, lib, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "hidden=-9 🙂\n9\n".as_bytes());
        assert!(r.stderr.is_empty());
        let source = r#"func cond(flag:bool)->Result<bool,bool>{print("cond");if flag{return Result::Success(true)}else{return Result::Error(false)}}func tryLoop(flag:bool)->Result<int,bool>{while try cond(flag){print("body");break}print("done");return Result::Success(7)}func nested(r:Result<Result<int,bool>,bool>)->Result<int,bool>{return try r}func main(){match tryLoop(false){Result::Success(_)=>{},Result::Error(b)=>{print("error={b}")}}match tryLoop(true){Result::Success(n)=>{print("loop={n}")},Result::Error(_)=>{}}let r:Result<Result<int,bool>,bool>=Result::Success(Result::Error(true));match nested(r){Result::Success(_)=>{},Result::Error(b)=>{print("nested={b}")}}}"#;
        let r = program_profile(source, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(
            r.stdout,
            b"cond\nerror=false\ncond\nbody\ndone\nloop=7\nnested=true\n"
        );
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p16_try_success_checked_failure_keeps_exact_utf8_span_o0_o2() {
    let source="// 한글 🙂\nfunc f(r:Result<int8,bool>)->Result<int8,bool>{let x=try r;return Result::Success(x+1)}func main(){let r:Result<int8,bool>=Result::Success(127);let n=f(r)}";
    let start = source.find("x+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert!(!r.status.success());
        assert!(r.stdout.is_empty());
        let stderr = String::from_utf8(r.stderr).unwrap();
        assert_eq!(
            stderr.lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#0:{start}..{}",
                    start + 3
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p17_native_named_fixture_context_effects_try_and_private_abi_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/named-arguments-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected=b"right\nleft\nreverse=702\npositional\nnamed\nmixed=102\nsecond\nfirst\ntext=first/second\nunit=3\nunicode=304\nminimum=-12500\ncopy=4/5\noption=7\nleaf\nlater\nafter\nsuccess=102\nleaf\nerror=-1\nbefore\nleaf\nprior-error=-1\nshort=false\n";
    for profile in ["debug", "release"] {
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(fixtures.join("main.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .args(["--profile", profile])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, expected);
        assert!(result.stderr.is_empty());
        for name in [
            "function_print_shadow.nova",
            "forward_recursive_grouped.nova",
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert!(r.stdout.is_empty() && r.stderr.is_empty());
        }
        let source = r#"struct S{let n:int8;let c:char}func takeValue(s:S,t:(int8,char),u:(),r:Result<int8,bool>)->int8{print("{s.n} {s.c} {t.0} {t.1}");match r{Result::Success(n)=>{return n},Result::Error(_)=>{return 0}}}func make()->S{print("struct");return S(3,'🙂')}func numbers(a:float,b:double,c:uint64,d:int16){print("{a} {b} {c} {d}")}func main(){let n=takeValue(r:Result::Success(7),u:(),t:(2,'가'),s:make());print("value={n}");numbers(d:300,c:18446744073709551615,b:1e100,a:0.5)}"#;
        let r = program_profile(source, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stderr.is_empty());
        assert_eq!(
            String::from_utf8(r.stdout).unwrap(),
            format!(
                "struct\n3 🙂 2 가\nvalue=7\n0.5 1{} 18446744073709551615 300\n",
                "0".repeat(100)
            )
        );
        let main = r#"use lib::compute as renamed;func main(){let n=renamed(right:2,left:1);print("{n}")}"#;
        let lib="private func hidden(a:int8,b:int8)->int8{return a+a+b}public func compute(left:int8,right:int8)->int8{return hidden(b:right,a:left)}";
        let r = module_program(main, lib, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"4\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p17_native_named_argument_overflow_preserves_effect_order_and_span_o0_o2() {
    let source="// 한글 🙂\nfunc first()->int8{print(\"first\");return 1}func second()->int8{print(\"second\");return 127}func joined(left:int8,right:int8){print(\"callee\")}func main(){joined(right:first(),left:second()+1)}";
    let start = source.find("second()+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert!(!r.status.success());
        assert_eq!(r.stdout, b"first\nsecond\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#0:{start}..{}",
                    start + 10
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p18_native_default_fixture_scope_contexts_effects_try_and_private_abi_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/default-arguments-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="defaults=620\nright\nnamed=602\nleft\npositional=120\nsecond\nfirst\nreverse=702\nholes=456\ntext=default/provided\nunit=3\ncopy=4/🙂\noption=none\nresult=7\nleaf\nafter\nsuccess=602\nleaf\nerror=-1\nshort=false\n";
    for profile in ["debug", "release"] {
        for (name, expected) in [
            ("main.nova", expected),
            ("unicode_print_shadow.nova", ""),
            ("forward_recursive_grouped.nova", ""),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, expected.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let source = r#"struct Box{let n:int8}enum Choice{One(Box)}
func defaults(a:int8=-128,b:uint8=255,c:int16=-32768,d:uint16=65535,e:int32=-2147483648,f:uint32=4294967295,g:int64=-9223372036854775808,h:uint64=18446744073709551615,i:float=0.5,j:double=-0.0,k:char='🙂',flag:bool=true,u:()=(),text:string="x\0🙂",s:Box=Box(7),choice:Choice=Choice::One(Box(8)),t:(int8,bool)=(9,false),r:Result<int8,()>=Result::Success(10)){
print("{a}/{b}/{c}/{d}/{e}/{f}/{g}/{h}/{i}/{j}/{k}/{flag}");print("{text}/{s.n}/{t.0}/{t.1}");match choice{Choice::One(v)=>{print("choice={v.n}")}}match r{Result::Success(n)=>{print("result={n}")},Result::Error(_)=>{}}}
func main(){defaults();defaults(a:1,text:"override")}"#;
        let r = program_profile(source, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stderr.is_empty());
        let expected="-128/255/-32768/65535/-2147483648/4294967295/-9223372036854775808/18446744073709551615/0.5/-0/🙂/true\nx\0🙂/7/9/false\nchoice=8\nresult=10\n1/255/-32768/65535/-2147483648/4294967295/-9223372036854775808/18446744073709551615/0.5/-0/🙂/true\noverride/7/9/false\nchoice=8\nresult=10\n";
        assert_eq!(r.stdout, expected.as_bytes());
        let main="use lib::show;use lib::saved;use lib::early;func main(){let text=saved();match early(){Result::Success(_)=>{},Result::Error(_)=>{}}show();print(text)}";
        let lib="private struct H{private let value:int8}public func show(value:H=H(7)){print(\"private={value.value}\")}public func saved(value:string=\"kept\")->string{return value}func leaf()->Result<int,bool>{return Result::Error(true)}func sum(a:int=99,b:int)->int{return a+b}public func early()->Result<int,bool>{let x=sum(b:try leaf());return Result::Success(x)}";
        let r = module_program(main, lib, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"private=7\nkept\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p18_default_callee_overflow_has_exact_cross_file_span_and_effects_o0_o2() {
    let main="use lib::overflow;func effect(){print(\"provided\")}func main(){overflow(marker:effect());print(\"after\")}";
    let lib="// 한글 🙂\npublic func overflow(value:int8=127,marker:()=()){let x=value+1;print(\"callee-after\")}";
    let start = lib.find("value+1").unwrap();
    for profile in ["debug", "release"] {
        let r = module_program(main, lib, profile);
        assert!(!r.status.success());
        assert_eq!(r.stdout, b"provided\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#1:{start}..{}",
                    start + 7
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p19_native_range_loop_fixture_edges_effects_snapshots_jumps_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/range-loop-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for profile in ["debug", "release"] {
        for (name,expected) in [("main.nova","range=8\nstart\nend\nbounds=23\nempty-start\nempty-end\nempty=0\nmaximum=2/255\nmixed=0\nshadow=99/3\nnested=4\nloop=3\ntry-start\ntry-end\ntry-ok=3\ntry-start\ntry-end\ntry-error=-1\n"),("unicode_scope_and_snapshots.nova",""),("integer_edges_and_mixed_jumps.nova","")] {
            let r=Command::new(env!("CARGO_BIN_EXE_nova")).arg("run").arg(root.join(name)).args(["--profile",profile]).current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).output().unwrap();
            assert!(r.status.success(),"{name}: {}",String::from_utf8_lossy(&r.stderr));assert_eq!(r.stdout,expected.as_bytes());assert!(r.stderr.is_empty());
        }
        let edges = [
            ("int8", "-128", "127"),
            ("uint8", "0", "255"),
            ("int16", "-32768", "32767"),
            ("uint16", "0", "65535"),
            ("int32", "-2147483648", "2147483647"),
            ("uint32", "0", "4294967295"),
            ("int64", "-9223372036854775808", "9223372036854775807"),
            ("uint64", "0", "18446744073709551615"),
        ];
        // Distinct helper functions keep each type's declarations in their own scope.
        let mut source = String::new();
        let mut calls = String::new();
        for (n, lo, hi) in edges {
            source.push_str(&format!("func test_{n}(){{const LOW:{n}={lo};const HIGH:{n}={hi};var count=0;for i in LOW until LOW+1{{count=count+1}}for i in HIGH through HIGH{{count=count+1;continue}}for i in HIGH through HIGH{{count=count+1}}for i in HIGH until HIGH{{count=100}}for i in HIGH through LOW{{count=100}}print(\"{n}={{count}}\")}}"));
            calls.push_str(&format!("test_{n}();"));
        }
        source.push_str(&format!("func main(){{{calls}}}"));
        let result = program_profile(&source, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            result.stdout,
            b"int8=3\nuint8=3\nint16=3\nuint16=3\nint32=3\nuint32=3\nint64=3\nuint64=3\n"
        );
        assert!(result.stderr.is_empty());
        let early="func edge(ok:bool,tag:string)->Result<int,bool>{print(tag);if ok{return Result::Success(1)}return Result::Error(true)}func f()->Result<int,bool>{for i in try edge(false,\"start\") until try edge(true,\"end\"){print(\"body\")}return Result::Success(0)}func main(){match f(){Result::Success(_)=>{},Result::Error(_)=>{print(\"error\")}}}";
        let result = program_profile(early, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"start\nerror\n");
        assert!(result.stderr.is_empty());
        let returns="func f()->int{for i in 1 through 3{loop{if i==2{return i}break}}return 9}func main(){print(\"{f()}\")}";
        let result = program_profile(returns, profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"2\n");
        let result=program_profile("struct S{let n:int;}func main(){var text=\"first{0}\";let saved=text;var unit:()=();for i in 0 through 1 {let s=S(i);let t=(s,i);text=\"next{t.0.n}\";unit=()}loop{unit=();break}print(\"{saved}/{text}\")}",profile);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"first0/next1\n");
        assert!(result.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p19_range_loop_checked_failure_exact_cross_file_utf8_spans_and_effects_o0_o2() {
    for profile in ["debug", "release"] {
        for (body,expression,stdout) in [
        ("let 値:int8=127;for i in begin() until 値+1{print(\"body\")}","値+1","start\n"),
        ("let 値:int8=127;for i in 値+1 until 値{print(\"body\")}","値+1",""),
        ("let 値:int8=127;for i in 0 through 1{print(\"before\");let bad=値+1;print(\"after\")}","値+1","before\n"),
    ] {
        let lib=format!("// 한글 🙂\nfunc begin()->int8{{print(\"start\");return 0}}public func fail(){{{body}}}");let start=lib.find(expression).unwrap();
        let result=module_program("use lib::fail;func main(){fail();print(\"after-main\")}",&lib,profile);
        assert!(!result.status.success());assert_eq!(result.stdout,stdout.as_bytes());
        assert_eq!(String::from_utf8(result.stderr).unwrap().lines().next(),Some(format!("Nova panic: integer overflow at file#1:{start}..{}",start+expression.len()).as_str()));
    }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p20_native_exists_fixture_truthiness_effects_snapshots_contexts_and_try_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/exists-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="basic=true/false\npayload=true/true\nnested=true/true\nconst=true/true\ndefault=true\nonce\nonce=true\nshort=false/true\nsnapshot=true/false\ntuple=true\nnegate=true\nsecond\nfirst\norder=false\ntry\ntry-ok=true\ntry\ntry-error=-1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("newline_and_shadow.nova", ""),
            ("skipped_abort.nova", ""),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let mut widths = String::new();
        let mut calls = String::new();
        let mut expected_widths = String::new();
        for (name, min, max) in [
            ("int8", "-128", "127"),
            ("uint8", "0", "255"),
            ("int16", "-32768", "32767"),
            ("uint16", "0", "65535"),
            ("int32", "-2147483648", "2147483647"),
            ("uint32", "0", "4294967295"),
            ("int64", "-9223372036854775808", "9223372036854775807"),
            ("uint64", "0", "18446744073709551615"),
        ] {
            widths.push_str(&format!(
                "func present_{name}(value:{name}?)->bool{{return value exists}}"
            ));
            calls.push_str(&format!("print(\"{name}={{present_{name}(Option::Some({min}))}}/{{present_{name}(Option::Some({max}))}}/{{present_{name}(none)}}\");"));
            expected_widths.push_str(&format!("{name}=true/true/false\n"));
        }
        widths.push_str(&format!("func main(){{{calls}}}"));
        let r = program_profile(&widths, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, expected_widths.as_bytes());
        assert!(r.stderr.is_empty());
        let source = r#"struct S{let n:int}enum E{V(S)}
func main(){let zero:double?=Option::Some(-0.0);let character:char?=Option::Some('\0');let result:Result<int,()>?=Option::Some(Result::Error(()));print("values={zero exists}/{character exists}/{result exists}");var value:int?=Option::Some(0);var count=0;while value exists{count=count+1;value=none}loop{if !value exists{break}}for i in 0 until 2{let e:E?=Option::Some(E::V(S(i)));if e exists{count=count+1}}print("loops={count}");match value exists{true=>{print("bad")},false=>{print("absent")}}}"#;
        let r = program_profile(source, profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"values=true/true/true\nloops=3\nabsent\n");
        assert!(r.stderr.is_empty());
        let r=module_program("use lib::fail;func main(){match fail(){Result::Success(_)=>{},Result::Error(_)=>{print(\"error\")}}}",
            "func leaf()->Result<int?,bool>{print(\"leaf\");return Result::Error(true)}public func fail()->Result<bool,bool>{let b=(try leaf()) exists;print(\"after\");return Result::Success(b)}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"leaf\nerror\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p20_exists_operand_abort_cross_file_utf8_span_and_effects_o0_o2() {
    for profile in ["debug", "release"] {
        let lib="// 한글 🙂\nfunc danger()->int?{let 値:int8=127;return Option::Some((値+1) as int)}public func fail(){print(\"before\");let present=danger() exists;print(\"after\")}";
        let start = lib.find("値+1").unwrap();
        let r = module_program(
            "use lib::fail;func main(){fail();print(\"after-main\")}",
            lib,
            profile,
        );
        assert!(!r.status.success());
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#1:{start}..{}",
                    start + "値+1".len()
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p21_native_alias_fixture_opaque_scope_canonical_abi_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/alias-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for profile in ["debug", "release"] {
        for (name, output) in [
            (
                "main.nova",
                "small=7\npair=7/2\nexists=true\nflag=on\ncast=7\ntext=한글\ntry=true\nerror=-1\n",
            ),
            ("multiline.nova", ""),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r=module_program("use lib::A;use lib::factory;use lib::read;type T=bool;func echo(x:A)->A{return x}func main(){print(\"opaque={read(echo(factory()))}\")}", "type T=int8;private struct Hidden{private let n:T}public type A=Hidden;public func factory()->A{return Hidden(7)}public func read(x:A)->T{return x.n}", profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"opaque=7\n");
        assert!(r.stderr.is_empty());
        let r=program_profile("type N=uint8;type C=char;type F=double;type U=();type T=(N,C,F,U);type O=Option<T>;const VALUE:T=(255,'🙂',-0.0,());func f(x:T=VALUE)->O{return Option::Some(x)}func main(){match f(){Option::Some(t)=>{print(\"{t.0}/{t.1}/{t.2}\")},Option::None=>{}}}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "255/🙂/-0\n".as_bytes());
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p21_alias_checked_abort_cross_file_utf8_span_o0_o2() {
    for profile in ["debug", "release"] {
        let lib="// 한글 🙂\ntype Small=int8;public func fail(){print(\"before\");let 値:Small=127;let bad=値+1;print(\"after\")}";
        let start = lib.find("値+1").unwrap();
        let r = module_program(
            "use lib::fail;func main(){fail();print(\"after-main\")}",
            lib,
            profile,
        );
        assert!(!r.status.success());
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#1:{start}..{}",
                    start + "値+1".len()
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p22_native_methods_receiver_default_try_opaque_and_abi_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/method-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for profile in ["debug", "release"] {
        for (name,output) in [("main.nova","sum=8\nalias=7\ncopy=3/5\ntext=3/4\nprivate=3\nmember-main=4\ntuple=7\nreceiver\narg\norder=9\nfetch\nafter\nok=11\nfetch\nerror=-1\n"),("newline_and_self.nova","")] {
            let r=Command::new(env!("CARGO_BIN_EXE_nova")).arg("run").arg(fixtures.join(name)).arg("--source-root").arg(&fixtures).args(["--profile",profile]).current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).output().unwrap();
            assert!(r.status.success(),"{}",String::from_utf8_lossy(&r.stderr));assert_eq!(r.stdout,output.as_bytes());assert!(r.stderr.is_empty());
        }
        let r=module_program("use lib::factory;func main(){let p=factory();print(p.text())}","private struct Hidden{private let x:int;public func text(self)->string{return self.secret()};private func secret(self)->string{return \"{self.x}\"}}public func factory()->Hidden{return Hidden(7)}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"7\n");
        assert!(r.stderr.is_empty());
        let r=program_profile("struct P{var x:int;func rec(self,n:int)->int{if n==0{return self.x}else{return self.rec(n-1)}}func copied(self)->P{var p=self;p.x=9;return p}func payload(self,f:double,c:char)->(double,char,Option<int>){return (f,c,Option::Some(self.x))}}func main(){let p=P(3);let q=p.copied();let t=p.payload(1.5,'🙂');print(\"{p.rec(4)}/{q.x}/{p.x}/{t.0}/{t.1}/{t.2 exists}\")}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "3/9/3/1.5/🙂/true\n".as_bytes());
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p22_method_abort_skips_arguments_and_cross_file_utf8_source_o0_o2() {
    for profile in ["debug", "release"] {
        let lib="// 한글 🙂\npublic struct P{public let x:int8;public func fail(self,n:int8=0)->int8{return self.x+1}}public func make()->P{print(\"before\");let p=P(127);let x=p.fail();print(\"after\");return p}";
        let start = lib.find("self.x+1").unwrap();
        let r=module_program("use lib::make;func arg()->int8{print(\"arg\");return 1}func main(){let v=make().fail(arg());print(\"after-main\")}",lib,profile);
        assert!(!r.status.success());
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#1:{start}..{}",
                    start + "self.x+1".len()
                )
                .as_str()
            )
        );
        let source = include_str!(
            "../../../docs/development-v0.1/method-proposal-fixtures/method_abort.nova"
        );
        let r = program_profile(source, profile);
        assert!(!r.status.success());
        assert_eq!(r.stdout, b"before\n");
        let start = source.find("self.x+1").unwrap();
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: integer overflow at file#0:{start}..{}",
                    start + "self.x+1".len()
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p23_native_named_constructors_const_defaults_try_and_aggregate_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/struct-named-arguments-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="y\nx\norder=1/2\nprefix\nnamed\nmixed=3/4\nmapped=7/300\ndefault=5/6\nconst=3/20\nnested=3/true/한/true\nself=7\nprivate=8\nempty=0\ncopy=1/6\nfetch\nlater\nconstructed\nok=1\nfetch\nerror=-1\n";
    for profile in ["debug", "release"] {
        for (name, out) in [
            ("main.nova", expected),
            ("multiline.nova", ""),
            ("value_namespace.nova", ""),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, out.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            r#"struct P{let unit:();let flag:bool;let value:float32}struct Q{let p:P;let pair:(char,double)}func use_unit(v:()){}func main(){let p=P(value:1.5,flag:true,unit:());let q=Q(pair:('🙂',2.5),p:p);use_unit(q.p.unit);print("{q.p.value}/{q.p.flag}/{q.pair.0}/{q.pair.1}")}"#,
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "1.5/true/🙂/2.5\n".as_bytes());
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p23_constructor_abort_uses_first_source_value_and_skips_later_o0_o2() {
    let source=include_str!("../../../docs/development-v0.1/struct-named-arguments-proposal-fixtures/constructor_abort.nova");
    let at = source.find("n+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(format!("Nova panic: integer overflow at file#0:{at}..{}", at + 3).as_str())
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p24_native_nested_copy_patterns_product_union_scope_try_jumps_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/nested-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nnested=7\npacket=9/false/한\nsnapshot=true/6\noriginal=false/false\nsingle=true\nunit\nclassify=3\nafter try\nok=4\nerror=5\nloop=2\n";
    for profile in ["debug", "release"] {
        for (name, out) in [
            ("main.nova", expected),
            ("partial_overlap.nova", "partial\n"),
            ("union_coverage.nova", "union\n"),
            ("bare_binder.nova", "binder=2\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, out.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r=program_profile("func partial(v:(bool,bool))->int{match v{(true,_)=>{return 10},(_,true)=>{return 20},(false,false)=>{return 30}}}func main(){print(\"{partial((false,false))}/{partial((false,true))}/{partial((true,false))}/{partial((true,true))}\")}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"30/20/10/10\n");
        assert!(r.stderr.is_empty());
        let r=program_profile("enum E{Empty;Int(int8);Flag(bool)}func f(v:(Option<E>,Option<E>))->int8{match v{(Option::Some(E::Int(a)),Option::Some(E::Int(b)))=>{return a-b},(Option::Some(E::Flag(true)),_)=>{return 1},_=>{return 0}}}func main(){print(\"{f((Option::Some(E::Int(7)),Option::Some(E::Int(2))))}/{f((none,none))}/{f((Option::Some(E::Empty),none))}/{f((Option::Some(E::Flag(true)),none))}\")}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"5/0/0/1\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p24_nested_payload_abort_exact_utf8_span_and_arm_effect_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/nested-pattern-proposal-fixtures/nested_abort.nova"
    );
    let at = source.find("n+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(format!("Nova panic: integer overflow at file#0:{at}..{}", at + 3).as_str())
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p25_native_guard_order_snapshot_try_scope_loops_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/guard-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\ng1\ng2\nselected=7\ng3\nfallback\nsnapshot-guard\nsnapshot=true/6\noriginal=false/6\nprobe\nworker-fallback\nok=9\nprobe\nerror=5\nloop=2\nunit\n";
    for profile in ["debug", "release"] {
        for (name, out) in [
            ("main.nova", expected),
            ("literal_guards.nova", "unguarded\n"),
            ("multiline.nova", "multiline\n"),
            ("binder_scope.nova", "binder=2\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, out.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r=program_profile("func partial(v:(bool,bool))->int{match v{(true,_) if false=>{return 10},(_,true) if true=>{return 20},_=>{return 30}}}func main(){print(\"{partial((false,false))}/{partial((false,true))}/{partial((true,false))}/{partial((true,true))}\")}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"30/20/30/20\n");
        assert!(r.stderr.is_empty());
        let r=program_profile("enum E{Empty;Int(int8);Flag(bool)}func f(v:(Option<E>,Option<E>))->int8{match v{(Option::Some(E::Int(a)),Option::Some(E::Int(b))) if a>b=>{return a-b},(Option::Some(E::Flag(flag)),_) if flag=>{return 1},_=>{return 0}}}func main(){print(\"{f((Option::Some(E::Int(7)),Option::Some(E::Int(2))))}/{f((none,none))}/{f((Option::Some(E::Empty),none))}/{f((Option::Some(E::Flag(true)),none))}\")}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"5/0/0/1\n");
        assert!(r.stderr.is_empty());
        let r=program_profile("struct P{let x:int8;func positive(self,limit:int8=0)->bool{print(\"method\");return self.x>limit}}func mark(name:string,value:bool)->bool{print(name);return value}func main(){match (P(7),Option::Some(true)){(p,Option::Some(flag)) if p.positive(limit:1)&&mark(\"rhs\",flag)=>{print(\"method-body\")},_=>{print(\"wrong\")}}match false{flag if mark(\"left\",false)&&mark(\"skipped\",true)=>{print(\"wrong\")},_=>{print(\"short\")}}match false{flag if mark(\"left2\",true)||mark(\"skipped\",true)=>{print(\"or-body\")},_=>{print(\"wrong\")}}}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(
            r.stdout,
            b"method\nrhs\nmethod-body\nleft\nshort\nleft2\nor-body\n"
        );
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p25_guard_abort_exact_utf8_span_and_skipped_fallback_o0_o2() {
    let source =
        include_str!("../../../docs/development-v0.1/guard-proposal-fixtures/guard_abort.nova");
    let at = source.find("x+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(format!("Nova panic: integer overflow at file#0:{at}..{}", at + 3).as_str())
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p26_native_destructuring_single_evaluation_snapshot_scope_try_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/destructuring-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="initializer\nnested=7/true/한\npair\npair=3/false\ncopy=5/true/6\noriginal=9\nsingle=true\nunit-call\nshadow=3\nlegacy=9\npoint=7/9\nloop=2\nfetch\nafter=true\nok=4\nfetch\nerror=5\n";
    for profile in ["debug", "release"] {
        for (name, out) in [
            ("main.nova", expected),
            ("discard_effect.nova", "discard-effect\n"),
            ("opaque_copy.nova", "opaque=6\n"),
            ("annotation_context.nova", "annotation=255/🙂\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, out.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r=program_profile("enum E{Only}func main(){let E::Only=E::Only;let ((a,b),())=((1.5,2.5),());print(\"{a}/{b}\")}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"1.5/2.5\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p26_initializer_abort_exact_source_span_and_skipped_binders_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/destructuring-proposal-fixtures/initializer_abort.nova"
    );
    let at = source.find("x+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(format!("Nova panic: integer overflow at file#0:{at}..{}", at + 3).as_str())
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p27_native_mutable_destructuring_paths_snapshot_scope_try_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/var-destructuring-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="initializer\nmutable=9/8/false/🙂\ncopy=5/true/original=9\ndiscard-effect\nunit-call\nshadow=7\nlegacy=10\nloop=3\nfetch\nafter=false\nok=5\nfetch\nerror=5\n";
    for profile in ["debug", "release"] {
        for (name, out) in [
            ("main.nova", expected),
            ("scalars.nova", "scalars=2.5/3.5/🙂\n"),
            ("mixed_paths.nova", "paths=9/false/original=7\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, out.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile("enum E{A(int8);B}func main(){var(e,flag):(E,bool)=(E::A(1),true);e=E::B;flag=false;var(unit,_):((),int)=((),1);unit=();match e{E::A(n)=>{print(\"wrong={n}\")},E::B=>{print(\"enum={flag}/unit\")}}}",profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"enum=false/unit\n");
        assert!(r.stderr.is_empty());
        let r = program_profile(
            include_str!("../../../examples/var_destructuring.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"initializer\n8/false\ncopy=5/original=9\n");
        assert!(r.stderr.is_empty());
        let r = program_profile(
            include_str!(
                "../../../docs/development-v0.1/destructuring-proposal-fixtures/var_pattern.nova"
            ),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p27_initializer_and_mutation_abort_exact_span_o0_o2() {
    for(source,needle)in[(include_str!("../../../docs/development-v0.1/var-destructuring-proposal-fixtures/initializer_abort.nova"),"x+1"),(include_str!("../../../docs/development-v0.1/var-destructuring-proposal-fixtures/binder_abort.nova"),"n+1")]{let at=source.find(needle).unwrap();for profile in["debug","release"]{let r=program_profile(source,profile);assert_eq!(r.status.code(),Some(1));assert_eq!(r.stdout,b"before\n");assert_eq!(String::from_utf8(r.stderr).unwrap().lines().next(),Some(format!("Nova panic: integer overflow at file#0:{at}..{}",at+3).as_str()));}}
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p28_native_const_destructuring_cached_values_scope_projection_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/const-destructuring-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="cached=7/true/🙂\nderived=15/false\npoint=7/7/9\nscalars=255/1.5\nsum=4/true\nsingle=6\nshadow=4\nlegacy=9\nloop=1/2/true\nloop=2/2/true\n";
    for profile in ["debug", "release"] {
        for (name, out) in [
            ("main.nova", expected),
            ("short_circuit.nova", "short=false/true\n"),
            ("opaque_const.nova", "opaque=7/7/9\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, out.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/const_destructuring.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "8/false/🙂\nconst=7/copy=9\n".as_bytes());
        assert!(r.stderr.is_empty());
        for s in[include_str!("../../../docs/development-v0.1/destructuring-proposal-fixtures/const_pattern.nova"),include_str!("../../../docs/development-v0.1/var-destructuring-proposal-fixtures/const_pattern.nova")]{let r=program_profile(s,profile);assert!(r.status.success(),"{}",String::from_utf8_lossy(&r.stderr));assert!(r.stdout.is_empty()&&r.stderr.is_empty());}
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p28_runtime_operations_on_const_binders_keep_checked_source_abort_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/const-destructuring-proposal-fixtures/runtime_abort.nova"
    );
    let at = source.find("n+1").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(format!("Nova panic: integer overflow at file#0:{at}..{}", at + 3).as_str())
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p29_native_global_components_import_defaults_and_history_o0_o2() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/global-const-destructuring-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for profile in ["debug", "release"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(fixtures.join("main.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .args(["--profile", profile])
            .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "global=8/true/🙂\nlocal=9\n".as_bytes());
        assert!(r.stderr.is_empty());
        let r = program_profile(
            include_str!("../../../examples/global_const_destructuring.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "global=8/true/🙂\n".as_bytes());
        assert!(r.stderr.is_empty());
        for s in [include_str!("../../../docs/development-v0.1/const-destructuring-proposal-fixtures/global_pattern.nova"),include_str!("../../../docs/development-v0.1/const-destructuring-proposal-fixtures/visible_global_pattern.nova")] {let r=program_profile(s,profile);assert!(r.status.success(),"{}",String::from_utf8_lossy(&r.stderr));assert!(r.stdout.is_empty()&&r.stderr.is_empty());}
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p30_native_copy_match_import_snapshot_guard_ieee_char_try_and_loops_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/copy-value-match-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nsnapshot=7/current=9\nchar=🙂\nnan\nnegative-zero\nmax=1\nprivate-copy\nsuccess=3\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(root.join("main.nova"))
            .arg("--source-root")
            .arg(&root)
            .args(["--profile", profile])
            .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, expected.as_bytes());
        assert!(r.stderr.is_empty());
        let r = program_profile(include_str!("../../../docs/development-v0.1/copy-value-match-proposal-fixtures/scalar_boundaries.nova"), profile);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout,b"int8=-128\nint16=-32768\nint32=-2147483648\nint64=-9223372036854775808\nuint8=255\nuint16=65535\nuint32=4294967295\nuint64=18446744073709551615\nfloat32=nan\nchar-control=ok\n");
        assert!(r.stderr.is_empty());
        let r = program_profile(
            include_str!("../../../examples/copy_value_match.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, "snapshot=-2/current=4\nchar=🙂\n".as_bytes());
        assert!(r.stderr.is_empty());
        let r = program_profile(
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/invalid_scrutinee.nova"
            ),
            profile,
        );
        assert!(r.status.success());
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
        for source in [
            include_str!(
                "../../../docs/development-v0.1/nested-pattern-proposal-fixtures/root_scalar.nova"
            ),
            include_str!("../../../docs/development-v0.1/guard-proposal-fixtures/root_scalar.nova"),
        ] {
            let r = program_profile(source, profile);
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert!(r.stdout.is_empty() && r.stderr.is_empty());
        }
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p30_native_guard_checked_abort_preserves_exact_operation_span_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/copy-value-match-proposal-fixtures/guard_abort.nova"
    );
    let start = source.find("2147483647+n").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: Int32 overflow at file#0:{start}..{}",
                    start + 12
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p31_native_literal_char_nested_alias_guard_order_unicode_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/char-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=7\nnul\nmaximum\nbefore-surrogate\nafter-surrogate\noption=true\ntry-ok\nresult=1\nerror=4\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            (
                "controls.nova",
                "newline\nbackslash\nquote\ndouble-quote\nhangul\n",
            ),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/char_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"emoji\nnested=true\n");
        assert!(r.stderr.is_empty());
        let r=program_profile(include_str!("../../../docs/development-v0.1/copy-value-match-proposal-fixtures/char_pattern.nova"),profile);
        assert!(r.status.success());
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p31_native_literal_success_guard_abort_exact_source_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/char-pattern-proposal-fixtures/guard_abort.nova"
    );
    let start = source.find("2147483647+n").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: Int32 overflow at file#0:{start}..{}",
                    start + 12
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p32_native_integer_patterns_width_radix_full_domain_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/integer-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested\nhex=255\nzero\noption=true\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for(name,output)in[("main.nova",expected),("boundaries.nova","int8=-128\nint16=-32768\nint32=-2147483648\nint64=-9223372036854775808\nuint8=255\nuint16=65535\nuint32=4294967295\nuint64=18446744073709551615\n"),("full_uint8.nova","full=0/255\n"),("guard_skipped.nova","skipped\n")] {
            let r=Command::new(env!("CARGO_BIN_EXE_nova")).arg("run").arg(root.join(name)).arg("--source-root").arg(&root).args(["--profile",profile]).current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).output().unwrap();assert!(r.status.success(),"{name}: {}",String::from_utf8_lossy(&r.stderr));assert_eq!(r.stdout,output.as_bytes());assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/integer_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"negative\nnested=true\n");
        assert!(r.stderr.is_empty());
        for source in [include_str!("../../../docs/development-v0.1/nested-pattern-proposal-fixtures/literal_pattern.nova"),include_str!("../../../docs/development-v0.1/copy-value-match-proposal-fixtures/literal_pattern.nova"),include_str!("../../../docs/development-v0.1/char-pattern-proposal-fixtures/integer_pattern.nova")] {let r=program_profile(source,profile);assert!(r.status.success());assert!(r.stdout.is_empty()&&r.stderr.is_empty());}
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p32_native_integer_literal_guard_abort_exact_operation_source_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/integer-pattern-proposal-fixtures/guard_abort.nova"
    );
    let start = source.find("2147483647+n").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: Int32 overflow at file#0:{start}..{}",
                    start + 12
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p33_native_struct_patterns_bindings_visibility_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/struct-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7/🙂\nlet=3/true/가\nvar=5/true\nconst=9/true/-7\nempty\ncomplete=3\noption=5\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("private_local.nova", "private=8\n"),
            ("alias_annotation.nova", "alias=3/true\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/struct_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"point=3/true\nmutable=5/true\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p33_native_struct_pattern_guard_abort_exact_operation_source_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/struct-pattern-proposal-fixtures/guard_abort.nova"
    );
    let start = source.find("2147483647+n").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: Int32 overflow at file#0:{start}..{}",
                    start + 12
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p34_native_named_struct_fields_bindings_visibility_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/struct-named-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7/🙂\ninitializer\nlet=3/true/가\nvar=5/true\nconst=9/true/-7\nempty\ncomplete=3\noption=5\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("private_local.nova", "private=8\n"),
            ("alias_annotation.nova", "alias=3/true\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/struct_named_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"point=3/true\nmutable=5/true\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p34_native_struct_pattern_guard_abort_exact_operation_source_o0_o2() {
    let source = include_str!(
        "../../../docs/development-v0.1/struct-named-pattern-proposal-fixtures/guard_abort.nova"
    );
    let start = source.find("2147483647+n").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: Int32 overflow at file#0:{start}..{}",
                    start + 12
                )
                .as_str()
            )
        );
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p35_native_named_struct_fields_bindings_visibility_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/struct-rest-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7\ninitializer\nomitted\nlet=3\nvar=5/true\nconst=9/-7\nempty\nrest-only\ncomplete=3\noption=5\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("private_local.nova", "private=true\n"),
            ("full_and_empty.nova", "full=1/true/가\nall\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/struct_rest_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"flag=true\nmutable=5\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p35_native_struct_pattern_guard_abort_exact_operation_source_o0_o2() {
    for source in [include_str!("../../../docs/development-v0.1/struct-rest-pattern-proposal-fixtures/guard_abort.nova"),include_str!("../../../docs/development-v0.1/struct-rest-pattern-proposal-fixtures/omitted_abort.nova")] {
    let start = source.find("2147483647+n").unwrap();
    for profile in ["debug", "release"] {
        let r = program_profile(source, profile);
        assert_eq!(r.status.code(), Some(1));
        assert_eq!(r.stdout, b"before\n");
        assert_eq!(
            String::from_utf8(r.stderr).unwrap().lines().next(),
            Some(
                format!(
                    "Nova panic: Int32 overflow at file#0:{start}..{}",
                    start + 12
                )
                .as_str()
            )
        );
    }
}
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p36_native_tuple_rest_bindings_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/tuple-rest-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7\ninitializer\nomitted\nlet=3\nvar=5/true\nconst=9/-7\none\nrest-only\ncomplete=3\nstruct=5\noption=6\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("full_and_single.nova", "single=8\nfull=1/true\nunit\n"),
            ("float_copy.nova", "float=1.5\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../docs/development-v0.1/struct-rest-pattern-proposal-fixtures/tuple_rest.nova"),
            profile,
        );
        assert!(r.status.success());
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
        let r = program_profile(
            include_str!("../../../examples/tuple_rest_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"first=3\nmutable=5\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p36_native_tuple_rest_guard_and_omitted_abort_exact_source_o0_o2() {
    for source in [
        include_str!("../../../docs/development-v0.1/tuple-rest-pattern-proposal-fixtures/guard_abort.nova"),
        include_str!("../../../docs/development-v0.1/tuple-rest-pattern-proposal-fixtures/omitted_abort.nova"),
    ] {
        let start = source.find("2147483647+n").unwrap();
        for profile in ["debug", "release"] {
            let r = program_profile(source, profile);
            assert_eq!(r.status.code(), Some(1));
            assert_eq!(r.stdout, b"before\n");
            assert_eq!(
                String::from_utf8(r.stderr).unwrap().lines().next(),
                Some(format!("Nova panic: Int32 overflow at file#0:{start}..{}", start + 12).as_str())
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p37_native_payload_rest_bindings_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/payload-rest-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7\ninitializer\nomitted\nlet=3\nvar=5/true\nconst=9/-7\none\nrest-only\ncomplete=3\nstruct=5\noption=6\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("full_and_nullary.nova", "full=8/true\nend\nnone\n"),
            ("float_copy.nova", "float=1.5\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../docs/development-v0.1/tuple-rest-pattern-proposal-fixtures/enum_rest.nova"),
            profile,
        );
        assert!(r.status.success());
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
        let r = program_profile(
            include_str!("../../../examples/payload_rest_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"first=3\nmutable=5\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p37_native_payload_rest_guard_and_omitted_abort_exact_source_o0_o2() {
    for source in [
        include_str!("../../../docs/development-v0.1/payload-rest-pattern-proposal-fixtures/guard_abort.nova"),
        include_str!("../../../docs/development-v0.1/payload-rest-pattern-proposal-fixtures/omitted_abort.nova"),
    ] {
        let start = source.find("2147483647+n").unwrap();
        for profile in ["debug", "release"] {
            let r = program_profile(source, profile);
            assert_eq!(r.status.code(), Some(1));
            assert_eq!(r.stdout, b"before\n");
            assert_eq!(
                String::from_utf8(r.stderr).unwrap().lines().next(),
                Some(format!("Nova panic: Int32 overflow at file#0:{start}..{}", start + 12).as_str())
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p38_native_tuple_middle_rest_bindings_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/tuple-middle-rest-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7\ninitializer\nomitted\nlet=3\nvar=5/true\nconst=9/-7\none\nrest-only\ncomplete=3\nstruct=5\noption=6\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("full_and_single.nova", "single=8\nfull=1/true\nunit\n"),
            ("float_copy.nova", "float=1.5\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../docs/development-v0.1/tuple-rest-pattern-proposal-fixtures/middle_rest.nova"),
            profile,
        );
        assert!(r.status.success());
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
        let r = program_profile(
            include_str!("../../../examples/tuple_middle_rest.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"first=3\nmutable=5\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p38_native_tuple_middle_rest_guard_and_omitted_abort_exact_source_o0_o2() {
    for source in [
        include_str!(
            "../../../docs/development-v0.1/tuple-middle-rest-proposal-fixtures/guard_abort.nova"
        ),
        include_str!(
            "../../../docs/development-v0.1/tuple-middle-rest-proposal-fixtures/omitted_abort.nova"
        ),
    ] {
        let start = source.find("2147483647+n").unwrap();
        for profile in ["debug", "release"] {
            let r = program_profile(source, profile);
            assert_eq!(r.status.code(), Some(1));
            assert_eq!(r.stdout, b"before\n");
            assert_eq!(
                String::from_utf8(r.stderr).unwrap().lines().next(),
                Some(
                    format!(
                        "Nova panic: Int32 overflow at file#0:{start}..{}",
                        start + 12
                    )
                    .as_str()
                )
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p39_native_payload_middle_rest_bindings_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/payload-middle-rest-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7\ninitializer\nomitted\nlet=3\nvar=5/true\nconst=9/-7\none\nrest-only\ncomplete=3\nstruct=5\noption=6\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("full_and_nullary.nova", "full=8/true\nend\nnone\n"),
            ("float_copy.nova", "float=1.5\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        for source in [
            include_str!("../../../docs/development-v0.1/payload-rest-pattern-proposal-fixtures/middle_rest.nova"),
            include_str!("../../../docs/development-v0.1/tuple-middle-rest-proposal-fixtures/payload_middle.nova"),
        ] {
            let r=program_profile(source,profile);
            assert!(r.status.success());
            assert!(r.stdout.is_empty()&&r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/payload_middle_rest.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"first=3\nmutable=5\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p39_native_payload_middle_rest_guard_and_omitted_abort_exact_source_o0_o2() {
    for source in [
        include_str!(
            "../../../docs/development-v0.1/payload-middle-rest-proposal-fixtures/guard_abort.nova"
        ),
        include_str!(
            "../../../docs/development-v0.1/payload-middle-rest-proposal-fixtures/omitted_abort.nova"
        ),
    ] {
        let start = source.find("2147483647+n").unwrap();
        for profile in ["debug", "release"] {
            let r = program_profile(source, profile);
            assert_eq!(r.status.code(), Some(1));
            assert_eq!(r.stdout, b"before\n");
            assert_eq!(
                String::from_utf8(r.stderr).unwrap().lines().next(),
                Some(
                    format!(
                        "Nova panic: Int32 overflow at file#0:{start}..{}",
                        start + 12
                    )
                    .as_str()
                )
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p40_native_struct_middle_rest_bindings_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/struct-middle-rest-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\nnested=-7\ninitializer\nomitted\nlet=3\nvar=5/true\nconst=9/-7\none\nrest-only\ncomplete=3\nstruct=5\noption=6\ntry-ok\nresult=1\nerror=4\nloop=1\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("full_and_empty.nova", "full=8/true\nempty\nnamed=1/false\n"),
            ("float_copy.nova", "float=1.5\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        for source in [
            include_str!("../../../docs/development-v0.1/struct-rest-pattern-proposal-fixtures/middle_rest.nova"),
            include_str!("../../../docs/development-v0.1/tuple-middle-rest-proposal-fixtures/struct_middle.nova"),
            include_str!("../../../docs/development-v0.1/payload-middle-rest-proposal-fixtures/struct_middle.nova"),
        ] {
            let r=program_profile(source,profile);
            assert!(r.status.success());
            assert!(r.stdout.is_empty()&&r.stderr.is_empty());
        }
        let r = program_profile(
            include_str!("../../../examples/struct_middle_rest.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"first=3/true\nmutable=5/true\nmatch=7\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p40_native_struct_middle_rest_guard_and_omitted_abort_exact_source_o0_o2() {
    for source in [
        include_str!(
            "../../../docs/development-v0.1/struct-middle-rest-proposal-fixtures/guard_abort.nova"
        ),
        include_str!(
            "../../../docs/development-v0.1/struct-middle-rest-proposal-fixtures/omitted_abort.nova"
        ),
    ] {
        let start = source.find("2147483647+n").unwrap();
        for profile in ["debug", "release"] {
            let r = program_profile(source, profile);
            assert_eq!(r.status.code(), Some(1));
            assert_eq!(r.stdout, b"before\n");
            assert_eq!(
                String::from_utf8(r.stderr).unwrap().lines().next(),
                Some(
                    format!(
                        "Nova panic: Int32 overflow at file#0:{start}..{}",
                        start + 12
                    )
                    .as_str()
                )
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p41_native_float_pattern_bindings_nested_guards_and_try_o0_o2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/float-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let expected="scrutinee\nfirst\nsecond\ndouble\nzero\nnan\ninfinity\nsubnormal\nunderflow\nrounded\ntuple\nstruct\noption\ntry-ok\nresult=1\nerror=4\nloop=1\nconst=1.5\n";
    for profile in ["debug", "release"] {
        for (name, output) in [
            ("main.nova", expected),
            ("zero_alias.nova", "zero\n"),
            ("finite_alias.nova", "direct\nalias\n"),
            ("guard_skipped.nova", "skipped\n"),
        ] {
            let r = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("run")
                .arg(root.join(name))
                .arg("--source-root")
                .arg(&root)
                .args(["--profile", profile])
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .output()
                .unwrap();
            assert!(
                r.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(r.stdout, output.as_bytes());
            assert!(r.stderr.is_empty());
        }
        let r=program_profile(include_str!("../../../docs/development-v0.1/integer-pattern-proposal-fixtures/float_pattern.nova"),profile);
        assert!(r.status.success());
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
        let r = program_profile(
            include_str!("../../../examples/float_patterns.nova"),
            profile,
        );
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(r.stdout, b"literal=1\nzero=2\nnan=3\n");
        assert!(r.stderr.is_empty());
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p41_native_float_pattern_guard_and_omitted_abort_exact_source_o0_o2() {
    for source in [
        include_str!(
            "../../../docs/development-v0.1/float-pattern-proposal-fixtures/guard_abort.nova"
        ),
        include_str!(
            "../../../docs/development-v0.1/float-pattern-proposal-fixtures/omitted_abort.nova"
        ),
    ] {
        let start = source.find("2147483647+n").unwrap();
        for profile in ["debug", "release"] {
            let r = program_profile(source, profile);
            assert_eq!(r.status.code(), Some(1));
            assert_eq!(r.stdout, b"before\n");
            assert_eq!(
                String::from_utf8(r.stderr).unwrap().lines().next(),
                Some(
                    format!(
                        "Nova panic: Int32 overflow at file#0:{start}..{}",
                        start + 12
                    )
                    .as_str()
                )
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and Windows x64 MSVC"]
fn p41_native_float_pattern_independent_ieee_bits_bank_o0_o2() {
    for wide in [false, true] {
        let ty = if wide { "double" } else { "float32" };
        let patterns = if wide {
            [0x3ff8000000000000u64, 0, 0x4170000010000000, 1]
        } else {
            [0x3fc00000, 0, 0x4b800000, 1]
        };
        let cases = if wide {
            vec![
                ("1.5", 0x3ff8000000000000),
                ("0.0", 0),
                ("-0.0", 0x8000000000000000),
                ("16777217.0", 0x4170000010000000),
                ("16777216.0", 0x4170000000000000),
                ("5e-324", 1),
                ("1.0/0.0", 0x7ff0000000000000),
                ("-1.0/0.0", 0xfff0000000000000),
                ("0.0/0.0", 0x7ff8000000000000),
            ]
        } else {
            vec![
                ("1.5", 0x3fc00000),
                ("0.0", 0),
                ("-0.0", 0x80000000),
                ("16777217.0", 0x4b800000),
                ("16777218.0", 0x4b800001),
                ("1e-45", 1),
                ("1.0/0.0", 0x7f800000),
                ("-1.0/0.0", 0xff800000),
                ("0.0/0.0", 0x7fc00000),
            ]
        };
        let tiny = if wide { "5e-324" } else { "1e-45" };
        let mut source=format!("func classify(x:{ty})->int{{match x{{1.5=>{{return 1}},0.0=>{{return 2}},16777217.0=>{{return 3}},{tiny}=>{{return 4}},_=>{{return 0}}}}}}func main(){{");
        let mut expected = String::new();
        for (expr, bits) in cases {
            source.push_str(&format!("print(\"{{classify({expr})}}\");"));
            let class = patterns
                .iter()
                .position(|&p| {
                    if wide {
                        f64::from_bits(bits) == f64::from_bits(p)
                    } else {
                        f32::from_bits(bits as u32) == f32::from_bits(p as u32)
                    }
                })
                .map_or(0, |i| i + 1);
            expected.push_str(&format!("{class}\n"));
        }
        source.push('}');
        for profile in ["debug", "release"] {
            let r = program_profile(&source, profile);
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(r.stdout, expected.as_bytes());
            assert!(r.stderr.is_empty());
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn forced_extraction_reports_call_span_without_printing_payload() {
    for profile in ["debug", "release"] {
        for (binding, call, reason, message) in [
            (
                "Option<int> = none",
                "v.unwrap()",
                "expected Some, found None",
                None,
            ),
            (
                "Option<int> = none",
                "v.expect(\"missing item\")",
                "expected Some, found None",
                Some("missing item"),
            ),
            (
                "Result<int,string> = Result::Error(\"private-data\")",
                "v.unwrap()",
                "expected Success, found Error",
                None,
            ),
            (
                "Result<int,string> = Result::Error(\"private-data\")",
                "v.expect(\"failed request\")",
                "expected Success, found Error",
                Some("failed request"),
            ),
            (
                "Result<int,int> = Result::Success(5)",
                "v.unwrapErr()",
                "expected Error, found Success",
                None,
            ),
        ] {
            let source =
                format!("// nova: 0.2\nfunc main() {{ let v: {binding}\n println({call}) }}");
            let start = source.find(call).unwrap();
            let end = start + call.len();
            let out = program_profile(&source, profile);
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && out.stdout.is_empty(),
                "{profile} {source} {out:?}"
            );
            assert!(
                stderr.contains(&format!("Nova panic: {reason} at file#0:{start}..{end}")),
                "{profile} {stderr}"
            );
            assert!(!stderr.contains("private-data"));
            if let Some(msg) = message {
                assert_eq!(
                    stderr.lines().filter(|line| *line == msg).count(),
                    1,
                    "{stderr}"
                );
            }
        }
    }
}
