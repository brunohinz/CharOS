//! Letras grandes feitas de caracteres: o logo e os dígitos do relógio.

const LOGO: [[&str; 5]; 6] = [
    ["  ____ ", " / ___|", "| |    ", "| |___ ", " \\____|"],
    [" _     ", "| |__  ", "| '_ \\ ", "| | | |", "|_| |_|"],
    ["       ", "  __ _ ", " / _` |", "| (_| |", " \\__,_|"],
    ["      ", " _ __ ", "| '__|", "| |   ", "|_|   "],
    ["  ___  ", " / _ \\ ", "| | | |", "| |_| |", " \\___/ "],
    [" ____  ", "/ ___| ", "\\___ \\ ", " ___) |", "|____/ "],
];

/// O logo "CharOS" com 5 linhas. As letras se encaixam uma coluna quando dá
/// (espaço com qualquer coisa, ou o mesmo caractere dos dois lados), como no figlet.
pub fn logo() -> Vec<String> {
    let mut rows: Vec<Vec<char>> = vec![vec![]; 5];
    for g in LOGO.iter() {
        let glyph: Vec<Vec<char>> = g.iter().map(|r| r.chars().collect()).collect();
        let merge = |a: char, b: char| match (a, b) {
            (' ', b) => Some(b),
            (a, ' ') => Some(a),
            (a, b) if a == b => Some(a),
            _ => None,
        };
        let fits = !rows[0].is_empty()
            && (0..5).all(|r| merge(*rows[r].last().unwrap(), glyph[r][0]).is_some());
        for r in 0..5 {
            let mut rest = &glyph[r][..];
            if fits {
                let m = merge(*rows[r].last().unwrap(), glyph[r][0]).unwrap();
                *rows[r].last_mut().unwrap() = m;
                rest = &glyph[r][1..];
            }
            rows[r].extend_from_slice(rest);
        }
    }
    rows.into_iter().map(|r| r.into_iter().collect()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn logo_rows_have_equal_width() {
        let l = super::logo();
        assert!(l.iter().all(|r| r.chars().count() == l[0].chars().count()));
    }
}

const DIGITS: [[&str; 5]; 10] = [
    ["###", "# #", "# #", "# #", "###"],
    [" # ", "## ", " # ", " # ", "###"],
    ["###", "  #", "###", "#  ", "###"],
    ["###", "  #", "###", "  #", "###"],
    ["# #", "# #", "###", "  #", "  #"],
    ["###", "#  ", "###", "  #", "###"],
    ["###", "#  ", "###", "# #", "###"],
    ["###", "  #", "  #", "  #", "  #"],
    ["###", "# #", "###", "# #", "###"],
    ["###", "# #", "###", "  #", "###"],
];
const COLON: [&str; 5] = [" ", "#", " ", "#", " "];

/// Texto em blocos grandes (só dígitos e ':'). Cada "pixel" vira dois caracteres.
/// `colon_on` apaga os dois pontos quando falso (para piscar).
pub fn big(text: &str, colon_on: bool) -> Vec<String> {
    let mut rows = vec![String::new(); 5];
    for (i, ch) in text.chars().enumerate() {
        let glyph: &[&str; 5] = match ch {
            '0'..='9' => &DIGITS[ch as usize - '0' as usize],
            ':' => &COLON,
            _ => continue,
        };
        for (r, row) in rows.iter_mut().enumerate() {
            if i > 0 {
                row.push_str("  ");
            }
            for px in glyph[r].chars() {
                let on = px == '#' && (ch != ':' || colon_on);
                row.push_str(if on { "##" } else { "  " });
            }
        }
    }
    rows
}
