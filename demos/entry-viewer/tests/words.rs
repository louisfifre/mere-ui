#[test]
fn catalog_is_complete() {
    let problems = mere_words::check(entry_viewer::text::ALL);
    assert!(problems.is_empty(), "{problems:#?}");
}
