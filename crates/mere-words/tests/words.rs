use mere_words::{check, lang, set_lang, Lang, Word};

mod cat {
    mere_words::words! {
        /// Play.
        PLAY = "Play", "Lecture";
        FILES = "{n} file|{n} files", "{n} fichier|{n} fichiers";
        PAIR = "{a} and {b}", "{a} et {b}";
        BRACES = "{{{a}}} {zz}", "{{{a}}} {zz}";
    }
}

#[test]
fn get_text_and_lang() {
    assert_eq!(Lang::from_code("fr"), Some(Lang::Fr));
    assert_eq!(Lang::from_code("FR"), None);
    assert_eq!(cat::PLAY.key, "PLAY");
    assert_eq!(cat::PLAY.get(Lang::Fr), "Lecture");
    assert_eq!(lang(), Lang::En);
    assert_eq!(cat::PLAY.text(), "Play");
    set_lang(Lang::Fr);
    assert_eq!(cat::PLAY.text(), "Lecture");
    set_lang(Lang::En);
    assert_eq!(cat::ALL.len(), 4);
}

#[test]
fn fill_arguments() {
    assert_eq!(cat::PAIR.fill(Lang::Fr, &[("a", &1), ("b", &"x")]), "1 et x");
    assert_eq!(cat::BRACES.fill(Lang::En, &[("a", &7)]), "{7} {zz}");
}

#[test]
fn count_forms() {
    let f = |l, n| cat::FILES.count(l, n, &[]);
    assert_eq!(f(Lang::En, 0), "0 files");
    assert_eq!(f(Lang::En, 1), "1 file");
    assert_eq!(f(Lang::En, 2), "2 files");
    assert_eq!(f(Lang::Fr, 0), "0 fichier");
    assert_eq!(f(Lang::Fr, 1), "1 fichier");
    assert_eq!(f(Lang::Fr, 2), "2 fichiers");
    assert_eq!(cat::PLAY.count(Lang::En, 5, &[]), "Play");
}

#[test]
fn check_finds_problems() {
    assert!(check(cat::ALL).is_empty());
    let w = |key, en, fr| Word { key, en, fr };
    let p = check(&[w("A", "a", "")]);
    assert!(p.len() == 1 && p[0].contains('A'), "{p:?}");
    assert_eq!(check(&[w("A", "a", "b"), w("A", "c", "d")]).len(), 1);
    assert_eq!(check(&[w("A", "{x}", "y")]).len(), 1);
    assert_eq!(check(&[w("A", "a|b", "ab")]).len(), 1);
}
