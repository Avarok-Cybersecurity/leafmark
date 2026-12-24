//! Line whitespace normalisation (A2.7): trim, then one non-overlapping pass replacing each
//! pair of spaces by one (2→1, 3→2, 4→2, 5→3). Whitespace characters were already mapped to
//! spaces when the line was built.

use alloc::string::String;

/// Append the normalised form of `line` to `out`.
pub fn push_normalized(out: &mut String, line: &str) {
    let t = line.trim_matches(' ');
    let mut rest = t;
    while let Some(i) = rest.find("  ") {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> String {
        let mut o = String::new();
        push_normalized(&mut o, s);
        o
    }

    #[test]
    fn the_double_space_pass_is_one_non_overlapping_pass() {
        assert_eq!(n("two  spaces"), "two spaces");
        assert_eq!(n("three   spaces"), "three  spaces");
        assert_eq!(n("a    b"), "a  b");
        assert_eq!(n("five     x"), "five   x");
    }

    #[test]
    fn lines_are_trimmed() {
        assert_eq!(n("  leading spaces"), "leading spaces");
        assert_eq!(n("trailing spaces   "), "trailing spaces");
        assert_eq!(n("   "), "");
    }
}
