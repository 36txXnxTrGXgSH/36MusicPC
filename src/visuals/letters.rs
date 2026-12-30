//! Textes courts envoyés aux shaders : le titre et l'artiste, en capitales, six bits par lettre.
//! Leur dessin est dans `letters.wgsl`.

/// Même ordre que dans le shader.
const ORDER: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-'.&!?/:()+,";
/// Lettres par ligne, au plus.
const ROW: usize = 16;

/// Lettre dessinable la plus proche ; rien si l'alphabet n'en a pas.
fn plain(c: char) -> Option<&'static str> {
    let c = c.to_uppercase().next().unwrap_or(c);
    if let Some(i) = ORDER.find(c) {
        return ORDER.get(i..=i);
    }
    Some(match c {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "A",
        'Ç' => "C",
        'È' | 'É' | 'Ê' | 'Ë' => "E",
        'Ì' | 'Í' | 'Î' | 'Ï' => "I",
        'Ñ' => "N",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => "O",
        'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
        'Ý' | 'Ÿ' => "Y",
        'Æ' => "AE",
        'Œ' => "OE",
        'ß' => "SS",
        '’' | '‘' | '`' | '´' => "'",
        '–' | '—' | '_' | '~' => "-",
        '[' | '{' => "(",
        ']' | '}' => ")",
        '…' => ".",
        ';' => ",",
        '\\' | '|' => "/",
        _ if c.is_whitespace() => " ",
        _ => return None,
    })
}

/// Un texte coupé en lignes de `ROW` lettres au plus, centrées entre elles. Rend les lignes et leur
/// largeur ; aucune ligne si l'alphabet ne sait pas l'écrire.
fn wrap(text: &str, most: usize) -> (Vec<String>, usize) {
    let (mut clean, mut lost, mut kept) = (String::new(), 0, 0);
    for c in text.chars() {
        match plain(c) {
            Some(s) => {
                clean.push_str(s);
                kept += usize::from(s != " ");
            }
            None => lost += 1,
        }
    }
    if kept == 0 || lost > kept {
        return (Vec::new(), 0);
    }
    let words: Vec<&str> = clean.split_whitespace().collect();
    let longest = words.iter().map(|w| w.len()).max().unwrap_or(1).min(ROW);
    // Des lignes courtes donnent de grandes lettres : on n'élargit que si tout ne tient pas.
    let fair = ((clean.len() * 2) as f32).sqrt().ceil() as usize;
    let mut lines = Vec::new();
    for width in longest.max(fair).min(ROW)..=ROW {
        lines = vec![String::new()];
        for w in &words {
            let mut rest = *w;
            while !rest.is_empty() {
                let (part, after) = rest.split_at(rest.len().min(width));
                rest = after;
                let line = lines.last_mut().map_or(0, |l| l.len());
                if line > 0 && line + 1 + part.len() > width {
                    lines.push(String::new());
                }
                if let Some(l) = lines.last_mut() {
                    if !l.is_empty() {
                        l.push(' ');
                    }
                    l.push_str(part);
                }
            }
        }
        if lines.len() <= most {
            break;
        }
    }
    if lines.len() > most {
        lines.truncate(most);
        if let Some(l) = lines.last_mut() {
            l.truncate(ROW - 1);
            l.push('.');
        }
    }
    let wide = lines.iter().map(String::len).max().unwrap_or(0);
    for l in &mut lines {
        l.insert_str(0, &" ".repeat((wide - l.len()) / 2));
    }
    (lines, wide)
}

/// Écrit les lignes dans des nombres, quatre lettres chacun.
fn fill(out: &mut [f32], lines: &[String]) {
    for (row, line) in lines.iter().enumerate() {
        for (i, four) in line.as_bytes().chunks(4).enumerate() {
            let code = |b: &u8| ORDER.bytes().position(|o| o == *b).unwrap_or(0) as u32;
            let n = four.iter().enumerate().fold(0, |n, (k, b)| n | code(b) << (6 * k));
            if let Some(o) = out.get_mut(row * ROW / 4 + i) {
                *o = n as f32;
            }
        }
    }
}

/// Le titre, l'artiste et l'année, comme `letters.wgsl` les lit dans `view` et `before`.
pub fn pack(title: &str, artist: &str, year: Option<i32>) -> [[[f32; 4]; 4]; 2] {
    let (mut view, mut before) = ([0.0; 16], [0.0; 16]);
    let ((t, tw), (a, aw)) = (wrap(title, 4), wrap(artist, 2));
    fill(&mut view, &t);
    fill(&mut before[..8], &a);
    before[8..12].copy_from_slice(&[t.len() as f32, a.len() as f32, tw as f32, aw as f32]);
    before[12] = year.unwrap_or(0) as f32;
    let square = |v: [f32; 16]| std::array::from_fn(|i| std::array::from_fn(|j| v[i * 4 + j]));
    [square(view), square(before)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Relit le texte comme le shader.
    fn read(v: &[[f32; 4]; 4], row: usize, count: usize) -> String {
        (0..count)
            .map(|c| {
                let i = row * ROW + c;
                let n = v[i / 16][i / 4 % 4] as u32 >> (i % 4 * 6) & 63;
                ORDER.as_bytes()[n as usize] as char
            })
            .collect()
    }

    #[test]
    fn a_title_reads_back_line_by_line() {
        let [t, a] = pack("Été indien (live)", "Mélodie Œuvre", Some(1975));
        let (rows, wide) = (a[2][0] as usize, a[2][2] as usize);
        let lines: Vec<String> = (0..rows).map(|r| read(&t, r, wide).trim().to_string()).collect();
        assert_eq!(lines.join(" "), "ETE INDIEN (LIVE)");
        assert_eq!(read(&a, 0, 7), "MELODIE");
        assert_eq!(a[3][0], 1975.0);
    }

    #[test]
    fn long_or_foreign_titles_never_overflow() {
        for text in ["a".repeat(300), "Un titre vraiment très long ".repeat(9), "x y".into(), String::new()]
        {
            let (lines, wide) = wrap(&text, 4);
            assert!(lines.len() <= 4 && wide <= ROW, "{lines:?}");
            assert!(lines.iter().all(|l| l.len() <= wide));
        }
        assert!(wrap("さくらの歌", 4).0.is_empty());
        assert_eq!(wrap("Bohemian Rhapsody", 4).0, ["BOHEMIAN", "RHAPSODY"]);
    }

    #[test]
    fn the_alphabet_matches_the_shader() {
        // Chaque signe a un dessin, et l'ordre tient dans six bits.
        assert!(ORDER.len() <= 64);
        let text = include_str!("shaders/letters.wgsl");
        assert_eq!(text.matches("vec2u(0x").count(), 64);
        assert_eq!(text.matches("vec2u(0xffffffffu, 0xffffffffu)").count(), 64 - ORDER.len() + 1);
    }
}
