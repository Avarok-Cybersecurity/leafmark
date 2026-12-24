"""Convert get_text("dict") JSON (as written by ref-run.py) to the plain TSV page format read by
the ignored calibration test `crates/leafmark/tests/md_calibrate.rs`. Scratch use only.

Usage: python scripts/dict-to-tsv.py IN.dict.json OUT.tsv
Rows: `P w h` per page, `B` per text block, `L wmode dx dy` per line,
`S size flags char_flags color alpha asc desc ox oy x0 y0 x1 y1<TAB>text<TAB>font` per span.
"""
import json, sys


def main() -> None:
    pages = json.load(open(sys.argv[1]))
    with open(sys.argv[2], "w") as out:
        for p in pages:
            out.write(f"P {p['width']} {p['height']}\n")
            for b in p["blocks"]:
                if b.get("type", 0) != 0:
                    continue
                out.write("B\n")
                for l in b["lines"]:
                    out.write(f"L {l['wmode']} {l['dir'][0]} {l['dir'][1]}\n")
                    for s in l["spans"]:
                        t = s["text"].replace("\t", " ").replace("\n", " ")
                        nums = [s["size"], s["flags"], s["char_flags"], s["color"], s["alpha"], s["ascender"],
                                s["descender"], *s["origin"], *s["bbox"]]
                        out.write("S " + " ".join(str(n) for n in nums) + "\t" + t + "\t" + s["font"] + "\n")


if __name__ == "__main__":
    main()
