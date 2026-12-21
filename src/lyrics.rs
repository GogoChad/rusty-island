//! Paroles synchronisées : parsing LRC (lignes et mots), ligne active par recherche dichotomique,
//! détection d'écriture, romanisation locale (russe, coréen, kana) et nettoyage des titres.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Script { Latin, Kana, Han, Hangul, Cyrillic, Arabic, Hebrew, Thai, Devanagari }

pub struct Line {
    pub t: f32,
    pub end: f32,
    pub text: String,
    /// Synchro mot à mot (LRC amélioré) : (instant, fraction du texte déjà chantée à cet instant).
    pub marks: Vec<(f32, f32)>,
}

pub struct Lyrics { pub lines: Vec<Line>, pub synced: bool, pub duration: f32, pub has_kana: bool }

/// Durée de chant estimée par unité de largeur de texte (secondes).
const SING: f32 = 0.085;

fn cw(c: char) -> f32 {
    match c as u32 {
        0x0300..=0x036f => 0.0,
        0x1100..=0x11ff | 0x2e80..=0xa4cf | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xff60 | 0x20000..=0x323af => 2.0,
        _ if c.is_whitespace() => 0.5,
        _ => 1.0,
    }
}

pub fn weight(s: &str) -> f32 { s.chars().map(cw).sum() }

impl Line {
    /// Part (0..1) de la ligne déjà « chantée » à l'instant `pos`.
    pub fn progress(&self, pos: f32) -> f32 {
        let total = weight(&self.text).max(1.0);
        let span = (self.end - self.t).max(0.1);
        let m = &self.marks;
        if !m.is_empty() {
            if pos < m[0].0 { return m[0].1.min(0.0); }
            let k = m.partition_point(|x| x.0 <= pos).saturating_sub(1);
            let (t0, f0) = m[k];
            let (t1, f1) = m.get(k + 1).copied().unwrap_or(((t0 + (1.0 - f0) * total * SING).min(self.end).max(t0 + 0.2), 1.0));
            return (f0 + (f1 - f0) * ((pos - t0) / (t1 - t0).max(0.05)).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        }
        // Sans mots : la ligne se remplit au rythme estimé du chant, sans traîner jusqu'à la ligne suivante.
        let dur = (total * SING).max(0.8).min(span);
        ((pos - self.t) / dur).clamp(0.0, 1.0)
    }
}

impl Lyrics {
    /// Ligne active ; sans synchro, estimation proportionnelle à la durée.
    pub fn active(&self, pos: f32) -> Option<usize> {
        if self.lines.is_empty() { return None; }
        if !self.synced {
            if self.duration <= 0.0 { return Some(0); }
            return Some(((pos / self.duration).clamp(0.0, 0.9999) * self.lines.len() as f32) as usize);
        }
        self.lines.partition_point(|l| l.t <= pos).checked_sub(1)
    }
}

pub fn script(s: &str) -> Script {
    let (mut best, mut rank) = (Script::Latin, 0);
    for c in s.chars() {
        let (sc, r) = match c as u32 {
            0x3040..=0x30ff | 0x31f0..=0x31ff | 0xff66..=0xff9d => (Script::Kana, 9),
            0xac00..=0xd7af | 0x1100..=0x11ff | 0x3130..=0x318f => (Script::Hangul, 8),
            0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af => (Script::Han, 7),
            0x0600..=0x06ff | 0x0750..=0x077f | 0xfb50..=0xfdff | 0xfe70..=0xfeff => (Script::Arabic, 6),
            0x0590..=0x05ff => (Script::Hebrew, 5),
            0x0e00..=0x0e7f => (Script::Thai, 4),
            0x0900..=0x097f => (Script::Devanagari, 3),
            0x0400..=0x052f | 0x2de0..=0x2dff | 0xa640..=0xa69f => (Script::Cyrillic, 2),
            _ => continue,
        };
        if r > rank { (rank, best) = (r, sc); }
    }
    best
}

fn stamp(s: &str) -> Option<f32> {
    let (a, b) = s.split_once(':')?;
    Some(a.trim().parse::<f32>().ok()? * 60.0 + b.trim().parse::<f32>().ok()?)
}

/// Retire les balises `<mm:ss.xx>` ; renvoie le texte nettoyé et les repères (instant, fraction du texte).
fn strip_words(s: &str) -> (String, Vec<(f32, f32)>) {
    let (mut out, mut raw, mut tag, mut n) = (String::new(), Vec::<(f32, usize)>::new(), None::<String>, 0usize);
    for c in s.chars() {
        if let Some(buf) = tag.as_mut() {
            if c == '>' {
                if let Some(t) = tag.take().as_deref().and_then(stamp) { raw.push((t, n)); }
            } else { buf.push(c); }
        } else if c == '<' { tag = Some(String::new()); } else { out.push(c); n += 1; }
    }
    let lead = out.chars().take_while(|c| c.is_whitespace()).count();
    let text = out.trim().to_owned();
    let chars: Vec<char> = text.chars().collect();
    let mut prefix = vec![0.0f32];
    for &c in &chars { prefix.push(prefix.last().copied().unwrap_or(0.0) + cw(c)); }
    let total = prefix.last().copied().unwrap_or(0.0).max(1.0);
    let marks = raw.into_iter().map(|(t, k)| (t, prefix[k.saturating_sub(lead).min(chars.len())] / total)).collect();
    (text, marks)
}

pub fn parse(text: &str, duration: f32) -> Lyrics {
    let (mut timed, mut plain, mut offset) = (Vec::<(f32, String, Vec<(f32, f32)>)>::new(), Vec::<String>::new(), 0.0f32);
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let (mut rest, mut stamps) = (raw.trim(), Vec::new());
        while rest.starts_with('[') {
            let Some(c) = rest.find(']') else { break };
            if let Some((a, b)) = rest[1..c].split_once(':') {
                match (a.trim().parse::<f32>(), b.trim().parse::<f32>()) {
                    (Ok(m), Ok(s)) => stamps.push(m * 60.0 + s),
                    _ if a.eq_ignore_ascii_case("offset") => offset = b.trim().parse::<f32>().unwrap_or(0.0) / 1000.0,
                    _ => {}
                }
            }
            rest = rest[c + 1..].trim_start();
        }
        let (line, marks) = strip_words(rest);
        if stamps.is_empty() {
            if !line.is_empty() { plain.push(line); }
        } else {
            let single = stamps.len() == 1;
            timed.extend(stamps.into_iter().map(|t| {
                let m = if single { marks.iter().map(|(mt, f)| ((mt - offset).max(0.0), *f)).collect() } else { Vec::new() };
                ((t - offset).max(0.0), line.clone(), m)
            }));
        }
    }
    let synced = !timed.is_empty();
    let lines: Vec<Line> = if synced {
        timed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ends: Vec<f32> = timed.iter().skip(1).map(|l| l.0).collect();
        timed.into_iter().enumerate().map(|(i, (t, s, mut marks))| {
            marks.sort_by(|a, b| a.0.total_cmp(&b.0));
            Line { t, end: ends.get(i).copied().unwrap_or(t + 5.0), text: s, marks }
        }).collect()
    } else {
        let n = plain.len().max(1) as f32;
        plain.into_iter().enumerate().map(|(i, s)| Line { t: i as f32 * duration / n, end: (i + 1) as f32 * duration / n, text: s, marks: Vec::new() }).collect()
    };
    let has_kana = lines.iter().any(|l| script(&l.text) == Script::Kana);
    Lyrics { lines, synced, duration, has_kana }
}

// ───────────────────────── Romanisation ─────────────────────────

/// Transcription latine d'une ligne (russe/ukrainien, coréen, kana). `None` si la ligne est déjà latine,
/// contient des kanji/hanzi (aucun dictionnaire embarqué) ou utilise une écriture non gérée.
pub fn romanize(text: &str) -> Option<String> {
    if text.chars().any(|c| matches!(c as u32, 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af)) { return None; }
    let out = match script(text) {
        Script::Kana => kana(text),
        Script::Hangul => hangul(text),
        Script::Cyrillic => cyrillic(text),
        _ => return None,
    };
    let out = out.trim().to_owned();
    (!out.is_empty() && out != text.trim()).then_some(out)
}

fn is_kana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30ff | 0x31f0..=0x31ff | 0xff66..=0xff9d)
}

fn is_han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af)
}

/// Vrai si la ligne est du japonais qui contient des kanji : il faut alors une lecture (furigana)
/// pour la romaniser. Les lignes en hanzi seuls ne comptent que si le morceau contient des kana.
pub fn needs_reading(text: &str, song_has_kana: bool) -> bool {
    text.chars().any(is_han) && (song_has_kana || text.chars().any(is_kana))
}

/// Script d'affichage d'une ligne : les lignes en kanji seuls d'une chanson japonaise
/// utilisent la police japonaise, pas la police chinoise.
pub fn display_script(text: &str, song_has_kana: bool) -> Script {
    match script(text) {
        Script::Han if song_has_kana => Script::Kana,
        s => s,
    }
}

const PARTICLES: [&str; 14] = ["は", "が", "を", "に", "へ", "で", "と", "の", "も", "や", "か", "ね", "よ", "から"];

/// Romanise une ligne japonaise à partir de sa découpe en mots (texte affiché, lecture en hiragana,
/// début de groupe). Les particules sont séparées par des espaces et は / へ se lisent « wa » / « e ».
pub fn romanize_reading(words: &[(String, String, bool)]) -> Option<String> {
    // On reconstruit d'abord toute la lecture en hiragana (avec les espaces entre mots), puis on la
    // romanise d'un bloc : les consonnes doubles (っ) restent correctes d'un mot à l'autre.
    let mut buf = String::new();
    let mut after_particle = false;
    for (display, yomi, phrase_start) in words {
        let japanese = display.chars().any(|c| is_kana(c) || is_han(c));
        if !japanese {
            buf.push_str(display);
            after_particle = false;
            continue;
        }
        let particle = !phrase_start && PARTICLES.contains(&display.as_str());
        let reading = match display.as_str() {
            "は" if particle => "わ",
            "へ" if particle => "え",
            _ if yomi.is_empty() => display.as_str(),
            _ => yomi.as_str(),
        };
        if (*phrase_start || particle || after_particle) && !buf.is_empty() && !buf.ends_with(' ') {
            buf.push(' ');
        }
        buf.push_str(reading);
        after_particle = particle;
    }
    let out = kana(&buf).split_whitespace().collect::<Vec<_>>().join(" ");
    // Une lecture qui garde des kanji n'a pas pu être résolue : mieux vaut ne rien afficher.
    (!out.is_empty() && !out.chars().any(is_han)).then_some(out)
}

fn cyr(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'е' => "e", 'ё' => "yo", 'ж' => "zh", 'з' => "z",
        'и' => "i", 'й' => "y", 'к' => "k", 'л' => "l", 'м' => "m", 'н' => "n", 'о' => "o", 'п' => "p", 'р' => "r",
        'с' => "s", 'т' => "t", 'у' => "u", 'ф' => "f", 'х' => "kh", 'ц' => "ts", 'ч' => "ch", 'ш' => "sh",
        'щ' => "shch", 'ъ' | 'ь' => "", 'ы' => "y", 'э' => "e", 'ю' => "yu", 'я' => "ya",
        'і' => "i", 'ї' => "yi", 'є' => "ye", 'ґ' => "g", 'ў' => "u",
        _ => return None,
    })
}

fn cyrillic(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c.to_lowercase().next().and_then(cyr) {
            Some(r) if c.is_uppercase() => {
                let mut it = r.chars();
                if let Some(f) = it.next() { out.extend(f.to_uppercase()); out.push_str(it.as_str()); }
            }
            Some(r) => out.push_str(r),
            None => out.push(c),
        }
    }
    out
}

fn hangul(s: &str) -> String {
    const I: [&str; 19] = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
    const M: [&str; 21] = ["a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu", "eu", "ui", "i"];
    const F: [&str; 28] = ["", "k", "kk", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p", "p", "t", "t", "ng", "t", "t", "k", "t", "p", "t"];
    // Consonne finale reportée sur une syllabe suivante qui commence par ㅇ (liaison).
    const LINK: [&str; 28] = ["", "g", "kk", "", "n", "", "", "d", "r", "", "", "", "", "", "", "", "m", "b", "", "s", "ss", "", "j", "ch", "k", "t", "p", ""];
    let is_syl = |c: char| (0xac00..=0xd7a3).contains(&(c as u32));
    let cs: Vec<char> = s.chars().collect();
    let (mut out, mut carry) = (String::new(), "");
    for (k, &c) in cs.iter().enumerate() {
        if !is_syl(c) { out.push(c); carry = ""; continue; }
        let idx = c as usize - 0xac00;
        let (i, m, f) = (idx / 588, (idx % 588) / 28, idx % 28);
        let next_vowel_start = cs.get(k + 1).is_some_and(|&n| is_syl(n) && (n as usize - 0xac00) / 588 == 11);
        out.push_str(if i == 11 && !carry.is_empty() { carry } else { I[i] });
        out.push_str(M[m]);
        let link = if next_vowel_start { LINK[f] } else { "" };
        if link.is_empty() { out.push_str(F[f]); carry = ""; } else { carry = link; }
    }
    out
}

fn hira(c: char) -> Option<&'static str> {
    Some(match c {
        'あ' => "a", 'い' => "i", 'う' => "u", 'え' => "e", 'お' => "o",
        'か' => "ka", 'き' => "ki", 'く' => "ku", 'け' => "ke", 'こ' => "ko",
        'が' => "ga", 'ぎ' => "gi", 'ぐ' => "gu", 'げ' => "ge", 'ご' => "go",
        'さ' => "sa", 'し' => "shi", 'す' => "su", 'せ' => "se", 'そ' => "so",
        'ざ' => "za", 'じ' => "ji", 'ず' => "zu", 'ぜ' => "ze", 'ぞ' => "zo",
        'た' => "ta", 'ち' => "chi", 'つ' => "tsu", 'て' => "te", 'と' => "to",
        'だ' => "da", 'ぢ' => "ji", 'づ' => "zu", 'で' => "de", 'ど' => "do",
        'な' => "na", 'に' => "ni", 'ぬ' => "nu", 'ね' => "ne", 'の' => "no",
        'は' => "ha", 'ひ' => "hi", 'ふ' => "fu", 'へ' => "he", 'ほ' => "ho",
        'ば' => "ba", 'び' => "bi", 'ぶ' => "bu", 'べ' => "be", 'ぼ' => "bo",
        'ぱ' => "pa", 'ぴ' => "pi", 'ぷ' => "pu", 'ぺ' => "pe", 'ぽ' => "po",
        'ま' => "ma", 'み' => "mi", 'む' => "mu", 'め' => "me", 'も' => "mo",
        'や' => "ya", 'ゆ' => "yu", 'よ' => "yo",
        'ら' => "ra", 'り' => "ri", 'る' => "ru", 'れ' => "re", 'ろ' => "ro",
        'わ' => "wa", 'ゐ' => "i", 'ゑ' => "e", 'を' => "o", 'ゔ' => "vu",
        _ => return None,
    })
}

fn add_syllable(out: &mut String, syl: &str, geminate: &mut bool) {
    if std::mem::take(geminate) {
        match syl.chars().next() {
            Some('c') => out.push('t'),
            Some(c) if !"aiueo".contains(c) => out.push(c),
            _ => {}
        }
    }
    out.push_str(syl);
}

fn kana(s: &str) -> String {
    // Les katakana sont ramenés aux hiragana ; « ー » reste tel quel.
    let cs: Vec<char> = s.chars().map(|c| if (0x30a1..=0x30f6).contains(&(c as u32)) { char::from_u32(c as u32 - 0x60).unwrap_or(c) } else { c }).collect();
    let (mut out, mut gem, mut i) = (String::new(), false, 0usize);
    while i < cs.len() {
        let c = cs[i];
        i += 1;
        if let Some(base) = hira(c) {
            let mut syl = base.to_owned();
            if let Some(&n) = cs.get(i) {
                match n {
                    'ゃ' | 'ゅ' | 'ょ' if syl.ends_with('i') => {
                        let v = match n { 'ゃ' => 'a', 'ゅ' => 'u', _ => 'o' };
                        syl.pop();
                        if !matches!(syl.as_str(), "sh" | "ch" | "j") { syl.push('y'); }
                        syl.push(v);
                        i += 1;
                    }
                    'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' => {
                        let v = match n { 'ぁ' => 'a', 'ぃ' => 'i', 'ぅ' => 'u', 'ぇ' => 'e', _ => 'o' };
                        match syl.as_str() {
                            "u" => syl = format!("w{v}"),
                            "i" => syl = format!("y{v}"),
                            _ => { syl.pop(); syl.push(v); }
                        }
                        if syl == "fu" { syl = format!("f{v}"); }
                        i += 1;
                    }
                    _ => {}
                }
            }
            add_syllable(&mut out, &syl, &mut gem);
            continue;
        }
        match c {
            'っ' => gem = true,
            'ん' => {
                out.push('n');
                if matches!(cs.get(i).copied(), Some('あ' | 'い' | 'う' | 'え' | 'お' | 'や' | 'ゆ' | 'よ')) { out.push('\''); }
            }
            'ー' => if let Some(l) = out.chars().last().filter(|c| "aiueo".contains(*c)) { out.push(l); },
            '、' | '，' => out.push_str(", "),
            '。' | '．' => out.push_str(". "),
            '！' => out.push('!'),
            '？' => out.push('?'),
            '・' | '\u{3000}' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

// ───────────────────────── Nettoyage de titres ─────────────────────────

fn has_key(s: &str) -> bool {
    const KEYS: [&str; 17] = ["feat", "ft", "featuring", "remaster", "remastered", "live", "version", "edit", "deluxe", "mono", "stereo", "bonus", "radio", "explicit", "from", "mix", "acoustic"];
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|t| KEYS.contains(&t))
}

/// Titre sans mentions parasites : « (feat. …) », « - Remastered 2011 », « [Live] »…
pub fn clean_title(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (String::new(), 0usize);
    while i < cs.len() {
        let c = cs[i];
        if c == '(' || c == '[' {
            let close = if c == '(' { ')' } else { ']' };
            if let Some(j) = cs[i + 1..].iter().position(|&x| x == close) {
                if has_key(&cs[i + 1..i + 1 + j].iter().collect::<String>()) { i += j + 2; continue; }
            }
        }
        out.push(c);
        i += 1;
    }
    if let Some(p) = out.find(" - ") {
        if has_key(&out[p + 3..]) { out.truncate(p); }
    }
    let low = out.to_ascii_lowercase();
    if let Some(p) = [" feat.", " feat ", " ft.", " ft "].iter().filter_map(|k| low.find(k)).min() { out.truncate(p); }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() { s.trim().to_owned() } else { out }
}

/// Premier artiste d'une liste (« A, B », « A & B », « A feat. B »).
pub fn first_artist(s: &str) -> String {
    let low = s.to_ascii_lowercase();
    let cut = [",", "&", ";", "/", " feat", " ft.", " x ", " and ", " et "].iter().filter_map(|k| low.find(k)).min();
    let first = cut.map_or(s, |p| &s[..p]).trim();
    if first.is_empty() { s.trim().to_owned() } else { first.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_offset_gaps_and_word_tags() {
        let l = parse("[ti:x]\n[offset:+500]\n[00:10.00]<00:10.00>Hello <00:11.00>world\n[00:14.00]\n[00:20.5]Привет", 30.0);
        assert!(l.synced);
        assert_eq!(l.lines.len(), 3);
        assert_eq!(l.lines[0].text, "Hello world");
        assert!((l.lines[0].t - 9.5).abs() < 1e-3 && (l.lines[0].end - 13.5).abs() < 1e-3);
        assert!(l.lines[1].text.is_empty());
        assert_eq!((l.active(9.4), l.active(9.6), l.active(15.0), l.active(99.0)), (None, Some(0), Some(1), Some(2)));
    }
    #[test]
    fn plain_lyrics_are_estimated() {
        let l = parse("a\nb\nc\nd", 40.0);
        assert!(!l.synced);
        assert_eq!((l.active(0.0), l.active(25.0), l.active(40.0)), (Some(0), Some(2), Some(3)));
    }
    #[test]
    fn detects_scripts() {
        let s = |t| script(t);
        assert_eq!((s("hello"), s("Привет"), s("こんにちは世界"), s("한국어"), s("漢字"), s("مرحبا"), s("שלום"), s("สวัสดี"), s("नमस्ते")),
            (Script::Latin, Script::Cyrillic, Script::Kana, Script::Hangul, Script::Han, Script::Arabic, Script::Hebrew, Script::Thai, Script::Devanagari));
    }
    #[test]
    fn word_marks_drive_progress() {
        let l = parse("[00:10.00]<00:10.00>aaaa <00:12.00>bbbb\n[00:20.00]x", 30.0);
        let line = &l.lines[0];
        assert_eq!(line.marks.len(), 2);
        assert!(line.progress(9.0) < 1e-3);
        assert!((line.progress(11.0) - line.marks[1].1 / 2.0).abs() < 1e-3);
        assert!(line.progress(12.0) >= line.marks[1].1 - 1e-3 && line.progress(12.0) < 0.6);
        assert!((line.progress(19.9) - 1.0).abs() < 1e-3);
    }
    #[test]
    fn progress_without_marks_finishes_before_next_line() {
        let l = parse("[00:00.00]hello world\n[00:30.00]next", 40.0);
        let line = &l.lines[0];
        assert!(line.progress(0.0) < 1e-3);
        assert!(line.progress(0.4) > 0.0 && line.progress(0.4) < 1.0);
        assert!((line.progress(3.0) - 1.0).abs() < 1e-3);
    }
    #[test]
    fn romanizes_cyrillic_hangul_kana() {
        assert_eq!(romanize("Привет, мир").as_deref(), Some("Privet, mir"));
        assert_eq!(romanize("Щука Ёж").as_deref(), Some("Shchuka Yozh"));
        assert_eq!(romanize("안녕하세요").as_deref(), Some("annyeonghaseyo"));
        assert_eq!(romanize("먹어").as_deref(), Some("meogeo"));
        assert_eq!(romanize("こんにちは").as_deref(), Some("konnichiha"));
        assert_eq!(romanize("きっと しゃべる").as_deref(), Some("kitto shaberu"));
        assert_eq!(romanize("ファイト ラーメン").as_deref(), Some("faito raamen"));
        assert_eq!(romanize("こんにちは世界"), None);
        assert_eq!(romanize("hello"), None);
        assert_eq!(romanize("مرحبا"), None);
    }
    #[test]
    fn romanizes_japanese_readings() {
        let w = |d: &str, y: &str, p: bool| (d.to_owned(), y.to_owned(), p);
        let words = [w("君", "きみ", true), w("の", "の", false), w("名", "な", true), w("は", "は", false)];
        assert_eq!(romanize_reading(&words).as_deref(), Some("kimi no na wa"));
        let words = [w("東京", "とうきょう", true), w("へ", "へ", false), w("行っ", "いっ", true), w("た", "た", false)];
        assert_eq!(romanize_reading(&words).as_deref(), Some("toukyou e itta"));
        let words = [w("Love", "Love", true), w(" ", " ", false), w("歌", "うた", true)];
        assert_eq!(romanize_reading(&words).as_deref(), Some("Love uta"));
        assert_eq!(romanize_reading(&[w("謎", "", true)]), None);
        assert!(needs_reading("君の名は", false));
        assert!(needs_reading("紅蓮華", true));
        assert!(!needs_reading("紅蓮華", false));
        assert!(!needs_reading("こんにちは", false));
        assert_eq!(display_script("紅蓮華", true), Script::Kana);
        assert_eq!(display_script("紅蓮華", false), Script::Han);
    }
    #[test]
    fn cleans_titles_and_artists() {
        assert_eq!(clean_title("Hello (feat. Someone) - Remastered 2011"), "Hello");
        assert_eq!(clean_title("Stay (Alive)"), "Stay (Alive)");
        assert_eq!(clean_title("Song [Live at Wembley]"), "Song");
        assert_eq!(clean_title("Song ft. Bob"), "Song");
        assert_eq!(clean_title("A - B"), "A - B");
        assert_eq!(first_artist("Daft Punk, Pharrell Williams"), "Daft Punk");
        assert_eq!(first_artist("Simon & Garfunkel"), "Simon");
        assert_eq!(first_artist("Muse"), "Muse");
    }
}
