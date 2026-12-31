//! Aides au travail indépendant : un prix calculé à partir des chiffres saisis, et les signes
//! d'une mission qui fait payer ou travailler sans rémunération.
use crate::{data::Data, scam, text::fold, veille};
use serde::Serialize;

const MAX: f64 = 1e12;

#[derive(Debug, PartialEq, Serialize)]
pub struct Price {
    pub work: f64,
    pub expenses: f64,
    pub tax: f64,
    pub total: f64,
}

/// `tax_percent` est le taux que la personne a vérifié elle-même ; aucun n'est supposé.
pub fn price(hours: f64, rate: f64, expenses: f64, tax_percent: f64) -> Option<Price> {
    let fine = |n: f64| n.is_finite() && (0.0..=MAX).contains(&n);
    if ![hours, rate, expenses, tax_percent].into_iter().all(fine) || tax_percent > 100.0 {
        return None;
    }
    let cents = |n: f64| (n * 100.0).round() / 100.0;
    let work = cents(hours * rate);
    let expenses = cents(expenses);
    let tax = cents((work + expenses) * tax_percent / 100.0);
    Some(Price {
        work,
        expenses,
        tax,
        total: cents(work + expenses + tax),
    })
}

const UNPAID: &[&str] = &[
    "essai non paye",
    "essai gratuit",
    "test non remunere",
    "travail non remunere",
    "sans remuneration",
    "travailler gratuitement",
    "paye en visibilite",
    "unpaid trial",
    "unpaid test",
    "work for free",
    "free sample",
    "paid in exposure",
];

#[derive(Debug, Serialize)]
pub struct Offer {
    /// Le message demande un travail sans le payer.
    pub unpaid: bool,
    pub risk: scam::Report,
}

pub fn check(data: &Data, text: &str) -> Offer {
    let folded = fold(text);
    Offer {
        unpaid: UNPAID.iter().any(|p| folded.contains(p)),
        risk: veille::check_message(data, text, None),
    }
}
