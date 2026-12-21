// Regular expressions: sets of characters, and the program that a pattern becomes

use std::cell::RefCell;
use crate::*;

// Runs of characters that Rust calls alphanumeric and Python doesn't, mostly marks
const RE_MARKS: [(u32, u32); 175] = [
    (0x345, 0x36f), (0x5b0, 0x5c7), (0x610, 0x61a), (0x64b, 0x65f), (0x670, 0x670), (0x6d6, 0x6e4), (0x6e7, 0x6ed),
    (0x711, 0x711), (0x730, 0x73f), (0x7a6, 0x7b0), (0x816, 0x817), (0x81b, 0x823), (0x825, 0x827), (0x829, 0x82c),
    (0x897, 0x897), (0x8d4, 0x903), (0x93a, 0x93b), (0x93e, 0x94f), (0x955, 0x957), (0x962, 0x963), (0x981, 0x983),
    (0x9be, 0x9cc), (0x9d7, 0x9d7), (0x9e2, 0x9e3), (0xa01, 0xa03), (0xa3e, 0xa51), (0xa70, 0xa71), (0xa75, 0xa83),
    (0xabe, 0xacc), (0xae2, 0xae3), (0xafa, 0xb03), (0xb3e, 0xb57), (0xb62, 0xb63), (0xb82, 0xb82), (0xbbe, 0xbcc),
    (0xbd7, 0xbd7), (0xc00, 0xc04), (0xc3e, 0xc56), (0xc62, 0xc63), (0xc81, 0xc83), (0xcbe, 0xcd6), (0xce2, 0xce3),
    (0xcf3, 0xd03), (0xd3e, 0xd4c), (0xd57, 0xd57), (0xd62, 0xd63), (0xd81, 0xd83), (0xdcf, 0xddf), (0xdf2, 0xdf3),
    (0xe31, 0xe31), (0xe34, 0xe3a), (0xe4d, 0xe4d), (0xeb1, 0xeb1), (0xeb4, 0xebc), (0xecd, 0xecd), (0xf71, 0xf83),
    (0xf8d, 0xfbc), (0x102b, 0x103e), (0x1056, 0x1059), (0x105e, 0x1060), (0x1062, 0x1064), (0x1067, 0x106d),
    (0x1071, 0x1074), (0x1082, 0x108d), (0x108f, 0x108f), (0x109a, 0x109d), (0x1712, 0x1713), (0x1732, 0x1733),
    (0x1752, 0x1753), (0x1772, 0x1773), (0x17b6, 0x17c8), (0x1885, 0x1886), (0x18a9, 0x18a9), (0x1920, 0x1938),
    (0x1a17, 0x1a1b), (0x1a55, 0x1a74), (0x1abf, 0x1b04), (0x1b35, 0x1b43), (0x1b80, 0x1b82), (0x1ba1, 0x1bad),
    (0x1be7, 0x1bf1), (0x1c24, 0x1c36), (0x1dd3, 0x1df4), (0x24b6, 0x24e9), (0x2de0, 0x2dff), (0xa674, 0xa67b),
    (0xa69e, 0xa69f), (0xa802, 0xa802), (0xa80b, 0xa80b), (0xa823, 0xa827), (0xa880, 0xa881), (0xa8b4, 0xa8c5),
    (0xa8ff, 0xa8ff), (0xa926, 0xa92a), (0xa947, 0xa952), (0xa980, 0xa983), (0xa9b4, 0xa9bf), (0xa9e5, 0xa9e5),
    (0xaa29, 0xaa36), (0xaa43, 0xaa43), (0xaa4c, 0xaa4d), (0xaa7b, 0xaa7d), (0xaab0, 0xaab0), (0xaab2, 0xaab4),
    (0xaab7, 0xaab8), (0xaabe, 0xaabe), (0xaaeb, 0xaaef), (0xaaf5, 0xaaf5), (0xabe3, 0xabea), (0xfb1e, 0xfb1e),
    (0x10376, 0x1037a), (0x10a01, 0x10a0f), (0x10d24, 0x10d27), (0x10d69, 0x10d69), (0x10eab, 0x10eac),
    (0x10efa, 0x10efc), (0x11000, 0x11002), (0x11038, 0x11045), (0x11073, 0x11074), (0x11080, 0x11082),
    (0x110b0, 0x110c2), (0x11100, 0x11102), (0x11127, 0x11132), (0x11145, 0x11146), (0x11180, 0x11182),
    (0x111b3, 0x111bf), (0x111ce, 0x111cf), (0x1122c, 0x1123e), (0x11241, 0x11241), (0x112df, 0x112e8),
    (0x11300, 0x11303), (0x1133e, 0x1134c), (0x11357, 0x11357), (0x11362, 0x11363), (0x113b8, 0x113cd),
    (0x11435, 0x11445), (0x114b0, 0x114c1), (0x115af, 0x115be), (0x115dc, 0x115dd), (0x11630, 0x11640),
    (0x116ab, 0x116b5), (0x1171d, 0x1172a), (0x1182c, 0x11838), (0x11930, 0x1193c), (0x11940, 0x11940),
    (0x11942, 0x11942), (0x119d1, 0x119df), (0x119e4, 0x119e4), (0x11a01, 0x11a0a), (0x11a35, 0x11a39),
    (0x11a3b, 0x11a3e), (0x11a51, 0x11a5b), (0x11a8a, 0x11a97), (0x11b60, 0x11b67), (0x11c2f, 0x11c3e),
    (0x11c92, 0x11cb6), (0x11d31, 0x11d43), (0x11d47, 0x11d47), (0x11d8a, 0x11d96), (0x11ef3, 0x11f01),
    (0x11f03, 0x11f03), (0x11f34, 0x11f40), (0x1611e, 0x1612e), (0x16f4f, 0x16f4f), (0x16f51, 0x16f92),
    (0x16ff0, 0x16ff1), (0x1bc9e, 0x1bc9e), (0x1e000, 0x1e02a), (0x1e08f, 0x1e08f), (0x1e6e3, 0x1e6e3),
    (0x1e6e6, 0x1e6e6), (0x1e6ee, 0x1e6ef), (0x1e6f5, 0x1e6f5), (0x1e947, 0x1e947), (0x1f130, 0x1f189),
];

// Decimal digits beyond ASCII
const RE_DIGITS: [(u32, u32); 71] = [
    (0x660, 0x669), (0x6f0, 0x6f9), (0x7c0, 0x7c9), (0x966, 0x96f), (0x9e6, 0x9ef), (0xa66, 0xa6f), (0xae6, 0xaef),
    (0xb66, 0xb6f), (0xbe6, 0xbef), (0xc66, 0xc6f), (0xce6, 0xcef), (0xd66, 0xd6f), (0xde6, 0xdef), (0xe50, 0xe59),
    (0xed0, 0xed9), (0xf20, 0xf29), (0x1040, 0x1049), (0x1090, 0x1099), (0x17e0, 0x17e9), (0x1810, 0x1819),
    (0x1946, 0x194f), (0x19d0, 0x19d9), (0x1a80, 0x1a89), (0x1a90, 0x1a99), (0x1b50, 0x1b59), (0x1bb0, 0x1bb9),
    (0x1c40, 0x1c49), (0x1c50, 0x1c59), (0xa620, 0xa629), (0xa8d0, 0xa8d9), (0xa900, 0xa909), (0xa9d0, 0xa9d9),
    (0xa9f0, 0xa9f9), (0xaa50, 0xaa59), (0xabf0, 0xabf9), (0xff10, 0xff19), (0x104a0, 0x104a9), (0x10d30, 0x10d39),
    (0x10d40, 0x10d49), (0x11066, 0x1106f), (0x110f0, 0x110f9), (0x11136, 0x1113f), (0x111d0, 0x111d9),
    (0x112f0, 0x112f9), (0x11450, 0x11459), (0x114d0, 0x114d9), (0x11650, 0x11659), (0x116c0, 0x116c9),
    (0x116d0, 0x116e3), (0x11730, 0x11739), (0x118e0, 0x118e9), (0x11950, 0x11959), (0x11bf0, 0x11bf9),
    (0x11c50, 0x11c59), (0x11d50, 0x11d59), (0x11da0, 0x11da9), (0x11de0, 0x11de9), (0x11f50, 0x11f59),
    (0x16130, 0x16139), (0x16a60, 0x16a69), (0x16ac0, 0x16ac9), (0x16b50, 0x16b59), (0x16d70, 0x16d79),
    (0x1ccf0, 0x1ccf9), (0x1d7ce, 0x1d7ff), (0x1e140, 0x1e149), (0x1e2f0, 0x1e2f9), (0x1e4f0, 0x1e4f9),
    (0x1e5f1, 0x1e5fa), (0x1e950, 0x1e959), (0x1fbf0, 0x1fbf9),
];

// Small letters that share their capital with another one, which stands for both
const RE_TWINS: [(u32, u32); 26] = [
    (0x131, 0x69), (0x17f, 0x73), (0x3b9, 0x345), (0x3bc, 0xb5), (0x3c3, 0x3c2), (0x3d0, 0x3b2), (0x3d1, 0x3b8),
    (0x3d5, 0x3c6), (0x3d6, 0x3c0), (0x3f0, 0x3ba), (0x3f1, 0x3c1), (0x3f5, 0x3b5), (0x1c80, 0x432), (0x1c81, 0x434),
    (0x1c82, 0x43e), (0x1c83, 0x441), (0x1c84, 0x442), (0x1c85, 0x442), (0x1c86, 0x44a), (0x1c87, 0x463),
    (0x1e9b, 0x1e61), (0x1fbe, 0x345), (0x1fd3, 0x390), (0x1fe3, 0x3b0), (0xa64b, 0x1c88), (0xfb06, 0xfb05),
];

fn in_ranges(ranges: &[(u32, u32)], c: u32) -> bool {
    let (mut low, mut high) = (0, ranges.len());
    while low < high {
        let mid = (low + high) / 2;
        if ranges[mid].1 < c {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low < ranges.len() && ranges[low].0 <= c
}

fn is_digit_code(c: u32, full: bool) -> bool {
    if c < 128 || !full { c >= 48 && c <= 57 } else { in_ranges(&RE_DIGITS, c) }
}

fn is_space_code(c: u32, full: bool) -> bool {
    if !full {
        return c == 32 || (c >= 9 && c <= 13);
    }
    match char::from_u32(c) {
        Some(c) => is_space(c),
        None => false,
    }
}

pub fn is_word_code(c: u32, full: bool) -> bool {
    if c < 128 || !full {
        return c == 95 || (c < 128 && (c as u8).is_ascii_alphanumeric());
    }
    match char::from_u32(c) {
        Some(x) => x.is_alphanumeric() && !in_ranges(&RE_MARKS, c),
        None => false,
    }
}

pub fn lower_code(c: u32, case: ReCase) -> u32 {
    if case == ReCase::Exact || (c >= 128 && case == ReCase::Ascii) {
        return c;
    }
    if c < 128 {
        return (c as u8).to_ascii_lowercase() as u32;
    }
    match char::from_u32(c) {
        Some(x) => match x.to_lowercase().next() {
            Some(x) => x as u32,
            None => c,
        },
        None => c,
    }
}

fn upper_code(c: u32, case: ReCase) -> u32 {
    if case == ReCase::Exact || (c >= 128 && case == ReCase::Ascii) {
        return c;
    }
    match char::from_u32(c) {
        Some(x) => match x.to_uppercase().next() {
            Some(x) => x as u32,
            None => c,
        },
        None => c,
    }
}

// What all characters that are the same without case have in common
pub fn fold_code(c: u32, case: ReCase) -> u32 {
    let c = lower_code(c, case);
    if c < 128 || case != ReCase::Full {
        return c;
    }
    let (mut low, mut high) = (0, RE_TWINS.len());
    while low < high {
        let mid = (low + high) / 2;
        if RE_TWINS[mid].0 < c {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    if low < RE_TWINS.len() && RE_TWINS[low].0 == c { RE_TWINS[low].1 } else { c }
}

fn has_case(c: u32, case: ReCase) -> bool {
    lower_code(c, case) != c || upper_code(c, case) != c
}

// How a run of characters of a set is found
#[derive(Clone, Copy, PartialEq)]
pub enum ReSpan {
    All,
    Except(u32),
    Table,
}

pub struct ReSet {
    pub bits: [bool; 256],
    // Whether all, or none, of the characters from 256 on are in it
    pub beyond: Option<bool>,
    pub span: ReSpan,
    class: ReClass,
    ranges: Vec<(u32, u32)>,
    // What was found out about the characters from 256 to 65535: 1 for those in it, 2 for others
    known: RefCell<Vec<u8>>,
}

const FIRST_WIDE: u32 = 0x10000;

impl ReSet {
    fn new(class: &ReClass) -> ReSet {
        let mut class = class.clone();
        let mut ranges = Vec::new();
        let mut cased = false;
        for item in class.items.iter() {
            let (a, b) = match item {
                ReItem::Range(a, b) => (*a, *b),
                _ => continue,
            };
            if class.case == ReCase::Exact {
                ranges.push((a, b));
                continue;
            }
            // Pairs of characters beyond the first 65536 are looked up one by one.
            let mut c = a;
            while c <= b && c < FIRST_WIDE {
                cased = cased || has_case(c, class.case);
                let folded = fold_code(c, class.case);
                match ranges.last_mut() {
                    Some((_, end)) if *end + 1 == folded => *end = folded,
                    _ => ranges.push((folded, folded)),
                }
                c += 1;
            }
            if b >= FIRST_WIDE {
                cased = true;
                ranges.push((if a < FIRST_WIDE { FIRST_WIDE } else { a }, b));
            }
        }
        if !cased {
            class.case = ReCase::Exact;
        }
        ranges.sort();
        let mut joined: Vec<(u32, u32)> = Vec::new();
        for (a, b) in ranges {
            match joined.last_mut() {
                Some((_, end)) if a <= end.saturating_add(1) => {
                    if b > *end {
                        *end = b;
                    }
                }
                _ => joined.push((a, b)),
            }
        }
        let mut out = ReSet { bits: [false; 256], beyond: None, span: ReSpan::Table, class, ranges: joined, known: RefCell::new(Vec::new()) };
        for c in 0..256 {
            out.bits[c] = out.test(c as u32);
        }
        out.beyond = out.find_beyond();
        out.span = out.find_span();
        out
    }

    fn find_beyond(&self) -> Option<bool> {
        let mut full = false;
        for item in self.class.items.iter() {
            match item {
                ReItem::Kind(_, negated, unicode) => {
                    if *unicode {
                        return None;
                    }
                    full = full || *negated;
                }
                _ => {}
            }
        }
        match self.ranges.last() {
            Some((a, b)) if *b >= 256 && !full => {
                if *a > 256 || *b < 0x10ffff {
                    return None;
                }
                full = true;
            }
            _ => {}
        }
        // Some small characters have capitals beyond, such as the Kelvin sign.
        if self.class.case == ReCase::Full && !full {
            return None;
        }
        Some(full != self.class.negated)
    }

    fn find_span(&self) -> ReSpan {
        let mut out = None;
        for c in 0..256 {
            if !self.bits[c] {
                if out.is_some() {
                    return ReSpan::Table;
                }
                out = Some(c as u32);
            }
        }
        match (out, self.beyond) {
            (Some(c), Some(true)) => ReSpan::Except(c),
            (None, Some(true)) => ReSpan::All,
            _ => ReSpan::Table,
        }
    }

    #[inline]
    pub fn has_wide(&self, c: u32) -> bool {
        match self.known.borrow().get(c as usize) {
            Some(1) => return true,
            Some(2) => return false,
            _ => {}
        }
        self.learn(c)
    }

    #[inline(never)]
    fn learn(&self, c: u32) -> bool {
        let found = self.test(c);
        if c < FIRST_WIDE {
            let mut known = self.known.borrow_mut();
            if known.is_empty() {
                *known = vec![0; FIRST_WIDE as usize];
            }
            known[c as usize] = if found { 1 } else { 2 };
        }
        found
    }

    // Whether a character is in it, worked out from the class
    fn test(&self, c: u32) -> bool {
        let case = self.class.case;
        let mut found = in_ranges(&self.ranges, fold_code(c, case));
        let lower = lower_code(c, case);
        if !found && c >= FIRST_WIDE && case != ReCase::Exact {
            found = in_ranges(&self.ranges, lower) || in_ranges(&self.ranges, upper_code(lower, case));
        }
        for item in self.class.items.iter() {
            if found {
                break;
            }
            if let ReItem::Kind(kind, negated, full) = item {
                let is = match kind {
                    'd' => is_digit_code(lower, *full),
                    's' => is_space_code(lower, *full),
                    _ => is_word_code(lower, *full),
                };
                found = is != *negated;
            }
        }
        found != self.class.negated
    }
}

// The characters that a match may go on with from some place in the program
#[derive(Clone)]
pub struct ReNext {
    pub bits: [bool; 256],
    pub beyond: bool,
    // Whether it may match at the end of the text
    pub end: bool,
    // Whether nothing is known
    pub open: bool,
    // The only character, if there is just one
    pub only: Option<u32>,
}

impl ReNext {
    fn new() -> ReNext {
        ReNext { bits: [false; 256], beyond: false, end: false, open: false, only: None }
    }

    fn anything() -> ReNext {
        ReNext { bits: [true; 256], beyond: true, end: true, open: true, only: None }
    }

    fn add(&mut self, c: u32) {
        if c < 256 {
            self.bits[c as usize] = true;
        } else {
            self.beyond = true;
        }
    }

    fn add_set(&mut self, set: &ReSet) {
        for c in 0..256 {
            self.bits[c] = self.bits[c] || set.bits[c];
        }
        self.beyond = self.beyond || set.beyond != Some(false);
    }

    fn find_only(&mut self) {
        if self.beyond || self.end {
            return;
        }
        for c in 0..256 {
            if self.bits[c] {
                if self.only.is_some() {
                    self.only = None;
                    return;
                }
                self.only = Some(c as u32);
            }
        }
    }

    fn apart_from(&self, set: &ReSet) -> bool {
        !self.open && !(self.beyond && set.beyond != Some(false)) && !(0..256).any(|c| self.bits[c] && set.bits[c])
    }
}

// Where to go on for each next character. The last two places are for those from 256 on and for the end.
pub struct ReTable {
    pub to: [u32; 258],
}

pub const RE_BEYOND: usize = 256;
pub const RE_END: usize = 257;

#[derive(Clone, Copy)]
pub enum ReOp {
    Char(u32),
    // A part of the literals. Its last field says whether some don't fit in a byte.
    Text(u32, u32, bool),
    // The same without case
    Fold(u32, u32, ReCase),
    Set(u32),
    // Repeats of a set
    Rep(ReRep),
    Save(u32),
    // The end of a group
    Close(u32),
    At(ReAt),
    // The places to try, by the next character
    Switch(u32),
    // The same before its table is made
    Alt(u32),
    // Tries the first, and then the second
    Try(u32, u32),
    Jump(u32),
    // Sets up the two registers of a loop
    Start(u32),
    // The loop follows. The place after it is in the loops of the program.
    Loop(u32),
    // Notes the height of the stack and the place in the text in two registers
    Look(u32, u32),
    LookEnd(u32),
    // The same, going on at the last one if the pattern before it doesn't match
    Not(u32, u32, u32),
    NotEnd(u32),
    // Drops what was still to be tried since the register was set
    Mark(u32),
    Cut(u32),
    Ref(u32, ReCase),
    // Goes elsewhere if the group didn't match
    If(u32, u32),
    Fail,
    Accept,
}

#[derive(Clone, Copy)]
pub struct ReRep {
    pub set: u32,
    pub min: u32,
    pub max: u32,
    pub kind: ReKind,
    pub next: u32,
    // Whether the longest run is the only one to try
    pub sure: bool,
}

pub struct ReLoop {
    pub min: u32,
    pub max: u32,
    pub kind: ReKind,
    // Whether the body may match without taking a character
    pub empty: bool,
    pub register: u32,
    pub body: u32,
    pub after: u32,
    // For each next character, as in a table: 1 if the body may match, and 2 if what follows may
    pub ways: [u8; 258],
}

// Where a search looks for a match
#[derive(Clone, Copy, PartialEq)]
pub enum ReWhere {
    Anywhere,
    // Only at the start of the text
    Start,
    // At the start of lines
    Lines,
    // At first where it is, and then at the start of lines: it begins with .*
    Rest,
    // Only where it is: it begins with a .* that takes lines too
    Once,
}

// What the first characters of a match are like
pub struct ReScan {
    // How many of them are known
    pub size: usize,
    // One bit for each of them
    pub mask: [u8; 256],
    pub beyond: u8,
    // Two of them with few choices, given by three ranges: where it is, and the start and width of each range
    pub pair: Option<[(usize, [(u8, u8); 3]); 2]>,
    // One that is always the same, if a match begins with some text
    pub rare: Option<(usize, char)>,
}

pub struct ReProgram {
    pub code: Vec<ReOp>,
    pub sets: Vec<ReSet>,
    pub nexts: Vec<ReNext>,
    pub tables: Vec<ReTable>,
    pub loops: Vec<ReLoop>,
    pub bytes: Vec<u8>,
    pub chars: Vec<char>,
    pub registers: usize,
    pub groups: u32,
    pub names: Vec<(Str, u32)>,
    pub flags: i64,
    pub is_text: bool,
    pub from: ReWhere,
    pub scan: Option<ReScan>,
}

struct Coder {
    p: ReProgram,
    classes: Vec<ReClass>,
    alts: Vec<Vec<u32>>,
    // How much more work may go into looking ahead
    budget: i64,
}

// The one character that a node stands for, as a class
fn one_class(node: &ReNode) -> Option<ReClass> {
    match node {
        ReNode::Lit(c, case) => Some(ReClass { items: vec![ReItem::Range(*c, *c)], negated: false, case: *case }),
        ReNode::Class(class) => Some(class.clone()),
        ReNode::Seq(nodes) if nodes.len() == 1 => one_class(&nodes[0]),
        _ => None,
    }
}

// Whether a node may match without taking a character
fn may_be_empty(node: &ReNode) -> bool {
    if is_deep() {
        return true;
    }
    match node {
        ReNode::Lit(_, _) | ReNode::Class(_) | ReNode::Never => false,
        ReNode::At(_) | ReNode::Ref(_, _) | ReNode::Look(_, _, _) => true,
        ReNode::Seq(nodes) => nodes.iter().all(may_be_empty),
        ReNode::Alt(items) => items.iter().any(|nodes| nodes.iter().all(may_be_empty)),
        ReNode::Repeat(min, _, _, node) => *min == 0 || may_be_empty(node),
        ReNode::Group(_, node) | ReNode::Atomic(node) => may_be_empty(node),
        ReNode::If(_, yes, no) => may_be_empty(yes) || may_be_empty(no),
    }
}

fn has_refs(code: &Vec<ReOp>) -> bool {
    code.iter().any(|op| match op {
        ReOp::Ref(_, _) | ReOp::If(_, _) => true,
        _ => false,
    })
}

// How often a byte turns up in texts, very roughly
fn weight(c: usize) -> u32 {
    match c as u8 {
        b' ' => 60,
        b'e' | b't' | b'a' | b'o' | b'i' | b'n' | b's' | b'r' => 30,
        b'a'..=b'z' => 10,
        b'\n' | b'.' | b',' | b'0'..=b'9' => 6,
        b'A'..=b'Z' | b'!'..=b'~' => 3,
        _ => 1,
    }
}

// The bytes of a set as three ranges, each with its start and width
fn three_ranges(bits: &[bool; 256]) -> Option<[(u8, u8); 3]> {
    let mut out = Vec::new();
    let mut c = 0;
    while c < 256 {
        if bits[c] {
            let start = c;
            while c + 1 < 256 && bits[c + 1] {
                c += 1;
            }
            out.push((start as u8, (c - start) as u8));
        }
        c += 1;
    }
    if out.is_empty() || out.len() > 3 {
        return None;
    }
    let last = out[out.len() - 1];
    while out.len() < 3 {
        out.push(last);
    }
    Some([out[0], out[1], out[2]])
}

impl Coder {
    fn put(&mut self, op: ReOp) -> usize {
        self.p.code.push(op);
        self.p.code.len() - 1
    }

    fn here(&self) -> u32 {
        self.p.code.len() as u32
    }

    fn registers(&mut self, n: usize) -> u32 {
        self.p.registers += n;
        (self.p.registers - n) as u32
    }

    fn set(&mut self, class: &ReClass) -> u32 {
        if let Some(i) = self.classes.iter().position(|c| c == class) {
            return i as u32;
        }
        self.classes.push(class.clone());
        self.p.sets.push(ReSet::new(class));
        self.classes.len() as u32 - 1
    }

    fn text(&mut self, codes: &[(u32, ReCase)]) {
        let mut case = ReCase::Exact;
        for (c, how) in codes.iter() {
            if has_case(*c, *how) {
                case = *how;
            }
        }
        if codes.len() == 1 {
            let (c, _) = codes[0];
            if case == ReCase::Exact {
                self.put(ReOp::Char(c));
            } else {
                let set = self.set(&ReClass { items: vec![ReItem::Range(c, c)], negated: false, case });
                self.put(ReOp::Set(set));
            }
            return;
        }
        let at = self.p.chars.len() as u32;
        let mut wide = false;
        for (c, _) in codes.iter() {
            match char::from_u32(fold_code(*c, case)) {
                Some(c) => {
                    wide = wide || c as u32 > 255;
                    self.p.chars.push(c);
                    self.p.bytes.push(c as u32 as u8);
                }
                None => {
                    self.put(ReOp::Fail);
                    return;
                }
            }
        }
        let size = codes.len() as u32;
        self.put(if case == ReCase::Exact { ReOp::Text(at, size, wide) } else { ReOp::Fold(at, size, case) });
    }

    fn all(&mut self, nodes: &Vec<ReNode>) -> R<()> {
        let mut run: Vec<(u32, ReCase)> = Vec::new();
        for node in nodes.iter() {
            if let ReNode::Lit(c, case) = node {
                let same = match run.last() {
                    Some((_, before)) => before == case,
                    None => true,
                };
                if !same {
                    self.text(&run);
                    run.clear();
                }
                run.push((*c, *case));
                continue;
            }
            if !run.is_empty() {
                self.text(&run);
                run.clear();
            }
            self.node(node)?;
        }
        if !run.is_empty() {
            self.text(&run);
        }
        Ok(())
    }

    fn node(&mut self, node: &ReNode) -> R<()> {
        if is_deep() {
            return Err(too_deep());
        }
        match node {
            ReNode::Lit(c, case) => self.text(&[(*c, *case)]),
            ReNode::Class(class) => {
                let set = self.set(class);
                self.put(ReOp::Set(set));
            }
            ReNode::At(at) => {
                self.put(ReOp::At(*at));
            }
            ReNode::Seq(nodes) => self.all(nodes)?,
            ReNode::Alt(items) => {
                let alt = self.alt();
                let mut ends = Vec::new();
                for (i, nodes) in items.iter().enumerate() {
                    self.way(alt);
                    self.all(nodes)?;
                    if i + 1 < items.len() {
                        ends.push(self.put(ReOp::Fail));
                    }
                }
                let after = self.here();
                for at in ends {
                    self.p.code[at] = ReOp::Jump(after);
                }
            }
            ReNode::Repeat(min, max, kind, node) => match one_class(node) {
                Some(class) => {
                    let set = self.set(&class);
                    self.put(ReOp::Rep(ReRep { set, min: *min, max: *max, kind: *kind, next: 0, sure: false }));
                }
                None => self.repeat(*min, *max, *kind, node)?,
            },
            ReNode::Group(group, node) => {
                self.put(ReOp::Save(*group * 2 - 2));
                self.node(node)?;
                self.put(ReOp::Close(*group));
            }
            ReNode::Ref(group, case) => {
                self.put(ReOp::Ref(*group * 2 - 2, *case));
            }
            ReNode::If(group, yes, no) => {
                let test = self.put(ReOp::Fail);
                self.node(yes)?;
                let end = self.put(ReOp::Fail);
                self.p.code[test] = ReOp::If(*group * 2 - 2, self.here());
                self.node(no)?;
                self.p.code[end] = ReOp::Jump(self.here());
            }
            ReNode::Look(negated, back, node) => {
                let register = self.registers(2);
                let look = self.put(ReOp::Look(register, *back));
                self.node(node)?;
                self.put(if *negated { ReOp::NotEnd(register) } else { ReOp::LookEnd(register) });
                if *negated {
                    self.p.code[look] = ReOp::Not(register, *back, self.here());
                }
            }
            ReNode::Atomic(node) => {
                let register = self.registers(1);
                self.put(ReOp::Mark(register));
                self.node(node)?;
                self.put(ReOp::Cut(register));
            }
            ReNode::Never => {
                self.put(ReOp::Fail);
            }
        }
        Ok(())
    }

    // Starts a choice, whose ways are then added one by one
    fn alt(&mut self) -> usize {
        self.alts.push(Vec::new());
        self.put(ReOp::Alt(self.alts.len() as u32 - 1));
        self.alts.len() - 1
    }

    fn way(&mut self, alt: usize) {
        let here = self.here();
        self.alts[alt].push(here);
    }

    fn repeat(&mut self, min: u32, max: u32, kind: ReKind, node: &ReNode) -> R<()> {
        if max == 0 {
            return Ok(());
        }
        if min == 1 && max == 1 && kind != ReKind::Possessive {
            return self.node(node);
        }
        let empty = may_be_empty(node);
        let lazy = kind == ReKind::Lazy;
        if kind != ReKind::Possessive && ((min == 0 && max == 1) || (min <= 1 && max == RE_MANY && !empty)) {
            // The body comes before the choice if it has to match once.
            let start = self.here();
            if min == 1 {
                self.node(node)?;
            }
            let alt = self.alt();
            if min == 1 {
                self.alts[alt].push(start);
            } else {
                self.way(alt);
                self.node(node)?;
                if max != 1 {
                    self.put(ReOp::Jump(start));
                }
            }
            self.way(alt);
            if lazy {
                self.alts[alt].reverse();
            }
            return Ok(());
        }
        let register = self.registers(3);
        self.put(ReOp::Start(register));
        let which = self.p.loops.len();
        let at = self.put(ReOp::Loop(which as u32)) as u32;
        self.p.loops.push(ReLoop { min, max, kind, empty, register, body: at + 1, after: 0, ways: [3; 258] });
        self.node(node)?;
        self.put(ReOp::Jump(at));
        self.p.loops[which].after = self.here();
        Ok(())
    }

    // The places that take a character next, starting at those given. Each place comes with how much of it is
    // done already. There is no answer if a match may also be complete, or do something unknown.
    fn reach(&mut self, from: &Vec<(u32, u32)>, at_start: bool, next: &mut ReNext) -> Option<Vec<(u32, u32)>> {
        let mut out = Vec::new();
        let mut left = from.clone();
        let mut seen: Vec<(u32, u32)> = Vec::new();
        // The atomic parts that are entered here. The end of any other drops choices, so what follows it can't
        // rule out a way through it.
        let mut entered: Vec<u32> = Vec::new();
        while let Some((at, done)) = left.pop() {
            if seen.contains(&(at, done)) {
                continue;
            }
            seen.push((at, done));
            self.budget -= seen.len() as i64;
            if self.budget < 0 {
                return None;
            }
            match self.p.code[at as usize] {
                ReOp::Char(_) | ReOp::Set(_) | ReOp::Text(_, _, _) | ReOp::Fold(_, _, _) => out.push((at, done)),
                ReOp::Rep(rep) => {
                    if done < rep.max {
                        out.push((at, done));
                    }
                    if done >= rep.min {
                        left.push((at + 1, 0));
                    }
                }
                ReOp::At(ReAt::Stop) => next.end = true,
                ReOp::At(ReAt::End) | ReOp::At(ReAt::LineEnd) => {
                    next.end = true;
                    out.push((at, 0));
                }
                ReOp::Save(_) | ReOp::Close(_) | ReOp::At(_) => left.push((at + 1, 0)),
                ReOp::Mark(register) => {
                    entered.push(register);
                    left.push((at + 1, 0));
                }
                ReOp::Cut(register) => {
                    if !entered.contains(&register) && !at_start {
                        return None;
                    }
                    left.push((at + 1, 0));
                }
                ReOp::Alt(alt) => {
                    for to in self.alts[alt as usize].iter() {
                        left.push((*to, 0));
                    }
                }
                ReOp::Jump(to) => left.push((to, 0)),
                ReOp::If(_, to) => {
                    left.push((at + 1, 0));
                    left.push((to, 0));
                }
                ReOp::Start(register) => {
                    entered.push(register);
                    // A loop that has to go round at least once
                    match self.p.code[at as usize + 1] {
                        ReOp::Loop(which) if self.p.loops[which as usize].min > 0 => left.push((at + 2, 0)),
                        _ => left.push((at + 1, 0)),
                    }
                }
                ReOp::Loop(which) => {
                    let l = &self.p.loops[which as usize];
                    if l.kind == ReKind::Possessive && !entered.contains(&l.register) && !at_start {
                        return None;
                    }
                    left.push((l.body, 0));
                    left.push((l.after, 0));
                }
                ReOp::Look(register, back) => {
                    let mut to = at as usize;
                    while !matches!(self.p.code[to], ReOp::LookEnd(r) if r == register) {
                        to += 1;
                    }
                    let is_last = back == 0 && matches!(self.p.code[to + 1], ReOp::Accept);
                    left.push((if is_last { at + 1 } else { to as u32 + 1 }, 0));
                }
                ReOp::Not(_, _, after) => left.push((after, 0)),
                ReOp::Fail => {}
                _ => return None,
            }
        }
        Some(out)
    }

    // Adds what a place takes, and gives the place after it.
    fn take(&self, (at, done): (u32, u32), next: &mut ReNext) -> (u32, u32) {
        let p = &self.p;
        match p.code[at as usize] {
            ReOp::Char(c) => next.add(c),
            ReOp::Set(set) => next.add_set(&p.sets[set as usize]),
            ReOp::Rep(rep) => {
                next.add_set(&p.sets[rep.set as usize]);
                return if done + 1 >= rep.max { (at + 1, 0) } else { (at, done + 1) };
            }
            ReOp::Text(from, size, _) => {
                next.add(p.chars[(from + done) as usize] as u32);
                return if done + 1 >= size { (at + 1, 0) } else { (at, done + 1) };
            }
            ReOp::Fold(from, size, case) => {
                let c = p.chars[(from + done) as usize] as u32;
                for x in 0..256 {
                    if fold_code(x, case) == c {
                        next.add(x);
                    }
                }
                next.beyond = next.beyond || case == ReCase::Full || c >= 256;
                return if done + 1 >= size { (at + 1, 0) } else { (at, done + 1) };
            }
            _ => next.add(10),
        }
        (at + 1, 0)
    }

    fn next(&mut self, at: u32) -> ReNext {
        let mut out = ReNext::new();
        match self.reach(&vec![(at, 0)], false, &mut out) {
            Some(places) => {
                for place in places.iter() {
                    self.take(*place, &mut out);
                }
            }
            None => return ReNext::anything(),
        }
        out.find_only();
        out
    }

    // What is known about the first few characters of a match
    fn heads(&mut self) -> Vec<ReNext> {
        let mut out = Vec::new();
        let mut places = vec![(0, 0)];
        while out.len() < 8 {
            let mut next = ReNext::new();
            let found = match self.reach(&places, true, &mut next) {
                Some(found) => found,
                None => break,
            };
            // Something that may match at the end of the text can't be asked for a character.
            if next.end {
                break;
            }
            places.clear();
            for place in found.iter() {
                let to = self.take(*place, &mut next);
                if !places.contains(&to) {
                    places.push(to);
                }
            }
            out.push(next);
        }
        out
    }

    // Which of some places may go on with each character: lists of them, and the number of the list for each
    fn ways(&mut self, places: &Vec<u32>) -> (Vec<Vec<u32>>, Vec<usize>) {
        let nexts: Vec<ReNext> = places.iter().map(|at| self.next(*at)).collect();
        let mut seen: Vec<Vec<u64>> = Vec::new();
        let mut which = Vec::with_capacity(258);
        for c in 0..258 {
            let mut some = vec![0u64; places.len() / 64 + 1];
            for (i, next) in nexts.iter().enumerate() {
                if match c { RE_BEYOND => next.beyond, RE_END => next.end, _ => next.bits[c] } {
                    some[i / 64] |= 1 << (i % 64);
                }
            }
            which.push(match seen.iter().position(|s| *s == some) {
                Some(i) => i,
                None => {
                    seen.push(some);
                    seen.len() - 1
                }
            });
        }
        let mut lists = Vec::new();
        for some in seen.iter() {
            let list = (0..places.len()).filter(|i| some[i / 64] >> (i % 64) & 1 == 1).map(|i| places[i]).collect();
            lists.push(list);
        }
        (lists, which)
    }

    // Code that tries places one after another
    fn chain(&mut self, places: &[u32], made: &mut Vec<(Vec<u32>, u32)>) -> u32 {
        if places.len() == 1 {
            return places[0];
        }
        if let Some((_, at)) = made.iter().find(|(p, _)| p.as_slice() == places) {
            return *at;
        }
        let at = if places.is_empty() {
            self.put(ReOp::Fail)
        } else {
            let rest = self.chain(&places[1..], made);
            self.put(ReOp::Try(places[0], rest))
        };
        made.push((places.to_vec(), at as u32));
        at as u32
    }

    fn finish_alts(&mut self) {
        let mut made = Vec::new();
        let mut done = Vec::new();
        for at in 0..self.p.code.len() {
            let alt = match self.p.code[at] {
                ReOp::Alt(alt) => alt as usize,
                _ => continue,
            };
            let places = self.alts[alt].clone();
            let (lists, which) = self.ways(&places);
            let total: usize = lists.iter().map(|w| w.len()).sum();
            let op = if lists.len() == 1 || total > 5000 {
                ReOp::Jump(self.long_chain(&places))
            } else {
                let starts: Vec<u32> = lists.iter().map(|w| self.chain(w, &mut made)).collect();
                let mut to = [0; 258];
                for c in 0..258 {
                    to[c] = starts[which[c]];
                }
                self.p.tables.push(ReTable { to });
                ReOp::Switch(self.p.tables.len() as u32 - 1)
            };
            done.push((at, op));
        }
        for (at, op) in done {
            self.p.code[at] = op;
        }
    }

    // The same for any number of places, without looking for one made before
    fn long_chain(&mut self, places: &Vec<u32>) -> u32 {
        let mut at = match places.last() {
            Some(last) => *last,
            None => return self.put(ReOp::Fail) as u32,
        };
        for place in places.iter().rev().skip(1) {
            at = self.put(ReOp::Try(*place, at)) as u32;
        }
        at
    }

    fn finish_repeats(&mut self) {
        for at in 0..self.p.code.len() {
            if let ReOp::Rep(rep) = self.p.code[at] {
                let mut to = at + 1;
                while let ReOp::Save(_) | ReOp::Close(_) = self.p.code[to] {
                    to += 1;
                }
                let is_last = matches!(self.p.code[to], ReOp::Accept);
                let next = self.next(at as u32 + 1);
                let sure = next.apart_from(&self.p.sets[rep.set as usize]) || (is_last && rep.kind != ReKind::Lazy);
                self.p.nexts.push(next);
                self.p.code[at] = ReOp::Rep(ReRep { next: self.p.nexts.len() as u32 - 1, sure, ..rep });
            }
        }
        for which in 0..self.p.loops.len() {
            let body = self.next(self.p.loops[which].body);
            let after = self.next(self.p.loops[which].after);
            let ways = &mut self.p.loops[which].ways;
            for c in 0..256 {
                ways[c] = body.bits[c] as u8 | (after.bits[c] as u8) << 1;
            }
            ways[RE_BEYOND] = body.beyond as u8 | (after.beyond as u8) << 1;
            ways[RE_END] = body.end as u8 | (after.end as u8) << 1;
        }
    }

    // Jumps to jumps go straight to where those lead.
    fn finish_jumps(&mut self) {
        let code = self.p.code.clone();
        let end = |to: u32| {
            let mut to = to;
            let mut n = 0;
            while let ReOp::Jump(next) = code[to as usize] {
                to = next;
                n += 1;
                if n > 1000 {
                    break;
                }
            }
            to
        };
        for op in self.p.code.iter_mut() {
            match op {
                ReOp::Jump(to) => *to = end(*to),
                ReOp::Try(a, b) => {
                    *a = end(*a);
                    *b = end(*b);
                }
                _ => {}
            }
        }
        for table in self.p.tables.iter_mut() {
            for to in table.to.iter_mut() {
                *to = end(*to);
            }
        }
    }

    fn find_where(&self) -> ReWhere {
        let mut at = 0;
        while let ReOp::Save(_) = self.p.code[at] {
            at += 1;
        }
        match self.p.code[at] {
            ReOp::At(ReAt::Start) => ReWhere::Start,
            ReOp::At(ReAt::LineStart) => ReWhere::Lines,
            ReOp::Rep(rep) if rep.min == 0 && rep.max == RE_MANY && rep.kind != ReKind::Possessive && !has_refs(&self.p.code) => {
                match self.p.sets[rep.set as usize].span {
                    ReSpan::Except(10) => ReWhere::Rest,
                    ReSpan::All => ReWhere::Once,
                    _ => ReWhere::Anywhere,
                }
            }
            _ => ReWhere::Anywhere,
        }
    }

    fn find_scan(&mut self) -> Option<ReScan> {
        let heads = self.heads();
        if heads.is_empty() {
            return None;
        }
        let mut out = ReScan { size: heads.len(), mask: [0; 256], beyond: 0, pair: None, rare: None };
        let mut best: Vec<(u32, usize, [(u8, u8); 3])> = Vec::new();
        for (i, next) in heads.iter().enumerate() {
            let mut sum = 0;
            for c in 0..256 {
                if next.bits[c] {
                    out.mask[c] |= 1 << i;
                    sum += weight(c);
                }
            }
            if next.beyond {
                out.beyond |= 1 << i;
            }
            // Only ASCII text is searched with the ranges, so the rest is free to choose.
            let mut bits = next.bits.clone();
            if self.p.is_text {
                for c in 128..256 {
                    bits[c] = bits[127];
                }
            }
            if let Some(ranges) = three_ranges(&bits) {
                best.push((sum, i, ranges));
            }
        }
        best.sort_by_key(|(sum, i, _)| (*sum, *i));
        out.rare = self.find_rare(out.size);
        match (best.get(0), best.get(1)) {
            // The second doesn't help much if it can be nearly anything.
            (Some(a), Some(b)) if a.0 < 60 && b.0 > 400 => out.pair = Some([(a.1, a.2), (a.1, a.2)]),
            (Some(a), Some(b)) if a.0 < 400 => out.pair = Some([(a.1, a.2), (b.1, b.2)]),
            (Some(a), None) if a.0 < 400 => out.pair = Some([(a.1, a.2), (a.1, a.2)]),
            _ => {}
        }
        Some(out)
    }

    fn find_rare(&self, size: usize) -> Option<(usize, char)> {
        let start = self.p.code.iter().find(|op| !matches!(op, ReOp::Save(_)))?;
        let text: Vec<char> = match start {
            ReOp::Char(c) => vec![char::from_u32(*c)?],
            ReOp::Text(from, size, _) => self.p.chars[*from as usize..(*from + *size) as usize].to_vec(),
            _ => return None,
        };
        text.into_iter().enumerate().take(size).min_by_key(|(_, c)| if *c < '\u{80}' { weight(*c as usize) } else { 0 })
    }
}

pub fn regex_code(pattern: RePattern, is_text: bool) -> R<ReProgram> {
    let p = ReProgram {
        code: Vec::new(),
        sets: Vec::new(),
        nexts: Vec::new(),
        tables: Vec::new(),
        loops: Vec::new(),
        bytes: Vec::new(),
        chars: Vec::new(),
        registers: pattern.groups as usize * 2 + 1,
        groups: pattern.groups,
        names: pattern.names,
        flags: pattern.flags,
        is_text,
        from: ReWhere::Anywhere,
        scan: None,
    };
    let mut c = Coder { p, classes: Vec::new(), alts: Vec::new(), budget: 100_000 };
    c.node(&pattern.root)?;
    c.put(ReOp::Accept);
    c.p.from = c.find_where();
    c.p.scan = c.find_scan();
    c.finish_repeats();
    c.finish_alts();
    c.finish_jumps();
    Ok(c.p)
}
