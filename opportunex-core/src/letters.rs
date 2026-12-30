//! Brouillons de lettres tirés du profil et de l'annonce. Aucun fait n'est inventé :
//! ce qui manque reste entre crochets, à compléter par la personne.
use crate::profile::UserProfile;

pub const TYPES: [&str; 7] = [
    "job",
    "internship",
    "scholarship",
    "research",
    "eoi",
    "email",
    "recommendation",
];

pub struct Target<'a> {
    pub title: &'a str,
    pub organisation: &'a str,
}

fn or(value: &str, blank: &str) -> String {
    let v = value.trim();
    if v.is_empty() {
        format!("[{blank}]")
    } else {
        v.to_string()
    }
}

/// `None` si le type est inconnu. `lang` vaut `en` ou français par défaut.
pub fn draft(
    kind: &str,
    lang: &str,
    profile: &UserProfile,
    name: &str,
    target: Option<Target>,
) -> Option<String> {
    if !TYPES.contains(&kind) {
        return None;
    }
    let en = lang == "en";
    let pick = |fr: &str, english: &str| {
        if en {
            english.to_string()
        } else {
            fr.to_string()
        }
    };
    let blank = |fr: &str, english: &str| pick(fr, english);
    let (title, organisation) = target.map_or(("", ""), |t| (t.title, t.organisation));
    let title = or(title, &blank("intitulé de l’offre", "title of the offer"));
    let organisation = or(organisation, &blank("organisation", "organisation"));
    let name = or(
        if profile.name.trim().is_empty() {
            name
        } else {
            &profile.name
        },
        &blank("votre nom", "your name"),
    );

    let studies = profile.education.iter().max_by_key(|e| e.year).map(|e| {
        let year = e.year.map(|y| format!(" ({y})")).unwrap_or_default();
        format!(
            "{}, {}{year}",
            or(&e.field, &blank("domaine", "field")),
            or(&e.school, &blank("établissement", "school"))
        )
    });
    let work = profile
        .experience
        .iter()
        .max_by(|a, b| a.start.cmp(&b.start))
        .map(|x| {
            format!(
                "{} {} {}",
                or(&x.role, &blank("fonction", "role")),
                pick("chez", "at"),
                or(&x.employer, &blank("employeur", "employer"))
            )
        });
    let skills = profile
        .skills
        .iter()
        .take(5)
        .map(|s| s.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let studies = or(
        studies.as_deref().unwrap_or(""),
        &blank("vos études ou diplômes", "your studies or degrees"),
    );
    let work = or(
        work.as_deref().unwrap_or(""),
        &blank(
            "votre expérience la plus utile ici",
            "your most relevant experience",
        ),
    );
    let skills = or(
        &skills,
        &blank("vos compétences utiles ici", "your relevant skills"),
    );

    let why = blank(
        "expliquez en deux phrases précises pourquoi cette organisation et cette offre",
        "say in two precise sentences why this organisation and this offer",
    );
    let (subject, opening, ask) = match kind {
        "internship" => (
            pick("Demande de stage", "Internship application"),
            pick(&format!("Je souhaite effectuer un stage au titre de « {title} »."), &format!("I would like to intern as “{title}”.")),
            pick("Je suis disponible à partir du [date] pour une durée de [durée].", "I am available from [date] for [duration]."),
        ),
        "scholarship" => (
            pick("Candidature à une bourse", "Scholarship application"),
            pick(&format!("Je présente ma candidature à « {title} »."), &format!("I am applying for “{title}”.")),
            pick("Cette bourse me permettrait de [projet d’études et ce qu’il servira ensuite].", "This scholarship would let me [study plan and what it will serve afterwards]."),
        ),
        "research" => (
            pick("Proposition de recherche", "Research proposal"),
            pick(&format!("Je souhaite contribuer à « {title} »."), &format!("I would like to contribute to “{title}”.")),
            pick("Ma question de recherche : [question]. Méthode envisagée : [méthode]. Résultats attendus : [résultats].", "My research question: [question]. Planned method: [method]. Expected results: [results]."),
        ),
        "eoi" => (
            pick("Manifestation d’intérêt", "Expression of interest"),
            pick(&format!("Je manifeste mon intérêt pour la mission « {title} »."), &format!("I express my interest in the assignment “{title}”.")),
            pick("Missions comparables : [mission, client, année, résultat]. Approche proposée : [approche].", "Comparable assignments: [assignment, client, year, outcome]. Proposed approach: [approach]."),
        ),
        "recommendation" => (
            pick("Demande de lettre de recommandation", "Request for a reference letter"),
            pick(&format!("Je prépare ma candidature à « {title} » et une recommandation est demandée."), &format!("I am applying for “{title}” and a reference is requested.")),
            pick("Accepteriez-vous de la rédiger avant le [date] ? Je vous joins mon CV et l’annonce.", "Would you be willing to write it before [date]? I attach my résumé and the notice."),
        ),
        "email" => (
            pick("Envoi de ma candidature", "My application"),
            pick(&format!("Veuillez trouver ci-joint ma candidature à « {title} »."), &format!("Please find attached my application for “{title}”.")),
            pick("Pièces jointes : [liste des pièces].", "Attached: [list of files]."),
        ),
        _ => (
            pick("Candidature", "Application"),
            pick(&format!("Je vous présente ma candidature au poste « {title} »."), &format!("I am applying for the position “{title}”.")),
            pick("Je suis disponible pour un entretien à votre convenance.", "I am available for an interview at your convenience."),
        ),
    };
    let hello = pick("Madame, Monsieur,", "Dear Sir or Madam,");
    let bye = pick(
        "Je vous prie d’agréer, Madame, Monsieur, l’expression de mes salutations distinguées.",
        "Yours faithfully,",
    );
    let about = if kind == "email" {
        String::new()
    } else {
        pick(
            &format!("Formation : {studies}.\nExpérience : {work}.\nCompétences : {skills}.\n\n[{why}]\n\n"),
            &format!("Education: {studies}.\nExperience: {work}.\nSkills: {skills}.\n\n[{why}]\n\n"),
        )
    };
    let subject_word = pick("Objet", "Subject");
    let to = pick("À l’attention de", "To");
    Some(format!(
        "{name}\n{to} : {organisation}\n\n{subject_word} : {subject}, {title}\n\n{hello}\n\n{opening}\n\n{about}{ask}\n\n{bye}\n\n{name}\n"
    ))
}
