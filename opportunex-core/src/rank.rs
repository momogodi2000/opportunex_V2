use crate::text::words;
use std::collections::HashMap;

/// Classement BM25 : un mot rare compte davantage qu'un mot courant.
pub fn bm25(query: &str, docs: &[String]) -> Vec<f64> {
    let (k, b) = (1.2, 0.75);
    let toks: Vec<Vec<String>> = docs.iter().map(|d| words(d)).collect();
    let avg = (toks.iter().map(Vec::len).sum::<usize>() as f64 / docs.len().max(1) as f64).max(1.0);
    let mut df: HashMap<&str, f64> = HashMap::new();
    for t in &toks {
        let mut u: Vec<&str> = t.iter().map(String::as_str).collect();
        u.sort_unstable();
        u.dedup();
        for w in u {
            *df.entry(w).or_default() += 1.0
        }
    }
    let mut q = words(query);
    q.sort();
    q.dedup();
    toks.iter()
        .map(|t| {
            q.iter()
                .map(|w| {
                    let tf = t.iter().filter(|x| *x == w).count() as f64;
                    let n = df.get(w.as_str()).copied().unwrap_or(0.0);
                    let idf = (1.0 + (docs.len() as f64 - n + 0.5) / (n + 0.5)).ln();
                    idf * tf * (k + 1.0) / (tf + k * (1.0 - b + b * t.len() as f64 / avg))
                })
                .sum()
        })
        .collect()
}
/// Fusionne plusieurs classements par leurs rangs (RRF), sans mélanger leurs unités.
pub fn fuse(lists: &[Vec<f64>]) -> Vec<usize> {
    let n = lists.first().map_or(0, Vec::len);
    let mut s = vec![0.0; n];
    for l in lists.iter().filter(|l| l.len() == n) {
        for (i, v) in l.iter().enumerate() {
            let rank = l.iter().filter(|x| *x > v).count();
            s[i] += 1.0 / (60.0 + rank as f64 + 1.0);
        }
    }
    let mut o: Vec<usize> = (0..n).collect();
    o.sort_by(|a, b| s[*b].total_cmp(&s[*a]).then(a.cmp(b)));
    o
}
/// Apprentissage local : un avis déplace peu les poids, toujours entre la moitié et le double.
pub fn learn(weights: &mut [f64], base: &[f64], satisfied: &[f64], liked: bool) {
    let sign = if liked { 1.0 } else { -1.0 };
    for ((w, b), x) in weights.iter_mut().zip(base).zip(satisfied) {
        *w = (*w * (1.0 + 0.05 * sign * (2.0 * x - 1.0))).clamp(b * 0.5, b * 2.0);
    }
}
