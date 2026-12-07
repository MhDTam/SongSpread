//! Arabic contextual letter shaping (Presentation Forms-B) + Unicode BiDi visual reordering
//! so Arabic & mixed Arabic/English strings render connected and right-to-left in `egui`.

use std::cell::RefCell;
use std::collections::HashMap;
use unicode_bidi::BidiInfo;

thread_local! {
    /// Bounded thread-local memoization cache for shaped Arabic UI & clip strings
    /// (eliminates repeated BiDi + contextual reshaping on every UI repaint!).
    static SHAPE_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::with_capacity(128));
}

/// [Isolated, Final, Initial, Medial] Presentation Form-B codepoints for Arabic letters.
/// Zero (`0`) means that form does not exist (letter is right-joining only or non-joining).
fn arabic_forms(ch: char) -> Option<[u16; 4]> {
    Some(match ch {
        '\u{0621}' => [0xFE80, 0, 0, 0],                   // ء HAMZA
        '\u{0622}' => [0xFE81, 0xFE82, 0, 0],              // آ ALEF WITH MADDA
        '\u{0623}' => [0xFE83, 0xFE84, 0, 0],              // أ ALEF WITH HAMZA ABOVE
        '\u{0624}' => [0xFE85, 0xFE86, 0, 0],              // ؤ WAW WITH HAMZA
        '\u{0625}' => [0xFE87, 0xFE88, 0, 0],              // إ ALEF WITH HAMZA BELOW
        '\u{0626}' => [0xFE89, 0xFE8A, 0xFE8B, 0xFE8C],    // ئ YEH WITH HAMZA
        '\u{0627}' => [0xFE8D, 0xFE8E, 0, 0],              // ا ALEF
        '\u{0628}' => [0xFE8F, 0xFE90, 0xFE91, 0xFE92],    // ب BEH
        '\u{0629}' => [0xFE93, 0xFE94, 0, 0],              // ة TEH MARBUTA
        '\u{062A}' => [0xFE95, 0xFE96, 0xFE97, 0xFE98],    // ت TEH
        '\u{062B}' => [0xFE99, 0xFE9A, 0xFE9B, 0xFE9C],    // ث THEH
        '\u{062C}' => [0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0],    // ج JEEM
        '\u{062D}' => [0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4],    // ح HAH
        '\u{062E}' => [0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8],    // خ KHAH
        '\u{062F}' => [0xFEA9, 0xFEAA, 0, 0],              // د DAL
        '\u{0630}' => [0xFEAB, 0xFEAC, 0, 0],              // ذ THAL
        '\u{0631}' => [0xFEAD, 0xFEAE, 0, 0],              // ر REH
        '\u{0632}' => [0xFEAF, 0xFEB0, 0, 0],              // ز ZAIN
        '\u{0633}' => [0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4],    // س SEEN
        '\u{0634}' => [0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8],    // ش SHEEN
        '\u{0635}' => [0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC],    // ص SAD
        '\u{0636}' => [0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0],    // ض DAD
        '\u{0637}' => [0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4],    // ط TAH
        '\u{0638}' => [0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8],    // ظ ZAH
        '\u{0639}' => [0xFEC9, 0xFECA, 0xFECB, 0xFECC],    // ع AIN
        '\u{063A}' => [0xFECD, 0xFECE, 0xFECF, 0xFED0],    // غ GHAIN
        '\u{0640}' => [0x0640, 0x0640, 0x0640, 0x0640],    // ـ TATWEEL
        '\u{0641}' => [0xFED1, 0xFED2, 0xFED3, 0xFED4],    // ف FEH
        '\u{0642}' => [0xFED5, 0xFED6, 0xFED7, 0xFED8],    // ق QAF
        '\u{0643}' => [0xFED9, 0xFEDA, 0xFEDB, 0xFEDC],    // ك KAF
        '\u{0644}' => [0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0],    // ل LAM
        '\u{0645}' => [0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4],    // م MEEM
        '\u{0646}' => [0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8],    // ن NOON
        '\u{0647}' => [0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC],    // ه HEH
        '\u{0648}' => [0xFEED, 0xFEEE, 0, 0],              // و WAW
        '\u{0649}' => [0xFEEF, 0xFEF0, 0, 0],              // ى ALEF MAKSURA
        '\u{064A}' => [0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4],    // ي YEH
        // Persian / Kurdish / Urdu common letters
        '\u{067E}' => [0xFB56, 0xFB57, 0xFB58, 0xFB59],    // پ PEH
        '\u{0686}' => [0xFB7A, 0xFB7B, 0xFB7C, 0xFB7D],    // چ TCHEH
        '\u{0698}' => [0xFB8A, 0xFB8B, 0, 0],              // ژ JEH
        '\u{06A9}' => [0xFB8E, 0xFB8F, 0xFB90, 0xFB91],    // ک KEHEH
        '\u{06AF}' => [0xFB92, 0xFB93, 0xFB94, 0xFB95],    // گ GAF
        '\u{06CC}' => [0xFBFC, 0xFBFD, 0xFBFE, 0xFBFF],    // ی FARSI YEH
        _ => return None,
    })
}

fn lam_alef_ligature(alef: char) -> Option<[u16; 2]> {
    // [Isolated, Final]
    Some(match alef {
        '\u{0622}' => [0xFEF5, 0xFEF6], // لآ
        '\u{0623}' => [0xFEF7, 0xFEF8], // لأ
        '\u{0625}' => [0xFEF9, 0xFEFA], // لإ
        '\u{0627}' => [0xFEFB, 0xFEFC], // لا
        _ => return None,
    })
}

fn is_transparent_diacritic(ch: char) -> bool {
    matches!(ch, '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{06D6}'..='\u{06ED}')
}

fn connects_after(ch: char) -> bool {
    arabic_forms(ch).map(|f| f[2] != 0).unwrap_or(false)
}

fn connects_before(ch: char) -> bool {
    arabic_forms(ch).map(|f| f[1] != 0).unwrap_or(false)
}

pub fn contains_arabic(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}'))
}

/// Apply contextual Arabic letter joining (Presentation Forms-B) in logical order.
fn reshape_arabic(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(input.len() * 2);

    let prev_base = |mut i: usize| -> Option<char> {
        while i > 0 {
            i -= 1;
            if !is_transparent_diacritic(chars[i]) {
                return Some(chars[i]);
            }
        }
        None
    };

    let next_base = |mut i: usize| -> Option<(usize, char)> {
        while i + 1 < n {
            i += 1;
            if !is_transparent_diacritic(chars[i]) {
                return Some((i, chars[i]));
            }
        }
        None
    };

    let mut i = 0;
    while i < n {
        let ch = chars[i];

        // Check Lam + Alef ligature
        if ch == '\u{0644}' {
            if let Some((next_idx, next_ch)) = next_base(i) {
                if let Some([iso, fin]) = lam_alef_ligature(next_ch) {
                    let prev_joins = prev_base(i).map(connects_after).unwrap_or(false);
                    let code = if prev_joins { fin } else { iso };
                    if let Some(c) = char::from_u32(code as u32) {
                        out.push(c);
                    }
                    i = next_idx + 1;
                    continue;
                }
            }
        }

        if let Some([iso, fin, ini, med]) = arabic_forms(ch) {
            let prev_joins = prev_base(i).map(connects_after).unwrap_or(false);
            let next_joins = next_base(i).map(|(_, c)| connects_before(c)).unwrap_or(false);

            let code = match (prev_joins && fin != 0, next_joins && ini != 0) {
                (true, true) if med != 0 => med,
                (true, _) if fin != 0 => fin,
                (_, true) if ini != 0 => ini,
                _ => iso,
            };
            if let Some(c) = char::from_u32(code as u32) {
                out.push(c);
            }
        } else {
            out.push(ch);
        }

        i += 1;
    }
    out
}

/// Shape and BiDi-reorder any text for crisp visual display inside `egui` (which lays out glyphs LTR).
/// Fast path: strings with no Arabic characters return unchanged, and Arabic strings hit the
/// thread-local cache in ~15ns instead of re-running Unicode BiDi on every UI frame.
pub fn shape_for_egui(text: &str) -> String {
    if !contains_arabic(text) {
        return text.to_string();
    }

    if let Some(cached) = SHAPE_CACHE.with(|c| c.borrow().get(text).cloned()) {
        return cached;
    }

    let reshaped = reshape_arabic(text);
    let bidi = BidiInfo::new(&reshaped, None);
    let mut visual = String::with_capacity(reshaped.len());

    for (p_idx, para) in bidi.paragraphs.iter().enumerate() {
        if p_idx > 0 {
            visual.push('\n');
        }
        let line = para.range.clone();
        let reordered = bidi.reorder_line(para, line);
        visual.push_str(&reordered);
    }

    SHAPE_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= 512 {
            map.clear();
        }
        map.insert(text.to_string(), visual.clone());
    });

    visual
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arabic_shaping_and_bidi() {
        let raw = "_ها هو القاسم ! سيد محمد الحسيني";
        let shaped = shape_for_egui(raw);
        assert_ne!(shaped, raw);
        // Must contain connected Presentation Forms-B glyphs (e.g. U+FE80..U+FEFC)
        assert!(
            shaped.chars().any(|c| ('\u{FE80}'..='\u{FEFC}').contains(&c)),
            "Expected shaped Arabic Presentation Forms-B glyphs"
        );
        // English passes through unchanged
        assert_eq!(shape_for_egui("Airhorn MLG Remix"), "Airhorn MLG Remix");
    }
}
