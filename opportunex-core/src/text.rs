/// Minuscules sans accents : « Bourse Entièrement » devient « bourse entierement ».
pub fn fold(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' => o.push('a'),
            'é' | 'è' | 'ê' | 'ë' => o.push('e'),
            'î' | 'ï' | 'í' => o.push('i'),
            'ô' | 'ö' | 'ó' => o.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => o.push('u'),
            'ç' => o.push('c'),
            'œ' => o.push_str("oe"),
            '’' => o.push('\''),
            '\u{a0}' | '\u{202f}' => o.push(' '),
            _ => o.push(c),
        }
    }
    o
}
pub fn words(s: &str) -> Vec<String> {
    fold(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}
