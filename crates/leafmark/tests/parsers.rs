//! Content lexer and CMap parsers: examples plus property tests (never panic, round-trips).

use leafmark::content::{decode_hex, decode_literal, parse_number, Lexer, Operand};
use leafmark::font::cmap::{parse_encoding, parse_to_unicode};
use leafmark::font::uni::Uni;
use proptest::prelude::*;

fn ops_of(src: &[u8]) -> Vec<(String, Vec<String>)> {
    let mut lx = Lexer::new(src);
    let mut ops = Vec::new();
    let mut out = Vec::new();
    while let Some(kw) = lx.next_op(&mut ops) {
        let shown = ops.iter().map(|o| format!("{o:?}")).collect();
        out.push((String::from_utf8_lossy(kw).into_owned(), shown));
    }
    out
}

#[test]
fn lexes_operators_and_operands() {
    let v = ops_of(b"BT /F1 12 Tf 72 700.5 Td [(a\\)b) -250 <48 49>] TJ ET % comment\nq");
    let names: Vec<&str> = v.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names, ["BT", "Tf", "Td", "TJ", "ET", "q"]);
    assert_eq!(v[1].1, ["Name([70, 49])", "Num(12.0)"]);
    assert_eq!(v[2].1, ["Num(72.0)", "Num(700.5)"]);
    assert_eq!(v[3].1.len(), 5, "[ str num hex ]");
}

#[test]
fn inline_images_are_skipped_as_one_operator() {
    let v = ops_of(b"q BI /W 2 /H 1 /BPC 8 /CS /G ID \x00EI\xff EI Q");
    let names: Vec<&str> = v.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names, ["q", "BI", "Q"]);
}

#[test]
fn numbers() {
    assert_eq!(parse_number(b"-.5"), Some(-0.5));
    assert_eq!(parse_number(b"+3"), Some(3.0));
    assert_eq!(parse_number(b"4."), Some(4.0));
    assert_eq!(parse_number(b"abc"), None);
}

#[test]
fn string_escapes() {
    let mut out = Vec::new();
    decode_literal(b"a\\n\\(\\101\\\r\nb", &mut out);
    assert_eq!(out, b"a\n(Ab");
    out.clear();
    decode_hex(b"48 6 9", &mut out);
    assert_eq!(out, b"Hi");
    out.clear();
    decode_hex(b"414", &mut out);
    assert_eq!(out, b"A@", "odd digit count pads with 0");
}

#[test]
fn to_unicode_bfchar_and_bfrange() {
    let cm = b"1 begincodespacerange <00> <FF> endcodespacerange\n\
        2 beginbfchar <01> <0041> <02> <00660069> endbfchar\n\
        2 beginbfrange <10> <12> <0061> <20> <21> [<0058> <0059>] endbfrange";
    let (m, bad) = parse_to_unicode(cm);
    assert_eq!(bad, 0);
    assert_eq!(m.get(1), Uni::Char('A'));
    assert_eq!(m.pool.get(m.get(2)), "fi");
    assert_eq!(m.get(0x12), Uni::Char('c'));
    assert_eq!(m.get(0x21), Uni::Char('Y'));
    assert_eq!(m.get(0x13), Uni::None);
}

#[test]
fn to_unicode_empty_and_nul_targets_map_nothing() {
    let (m, _) = parse_to_unicode(b"2 beginbfchar <01> <> <02> <0000> endbfchar");
    assert_eq!(m.get(1), Uni::None);
    assert_eq!(m.get(2), Uni::None);
}

#[test]
fn to_unicode_control_targets() {
    // Measured: lone control characters map nothing, lone tab/LF/CR become a space, and a
    // control character inside a longer target is kept.
    let (m, _) = parse_to_unicode(
        b"6 beginbfchar <01> <0001> <02> <007F> <03> <0085> <04> <0009> <05> <000D> \
          <06> <00410001> endbfchar 1 beginbfrange <10> <11> <001E> endbfrange",
    );
    assert_eq!(m.get(1), Uni::None);
    assert_eq!(m.get(2), Uni::None);
    assert_eq!(m.get(3), Uni::None);
    assert_eq!(m.get(4), Uni::Char(' '));
    assert_eq!(m.get(5), Uni::Char(' '));
    assert_eq!(m.pool.get(m.get(6)), "A\u{1}");
    assert_eq!(m.get(0x10), Uni::None);
    assert_eq!(m.get(0x11), Uni::None);
}

#[test]
fn encoding_cmap_two_byte_codes() {
    let cm = b"/WMode 1 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
        1 begincidrange <0010> <0020> 100 endcidrange 1 begincidchar <0030> 7 endcidchar";
    let e = parse_encoding(cm);
    assert_eq!(e.wmode, 1);
    assert_eq!(e.next_code(&[0x00, 0x12, 0x99]), (0x12, 2));
    assert_eq!(e.cid(0x12), Some(102));
    assert_eq!(e.cid(0x30), Some(7));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    #[test]
    fn lexer_never_panics(data in proptest::collection::vec(any::<u8>(), 0..512)) {
        let mut lx = Lexer::new(&data);
        let mut ops = Vec::new();
        let mut n = 0;
        while lx.next_op(&mut ops).is_some() {
            n += 1;
            prop_assert!(n <= data.len() + 1, "the lexer always makes progress");
        }
    }

    #[test]
    fn numbers_round_trip(x in -1.0e6f32..1.0e6f32) {
        let s = format!("{x}");
        let got = parse_number(s.as_bytes()).expect("number");
        prop_assert!((got - x).abs() <= x.abs() * 1e-6 + 1e-6);
        let ops = ops_of(format!("{s} w").as_bytes());
        prop_assert_eq!(ops.len(), 1);
    }

    #[test]
    fn literal_strings_round_trip(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        let mut src = Vec::from(&b"("[..]);
        for &b in &bytes {
            if matches!(b, b'(' | b')' | b'\\') { src.push(b'\\'); }
            if b == b'\r' { src.extend_from_slice(b"\\r"); continue; }
            src.push(b);
        }
        src.extend_from_slice(b") Tj");
        let mut lx = Lexer::new(&src);
        let mut ops = Vec::new();
        prop_assert_eq!(lx.next_op(&mut ops), Some(&b"Tj"[..]));
        let Operand::Str(raw) = ops[0] else { panic!("not a string: {:?}", ops[0]) };
        let mut out = Vec::new();
        decode_literal(raw, &mut out);
        prop_assert_eq!(out, bytes);
    }

    #[test]
    fn cmap_parsers_never_panic(data in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = parse_to_unicode(&data);
        let e = parse_encoding(&data);
        let _ = e.next_code(&data);
    }

    #[test]
    fn to_unicode_round_trips(map in proptest::collection::btree_map(0u32..0x10000, proptest::char::range('\u{20}', '\u{D7FF}').prop_filter("lone controls map nothing", |c| !c.is_control()), 1..40)) {
        let mut cm = format!("1 begincodespacerange <0000> <FFFF> endcodespacerange\n{} beginbfchar\n", map.len());
        for (code, ch) in &map {
            let mut u = [0u16; 2];
            let units: Vec<u8> = ch.encode_utf16(&mut u).iter().flat_map(|w| w.to_be_bytes()).collect();
            cm.push_str(&format!("<{}> <{}>\n", hex(&code.to_be_bytes()[2..]), hex(&units)));
        }
        cm.push_str("endbfchar");
        let (m, bad) = parse_to_unicode(cm.as_bytes());
        prop_assert_eq!(bad, 0);
        for (code, ch) in &map {
            prop_assert_eq!(m.pool.get(m.get(*code)).chars().next().or(match m.get(*code) { Uni::Char(c) => Some(c), _ => None }), Some(*ch));
        }
    }
}
