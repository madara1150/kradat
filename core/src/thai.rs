//! Thai language tools: word and line breaking, digits, dates, money, keyboard layout repair.
use icu_segmenter::options::{LineBreakOptions, WordBreakInvariantOptions};
use icu_segmenter::{LineSegmenter, WordSegmenter};

pub fn is_thai(c: char) -> bool {
    ('\u{0e00}'..='\u{0e7f}').contains(&c)
}

/// Marks that sit above or below the previous consonant and never stand alone.
pub fn is_mark(c: char) -> bool {
    matches!(c, '\u{0e31}' | '\u{0e34}'..='\u{0e3a}' | '\u{0e47}'..='\u{0e4e}')
        || matches!(c, '\u{0300}'..='\u{036f}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{20d0}'..='\u{20ff}')
}

/// True when `c` continues the caret cluster started by the character before it.
pub fn joins(prev: char, c: char) -> bool {
    if prev < ' ' || prev == '\u{fffc}' {
        return false;
    }
    is_mark(c) || (c == '\u{0e33}' && is_thai(prev) && prev != '\u{0e33}')
}

fn byte_breaks_to_chars(s: &str, it: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut chars = 0;
    let mut last = 0;
    for b in it {
        chars += s[last..b].chars().count();
        last = b;
        out.push(chars);
    }
    out
}

/// Char offsets where a line may break. The dictionary model is used because the neural one
/// sometimes splits inside common words ("สวัส|ดี").
pub fn line_breaks(s: &str) -> Vec<usize> {
    let seg = LineSegmenter::new_dictionary(LineBreakOptions::default());
    byte_breaks_to_chars(s, seg.segment_str(s))
}

/// Char offsets of word boundaries (double-click, Ctrl+arrow, word count).
pub fn word_breaks(s: &str) -> Vec<usize> {
    let seg = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    byte_breaks_to_chars(s, seg.segment_str(s))
}

pub fn count_words(s: &str) -> usize {
    let chars: Vec<char> = s.chars().collect();
    word_breaks(s).windows(2).filter(|w| chars[w[0]..w[1]].iter().any(|c| c.is_alphanumeric())).count()
}

pub fn to_thai_digits(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_digit() { char::from_u32(0x0e50 + (c as u32 - 48)).unwrap() } else { c }).collect()
}

pub fn to_arabic_digits(s: &str) -> String {
    s.chars().map(|c| if ('\u{0e50}'..='\u{0e59}').contains(&c) { (48 + (c as u32 - 0x0e50) as u8) as char } else { c }).collect()
}

/// Latin words with a capital first letter.
pub fn title_case(s: &str) -> String {
    let mut prev = ' ';
    s.chars()
        .map(|c| {
            let c = if prev.is_alphanumeric() || prev == '\'' { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() };
            prev = c;
            c
        })
        .collect()
}

/// Repair text that looks right but is stored wrong: doubled vowels, split sara am,
/// tone marks typed before vowels, and the private-use glyphs old Thai fonts and PDFs use.
pub fn normalize(s: &str) -> String {
    let mut v: Vec<char> = Vec::with_capacity(s.len());
    for c in s.chars() {
        let c = match c {
            '\u{f700}' => '\u{0e10}',
            '\u{f701}'..='\u{f704}' => char::from_u32(0x0e34 + (c as u32 - 0xf701)).unwrap(),
            '\u{f705}'..='\u{f709}' => char::from_u32(0x0e48 + (c as u32 - 0xf705)).unwrap(),
            '\u{f70a}'..='\u{f70e}' => char::from_u32(0x0e48 + (c as u32 - 0xf70a)).unwrap(),
            '\u{f70f}' => '\u{0e0d}',
            '\u{f710}' => '\u{0e31}',
            '\u{f711}' => '\u{0e4d}',
            '\u{f712}' => '\u{0e47}',
            '\u{f713}'..='\u{f717}' => char::from_u32(0x0e48 + (c as u32 - 0xf713)).unwrap(),
            '\u{f718}'..='\u{f71a}' => char::from_u32(0x0e38 + (c as u32 - 0xf718)).unwrap(),
            c => c,
        };
        let tone = |c: char| ('\u{0e48}'..='\u{0e4b}').contains(&c);
        let vowel = |c: char| matches!(c, '\u{0e31}' | '\u{0e34}'..='\u{0e39}');
        let n = v.len();
        if c == 'เ' && n > 0 && v[n - 1] == 'เ' {
            v[n - 1] = 'แ';
        } else if c == 'า' && n > 0 && v[n - 1] == '\u{0e4d}' {
            v[n - 1] = 'ำ';
        } else if c == 'า' && n > 1 && tone(v[n - 1]) && v[n - 2] == '\u{0e4d}' {
            v[n - 2] = v[n - 1];
            v[n - 1] = 'ำ';
        } else if vowel(c) && n > 0 && tone(v[n - 1]) {
            v.insert(n - 1, c);
        } else if c == '\u{0e33}' && n > 0 && v[n - 1] == '\u{0e4d}' {
            v[n - 1] = c;
        } else if is_mark(c) && is_thai(c) && n > 0 && v[n - 1] == c {
            // the same mark typed twice
        } else {
            v.push(c);
        }
    }
    v.into_iter().collect()
}

const EN: &str = "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./~!@#$%^&*()_+QWERTYUIOP{}|ASDFGHJKL:\"ZXCVBNM<>?";
const TH: &str = "_ๅ/-ภถุึคตจขชๆไำพะัีรนยบลฃฟหกดเ้่าสวงผปแอิืทมใฝ%+๑๒๓๔ู฿๕๖๗๘๙๐\"ฎฑธํ๊ณฯญฐ,ฅฤฆฏโฌ็๋ษศซ.()ฉฮฺ์?ฒฬฦ";

/// Text typed with the wrong keyboard language: "l;ylfu" becomes "สวัสดี" and back.
pub fn swap_layout(s: &str) -> String {
    let thai = s.chars().filter(|&c| is_thai(c)).count();
    let latin = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let (from, to) = if thai > latin { (TH, EN) } else { (EN, TH) };
    let out: String = s
        .chars()
        .map(|c| from.chars().position(|f| f == c).and_then(|i| to.chars().nth(i)).unwrap_or(c))
        .collect();
    out
}

const DIGIT: [&str; 10] = ["ศูนย์", "หนึ่ง", "สอง", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า"];
const PLACE: [&str; 6] = ["", "สิบ", "ร้อย", "พัน", "หมื่น", "แสน"];

fn read_int(n: u128) -> String {
    if n == 0 {
        return String::new();
    }
    let (hi, lo) = (n / 1_000_000, (n % 1_000_000) as u32);
    let mut s = String::new();
    if hi > 0 {
        s += &read_int(hi);
        s += "ล้าน";
    }
    for p in (0..6).rev() {
        let d = (lo / 10u32.pow(p)) % 10;
        if d == 0 {
            continue;
        }
        match (p, d) {
            (1, 1) => s += "สิบ",
            (1, 2) => s += "ยี่สิบ",
            (0, 1) if hi > 0 || lo >= 10 => s += "เอ็ด",
            _ => {
                s += DIGIT[d as usize];
                s += PLACE[p as usize];
            }
        }
    }
    s
}

/// 1234.50 becomes "หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์".
pub fn baht_text(v: f64) -> String {
    if !v.is_finite() || v.abs() >= 1e15 {
        return "#NUM!".into();
    }
    let satang = (v.abs() * 100.0).round() as u128;
    let (b, s) = (satang / 100, satang % 100);
    let mut out = if v < 0.0 && satang > 0 { "ลบ".to_string() } else { String::new() };
    if b > 0 || s == 0 {
        out += &if b == 0 { "ศูนย์".to_string() } else { read_int(b) };
        out += "บาท";
    }
    out += &if s == 0 { "ถ้วน".to_string() } else { read_int(s) + "สตางค์" };
    out
}

pub const MONTHS: [&str; 12] = [
    "มกราคม", "กุมภาพันธ์", "มีนาคม", "เมษายน", "พฤษภาคม", "มิถุนายน", "กรกฎาคม", "สิงหาคม", "กันยายน", "ตุลาคม",
    "พฤศจิกายน", "ธันวาคม",
];
pub const MONTHS_SHORT: [&str; 12] =
    ["ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.", "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค."];

/// Excel serial day number to (year, month, day) in the common era.
pub fn serial_to_ymd(serial: f64) -> Option<(i32, u32, u32)> {
    if !(0.0..2_958_466.0).contains(&serial) {
        return None;
    }
    let z = serial.floor() as i64 - 25569 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    Some(((yoe + era * 400 + (m <= 2) as i64) as i32, m, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baht() {
        assert_eq!(baht_text(0.0), "ศูนย์บาทถ้วน");
        assert_eq!(baht_text(1.0), "หนึ่งบาทถ้วน");
        assert_eq!(baht_text(11.0), "สิบเอ็ดบาทถ้วน");
        assert_eq!(baht_text(21.25), "ยี่สิบเอ็ดบาทยี่สิบห้าสตางค์");
        assert_eq!(baht_text(101.0), "หนึ่งร้อยเอ็ดบาทถ้วน");
        assert_eq!(baht_text(1234.5), "หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์");
        assert_eq!(baht_text(1_000_001.0), "หนึ่งล้านเอ็ดบาทถ้วน");
        assert_eq!(baht_text(0.5), "ห้าสิบสตางค์");
        assert_eq!(baht_text(-5.0), "ลบห้าบาทถ้วน");
    }

    #[test]
    fn layout() {
        assert_eq!(EN.chars().count(), TH.chars().count());
        assert_eq!(swap_layout("l;ylfu"), "สวัสดี");
        assert_eq!(swap_layout("สวัสดี"), "l;ylfu");
        assert_eq!(swap_layout("เนนเสำ"), "google");
    }

    #[test]
    fn normalizes() {
        assert_eq!(normalize("เเม่น้ํา"), "แม่น้ำ");
        assert_eq!(normalize("ท\u{0e48}\u{0e35}"), "ที่");
        assert_eq!(normalize("ป\u{f70a}า"), "ป่า");
        assert_eq!(normalize("น\u{0e4d}\u{0e49}า"), "น้ำ");
        assert_eq!(normalize("ปกติดี"), "ปกติดี");
    }

    #[test]
    fn words() {
        let s = "ฉันรักภาษาไทย";
        let c: Vec<char> = s.chars().collect();
        let w: Vec<String> = word_breaks(s).windows(2).map(|w| c[w[0]..w[1]].iter().collect()).collect();
        assert_eq!(w, ["ฉัน", "รัก", "ภาษา", "ไทย"]);
        assert!(!word_breaks("สวัสดีครับ").contains(&4));
        assert_eq!(count_words("สวัสดีครับ hello world"), 4);
        assert!(line_breaks(s).len() >= 4);
    }

    #[test]
    fn dates() {
        assert_eq!(serial_to_ymd(45658.0), Some((2025, 1, 1)));
        assert_eq!(serial_to_ymd(46380.0), Some((2026, 12, 24)));
        assert_eq!(to_thai_digits("พ.ศ. 2569"), "พ.ศ. ๒๕๖๙");
    }
}
