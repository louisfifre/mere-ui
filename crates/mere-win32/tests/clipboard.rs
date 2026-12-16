
use mere_app::Clipboard;
use mere_win32::SystemClipboard;

#[test]
#[ignore = "touches the real clipboard"]
fn text_round_trip() {
    let mut c = SystemClipboard;
    let saved = c.get();
    c.set("mere clipboard round trip");
    let got = c.get();
    if let Some(text) = &saved {
        c.set(text);
    }
    assert_eq!(got.as_deref(), Some("mere clipboard round trip"));
}
