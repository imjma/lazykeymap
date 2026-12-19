use super::keycodes;
use super::layout::{CustomCode, Midi, Tone};

pub(super) struct Table {
    entries: Vec<Entry>,
    shelves: Vec<Shelf>,
}

struct Shelf {
    name: &'static str,
    start: usize,
    end: usize,
}

struct Entry {
    token: String,
    legend: String,
    code: u16,
    /// Set from the table row. Callers ask the table. They do not compare a code number.
    hold_first: bool,
    /// A Vial `(kc)` code. Confirm takes a basic key to fill its low byte.
    masked: bool,
}

#[derive(Clone)]
pub(in crate::session) struct Found {
    pub(in crate::session) code: u16,
    pub(in crate::session) legend: String,
    /// The QMK name, shown beside the legend when it adds something.
    pub(in crate::session) token: String,
    pub(in crate::session) pick: Pick,
}

/// What Enter does with a hit.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::session) enum Pick {
    /// Stages `code`.
    Code,
    /// A Vial `(kc)` code: asks for the basic key that fills its low byte.
    Masked,
    /// vial-gui's Any button: opens the query on the key's keycode, to type an expression
    /// (`any`). Its `code` means nothing.
    Any,
}

pub(in crate::session) struct Listed {
    pub(in crate::session) title: String,
    pub(in crate::session) hits: Vec<Found>,
}

pub(in crate::session) enum Range<'a> {
    Shelf(usize),
    Find(&'a str),
}

/// Optional QMK features Vial checks before it shows a key.
#[derive(Clone, Copy, Default)]
pub(super) struct Features {
    pub(super) caps_word: bool,
    pub(super) layer_lock: bool,
    pub(super) repeat_key: bool,
    pub(super) persistent_default_layer: bool,
}

/// Shelves are the Vial keycode tabs, in Vial's order. An empty tab is omitted.
pub(super) fn merge(
    custom: &[CustomCode],
    tap_dance: u8,
    macros: u8,
    midi: Midi,
    layers: u8,
    features: Features,
) -> Table {
    let midi = match midi {
        Midi::None => Vec::new(),
        Midi::Basic => rows(keycodes::MIDI_BASIC),
        Midi::Advanced => [keycodes::MIDI_BASIC, keycodes::MIDI_ADVANCED]
            .iter()
            .flat_map(|table| rows(table))
            .collect(),
    };
    let user = if custom.is_empty() {
        rows(keycodes::USER_DEFAULT)
    } else {
        custom
            .iter()
            .map(|item| entry(&item.name, &item.name, item.code))
            .collect()
    };
    let dances = (0..u16::from(tap_dance))
        .map(|index| {
            let name = format!("TD({index})");
            entry(&name, &name, 0x5700 | index)
        })
        .collect();
    let mut macro_keys: Vec<Entry> = (0..u16::from(macros))
        .map(|index| {
            let name = format!("M{index}");
            entry(&name, &name, 0x7700 | index)
        })
        .collect();
    macro_keys.extend(rows(keycodes::MACRO_DYNAMIC));

    let mut entries = Vec::new();
    let mut shelves = Vec::new();
    for (name, body) in [
        ("Basic", rows(keycodes::BASIC)),
        ("ISO/JIS", rows(keycodes::ISO_JIS)),
        ("Layers", layer_keys(layers, features)),
        (
            "Quantum",
            rows(keycodes::QUANTUM)
                .into_iter()
                .filter(|entry| match entry.token.as_str() {
                    "QK_CAPS_WORD_TOGGLE" => features.caps_word,
                    "QK_REPEAT_KEY" | "QK_ALT_REPEAT_KEY" => features.repeat_key,
                    _ => true,
                })
                .collect(),
        ),
        ("Backlight", rows(keycodes::BACKLIGHT)),
        ("App, Media and Mouse", rows(keycodes::MEDIA)),
        ("MIDI", midi),
        ("Tap Dance", dances),
        ("User", user),
        ("Macro", macro_keys),
    ] {
        if body.is_empty() {
            continue;
        }
        let start = entries.len();
        entries.extend(body);
        shelves.push(Shelf {
            name,
            start,
            end: entries.len(),
        });
    }
    Table { entries, shelves }
}

/// Adds a custom keycode to the User shelf, made at the end when there is none. A code the
/// table already has is left as it is.
pub(super) fn add_custom(table: &mut Table, code: u16, name: &str) {
    if table.entries.iter().any(|entry| entry.code == code) {
        return;
    }
    let Some(at) = table.shelves.iter().position(|shelf| shelf.name == "User") else {
        let start = table.entries.len();
        table.entries.push(entry(name, name, code));
        table.shelves.push(Shelf {
            name: "User",
            start,
            end: start + 1,
        });
        return;
    };
    let end = table.shelves[at].end;
    table.entries.insert(end, entry(name, name, code));
    table.shelves[at].end += 1;
    for shelf in &mut table.shelves[at + 1..] {
        shelf.start += 1;
        shelf.end += 1;
    }
}

/// Drops the entries `keep` refuses, and a shelf left empty. A `(kc)` entry is asked with `A`
/// inside it.
pub(super) fn retain(table: Table, keep: impl Fn(u16) -> bool) -> Table {
    let mut entries = Vec::new();
    let mut shelves = Vec::new();
    let mut all = table.entries.into_iter();
    for shelf in table.shelves {
        let start = entries.len();
        entries.extend(all.by_ref().take(shelf.end - shelf.start).filter(|entry| {
            keep(if entry.masked {
                entry.code | 0x04
            } else {
                entry.code
            })
        }));
        if entries.len() > start {
            shelves.push(Shelf {
                name: shelf.name,
                start,
                end: entries.len(),
            });
        }
    }
    Table { entries, shelves }
}

/// The Layers shelf for a board with `count` layers: each kind for every layer, `LT` for the first 16.
fn layer_keys(count: u8, features: Features) -> Vec<Entry> {
    // QMK packs the layer into the low 5 bits.
    let count = u16::from(count.min(32));
    let mut out = Vec::new();
    for &(token, legend, code) in keycodes::LAYER {
        let shown = match token {
            "QK_LAYER_LOCK" => features.layer_lock,
            // Tri-layer needs a lower, an upper and the third layer above them.
            _ => count >= 4,
        };
        if shown {
            out.push(entry(token, legend, code));
        }
    }
    let pdf = features.persistent_default_layer;
    for (kind, base, shown) in [
        ("MO", 0x5220, true),  // QK_MOMENTARY
        ("DF", 0x5240, true),  // QK_DEF_LAYER
        ("PDF", 0x52E0, pdf),  // QK_PERSISTENT_DEF_LAYER
        ("TG", 0x5260, true),  // QK_TOGGLE_LAYER
        ("TT", 0x52C0, true),  // QK_LAYER_TAP_TOGGLE
        ("OSL", 0x5280, true), // QK_ONE_SHOT_LAYER
        ("TO", 0x5200, true),  // QK_TO
    ] {
        if !shown {
            continue;
        }
        for layer in 0..count {
            let name = format!("{kind}({layer})");
            out.push(entry(&name, &name, base | layer));
        }
    }
    for layer in 0..count.min(16) {
        let name = format!("LT{layer}(kc)");
        out.push(entry(&name, &name, 0x4000 | layer << 8));
    }
    out
}

fn rows(table: &[(&str, &str, u16)]) -> Vec<Entry> {
    table
        .iter()
        .map(|&(token, legend, code)| entry(token, legend, code))
        .collect()
}

fn entry(token: &str, legend: &str, code: u16) -> Entry {
    // One-shot mods read as the rest do: `OSM(LCtl+Sft)`, not the table's `OSM LCS`.
    let legend = if (0x52A0..0x52C0).contains(&code) {
        format!("OSM({})", mod_name(code & 0x1F))
    } else {
        legend.to_string()
    };
    Entry {
        token: token.to_string(),
        legend,
        code,
        // QMK's QK_BOOT. The flag, not the number, is what begin_hold checks.
        hold_first: token == "QK_BOOTLOADER",
        masked: token.ends_with("(kc)"),
    }
}

pub(super) fn shelf_count(table: &Table) -> usize {
    table.shelves.len()
}

/// `Shelf` returns that run in vec order. `Find` ranks a prefix before a substring,
/// then a shorter legend, then vec order. Case-insensitive over token and legend.
/// An empty token returns no hits.
pub(super) fn list(table: &Table, range: Range<'_>) -> Listed {
    match range {
        Range::Shelf(index) => {
            let mut hits = Vec::new();
            if let Some(shelf) = table.shelves.get(index) {
                // vial-gui starts these two tabs with its Any button.
                if matches!(shelf.name, "Basic" | "ISO/JIS") {
                    hits.push(Found {
                        code: 0,
                        legend: "Any".to_string(),
                        token: String::new(),
                        pick: Pick::Any,
                    });
                }
                hits.extend(table.entries[shelf.start..shelf.end].iter().map(found));
            }
            Listed {
                title: shelf_title(&table.shelves, index),
                hits,
            }
        }
        Range::Find(token) => Listed {
            title: format!("search {token}"),
            hits: if token.is_empty() {
                Vec::new()
            } else {
                rank(table, token)
            },
        },
    }
}

fn shelf_title(shelves: &[Shelf], index: usize) -> String {
    shelves
        .iter()
        .enumerate()
        .map(|(place, shelf)| {
            let name = if place == index {
                format!("[{}]", shelf.name)
            } else {
                shelf.name.to_string()
            };
            super::layout::mark(&super::layout::Hit::Shelf(place), &name)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn found(entry: &Entry) -> Found {
    Found {
        code: entry.code,
        legend: entry.legend.clone(),
        token: entry.token.clone(),
        pick: if entry.masked {
            Pick::Masked
        } else {
            Pick::Code
        },
    }
}

/// Vial's Any key: the keycode an expression names, read as vial-gui's `any_keycode.py`
/// reads one. Numbers as Python writes them (`0x7E00`, `0b101`, `4`), the QMK names the
/// table lists (`KC_A`) and their aliases (`KC_ESC`, `XXXXXXX`), `MOD_*` masks,
/// `| ^ & << >> + - *` and parentheses, and QMK's
/// keycode functions: `LCTL(KC_A)`, `LCTL_T(KC_A)`, `MT(MOD_LSFT, KC_B)`, `LT(1, KC_SPACE)`,
/// `LT1(KC_SPACE)`, `MO(2)`, `OSM(MOD_LSFT)`, `TD(0)`. Case does not matter. `None` unless
/// the whole text is one 16-bit keycode.
pub(super) fn any(table: &Table, text: &str) -> Option<u16> {
    let mut expr = Expr { table, text, at: 0 };
    let value = expr.binary(0)?;
    expr.skip();
    if expr.at != text.len() {
        return None;
    }
    u16::try_from(value).ok()
}

/// Operators by precedence, loosest first, as Python binds them.
const LEVELS: &[&[&str]] = &[&["|"], &["^"], &["&"], &["<<", ">>"], &["+", "-"], &["*"]];

/// QMK's five mod bits under each name its functions take: `LCTL(kc)` holds them, `LCTL_T(kc)`
/// is their mod-tap, and `MOD_LCTL` is the mask itself.
const MODS: &[(&str, i64)] = &[
    ("LCTL", 0x01),
    ("CTL", 0x01),
    ("C", 0x01),
    ("LSFT", 0x02),
    ("SFT", 0x02),
    ("S", 0x02),
    ("LALT", 0x04),
    ("LOPT", 0x04),
    ("ALT", 0x04),
    ("OPT", 0x04),
    ("A", 0x04),
    ("LGUI", 0x08),
    ("LCMD", 0x08),
    ("LWIN", 0x08),
    ("GUI", 0x08),
    ("CMD", 0x08),
    ("WIN", 0x08),
    ("G", 0x08),
    ("RCTL", 0x11),
    ("RSFT", 0x12),
    ("RALT", 0x14),
    ("ROPT", 0x14),
    ("ALGR", 0x14),
    ("RGUI", 0x18),
    ("RCMD", 0x18),
    ("RWIN", 0x18),
    ("C_S", 0x03),
    ("LCA", 0x05),
    ("LSA", 0x06),
    ("MEH", 0x07),
    ("LCG", 0x09),
    ("SGUI", 0x0A),
    ("SCMD", 0x0A),
    ("SWIN", 0x0A),
    ("LSG", 0x0A),
    ("LAG", 0x0C),
    ("LCAG", 0x0D),
    ("HYPR", 0x0F),
    ("ALL", 0x0F),
    ("RCS", 0x13),
    ("RSA", 0x16),
    ("SAGR", 0x16),
    ("RCG", 0x19),
    ("RCAG", 0x1D),
];

/// Layer functions that take the layer in the low five bits, as in `layer_keys`.
const LAYER_FNS: &[(&str, i64)] = &[
    ("TO", 0x5200),
    ("MO", 0x5220),
    ("DF", 0x5240),
    ("TG", 0x5260),
    ("OSL", 0x5280),
    ("TT", 0x52C0),
    ("PDF", 0x52E0),
];

fn mods(name: &str) -> Option<i64> {
    MODS.iter()
        .find(|(known, _)| *known == name)
        .map(|&(_, bits)| bits)
}

/// A recursive-descent reader over `text`, `at` bytes in.
struct Expr<'a> {
    table: &'a Table,
    text: &'a str,
    at: usize,
}

impl<'a> Expr<'a> {
    fn skip(&mut self) {
        while self.text.as_bytes().get(self.at) == Some(&b' ') {
            self.at += 1;
        }
    }

    fn eat(&mut self, op: &str) -> bool {
        self.skip();
        let next = self.text[self.at..].starts_with(op);
        if next {
            self.at += op.len();
        }
        next
    }

    fn binary(&mut self, level: usize) -> Option<i64> {
        let Some(ops) = LEVELS.get(level) else {
            return self.unary();
        };
        let mut left = self.binary(level + 1)?;
        while let Some(&op) = ops.iter().find(|op| self.eat(op)) {
            let right = self.binary(level + 1)?;
            left = match op {
                "|" => left | right,
                "^" => left ^ right,
                "&" => left & right,
                "<<" => left.checked_shl(u32::try_from(right).ok()?)?,
                ">>" => left.checked_shr(u32::try_from(right).ok()?)?,
                "+" => left.checked_add(right)?,
                "-" => left.checked_sub(right)?,
                _ => left.checked_mul(right)?,
            };
        }
        Some(left)
    }

    fn unary(&mut self) -> Option<i64> {
        if self.eat("-") {
            return self.unary()?.checked_neg();
        }
        if self.eat("+") {
            return self.unary();
        }
        if self.eat("(") {
            let value = self.binary(0)?;
            return self.eat(")").then_some(value);
        }
        let word = self.word()?;
        if word.as_bytes()[0].is_ascii_digit() {
            return number(word);
        }
        if !self.eat("(") {
            return self.name(word);
        }
        let mut args = Vec::new();
        if !self.eat(")") {
            loop {
                args.push(self.binary(0)?);
                if self.eat(")") {
                    break;
                }
                if !self.eat(",") {
                    return None;
                }
            }
        }
        call(&word.to_ascii_uppercase(), &args)
    }

    /// A run of letters, digits, and `_`: a number or a name.
    fn word(&mut self) -> Option<&'a str> {
        self.skip();
        let start = self.at;
        let bytes = self.text.as_bytes();
        while bytes
            .get(self.at)
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            self.at += 1;
        }
        (self.at > start).then(|| &self.text[start..self.at])
    }

    fn name(&self, word: &str) -> Option<i64> {
        if let Some(entry) = self
            .table
            .entries
            .iter()
            .find(|entry| entry.token.eq_ignore_ascii_case(word))
        {
            return Some(i64::from(entry.code));
        }
        if let Some(&(_, code)) = keycodes::ALIASES
            .iter()
            .find(|(alias, _)| alias.eq_ignore_ascii_case(word))
        {
            return Some(i64::from(code));
        }
        mods(word.to_ascii_uppercase().strip_prefix("MOD_")?)
    }
}

/// A Python integer literal: `0x`, `0o`, `0b`, or decimal, with `_` between digits.
fn number(word: &str) -> Option<i64> {
    let lower = word.to_ascii_lowercase().replace('_', "");
    let (radix, digits) = match lower.get(..2) {
        Some("0x") => (16, &lower[2..]),
        Some("0o") => (8, &lower[2..]),
        Some("0b") => (2, &lower[2..]),
        _ => (10, lower.as_str()),
    };
    i64::from_str_radix(digits, radix).ok()
}

/// QMK's keycode functions, packed as quantum_keycodes.h packs them.
fn call(name: &str, args: &[i64]) -> Option<i64> {
    let mod_tap = |mods: i64, kc: i64| 0x2000 | (mods & 0x1F) << 8 | kc & 0xFF;
    let layer_tap = |layer: i64, kc: i64| 0x4000 | (layer & 0x0F) << 8 | kc & 0xFF;
    Some(match (name, args) {
        ("MT", &[mods, kc]) => mod_tap(mods, kc),
        ("LT", &[layer, kc]) => layer_tap(layer, kc),
        ("LM", &[layer, mods]) => 0x5000 | (layer & 0x0F) << 5 | mods & 0x1F,
        ("OSM", &[mods]) => 0x52A0 | mods & 0x1F,
        ("TD", &[index]) => 0x5700 | index & 0xFF,
        (_, &[kc]) => {
            if let Some(&(_, base)) = LAYER_FNS.iter().find(|(known, _)| *known == name) {
                base | kc & 0x1F
            } else if let Some(layer) = name
                .strip_prefix("LT")
                .and_then(|n| n.parse::<i64>().ok())
                .filter(|n| *n < 16)
            {
                layer_tap(layer, kc)
            } else if let Some(bits) = name.strip_suffix("_T").and_then(mods) {
                mod_tap(bits, kc)
            } else {
                mods(name)? << 8 | kc
            }
        }
        _ => return None,
    })
}

/// Hits by how they match: the legend itself (`k` is `K`), a legend that starts with it, then
/// the QMK name or one of its aliases without its `KC_` or `QK_` (`kp` is `KC_KP_…`, `spc` is
/// `KC_SPACE`), then anywhere in the legend or name. Every QMK name
/// starts with `KC_`, so a bare `k` would otherwise rank every key alike.
fn rank(table: &Table, query: &str) -> Vec<Found> {
    fn bare_of(token: &str) -> &str {
        token
            .strip_prefix("kc_")
            .or_else(|| token.strip_prefix("qk_"))
            .unwrap_or(token)
    }
    let query = query.to_lowercase();
    // QMK's aliases rank as the name itself does (`kc_spc` is `KC_SPACE`), but only whole or
    // as a prefix: a substring of every alias would bury the keys.
    let mut by_alias: Vec<(u16, u8)> = Vec::new();
    for &(alias, code) in keycodes::ALIASES {
        let alias = alias.to_lowercase();
        let bare = bare_of(&alias);
        let tier = if bare == query || alias == query {
            2u8
        } else if bare.starts_with(&query) || alias.starts_with(&query) {
            3
        } else {
            continue;
        };
        match by_alias.iter_mut().find(|(known, _)| *known == code) {
            Some(best) => best.1 = best.1.min(tier),
            None => by_alias.push((code, tier)),
        }
    }
    let mut ranked = Vec::new();
    for (index, entry) in table.entries.iter().enumerate() {
        let legend = entry.legend.to_lowercase();
        let token = entry.token.to_lowercase();
        let bare = bare_of(&token);
        let alias = by_alias
            .iter()
            .find(|(code, _)| !entry.masked && *code == entry.code)
            .map_or(u8::MAX, |&(_, tier)| tier);
        let tier = if legend == query {
            0u8
        } else if legend.starts_with(&query) {
            1
        } else if bare == query || token == query {
            2
        } else if bare.starts_with(&query) || token.starts_with(&query) {
            3
        } else if legend.contains(&query) || token.contains(&query) {
            4
        } else {
            u8::MAX
        }
        .min(alias);
        if tier == u8::MAX {
            continue;
        }
        ranked.push((tier, entry.legend.len(), index, found(entry)));
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    ranked.into_iter().map(|(_, _, _, hit)| hit).collect()
}

pub(super) fn legend(table: &Table, code: u16) -> String {
    if let Some(entry) = table.entries.iter().find(|entry| entry.code == code) {
        return entry.legend.clone();
    }
    compose(table, code).unwrap_or_else(|| format!("{code:04X}"))
}

/// The QMK name when the table lists this exact code, as `KC_ESCAPE`.
pub(super) fn token(table: &Table, code: u16) -> Option<String> {
    table
        .entries
        .iter()
        .find(|entry| entry.code == code)
        .map(|entry| entry.token.clone())
}

/// What a keycode does, in a few words. Ranges are QMK's, as in `compose` and `tone`.
/// Layers count from 0, as QMK, the legends (`MO(1)`), and the tabs (`L1`) do.
pub(super) fn kind(code: u16) -> String {
    let tap = code & 0xFF;
    let layer = |bits: u16| format!("layer {bits}");
    match code {
        0x0000 => "does nothing".to_string(),
        0x0001 => "transparent: uses the layer below".to_string(),
        0x00E0..=0x00E7 => "modifier".to_string(),
        0x00A8..=0x00AE => "media key".to_string(),
        0x0002..=0x00FF => "basic key".to_string(),
        0x0100..=0x1FFF => "key with modifiers held".to_string(),
        0x2000..=0x3FFF => "mod-tap: hold for the modifier, tap for the key".to_string(),
        0x4000..=0x4FFF => format!(
            "layer-tap: hold for {}, tap for the key",
            layer((code >> 8) & 0x0F)
        ),
        0x5200..=0x521F => format!("switches to {}", layer(code & 0x1F)),
        0x5220..=0x523F => format!("{} while held", layer(code & 0x1F)),
        0x5240..=0x525F => format!("sets the default layer to {}", layer(code & 0x1F)),
        0x5260..=0x527F => format!("toggles {}", layer(code & 0x1F)),
        0x5280..=0x529F => format!("{} for the next key", layer(code & 0x1F)),
        0x52C0..=0x52DF => format!("{} while held, toggles on taps", layer(code & 0x1F)),
        0x5700..=0x57FF => format!("tap dance {tap}"),
        0x7700..=0x77FF => format!("macro {tap}"),
        0x7E00..=0x7FFF => "keyboard's own keycode".to_string(),
        _ => "QMK function".to_string(),
    }
}

/// Short name for a composite QMK code the table does not list one by one.
fn compose(table: &Table, code: u16) -> Option<String> {
    let tap = code & 0xFF;
    // A key with modifiers held, `LGui+C`; a mod-tap, `RGui(J)`: the modifier over the tap.
    if (0x0100..0x2000).contains(&code) {
        let mods = (code >> 8) & 0x1F;
        return Some(format!("{}+{}", mod_name(mods), legend(table, tap)));
    }
    if (0x2000..0x4000).contains(&code) {
        let mods = (code >> 8) & 0x1F;
        return Some(format!("{}({})", mod_name(mods), legend(table, tap)));
    }
    if (0x4000..0x5000).contains(&code) {
        let layer = (code >> 8) & 0x0F;
        return Some(format!("LT{layer}({})", legend(table, tap)));
    }
    if (0x5700..0x5800).contains(&code) {
        return Some(format!("TD({})", code & 0xFF));
    }
    None
}

/// Paint family for a keycode. Ranges sit next to `compose` so a new family is one match.
pub(super) fn tone(code: u16) -> Tone {
    if code == 0x0000 {
        return Tone::None;
    }
    if code == 0x0001 {
        return Tone::Trans;
    }
    if (0x00A8..=0x00AE).contains(&code) {
        return Tone::Media;
    }
    if (0x00E0..=0x00E7).contains(&code) || (0x0100..0x4000).contains(&code) {
        return Tone::Hold;
    }
    if (0x4000..0x5000).contains(&code)
        || (0x5200..0x52A0).contains(&code)
        || (0x52C0..0x52E0).contains(&code)
    {
        return Tone::Layer;
    }
    if (0x52A0..0x52C0).contains(&code) || (0x5700..0x5800).contains(&code) {
        return Tone::Hold;
    }
    if code >= 0x7E00 {
        return Tone::Key;
    }
    if code >= 0x5000 {
        return Tone::Raw;
    }
    Tone::Key
}

/// QMK's five mod bits as Vial names them: `LGui`, `RCtl`, `LCtl+Sft`; `Meh` and `Hyper` for
/// their left-hand sets.
fn mod_name(mask: u16) -> String {
    let side = if mask & 0x10 == 0 { "L" } else { "R" };
    let parts: Vec<&str> = [(0x01, "Ctl"), (0x02, "Sft"), (0x04, "Alt"), (0x08, "Gui")]
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, name)| *name)
        .collect();
    match (mask & 0x0F, side) {
        (0x07, "L") => "Meh".to_string(),
        (0x0F, "L") => "Hyper".to_string(),
        (0, _) => format!("{mask:02X}"),
        _ => format!("{side}{}", parts.join("+")),
    }
}

pub(super) fn hold_first(table: &Table, code: u16) -> bool {
    table
        .entries
        .iter()
        .any(|entry| entry.code == code && entry.hold_first)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Features = Features {
        caps_word: true,
        layer_lock: true,
        repeat_key: true,
        persistent_default_layer: true,
    };

    fn tokens(table: &Table, shelf: usize) -> Vec<&str> {
        let shelf = &table.shelves[shelf];
        table.entries[shelf.start..shelf.end]
            .iter()
            .map(|entry| entry.token.as_str())
            .collect()
    }
    #[test]
    fn composites_name_their_modifiers_in_full() {
        let table = merge(&[], 0, 0, Midi::None, 4, ALL);
        // Mod-taps: the modifier over the tap, by Vial's names, not `C(A)` or `Rc(;)`.
        assert_eq!(legend(&table, 0x2104), "LCtl(A)");
        assert_eq!(legend(&table, 0x3133), "RCtl(;)");
        assert_eq!(legend(&table, 0x380D), "RGui(J)");
        assert_eq!(legend(&table, 0x2704), "Meh(A)");
        assert_eq!(legend(&table, 0x2304), "LCtl+Sft(A)");
        // A key with modifiers held, a layer-tap, a one-shot mod.
        assert_eq!(legend(&table, 0x0806), "LGui+C");
        assert_eq!(legend(&table, 0x4129), "LT1(Esc)");
        assert_eq!(legend(&table, 0x52B8), "OSM(RGui)");
        assert_eq!(legend(&table, 0x00A9), "Vol +");
        assert_eq!(legend(&table, 0x0235), "~");
        assert_eq!(legend(&table, 0x5719), "TD(25)");
        assert_eq!(legend(&table, 0x5F0D), "5F0D");
        assert!(matches!(tone(0x0000), Tone::None));
        assert!(matches!(tone(0x0001), Tone::Trans));
        assert!(matches!(tone(0x00A9), Tone::Media));
        assert!(matches!(tone(0x00E0), Tone::Hold));
        assert!(matches!(tone(0x2104), Tone::Hold));
        assert!(matches!(tone(0x5221), Tone::Layer));
        assert!(matches!(tone(0x4104), Tone::Layer));
        assert!(matches!(tone(0x5719), Tone::Hold));
        assert!(matches!(tone(0x5F0D), Tone::Raw));
        assert!(matches!(tone(0x7C00), Tone::Raw));
        assert!(matches!(tone(0x7E00), Tone::Key));
        assert!(matches!(tone(0x0004), Tone::Key));
    }

    #[test]
    fn shelf_zero_is_basic() {
        let table = merge(&[], 32, 0, Midi::None, 4, ALL);
        let listed = list(&table, Range::Shelf(0));
        let first: Vec<&str> = listed.hits[..2]
            .iter()
            .map(|hit| hit.legend.as_str())
            .collect();
        assert_eq!(first, ["Any", "NO"]);
        assert!(listed.hits[0].pick == Pick::Any);
        assert_eq!(listed.hits.last().map(|hit| hit.legend.as_str()), Some("?"));
        assert!(listed.hits.iter().all(|hit| hit.legend != "MO(0)"));
        assert!(listed.hits.iter().all(|hit| hit.legend != "Mute"));
        assert!(listed.hits.iter().all(|hit| hit.legend != "Boot"));
    }

    #[test]
    fn any_reads_vial_expressions() {
        let table = merge(&[], 4, 0, Midi::None, 4, ALL);
        let any = |text| any(&table, text);
        assert_eq!(any("0x7E00"), Some(0x7E00));
        assert_eq!(any("0X1f"), Some(0x1F));
        assert_eq!(any("0b101"), Some(5));
        assert_eq!(any("260"), Some(0x0104));
        assert_eq!(any("KC_A"), Some(0x0004));
        assert_eq!(any("LCTL(KC_A)"), Some(0x0104));
        assert_eq!(any("lctl(kc_a)"), Some(0x0104));
        assert_eq!(any("LCTL(LSFT(KC_A))"), Some(0x0304));
        assert_eq!(any("KC_ESC"), Some(0x0029));
        assert_eq!(any("LT(1, KC_SPC)"), Some(0x412C));
        assert_eq!(any("XXXXXXX | _______"), Some(0x0001));
        assert_eq!(any("KC_TILDE"), Some(0x0235));
        assert_eq!(any("KC_A | 0x100"), Some(0x0104));
        assert_eq!(any("(1 + 2) * 3 << 1"), Some(18));
        assert_eq!(any("LSFT_T(KC_B)"), Some(0x2205));
        assert_eq!(any("MT(MOD_LSFT | MOD_LCTL, KC_B)"), Some(0x2305));
        assert_eq!(any("RCAG_T(KC_A)"), Some(0x3D04));
        assert_eq!(any("LT(1, KC_SPACE)"), Some(0x412C));
        assert_eq!(any("LT1(KC_SPACE)"), Some(0x412C));
        assert_eq!(any("MO(2)"), Some(0x5222));
        assert_eq!(any("TO(3)"), Some(0x5203));
        assert_eq!(any("OSM(MOD_RGUI)"), Some(0x52B8));
        assert_eq!(any("TD(25)"), Some(0x5719));
        assert_eq!(any("LM(1, MOD_LALT)"), Some(0x5024));
        for bad in [
            "", "0x", "0x10000", "-1", "KC_A)", "(KC_A", "KC_NOPE", "LCTL()", "MO(1, 2)", "1 +",
            "2 ** 3", "a",
        ] {
            assert_eq!(any(bad), None, "{bad}");
        }
    }

    #[test]
    fn find_ranks_qmk_aliases_as_names() {
        let table = merge(&[], 0, 0, Midi::None, 4, ALL);
        let first = |query| list(&table, Range::Find(query)).hits[0].legend.clone();
        assert_eq!(first("kc_spc"), "Space");
        assert_eq!(first("KC_ESC"), "Esc");
        assert_eq!(first("bspc"), "Bksp");
        assert_eq!(first("xxxxxxx"), "NO");
        // A legend match still comes before an alias.
        assert_eq!(first("esc"), "Esc");
        assert_eq!(first("1"), "1");
    }

    #[test]
    fn find_td_starts_at_the_first_tap_dance() {
        let table = merge(&[], 32, 0, Midi::None, 4, ALL);
        let listed = list(&table, Range::Find("td"));
        assert_eq!(listed.title, "search td");
        assert_eq!(
            listed.hits.first().map(|hit| hit.legend.as_str()),
            Some("TD(0)")
        );
        assert!(listed.hits.iter().any(|hit| hit.legend == "TD(25)"));
        let dances = |listed: &Listed| {
            listed
                .hits
                .iter()
                .filter(|hit| hit.legend.starts_with("TD("))
                .count()
        };
        assert_eq!(dances(&listed), 32);
        assert!(list(&table, Range::Find("td(25)"))
            .hits
            .iter()
            .any(|hit| hit.legend == "TD(25)"));
        assert_eq!(
            dances(&list(
                &merge(&[], 0, 0, Midi::None, 4, ALL),
                Range::Find("td")
            )),
            0
        );
        assert!(list(&table, Range::Find("")).hits.is_empty());
    }

    #[test]
    fn a_search_lists_the_key_named_so_before_qmk_names() {
        let table = merge(&[], 0, 0, Midi::None, 4, ALL);
        let first = |query| {
            list(&table, Range::Find(query))
                .hits
                .into_iter()
                .map(|hit| hit.token)
                .take(2)
                .collect::<Vec<_>>()
        };
        // `k` is the K key, not one of the hundreds of `KC_` names.
        assert_eq!(first("k")[0], "KC_K");
        assert_eq!(first("esc")[0], "KC_ESCAPE");
        // A QMK name still finds its key, with or without `KC_`.
        assert_eq!(first("kc_k")[0], "KC_K");
        assert_eq!(first("kp_1")[0], "KC_KP_1");
    }

    #[test]
    fn layers_follow_the_board_layer_count() {
        let layers = |count| merge(&[], 0, 0, Midi::None, count, ALL);
        let table = layers(2);
        let two = tokens(&table, 2);
        assert!(two.contains(&"MO(1)"));
        assert!(!two.contains(&"MO(2)"));
        assert!(!two.contains(&"LT2(kc)"));
        assert!(!two.contains(&"QK_TRI_LAYER_LOWER"));
        assert_eq!(two.len(), 1 + 7 * 2 + 2);
        let table = layers(4);
        let four = tokens(&table, 2);
        assert!(four.contains(&"QK_TRI_LAYER_LOWER"));
        assert!(four.contains(&"TO(3)"));
        let table = layers(20);
        let many = tokens(&table, 2);
        assert!(many.contains(&"MO(19)"));
        assert!(many.contains(&"LT15(kc)"));
        assert!(!many.contains(&"LT16(kc)"));
    }

    #[test]
    fn unsupported_features_are_hidden() {
        let gated = [
            "QK_LAYER_LOCK",
            "PDF(0)",
            "QK_CAPS_WORD_TOGGLE",
            "QK_REPEAT_KEY",
            "QK_ALT_REPEAT_KEY",
        ];
        let present = |features| {
            let table = merge(&[], 0, 0, Midi::None, 2, features);
            let mut shown = tokens(&table, 2);
            shown.extend(tokens(&table, 3));
            gated.iter().filter(|token| shown.contains(token)).count()
        };
        assert_eq!(present(Features::default()), 0);
        assert_eq!(present(ALL), gated.len());
        let caps_only = Features {
            caps_word: true,
            ..Features::default()
        };
        assert_eq!(present(caps_only), 1);
    }

    #[test]
    fn empty_tabs_are_omitted() {
        let table = merge(&[], 0, 0, Midi::None, 4, ALL);
        let names: Vec<_> = table.shelves.iter().map(|shelf| shelf.name).collect();
        assert_eq!(
            names,
            [
                "Basic",
                "ISO/JIS",
                "Layers",
                "Quantum",
                "Backlight",
                "App, Media and Mouse",
                "User",
                "Macro"
            ]
        );
        let user = list(&table, Range::Shelf(6));
        assert_eq!(user.hits.first().map(|hit| hit.code), Some(0x7E00));
        assert_eq!(user.hits.len(), 16);
        let macros = list(&table, Range::Shelf(7));
        assert_eq!(
            macros.hits.first().map(|hit| hit.legend.as_str()),
            Some("DM Rec 1")
        );
    }

    #[test]
    fn shelves_partition_the_entries() {
        let custom = [CustomCode {
            code: 0x7E00,
            name: "MyKey".to_string(),
        }];
        let table = merge(&custom, 2, 3, Midi::Advanced, 4, ALL);
        let mut legends = Vec::new();
        for index in 0..table.shelves.len() {
            legends.extend(
                list(&table, Range::Shelf(index))
                    .hits
                    .into_iter()
                    .filter(|hit| hit.pick != Pick::Any)
                    .map(|hit| hit.legend),
            );
        }
        let entries: Vec<_> = table
            .entries
            .iter()
            .map(|entry| entry.legend.clone())
            .collect();
        assert_eq!(legends, entries);
        assert_eq!(
            super::super::layout::visible_text(&list(&table, Range::Shelf(0)).title),
            "[Basic] ISO/JIS Layers Quantum Backlight App, Media and Mouse MIDI Tap Dance User Macro"
        );
        let user = list(&table, Range::Shelf(8));
        assert_eq!(user.hits.len(), 1);
        let macros = list(&table, Range::Shelf(9));
        assert_eq!(macros.hits.first().map(|hit| hit.code), Some(0x7700));
        assert_eq!(
            macros.hits.get(2).map(|hit| hit.legend.as_str()),
            Some("M2")
        );
    }
}
