//! `pages` resolution (spec 01 §3): order and duplicates kept, negative indices from the end,
//! out-of-range pages are an error.

use alloc::vec::Vec;

use super::error::Error;
use super::options::PageSelection;

/// The 0-based page numbers to render, in output order.
pub fn resolve_pages(sel: &PageSelection, page_count: u32) -> Result<Vec<u32>, Error> {
    match sel {
        PageSelection::All => Ok((0..page_count).collect()),
        PageSelection::List(list) => list
            .iter()
            .map(|&p| {
                let n = i64::from(page_count);
                let idx = if p < 0 { p + n } else { p };
                if (0..n).contains(&idx) {
                    Ok(idx as u32)
                } else {
                    Err(Error::PageNotInDocument(p))
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn order_duplicates_and_negatives_are_kept() {
        let sel = PageSelection::List(vec![3, 1, 1, -1]);
        assert_eq!(resolve_pages(&sel, 5).unwrap(), vec![3, 1, 1, 4]);
    }

    #[test]
    fn out_of_range_is_an_error_with_the_targets_message() {
        let e = resolve_pages(&PageSelection::List(vec![5]), 5).unwrap_err();
        assert_eq!(alloc::format!("{e}"), "page 5 not in document");
        assert!(resolve_pages(&PageSelection::List(vec![-6]), 5).is_err());
    }

    #[test]
    fn all_is_every_page() {
        assert_eq!(
            resolve_pages(&PageSelection::All, 3).unwrap(),
            vec![0, 1, 2]
        );
    }
}
