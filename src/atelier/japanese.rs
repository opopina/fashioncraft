//! Japanese interface text for the menus and the Preferences window.
//!
//! The English source text is the key. The UTF-8 TSV is the single source of translations;
//! text not listed here returns `None` and falls back to English in `i18n::tr`.

const MENU_TRANSLATIONS: &str = include_str!("../../scripts/ja/ja/menus.tsv");
const PREFERENCES_TRANSLATIONS: &str = include_str!("../../scripts/ja/ja/preferences.tsv");

/// Japanese translation for a UI string, or `None` when it is outside the translated scope.
pub(super) fn japanese(text: &str) -> Option<&'static str> {
    MENU_TRANSLATIONS
        .lines()
        .chain(PREFERENCES_TRANSLATIONS.lines())
        .find_map(|line| {
            let row = line.strip_prefix("key\t")?;
            let (english, japanese) = row.split_once('\t')?;
            (english == text).then_some(japanese)
        })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    #[test]
    fn japanese_translation_files_have_unique_well_formed_keys() {
        let mut keys = HashSet::new();
        for (file, contents) in [
            ("menus.tsv", super::MENU_TRANSLATIONS),
            ("preferences.tsv", super::PREFERENCES_TRANSLATIONS),
        ] {
            for (line_index, line) in contents.lines().enumerate() {
                let fields: Vec<_> = line.split('\t').collect();
                assert_eq!(fields.len(), 3, "{file}:{}: expected three TSV fields", line_index + 1);
                assert_eq!(fields[0], "key", "{file}:{}: unexpected row kind", line_index + 1);
                assert!(!fields[1].is_empty(), "{file}:{}: empty English key", line_index + 1);
                assert!(!fields[2].is_empty(), "{file}:{}: empty Japanese translation", line_index + 1);
                assert!(keys.insert(fields[1]), "duplicate Japanese key {:?} in {file}", fields[1]);
            }
        }
    }
}
