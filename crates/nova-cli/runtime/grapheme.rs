include!("grapheme_data.rs");

fn properties(ch: char) -> u8 {
    let cp = ch as u32;
    match cp {
        0xac00..=0xd7a3 => {
            if (cp - 0xac00) % 28 == 0 {
                LV
            } else {
                LVT
            }
        }
        0x20..=0x7e => OTHER,
        _ => {
            let end = TRANSITIONS.partition_point(|entry| entry >> 7 <= cp);
            (TRANSITIONS[end - 1] & 127) as u8
        }
    }
}

// UAX #29 extended grapheme clusters. State summarizes the suffix before
// the next scalar so arbitrarily long runs never require a backward scan.
pub(crate) fn starts(text: &str) -> impl Iterator<Item = usize> + '_ {
    let mut previous = CONTROL;
    let mut odd_ri = false;
    let mut pictographic = false;
    let mut after_emoji_zwj = false;
    let mut linked = false;
    text.char_indices().filter_map(move |(index, ch)| {
        let bits = properties(ch);
        let class = bits & 15;
        let emoji = bits & 16 != 0;
        let indic = bits >> 5;
        let boundary = match (previous, class) {
            (CR, LF) => false,
            (CR | LF | CONTROL, _) | (_, CR | LF | CONTROL) => true,
            (L, L | V | LV | LVT) | (LV | V, V | T) | (LVT | T, T) => false,
            (_, EXTEND | ZWJ | SPACINGMARK) | (PREPEND, _) => false,
            _ if linked && indic == 1 => false,
            _ if after_emoji_zwj && emoji => false,
            (_, REGIONAL_INDICATOR) if odd_ri => false,
            _ => true,
        };
        odd_ri = class == REGIONAL_INDICATOR && !odd_ri;
        after_emoji_zwj = pictographic && class == ZWJ;
        pictographic = emoji || (pictographic && class == EXTEND);
        // Unicode 18 GB9c allows a linker even without a preceding consonant.
        linked = indic == 3 || (linked && indic == 2);
        previous = class;
        boundary.then_some(index)
    })
}
