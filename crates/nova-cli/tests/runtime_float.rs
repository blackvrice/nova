#[allow(dead_code)]
#[path = "../runtime/stage_a.rs"]
mod runtime;
#[no_mangle]
pub extern "C" fn nova_stage_a_entry() {}

// Keep TZ scoped to a child process so concurrent tests never see a changed zone.
#[cfg(all(target_os = "linux", not(miri)))]
#[test]
fn local_offset_observes_dst_at_the_requested_instant() {
    const ZONE: &str = "EST5EDT,M3.2.0/2,M11.1.0/2";
    if std::env::var("TZ").as_deref() == Ok(ZONE) {
        assert_eq!(runtime::nova_clock_local_offset(1704067200000), -300);
        assert_eq!(runtime::nova_clock_local_offset(1719792000000), -240);
        return;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "local_offset_observes_dst_at_the_requested_instant",
        ])
        .env("TZ", ZONE)
        .status()
        .unwrap();
    assert!(status.success());
}
