//! The kit's catalog of interface words: every string a person reads lives under a stable key with its English
//! and its French text, so that a language is a column of the catalog and not a change in the code.
//! Number formatting by language (decimal comma, thousands) is not here: an application formats its numbers.

use std::fmt::{Display, Write};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Fr];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Fr => "fr",
        }
    }

    /// Exact and lowercase: a code comes from a command line, where guessing would hide a typing mistake.
    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }
}

// A static, so that a word can be read anywhere without carrying the language through every call.
static LANG: AtomicU8 = AtomicU8::new(0);

/// The language every `Word::text` reads, set once at start; English until set.
pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::Fr as u8 { Lang::Fr } else { Lang::En }
}

pub type Args<'a> = &'a [(&'a str, &'a dyn Display)];

#[derive(Copy, Clone, Debug)]
pub struct Word {
    pub key: &'static str,
    pub en: &'static str,
    pub fr: &'static str,
}

impl Word {
    pub const fn get(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::En => self.en,
            Lang::Fr => self.fr,
        }
    }

    pub fn text(&self) -> &'static str {
        self.get(lang())
    }

    /// Replaces each `{name}` by its argument; `{{` and `}}` write a brace. An unknown name is left as written.
    pub fn fill(&self, lang: Lang, args: &[(&str, &dyn Display)]) -> String {
        fill_text(self.get(lang), args)
    }

    /// A word written `singular|plural`: picks the form for `n` and fills `{n}` and `args`. English takes the
    /// singular for n == 1 only, French for n == 0 or 1. A word without `|` uses its one form.
    pub fn count(&self, lang: Lang, n: u64, args: &[(&str, &dyn Display)]) -> String {
        let text = self.get(lang);
        let form = match text.split_once('|') {
            None => text,
            Some((one, many)) => {
                let singular = match lang {
                    Lang::En => n == 1,
                    Lang::Fr => n <= 1,
                };
                if singular { one } else { many }
            }
        };
        let mut all: Vec<(&str, &dyn Display)> = vec![("n", &n)];
        all.extend_from_slice(args);
        fill_text(form, &all)
    }
}

fn fill_text(text: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
        } else if tail.starts_with('{') {
            match tail.find('}') {
                Some(end) => {
                    let name = &tail[1..end];
                    match args.iter().find(|(n, _)| *n == name) {
                        Some((_, v)) => {
                            let _ = write!(out, "{v}");
                        }
                        None => out.push_str(&tail[..=end]),
                    }
                    rest = &tail[end + 1..];
                }
                None => {
                    out.push_str(tail);
                    rest = "";
                }
            }
        } else {
            out.push('}');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The sorted argument names a text uses, each once; escaped braces are not names.
fn names(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(['{', '}']) {
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            rest = &tail[2..];
        } else if tail.starts_with('{') {
            let Some(end) = tail.find('}') else { break };
            out.push(&tail[1..end]);
            rest = &tail[end + 1..];
        } else {
            rest = &tail[1..];
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// What is wrong with a catalog: a text empty in one language, a key given twice, an argument name present in
/// one language and not the other, a plural bar in one language and not the other. Empty when complete.
pub fn check(words: &[Word]) -> Vec<String> {
    let mut problems = Vec::new();
    for (i, w) in words.iter().enumerate() {
        if words[..i].iter().any(|o| o.key == w.key) {
            problems.push(format!("{}: the key is given twice", w.key));
        }
        for l in Lang::ALL {
            if w.get(l).is_empty() {
                problems.push(format!("{}: the {} text is empty", w.key, l.code()));
            }
        }
        let (en, fr) = (names(w.en), names(w.fr));
        if en != fr {
            problems.push(format!("{}: the arguments differ, en {en:?} and fr {fr:?}", w.key));
        }
        if w.en.contains('|') != w.fr.contains('|') {
            problems.push(format!("{}: a plural bar is in one language and not the other", w.key));
        }
    }
    problems
}

/// Declares one constant per word and `ALL`, every word of the catalog, for `check`.
#[macro_export]
macro_rules! words {
    ($($(#[$meta:meta])* $name:ident = $en:expr, $fr:expr;)*) => {
        $($(#[$meta])* pub const $name: $crate::Word = $crate::Word { key: stringify!($name), en: $en, fr: $fr };)*
        /// Every word of the catalog.
        pub const ALL: &[$crate::Word] = &[$($name),*];
    };
}
