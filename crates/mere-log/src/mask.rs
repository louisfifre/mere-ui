//! Hides the profile folder in a message, so a log written to a file or pasted in a report names no person.

/// The profile folder, from `USERPROFILE` (Windows) else `HOME` (elsewhere): the library names no system, only
/// the two variables that hold the same thing on each. Empty or missing is `None`.
pub fn home_from_env() -> Option<String> {
    let value = |k: &str| std::env::var(k).ok().filter(|v| !v.trim_matches(['\\', '/']).is_empty());
    value("USERPROFILE").or_else(|| value("HOME"))
}

fn same(a: u8, b: u8) -> bool {
    let sep = |c: u8| c == b'\\' || c == b'/';
    (sep(a) && sep(b)) || a.eq_ignore_ascii_case(&b)
}

/// Every occurrence of `home`, with either slash and in any ASCII case, becomes `~`.
pub fn mask(message: &str, home: &str) -> String {
    let home = home.trim_end_matches(['\\', '/']).as_bytes();
    let m = message.as_bytes();
    if home.is_empty() || m.len() < home.len() {
        return message.to_string();
    }
    let mut out = Vec::with_capacity(m.len());
    let mut i = 0;
    while i < m.len() {
        if i + home.len() <= m.len() && m[i..i + home.len()].iter().zip(home).all(|(a, b)| same(*a, *b)) {
            out.push(b'~');
            i += home.len();
        } else {
            out.push(m[i]);
            i += 1;
        }
    }
    // Only whole UTF-8 sequences were swapped for an ASCII byte: a continuation byte never equals a lead byte.
    String::from_utf8(out).unwrap_or_else(|_| message.to_string())
}
