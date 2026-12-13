#[path = "../runtime/grapheme.rs"]
mod grapheme;

#[test]
fn unicode_18_extended_grapheme_boundaries() {
    assert_eq!(grapheme::starts("").count(), 0);
    let mut cases = 0;
    for line in include_str!("GraphemeBreakTest.txt").lines() {
        let mut text = String::new();
        let mut expected = Vec::new();
        for token in line.split('#').next().unwrap().split_whitespace() {
            match token {
                "÷" => expected.push(text.len()),
                "×" => (),
                hex => text.push(char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap()),
            }
        }
        if expected.is_empty() {
            continue;
        }
        let actual = grapheme::starts(&text)
            .chain([text.len()])
            .collect::<Vec<_>>();
        assert_eq!(actual, expected, "{line}");
        cases += 1;
    }
    assert_eq!(cases, 853);
}
