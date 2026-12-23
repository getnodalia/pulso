// SPDX-License-Identifier: MIT OR Apache-2.0
//! The languages whose translations are plain tables (`tsv/<code>.tsv`): one `English<TAB>text`
//! row per string, shared by the menu bar, the panels and the effect names.
//!
//! A row writes a line break as `\n`, a tab as `\t`, a backslash as `\\` and a space that ends a
//! line as `\s`. Each table is parsed once, the first time its language is drawn.

use std::collections::HashMap;
use std::sync::OnceLock;

pub(super) type Map = HashMap<&'static str, &'static str>;

/// A menu row: command id, English label, translation.
pub(super) type MenuRow = (&'static str, &'static str, &'static str);

/// How many languages have a table.
pub(super) const COUNT: usize = 16;

const TABLES: [(&str, &str); COUNT] = [
    ("ar", include_str!("tsv/ar.tsv")),
    ("bg", include_str!("tsv/bg.tsv")),
    ("bs", include_str!("tsv/bs.tsv")),
    ("da", include_str!("tsv/da.tsv")),
    ("fi", include_str!("tsv/fi.tsv")),
    ("he", include_str!("tsv/he.tsv")),
    ("hu", include_str!("tsv/hu.tsv")),
    ("id", include_str!("tsv/id.tsv")),
    ("it", include_str!("tsv/it.tsv")),
    ("ko", include_str!("tsv/ko.tsv")),
    ("nb", include_str!("tsv/nb.tsv")),
    ("nl", include_str!("tsv/nl.tsv")),
    ("ro", include_str!("tsv/ro.tsv")),
    ("sr", include_str!("tsv/sr.tsv")),
    ("tr", include_str!("tsv/tr.tsv")),
    ("vi", include_str!("tsv/vi.tsv")),
];

/// The languages with a table.
#[cfg(test)]
pub(super) fn codes() -> impl Iterator<Item = &'static str> {
    TABLES.iter().map(|(code, _)| *code)
}

fn unescape(cell: &'static str) -> &'static str {
    if !cell.contains('\\') {
        return cell;
    }
    let mut out = String::with_capacity(cell.len());
    let mut chars = cell.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('s') => out.push(' '),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    // Each table is parsed once, so this is bounded by the size of the embedded files.
    Box::leak(out.into_boxed_str())
}

/// The position of `language` among the table languages.
pub(super) fn slot(language: &str) -> Option<usize> {
    TABLES.iter().position(|(code, _)| *code == language)
}

/// The English-to-translation table of `language`; `None` when it has none.
pub(super) fn map(language: &str) -> Option<&'static Map> {
    static MAPS: [OnceLock<Map>; COUNT] = [const { OnceLock::new() }; COUNT];
    let at = slot(language)?;
    let (_, source) = TABLES.get(at)?;
    Some(MAPS.get(at)?.get_or_init(|| source.lines().filter_map(|line| line.split_once('\t')).map(|(en, to)| (unescape(en), unescape(to))).collect()))
}

/// The menu bar rows of `language`: every (command, label) pair the hand-written menu catalogs
/// list, translated through the language's table.
pub(super) fn menu(language: &str) -> Option<&'static [MenuRow]> {
    static MENUS: [OnceLock<Vec<MenuRow>>; COUNT] = [const { OnceLock::new() }; COUNT];
    let at = slot(language)?;
    let table = map(language)?;
    Some(MENUS.get(at)?.get_or_init(|| {
        let mut seen = std::collections::HashSet::new();
        super::menu_keys().filter(|key| seen.insert(*key)).filter_map(|(command, en)| Some((command, en, *table.get(en)?))).collect()
    }))
}

/// The wording of the Undo and Redo entries: (undo, can't undo, redo, can't redo). A colon keeps
/// the history's untranslated action name apart in any word order.
pub(super) fn history(language: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    static WORDS: [OnceLock<Option<(String, String)>>; COUNT] = [const { OnceLock::new() }; COUNT];
    let at = slot(language)?;
    let table = map(language)?;
    let (undo, redo) = WORDS.get(at)?.get_or_init(|| Some((format!("{}:", table.get("Undo")?), format!("{}:", table.get("Redo")?)))).as_ref()?;
    Some((undo, table.get("Can't Undo")?, redo, table.get("Can't Redo")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_complete_and_keeps_placeholders() {
        for code in codes() {
            let table = map(code).expect("table");
            for (en, translated) in table {
                assert!(!translated.trim().is_empty(), "{code}: {en:?} is empty");
                assert_eq!(en.matches("{}").count(), translated.matches("{}").count(), "{code}: {en:?} placeholders");
            }
            assert_eq!(super::super::ui::missing(code), Vec::<String>::new(), "{code}: panel strings");
            assert_eq!(super::super::effects::missing(code), Vec::<String>::new(), "{code}: effects");
            let menu: Vec<_> = super::super::menu_keys().filter(|(_, en)| !table.contains_key(en)).collect();
            assert!(menu.is_empty(), "{code}: menu rows without a translation: {menu:?}");
            assert!(history(code).is_some(), "{code}: undo and redo");
        }
    }
}
