import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import pytest  # noqa: E402
from fidelity import char_similarity, headings, list_items, reading_order, score, table_cells  # noqa: E402


def test_identical_pages_score_one():
    pages = ["# Title\n\nSome **bold** text\n\n- item\n", "| a | b |\n|---|---|\n| 1 | 2 |\n"]
    s = score(pages, pages)
    assert s["char_similarity"] == 1.0 and s["reading_order"] == 1.0
    assert s["headings_p"] == s["headings_r"] == 1.0
    assert s["tables_ref"] == s["tables_ours"] == 1 and s["table_cells_f1"] == 1.0


def test_whitespace_differences_do_not_count():
    assert char_similarity("a  b\n\nc", "a b c") == 1.0


def test_reordered_words_lower_reading_order_only_partly():
    assert 0.0 < reading_order("one two three four", "three four one two") < 1.0


def test_heading_levels_matter():
    assert headings("## Intro") != headings("# Intro")
    assert headings("# **Intro**") == headings("# Intro")


def test_list_items_numbered_and_bulleted():
    assert sum(list_items("- a\n1. b\n2) c\nplain").values()) == 3


def test_table_separator_row_is_not_a_cell():
    n, cells = table_cells("| x | y |\n| --- | :-: |\n| 1 | 2 |")
    assert n == 1 and sum(cells.values()) == 4


def test_page_count_mismatch_fails_fast():
    with pytest.raises(ValueError):
        score(["a"], ["a", "b"])


def test_completely_different_text_scores_low():
    assert char_similarity("abcdefgh", "zyxwvuts") < 0.2


def test_table_counts_match_per_page():
    t = "|a|\n|---|\n|1|\n"
    s = score([t, t + "\nx\n\n" + t, ""], [t + "\nx\n\n" + t, t, t])
    assert (s["tables_ref"], s["tables_ours"], s["tables_matched"]) == (3, 4, 2)
