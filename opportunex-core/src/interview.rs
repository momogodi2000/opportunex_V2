//! Préparation d'entretien, entièrement sur l'appareil : questions probables tirées de
//! l'annonce et du profil, et remarques sur la clarté d'une réponse. Rien n'est inventé
//! et rien ne porte sur l'accent ni sur l'apparence.
use crate::{data::Data, profile::UserProfile, text::fold};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Prepared {
    pub question: String,
    pub hint: String,
}

/// Au plus cinq questions sur les compétences citées, puis parcours, organisme et fin.
pub fn prepare(
    data: &Data,
    profile: &UserProfile,
    title: &str,
    organisation: &str,
    body: &str,
    lang: &str,
) -> Vec<Prepared> {
    let en = lang == "en";
    let ask = |question: String, fr: &str, english: &str| Prepared {
        question,
        hint: if en { english } else { fr }.to_string(),
    };
    let names = profile
        .skills
        .iter()
        .map(|s| s.name.as_str())
        .collect::<Vec<_>>()
        .join(" ; ");
    let mut mine: Vec<String> = data.skills_in(&names).iter().map(|s| fold(s)).collect();
    mine.extend(profile.skills.iter().map(|s| fold(&s.name)));

    let mut out: Vec<Prepared> = data
        .skills_in(&format!("{title}\n{body}"))
        .into_iter()
        .take(5)
        .map(|skill| {
            if mine.contains(&fold(&skill)) {
                ask(
                    if en {
                        format!("The notice asks for “{skill}”. Tell us about a time you used it.")
                    } else {
                        format!("L’annonce demande « {skill} ». Racontez une situation où vous l’avez utilisée.")
                    },
                    "Choisissez un exemple réel de votre parcours, avec ce que vous avez fait vous-même.",
                    "Pick a real example from your own background, with what you did yourself.",
                )
            } else {
                ask(
                    if en {
                        format!("The notice asks for “{skill}”, which is not in your profile. How would you handle it?")
                    } else {
                        format!("L’annonce demande « {skill} », absente de votre profil. Comment l’abordez-vous ?")
                    },
                    "Dites honnêtement ce que vous savez déjà et comment vous comptez apprendre.",
                    "Say honestly what you already know and how you plan to learn.",
                )
            }
        })
        .collect();

    if let Some(x) = profile
        .experience
        .iter()
        .filter(|x| !x.role.trim().is_empty())
        .max_by(|a, b| a.start.cmp(&b.start))
    {
        out.push(ask(
            if en {
                format!(
                    "What did your work as {} teach you that helps here?",
                    x.role
                )
            } else {
                format!(
                    "Qu’avez-vous appris comme {} qui servira à ce poste ?",
                    x.role
                )
            },
            "Citez une tâche, une difficulté et un résultat.",
            "Name one task, one difficulty and one result.",
        ));
    }
    let who = match (organisation.trim(), en) {
        ("", true) => "this organisation",
        ("", false) => "cet organisme",
        (name, _) => name,
    };
    out.push(ask(
        if en {
            format!("What do you know about {who}, and why apply for “{title}”?")
        } else {
            format!("Que savez-vous de {who}, et pourquoi postuler à « {title} » ?")
        },
        "Relisez l’annonce et le site officiel avant l’entretien.",
        "Read the notice and the official site again before the interview.",
    ));
    out.push(ask(
        if en {
            "What would you like to ask us?".to_string()
        } else {
            "Quelles questions souhaitez-vous nous poser ?".to_string()
        },
        "Préparez deux questions sur le travail lui-même et l’accompagnement.",
        "Prepare two questions about the work itself and the support you will get.",
    ));
    out
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Codes des remarques sur une réponse STAR (situation, tâche, action, résultat).
pub fn clarity(parts: [&str; 4], lang: &str) -> Vec<&'static str> {
    let all: Vec<String> = parts.iter().flat_map(|p| words(p)).collect();
    if all.is_empty() {
        return vec![];
    }
    let [_, _, action, result] = parts;
    let action = words(action);
    let has = |list: &[String], wanted: &[&str]| list.iter().any(|w| wanted.contains(&w.as_str()));
    let en = lang == "en";
    let (we, me, fillers): (&[&str], &[&str], &[&str]) = if en {
        (&["we"], &["i"], &["um", "uh", "basically", "actually"])
    } else {
        (
            &["nous", "on"],
            &["je", "j"],
            &["euh", "genre", "voilà", "bref"],
        )
    };
    let mut out = vec![];
    if parts.iter().any(|p| words(p).is_empty()) {
        out.push("missing");
    }
    if !action.is_empty() && action.len() < 12 {
        out.push("short_action");
    }
    // Deux minutes parlées font environ 300 mots.
    if all.len() > 300 {
        out.push("long");
    }
    if !result.trim().is_empty() && !result.chars().any(|c| c.is_ascii_digit()) {
        out.push("no_figure");
    }
    if has(&action, we) && !has(&action, me) {
        out.push("collective");
    }
    if all.iter().filter(|w| fillers.contains(&w.as_str())).count() >= 3 {
        out.push("fillers");
    }
    out
}
