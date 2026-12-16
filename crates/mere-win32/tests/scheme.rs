
#[test]
fn system_dark_matches_the_registry_as_reg_query_prints_it() {
    let out = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme"])
        .output()
        .expect("reg.exe runs");
    let dark = out.status.success() && String::from_utf8_lossy(&out.stdout).contains("0x0");
    println!("AppsUseLightTheme says dark = {dark}");
    assert_eq!(mere_win32::system_dark(), dark);
}
#[test]
fn reduced_motion_reads_without_panicking() {
    let _ = mere_win32::reduced_motion();
}
