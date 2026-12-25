use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use super::{EN, FR, JA};

const TRANSLATIONS: &[(&str, &[(&str, &str)])] = &[("fr", FR), ("ja", JA)];

fn placeholders(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = s;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        if let Some(close) = rest.find('}')
            && !rest[..close].is_empty()
            && rest[..close].bytes().all(|b| b.is_ascii_digit())
        {
            out.insert(rest[..close].to_string());
        }
    }
    out
}

#[test]
fn no_duplicate_keys() {
    for (lang, table) in [("en", EN), ("fr", FR), ("ja", JA)] {
        let mut seen = HashSet::new();
        let dupes: Vec<&str> = table
            .iter()
            .map(|(k, _)| *k)
            .filter(|k| !seen.insert(*k))
            .collect();
        assert!(dupes.is_empty(), "{lang} lists these keys twice: {dupes:?}");
    }
}

#[test]
fn translations_only_use_english_keys() {
    let en: HashSet<&str> = EN.iter().map(|(k, _)| *k).collect();
    for (lang, table) in TRANSLATIONS {
        let unknown: Vec<&str> = table
            .iter()
            .map(|(k, _)| *k)
            .filter(|k| !en.contains(k))
            .collect();
        assert!(
            unknown.is_empty(),
            "{lang} has keys English doesn't (renamed or removed?): {unknown:?}"
        );
    }
}

#[test]
fn translations_keep_placeholders() {
    let en: std::collections::HashMap<&str, &str> = EN.iter().copied().collect();
    let mut wrong = vec![];
    for (lang, table) in TRANSLATIONS {
        for (k, v) in *table {
            if let Some(e) = en.get(k)
                && placeholders(e) != placeholders(v)
            {
                wrong.push(format!(
                    "{lang} {k}: {:?} vs {:?}",
                    placeholders(v),
                    placeholders(e)
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "placeholders differ from English:\n{}",
        wrong.join("\n")
    );
}

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs")
            && !p.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/i18n"))
        {
            out.push(p);
        }
    }
}

/// Keys written as `t("…")` or `tf("…", …)` anywhere in the interface.
fn used_keys(src: &str) -> Vec<String> {
    let mut keys = vec![];
    for call in ["t(\"", "tf(\""] {
        let mut from = 0;
        while let Some(i) = src[from..].find(call) {
            let at = from + i;
            from = at + call.len();
            let before = src[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            if let Some(end) = src[from..].find('"') {
                keys.push(src[from..from + end].to_string());
            }
        }
    }
    keys
}

#[test]
fn finds_keys_in_source() {
    assert_eq!(
        used_keys(r#"x(t("a.b")); tf("c", &[]); let_t("no"); i18n::t("d")"#),
        ["a.b", "d", "c"]
    );
}

#[test]
fn every_key_in_the_interface_has_english_text() {
    let en: HashSet<&str> = EN.iter().map(|(k, _)| *k).collect();
    let mut files = vec![];
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 10, "found only {} source files", files.len());
    let mut missing = BTreeSet::new();
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        for k in used_keys(&src) {
            if !en.contains(k.as_str()) {
                missing.insert(format!(
                    "{k} ({})",
                    f.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "add these keys to src/i18n/en.rs: {missing:?}"
    );
}
