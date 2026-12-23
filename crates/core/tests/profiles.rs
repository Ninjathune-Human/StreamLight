use studio_core::profiles::{
    check_title, normalize_tag, normalize_tags, valid_profile_name, Category, Profile, ProfileBook, ProfileError, MAX_TAGS, MAX_TAG_LEN,
    MAX_TITLE,
};

#[test]
fn le_titre_est_limite_a_140_caracteres_et_peut_etre_vide_tant_qu_il_n_est_pas_envoye() {
    assert_eq!(check_title(&"é".repeat(MAX_TITLE)), Ok(()));
    assert_eq!(check_title(&"é".repeat(MAX_TITLE + 1)), Err(ProfileError::TitleTooLong));
    // Les 140 caractères se comptent en caractères, pas en octets.
    assert_eq!(check_title(&"ñ".repeat(140)), Ok(()));
    assert_eq!(check_title(""), Ok(()));
}

#[test]
fn un_tag_est_sans_espace_ni_caractere_special_de_25_caracteres_au_plus() {
    assert_eq!(normalize_tag("  FPS "), Ok("FPS".to_string()));
    assert_eq!(normalize_tag("Français"), Ok("Français".to_string()));
    assert_eq!(normalize_tag("Coop2"), Ok("Coop2".to_string()));
    assert_eq!(normalize_tag(""), Err(ProfileError::TagEmpty));
    assert_eq!(normalize_tag("   "), Err(ProfileError::TagEmpty));
    assert_eq!(normalize_tag("deux mots"), Err(ProfileError::TagInvalid));
    assert_eq!(normalize_tag("a-b"), Err(ProfileError::TagInvalid));
    assert_eq!(normalize_tag("#fps"), Err(ProfileError::TagInvalid));
    assert_eq!(normalize_tag("a,b"), Err(ProfileError::TagInvalid));
    assert_eq!(normalize_tag(&"a".repeat(MAX_TAG_LEN)), Ok("a".repeat(MAX_TAG_LEN)));
    assert_eq!(normalize_tag(&"a".repeat(MAX_TAG_LEN + 1)), Err(ProfileError::TagTooLong));
}

#[test]
fn la_liste_de_tags_ignore_les_doublons_sans_tenir_compte_de_la_casse_et_se_limite_a_dix() {
    let tags = vec!["FPS".to_string(), "fps".to_string(), "Coop".to_string(), "FPS".to_string()];
    assert_eq!(normalize_tags(&tags), Ok(vec!["FPS".to_string(), "Coop".to_string()]));
    let onze: Vec<String> = (0..11).map(|i| format!("t{i}")).collect();
    assert_eq!(normalize_tags(&onze), Err(ProfileError::TooManyTags));
    let dix: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
    assert_eq!(normalize_tags(&dix).unwrap().len(), MAX_TAGS);
    assert_eq!(normalize_tags(&["ok".to_string(), "pas ok".to_string()]), Err(ProfileError::TagInvalid));
}

#[test]
fn un_nom_de_profil_est_non_vide_sans_caractere_de_controle_et_de_60_caracteres_au_plus() {
    assert!(valid_profile_name("ARC Raiders"));
    assert!(!valid_profile_name("   "));
    assert!(!valid_profile_name(&"x".repeat(61)));
    assert!(valid_profile_name(&"x".repeat(60)));
    assert!(!valid_profile_name("a\nb"));
}

fn profil(id: &str, name: &str) -> Profile {
    Profile { id: id.into(), name: name.into(), title: "t".into(), category: None, tags: vec![] }
}

#[test]
fn le_fichier_est_relu_tel_quel_et_un_fichier_absent_ou_illisible_donne_un_livre_vide() {
    let dir = std::env::temp_dir().join(format!("profils-{}-{}", std::process::id(), 1));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("profils.json");
    assert_eq!(ProfileBook::load(&path), ProfileBook::default());
    let mut book = ProfileBook::default();
    let mut p = profil("a", "ARC Raiders");
    p.title = "Raids du soir".into();
    p.category = Some(Category { id: "1".into(), name: "ARC Raiders".into(), box_art_url: "https://static-cdn.jtvnw.net/ttv-boxart/1-52x72.jpg".into() });
    p.tags = vec!["FPS".into(), "Coop".into()];
    book.profiles.push(p);
    book.profiles.push(profil("b", "WoW"));
    book.active = Some("a".into());
    book.save(&path).unwrap();
    assert_eq!(ProfileBook::load(&path), book);
    std::fs::write(&path, "{pas du json").unwrap();
    assert_eq!(ProfileBook::load(&path), ProfileBook::default());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_la_lecture_un_profil_incoherent_est_corrige_ou_retire_et_le_profil_actif_inconnu_est_oublie() {
    let dir = std::env::temp_dir().join(format!("profils-{}-{}", std::process::id(), 2));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("profils.json");
    let long = "x".repeat(300);
    let json = format!(
        r#"{{"active":"inconnu","profiles":[
        {{"id":"a","name":"Bon","title":"{long}","category":null,"tags":["ok","pas ok","OK","t3","t4","t5","t6","t7","t8","t9","t10","t11","t12"]}},
        {{"id":"a","name":"Doublon d'identifiant","title":"","category":null,"tags":[]}},
        {{"id":"c","name":"   ","title":"","category":null,"tags":[]}},
        {{"id":"d","name":"Sans champs optionnels"}}
        ]}}"#
    );
    std::fs::write(&path, json).unwrap();
    let book = ProfileBook::load(&path);
    assert_eq!(book.active, None);
    assert_eq!(book.profiles.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a", "d"]);
    assert_eq!(book.profiles[0].title.chars().count(), MAX_TITLE);
    // Tags : l'invalide est retiré, le doublon aussi, et la liste est coupée à dix.
    assert_eq!(book.profiles[0].tags.len(), MAX_TAGS);
    assert!(!book.profiles[0].tags.iter().any(|t| t == "pas ok" || t == "OK"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn les_identifiants_et_les_noms_de_copie_ne_se_repetent_pas() {
    let mut book = ProfileBook::default();
    let a = book.new_id();
    book.profiles.push(profil(&a, "Nouveau profil"));
    let b = book.new_id();
    assert_ne!(a, b);
    assert_eq!(book.unique_name("Nouveau profil"), "Nouveau profil 2");
    assert_eq!(book.unique_name("Autre"), "Autre");
    book.profiles.push(profil(&b, "Nouveau profil 2"));
    assert_eq!(book.unique_name("Nouveau profil"), "Nouveau profil 3");
    // Casse ignorée.
    assert_eq!(book.unique_name("nouveau PROFIL"), "nouveau PROFIL 3");
    assert!(book.name_taken("WOW", None) == false);
    book.profiles.push(profil("w", "WoW"));
    assert!(book.name_taken("WOW", None));
    assert!(!book.name_taken("WOW", Some("w")));
}

#[test]
fn un_nom_unique_ne_depasse_jamais_soixante_caracteres() {
    let long = "é".repeat(studio_core::profiles::MAX_NAME);
    let mut book = ProfileBook::default();
    book.profiles.push(profil("p1", &long));
    let deux = book.unique_name(&long);
    assert_eq!(deux.chars().count(), studio_core::profiles::MAX_NAME);
    assert_eq!(deux, format!("{} 2", "é".repeat(58)));
    assert!(valid_profile_name(&deux));
    book.profiles.push(profil("p2", &deux));
    let trois = book.unique_name(&long);
    assert_eq!(trois, format!("{} 3", "é".repeat(58)));
    // Une base plus longue que la limite est coupée elle aussi, même libre.
    let trop = "x".repeat(studio_core::profiles::MAX_NAME + 5);
    assert_eq!(book.unique_name(&trop), "x".repeat(studio_core::profiles::MAX_NAME));
}
