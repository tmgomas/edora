use super::roman::{from_roman, to_roman};
use super::variants::get_default_variant_for_page;
use crate::models::PageConfig;
use std::collections::HashMap;

pub fn is_roman_group(group: &str) -> bool {
    group.to_lowercase().contains("roman")
}

pub fn is_junior_group(group: &str) -> bool {
    group.to_lowercase().contains("junior")
}

/// Computes the next sequential page string for a given group in the existing page list.
pub fn get_next_page_number(pages: &[PageConfig], group: &str) -> String {
    if is_roman_group(group) {
        let max_roman = pages
            .iter()
            .filter(|p| is_roman_group(&p.group))
            .filter_map(|p| from_roman(&p.page))
            .max()
            .unwrap_or(0);
        return to_roman(max_roman + 1);
    }

    if is_junior_group(group) {
        let max_jr = pages
            .iter()
            .filter(|p| is_junior_group(&p.group))
            .filter_map(|p| p.page.trim().parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        return (max_jr + 1).to_string();
    }

    let max_reg = pages
        .iter()
        .filter(|p| !is_roman_group(&p.group) && !is_junior_group(&p.group))
        .filter_map(|p| p.page.trim().parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    (max_reg + 1).to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkNumberingMode {
    AutoContinuous,
    RestartFromOne,
    CustomStart(u32),
    KeepCurrent,
}

/// Applies group and numbering mode across a 1-based inclusive row range (`from_row..=to_row`).
pub fn apply_bulk_group(
    pages: &mut [PageConfig],
    from_row: usize,
    to_row: usize,
    group: &str,
    mode: BulkNumberingMode,
    variant_map: &HashMap<String, Vec<String>>,
) {
    if pages.is_empty() {
        return;
    }
    let start_idx = from_row.saturating_sub(1).min(pages.len().saturating_sub(1));
    let end_idx = to_row.saturating_sub(1).min(pages.len().saturating_sub(1));
    if start_idx > end_idx {
        return;
    }

    let mut counter: u32 = match mode {
        BulkNumberingMode::RestartFromOne => 1,
        BulkNumberingMode::CustomStart(n) => n.max(1),
        BulkNumberingMode::AutoContinuous => {
            if is_roman_group(group) {
                pages[..start_idx]
                    .iter()
                    .filter(|p| is_roman_group(&p.group))
                    .filter_map(|p| from_roman(&p.page))
                    .max()
                    .unwrap_or(0)
                    + 1
            } else if is_junior_group(group) {
                pages[..start_idx]
                    .iter()
                    .filter(|p| is_junior_group(&p.group))
                    .filter_map(|p| p.page.trim().parse::<u32>().ok())
                    .max()
                    .unwrap_or(0)
                    + 1
            } else {
                pages[..start_idx]
                    .iter()
                    .filter(|p| !is_roman_group(&p.group) && !is_junior_group(&p.group))
                    .filter_map(|p| p.page.trim().parse::<u32>().ok())
                    .max()
                    .unwrap_or(0)
                    + 1
            }
        }
        BulkNumberingMode::KeepCurrent => 0,
    };

    for row in &mut pages[start_idx..=end_idx] {
        row.group = group.to_string();
        if mode != BulkNumberingMode::KeepCurrent {
            row.page = if is_roman_group(group) {
                to_roman(counter)
            } else {
                counter.to_string()
            };
            counter += 1;
        }
        if let Some(vars) = variant_map.get(&row.section) {
            if !vars.is_empty() {
                let is_tab = row.variant.to_lowercase().contains("tab");
                row.variant = get_default_variant_for_page(&row.page, vars, is_tab);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_independent_numbering() {
        let mut pages = vec![
            PageConfig { page: "1".into(), section: "News".into(), variant: "Odd".into(), group: "Main".into() },
            PageConfig { page: "2".into(), section: "News".into(), variant: "Even".into(), group: "Main".into() },
        ];
        assert_eq!(get_next_page_number(&pages, "Main"), "3");
        assert_eq!(get_next_page_number(&pages, "Roman"), "i");
        assert_eq!(get_next_page_number(&pages, "Junior"), "1");

        let vmap = HashMap::new();
        apply_bulk_group(&mut pages, 1, 2, "Roman", BulkNumberingMode::RestartFromOne, &vmap);
        assert_eq!(pages[0].page, "i");
        assert_eq!(pages[1].page, "ii");
    }
}
