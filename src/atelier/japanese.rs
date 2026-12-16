//! Japanese interface text for the menus, Preferences window, and general UI.
//!
//! The English source text is the key. The UTF-8 TSV is the single source of translations;
//! text not listed here returns `None` and falls back to English in `i18n::tr`.

const MENU_TRANSLATIONS: &str = include_str!("../../scripts/ja/ja/menus.tsv");
const PREFERENCES_TRANSLATIONS: &str = include_str!("../../scripts/ja/ja/preferences.tsv");
const GENERAL_TRANSLATIONS: &str = include_str!("../../scripts/ja/ja/general.tsv");
pub(super) const STATUS_TRANSLATIONS: &str = include_str!("../../scripts/ja/ja/status.tsv");

/// Japanese translation for a UI string, or `None` when it is outside the translated scope.
pub(super) fn japanese(text: &str) -> Option<&'static str> {
    MENU_TRANSLATIONS
        .lines()
        .chain(PREFERENCES_TRANSLATIONS.lines())
        .chain(GENERAL_TRANSLATIONS.lines())
        .find_map(|line| {
            let row = line.strip_prefix("key\t")?;
            let (english, japanese) = row.split_once('\t')?;
            (english == text).then_some(japanese)
        })
}

/// Japanese translation for a status message, or `None` when no exact row exists.
pub(super) fn japanese_status(text: &str) -> Option<&'static str> {
    STATUS_TRANSLATIONS.lines().find_map(|line| {
        let row = line.strip_prefix("status\t")?;
        let (english, japanese) = row.split_once('\t')?;
        (english == text).then_some(japanese)
    })
}

/// Status templates and their Japanese translations, in TSV order.
pub(super) fn japanese_status_templates() -> impl Iterator<Item = (&'static str, &'static str)> {
    STATUS_TRANSLATIONS.lines().filter_map(|line| {
        let row = line.strip_prefix("status\t")?;
        let (english, japanese) = row.split_once('\t')?;
        english.contains("{}").then_some((english, japanese))
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    fn placeholders(text: &str) -> Vec<&str> {
        let mut rest = text;
        let mut result = Vec::new();
        while let Some(open) = rest.find('{') {
            rest = &rest[open..];
            let Some(close) = rest.find('}') else {
                break;
            };
            result.push(&rest[..=close]);
            rest = &rest[close + 1..];
        }
        result
    }

    #[test]
    fn japanese_translation_files_have_unique_well_formed_keys() {
        for (file, kind, contents) in [
            ("menus.tsv", "key", super::MENU_TRANSLATIONS),
            ("preferences.tsv", "key", super::PREFERENCES_TRANSLATIONS),
            ("general.tsv", "key", super::GENERAL_TRANSLATIONS),
            ("status.tsv", "status", super::STATUS_TRANSLATIONS),
        ] {
            let mut keys = HashSet::new();
            for (line_index, line) in contents.lines().enumerate() {
                let fields: Vec<_> = line.split('\t').collect();
                assert_eq!(
                    fields.len(),
                    3,
                    "{file}:{}: expected three TSV fields",
                    line_index + 1
                );
                assert_eq!(
                    fields[0],
                    kind,
                    "{file}:{}: unexpected row kind",
                    line_index + 1
                );
                assert!(
                    !fields[1].is_empty(),
                    "{file}:{}: empty English key",
                    line_index + 1
                );
                assert!(
                    !fields[2].is_empty(),
                    "{file}:{}: empty Japanese translation",
                    line_index + 1
                );
                assert!(
                    keys.insert(fields[1]),
                    "duplicate Japanese key {:?} in {file}",
                    fields[1]
                );
                assert_eq!(
                    placeholders(fields[1]),
                    placeholders(fields[2]),
                    "{file}:{}: placeholders differ or changed order for {:?}",
                    line_index + 1,
                    fields[1]
                );
            }
        }
    }
}
