#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MARGE_LATERALE_MM: f64 = 10.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Langue {
    Francais,
    Anglais,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum TypeForme {
    Ovale,
    Rectangle,
    Carre,
    Rond,
    CarreDemiCercle,
}

impl TypeForme {
    fn to_str(&self) -> &'static str {
        match self {
            TypeForme::Ovale => "Ovale",
            TypeForme::Rectangle => "Rectangle",
            TypeForme::Carre => "Carre",
            TypeForme::Rond => "Rond",
            TypeForme::CarreDemiCercle => "CarreDemiCercle",
        }
    }

    fn from_str(s: &str) -> Self {
        match s.trim() {
            "Rectangle" => TypeForme::Rectangle,
            "Carre" => TypeForme::Carre,
            "Rond" => TypeForme::Rond,
            "CarreDemiCercle" | "Carré Demi-Cercle" | "Cabine" => TypeForme::CarreDemiCercle,
            _ => TypeForme::Ovale,
        }
    }

    fn label(&self, langue: Langue) -> &'static str {
        match (self, langue) {
            (TypeForme::Ovale, Langue::Francais) => "Ovale",
            (TypeForme::Ovale, Langue::Anglais) => "Oval",
            (TypeForme::Rectangle, Langue::Francais) => "Rectangle",
            (TypeForme::Rectangle, Langue::Anglais) => "Rectangle",
            (TypeForme::Carre, Langue::Francais) => "Carré",
            (TypeForme::Carre, Langue::Anglais) => "Square",
            (TypeForme::Rond, Langue::Francais) => "Rond",
            (TypeForme::Rond, Langue::Anglais) => "Round",
            (TypeForme::CarreDemiCercle, Langue::Francais) => "Carré+Demi-Cercle",
            (TypeForme::CarreDemiCercle, Langue::Anglais) => "Square+Half-Circle",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DispositionPlaque {
    HautBas,
    GaucheDroite,
}

impl DispositionPlaque {
    fn to_str(&self) -> &'static str {
        match self {
            DispositionPlaque::HautBas => "HautBas",
            DispositionPlaque::GaucheDroite => "GaucheDroite",
        }
    }

    fn from_str(s: &str) -> Self {
        match s.trim() {
            "GaucheDroite" => DispositionPlaque::GaucheDroite,
            _ => DispositionPlaque::HautBas,
        }
    }
}

#[derive(Clone, Copy)]
struct ParametresPlaque {
    longueur_plaque: f64,
    largeur_plaque: f64,
    largeur_decoupe: f64,
    hauteur_decoupe: f64,
    espacement_x: f64,
    espacement_y: f64,
    nb_couples: usize,
    ecart_couples: f64,
    disposition: DispositionPlaque,
}

type Point2D = (f64, f64);
type Polygone = Vec<Point2D>;

struct GeometriePlaque {
    contour_ext: Polygone,
    decoupes: Vec<Polygone>,
}

enum MessageEtatPlaque {
    Info(String),
    Succes(String),
    Avertissement(String),
    Erreur(String),
}

struct PieceDxf {
    contours: Vec<Vec<egui::Pos2>>,
    label: String,
    label_pos: egui::Pos2,
    hauteur_texte: f32,
}

enum AsyncResult {
    Status(String),
    PlaqueExportSuccess(String),
    PlaqueExportError(String),
    ProjectLoaded(String),
    ImageLoaded {
        est_plan: bool,
        nom: String,
        path: Option<PathBuf>,
        size: [usize; 2],
        rgba: Vec<u8>,
    },
}

fn spawn_task<F>(fut: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(fut);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(fut);
        });
    }
}

fn format_dxf_multi_mm(pieces: &[PieceDxf]) -> String {
    let mut out = String::new();
    out.push_str("  0\nSECTION\n  2\nHEADER\n  0\nENDSEC\n");
    out.push_str("  0\nSECTION\n  2\nTABLES\n");
    out.push_str("  0\nTABLE\n  2\nLAYER\n 70\n2\n");
    out.push_str("  0\nLAYER\n  2\n0\n 70\n0\n 62\n7\n  6\nCONTINUOUS\n");
    out.push_str("  0\nLAYER\n  2\nGRAVURE\n 70\n0\n 62\n1\n  6\nCONTINUOUS\n");
    out.push_str("  0\nENDTAB\n  0\nENDSEC\n");
    out.push_str("  0\nSECTION\n  2\nENTITIES\n");

    for piece in pieces {
        for contour in &piece.contours {
            if !contour.is_empty() {
                out.push_str("  0\nLWPOLYLINE\n  100\nAcDbEntity\n  8\n0\n  100\nAcDbPolyline\n");
                out.push_str(&format!("  90\n{}\n  70\n1\n", contour.len()));
                for p in contour {
                    out.push_str(&format!("  10\n{:.4}\n  20\n{:.4}\n", p.x, -p.y));
                }
            }
        }

        if !piece.label.is_empty() {
            out.push_str("  0\nTEXT\n  100\nAcDbEntity\n  8\nGRAVURE\n  100\nAcDbText\n");
            out.push_str(&format!(
                "  10\n{:.4}\n  20\n{:.4}\n  30\n0.0\n  40\n{:.2}\n  1\n{}\n  72\n1\n  11\n{:.4}\n  21\n{:.4}\n  31\n0.0\n  100\nAcDbText\n  73\n2\n",
                piece.label_pos.x,
                -piece.label_pos.y,
                piece.hauteur_texte.max(3.0),
                piece.label,
                piece.label_pos.x,
                -piece.label_pos.y,
            ));
        }
    }

    out.push_str("  0\nENDSEC\n  0\nEOF\n");
    out
}

fn format_dxf_contours_mm(
    contours: &[Vec<egui::Pos2>],
    label: &str,
    label_pos: egui::Pos2,
    hauteur_texte: f32,
) -> String {
    let piece = PieceDxf {
        contours: contours.to_vec(),
        label: label.to_string(),
        label_pos,
        hauteur_texte,
    };
    format_dxf_multi_mm(&[piece])
}

async fn enregistrer_octets_fichier(
    titre: &str,
    nom_defaut: &str,
    filtre_nom: &str,
    extensions: &[&str],
    contenu: Vec<u8>,
) -> Result<Option<String>, String> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_title(titre)
        .set_file_name(nom_defaut)
        .add_filter(filtre_nom, extensions);

    #[cfg(not(target_arch = "wasm32"))]
    let dialog = {
        if let Ok(parent) = std::env::current_dir() {
            dialog.set_directory(parent)
        } else {
            dialog
        }
    };

    let Some(handle) = dialog.save_file().await else {
        return Ok(None);
    };

    handle
        .write(&contenu)
        .await
        .map_err(|e| format!("{e}"))?;

    let nom = handle.file_name();
    Ok(Some(if nom.is_empty() {
        nom_defaut.to_string()
    } else {
        nom
    }))
}

fn couleur_couple(index: usize) -> egui::Color32 {
    let palette = [
        egui::Color32::from_rgb(255, 99, 71),
        egui::Color32::from_rgb(50, 205, 50),
        egui::Color32::from_rgb(30, 144, 255),
        egui::Color32::from_rgb(255, 215, 0),
        egui::Color32::from_rgb(186, 85, 211),
        egui::Color32::from_rgb(0, 206, 209),
        egui::Color32::from_rgb(255, 105, 180),
        egui::Color32::from_rgb(255, 140, 0),
        egui::Color32::from_rgb(127, 255, 212),
        egui::Color32::from_rgb(238, 130, 238),
    ];
    palette[index % palette.len()]
}

fn parse_fr_f64(raw: &str, nom_champ: &str) -> Result<f64, String> {
    let cleaned = raw.trim().replace(',', ".");
    let val = cleaned
        .parse::<f64>()
        .map_err(|_| format!("Valeur invalide pour '{nom_champ}'."))?;
    if !val.is_finite() {
        return Err(format!("Valeur non finie pour '{nom_champ}'."));
    }
    Ok(val)
}

fn format_num_court(v: f32) -> String {
    if (v - v.round()).abs() < 0.01_f32 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.2}", v)
    }
}

fn dessiner_mesure_vue(
    painter: &egui::Painter,
    resp: &egui::Response,
    mesure_active: bool,
    p1: Option<egui::Pos2>,
    p2: Option<egui::Pos2>,
    dist_mm: Option<f32>,
) {
    if let Some(a) = p1 {
        painter.circle_filled(a, 5.0_f32, egui::Color32::CYAN);
        if mesure_active {
            if let Some(hp) = resp.hover_pos() {
                painter.line_segment([a, hp], egui::Stroke::new(1.5_f32, egui::Color32::CYAN));
            }
        }
    }
    if let (Some(a), Some(b), Some(d)) = (p1, p2, dist_mm) {
        painter.line_segment([a, b], egui::Stroke::new(2.0_f32, egui::Color32::CYAN));
        painter.circle_filled(a, 4.5_f32, egui::Color32::CYAN);
        painter.circle_filled(b, 4.5_f32, egui::Color32::CYAN);
        let mid = egui::pos2(0.5_f32 * (a.x + b.x), 0.5_f32 * (a.y + b.y) - 8.0_f32);
        painter.text(
            mid,
            egui::Align2::CENTER_BOTTOM,
            format!("{:.1} mm", d),
            egui::FontId::proportional(12.0_f32),
            egui::Color32::CYAN,
        );
    }
}

struct CoupleApp {
    langue: Langue,
    nb_couples: usize,
    couple_actif: usize,
    positions_x: Vec<f32>,
    largeurs: Vec<f32>,
    hauteurs: Vec<f32>,
    decalage_y_profil: Vec<f32>,
    decalage_y_plan: Vec<f32>,
    types_formes: Vec<TypeForme>,
    berceau_actif: bool,
    berceau_auto_planche: bool,
    supports_h: Vec<f32>,
    supports_largeurs: Vec<f32>,
    berceau_env_hauteurs: Vec<f32>,

    legere_active: Vec<bool>,
    legere_taille: Vec<f32>,

    // Plaque avec couples de découpes alignées
    plaque_active: bool,
    fenetre_plaque_ouverte: bool,
    sync_plaque_couples: bool,
    s_longueur_plaque: String,
    s_largeur_plaque: String,
    s_largeur_decoupe: String,
    s_hauteur_decoupe: String,
    s_espacement_x: String,
    s_espacement_y: String,
    s_nb_couples_plaque: String,
    s_ecart_couples_plaque: String,
    disposition_plaque: DispositionPlaque,
    valide_apercu_plaque: bool,
    etat_plaque: MessageEtatPlaque,

    crutch_actif: bool,
    crutch_y: f32,
    crutch_largeur: f32,
    crutch_epaisseur: f32,
    epaisseur_bois_couple: f32,

    encoche_milieu_actif: bool,
    encoche_milieu_largeur: f32,
    encoche_milieu_longueur: f32,

    planche_travail_active: bool,
    planche_travail_y: f32,
    planche_travail_epaisseur: f32,

    nb_lisses: usize,
    largeur_encoche: f32,
    profondeur_encoche: f32,
    message_statut: String,

    vue_maximisee: Option<usize>,

    profil_image_path: Option<PathBuf>,
    profil_image_texture: Option<egui::TextureHandle>,
    profil_opacite_image: f32,
    profil_image_echelle: f32,
    profil_image_offset: egui::Vec2,
    mode_deplacement_profil: bool,
    calib_profil_actif: bool,
    calib_profil_mm: f32,
    calib_profil_p1: Option<egui::Pos2>,

    plan_image_path: Option<PathBuf>,
    plan_image_texture: Option<egui::TextureHandle>,
    plan_opacite_image: f32,
    plan_image_echelle: f32,
    plan_image_offset: egui::Vec2,
    mode_deplacement_plan: bool,
    meme_echelle_blueprint: bool,
    calib_plan_actif: bool,
    calib_plan_mm: f32,
    calib_plan_p1: Option<egui::Pos2>,

    mesure_active: bool,
    mesure_vue: Option<usize>,
    mesure_p1: Option<egui::Pos2>,
    mesure_p2: Option<egui::Pos2>,
    mesure_dist_mm: Option<f32>,

    profil_zoom: f32,
    profil_pan: egui::Vec2,
    en_deplacement_pan: bool,

    pan_2d: egui::Vec2,
    zoom_2d_mult: f32,
    en_deplacement_pan_2d: bool,

    resultats_async: Arc<Mutex<VecDeque<AsyncResult>>>,
}

impl Default for CoupleApp {
    fn default() -> Self {
        let n = 8;
        let mut positions_x = vec![0.0_f32; n];
        let mut largeurs = vec![250.0_f32; n];
        let mut hauteurs = vec![250.0_f32; n];
        let decalage_y_profil = vec![0.0_f32; n];
        let decalage_y_plan = vec![0.0_f32; n];
        let supports_h = vec![40.0_f32; n];
        let mut supports_largeurs = vec![270.0_f32; n];
        let mut berceau_env_hauteurs = vec![60.0_f32; n];
        let mut types_formes = vec![TypeForme::Ovale; n];
        let legere_active = vec![false; n];
        let legere_taille = vec![150.0_f32; n];

        if n > 0 { types_formes[0] = TypeForme::Rond; }
        if n > 1 { types_formes[1] = TypeForme::Carre; }
        if n > 2 { types_formes[2] = TypeForme::CarreDemiCercle; }

        for i in 0..n {
            positions_x[i] = (i as f32) * 500.0_f32;
            let ratio = 1.0_f32 - (i as f32 / (n - 1) as f32) * 0.5_f32;
            largeurs[i] = 250.0_f32 * ratio;
            hauteurs[i] = 250.0_f32 * ratio;
            supports_largeurs[i] = largeurs[i] + 20.0_f32;
            berceau_env_hauteurs[i] = hauteurs[i] * 0.4_f32;
        }

        let mut app = Self {
            langue: Langue::Francais,
            nb_couples: n,
            couple_actif: 0,
            positions_x,
            largeurs,
            hauteurs,
            decalage_y_profil,
            decalage_y_plan,
            types_formes,
            berceau_actif: true,
            berceau_auto_planche: false,
            supports_h,
            supports_largeurs,
            berceau_env_hauteurs,
            legere_active,
            legere_taille,
            plaque_active: false,
            fenetre_plaque_ouverte: false,
            sync_plaque_couples: true,
            s_longueur_plaque: "4200".to_string(),
            s_largeur_plaque: "200".to_string(),
            s_largeur_decoupe: "20".to_string(),
            s_hauteur_decoupe: "10".to_string(),
            s_espacement_x: "120".to_string(),
            s_espacement_y: "120".to_string(),
            s_nb_couples_plaque: n.to_string(),
            s_ecart_couples_plaque: "500".to_string(),
            disposition_plaque: DispositionPlaque::HautBas,
            valide_apercu_plaque: false,
            etat_plaque: MessageEtatPlaque::Avertissement(
                "Cochez 'J'ai vérifié l'aperçu de la plaque' pour activer l'export.".to_string(),
            ),
            crutch_actif: true,
            crutch_y: -150.0_f32,
            crutch_largeur: 15.0_f32,
            crutch_epaisseur: 6.0_f32,
            epaisseur_bois_couple: 3.0_f32,
            encoche_milieu_actif: false,
            encoche_milieu_largeur: 20.0_f32,
            encoche_milieu_longueur: 10.0_f32,
            planche_travail_active: true,
            planche_travail_y: 160.0_f32,
            planche_travail_epaisseur: 18.0_f32,
            nb_lisses: 8,
            largeur_encoche: 5.0_f32,
            profondeur_encoche: 5.0_f32,
            message_statut: String::new(),
            vue_maximisee: None,
            profil_image_path: None,
            profil_image_texture: None,
            profil_opacite_image: 0.7_f32,
            profil_image_echelle: 1.0_f32,
            profil_image_offset: egui::Vec2::ZERO,
            mode_deplacement_profil: false,
            calib_profil_actif: false,
            calib_profil_mm: 4000.0_f32,
            calib_profil_p1: None,
            plan_image_path: None,
            plan_image_texture: None,
            plan_opacite_image: 0.7_f32,
            plan_image_echelle: 1.0_f32,
            plan_image_offset: egui::Vec2::ZERO,
            mode_deplacement_plan: false,
            meme_echelle_blueprint: true,
            calib_plan_actif: false,
            calib_plan_mm: 4000.0_f32,
            calib_plan_p1: None,
            mesure_active: false,
            mesure_vue: None,
            mesure_p1: None,
            mesure_p2: None,
            mesure_dist_mm: None,
            profil_zoom: 0.4_f32,
            profil_pan: egui::Vec2::ZERO,
            en_deplacement_pan: false,
            pan_2d: egui::Vec2::ZERO,
            zoom_2d_mult: 1.0_f32,
            en_deplacement_pan_2d: false,
            resultats_async: Arc::new(Mutex::new(VecDeque::new())),
        };
        app.synchroniser_plaque_depuis_couples();
        app
    }
}

impl CoupleApp {
    fn tr<'a>(&self, fr: &'a str, en: &'a str) -> &'a str {
        match self.langue {
            Langue::Francais => fr,
            Langue::Anglais => en,
        }
    }

    fn calculer_ecart_moyen_positions_x(&self) -> f32 {
        if self.nb_couples < 2 {
            return 0.0_f32;
        }
        let mut xs: Vec<f32> = self.positions_x[..self.nb_couples].to_vec();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut somme = 0.0_f32;
        for w in xs.windows(2) {
            somme += (w[1] - w[0]).max(0.0_f32);
        }
        somme / ((self.nb_couples - 1) as f32)
    }

    fn redimensionner_nb_couples(&mut self, nouveau_nb: usize) {
        let nouveau_nb = nouveau_nb.clamp(2, 25);
        if nouveau_nb == self.nb_couples {
            return;
        }
        let old_len = self.positions_x.len();
        self.nb_couples = nouveau_nb;
        self.positions_x.resize(self.nb_couples, 0.0_f32);
        self.largeurs.resize(self.nb_couples, 200.0_f32);
        self.hauteurs.resize(self.nb_couples, 200.0_f32);
        self.decalage_y_profil.resize(self.nb_couples, 0.0_f32);
        self.decalage_y_plan.resize(self.nb_couples, 0.0_f32);
        self.supports_h.resize(self.nb_couples, 40.0_f32);
        self.supports_largeurs.resize(self.nb_couples, 220.0_f32);
        self.berceau_env_hauteurs.resize(self.nb_couples, 80.0_f32);
        self.types_formes.resize(self.nb_couples, TypeForme::Ovale);
        self.legere_active.resize(self.nb_couples, false);
        self.legere_taille.resize(self.nb_couples, 150.0_f32);

        for i in old_len..self.nb_couples {
            self.positions_x[i] = self.positions_x[i - 1] + 200.0_f32;
            let ratio = 1.0_f32 - (i as f32 / (self.nb_couples - 1).max(1) as f32) * 0.5_f32;
            self.largeurs[i] = 200.0_f32 * ratio;
            self.hauteurs[i] = 200.0_f32 * ratio;
            self.supports_largeurs[i] = self.largeurs[i] + 20.0_f32;
            self.berceau_env_hauteurs[i] = self.hauteurs[i] * 0.4_f32;
        }
        if self.couple_actif >= self.nb_couples {
            self.couple_actif = self.nb_couples - 1;
        }
    }

    fn synchroniser_plaque_depuis_couples(&mut self) {
        if !self.sync_plaque_couples {
            return;
        }

        let new_larg_dec = format_num_court(self.encoche_milieu_largeur);
        let new_haut_dec = format_num_court(self.encoche_milieu_longueur);
        let new_nb = self.nb_couples.to_string();
        let ecart_x = self.calculer_ecart_moyen_positions_x();
        let new_ecart = format_num_court(ecart_x);

        let modifie = self.s_largeur_decoupe != new_larg_dec
            || self.s_hauteur_decoupe != new_haut_dec
            || self.s_nb_couples_plaque != new_nb
            || self.s_ecart_couples_plaque != new_ecart;

        if modifie {
            self.s_largeur_decoupe = new_larg_dec;
            self.s_hauteur_decoupe = new_haut_dec;
            self.s_nb_couples_plaque = new_nb;
            self.s_ecart_couples_plaque = new_ecart;
            self.on_parametre_plaque_change();
        }
    }

    fn synchroniser_couples_depuis_plaque(&mut self) {
        if !self.sync_plaque_couples {
            return;
        }

        if let Ok(v) = parse_fr_f64(&self.s_largeur_decoupe, "") {
            if v > 0.0 {
                self.encoche_milieu_largeur = (v as f32).clamp(2.0_f32, 150.0_f32);
            }
        }

        if let Ok(v) = parse_fr_f64(&self.s_hauteur_decoupe, "") {
            if v > 0.0 {
                self.encoche_milieu_longueur = (v as f32).clamp(2.0_f32, 150.0_f32);
            }
        }

        if let Ok(v) = parse_fr_f64(&self.s_nb_couples_plaque, "") {
            if v.fract() == 0.0 && (2.0..=25.0).contains(&v) {
                self.redimensionner_nb_couples(v as usize);
            }
        }

        if let Ok(v) = parse_fr_f64(&self.s_ecart_couples_plaque, "") {
            if v >= 0.0 && self.nb_couples >= 2 {
                let pas = v as f32;
                let x0 = self.positions_x[0];
                for i in 1..self.nb_couples {
                    self.positions_x[i] = (x0 + (i as f32) * pas).clamp(0.0_f32, 4000.0_f32);
                }
            }
        }
    }

    fn on_parametre_plaque_change(&mut self) {
        self.valide_apercu_plaque = false;
        self.etat_plaque = MessageEtatPlaque::Avertissement(
            self.tr(
                "Cochez 'J'ai vérifié l'aperçu de la plaque' pour activer l'export.",
                "Check 'I verified the plate preview' to enable export.",
            )
            .to_string(),
        );
    }

    fn lire_dimensions_plaque(&self) -> Result<ParametresPlaque, String> {
        let l = parse_fr_f64(&self.s_longueur_plaque, "Longueur de la plaque")?;
        let w = parse_fr_f64(&self.s_largeur_plaque, "Largeur de la plaque")?;
        let larg_dec = parse_fr_f64(&self.s_largeur_decoupe, "Largeur d'une découpe")?;
        let haut_dec = parse_fr_f64(&self.s_hauteur_decoupe, "Hauteur d'une découpe")?;
        let esp_x = parse_fr_f64(&self.s_espacement_x, "Espacement en X")?;
        let esp_y = parse_fr_f64(&self.s_espacement_y, "Espacement en Y")?;
        let ecart_couples = parse_fr_f64(&self.s_ecart_couples_plaque, "Écart entre couples")?;
        let m_lat = MARGE_LATERALE_MM;

        let nb_float = parse_fr_f64(&self.s_nb_couples_plaque, "Nombre de couples")?;
        if nb_float.fract() != 0.0 || nb_float < 1.0 || nb_float > usize::MAX as f64 {
            return Err("Le nombre de couples doit être un entier >= 1.".to_string());
        }
        let nb_couples = nb_float as usize;

        if l.min(w).min(larg_dec).min(haut_dec) <= 0.0
            || esp_x < 0.0
            || esp_y < 0.0
            || ecart_couples < 0.0
        {
            return Err(
                "Les dimensions doivent être > 0 et les espacements/écarts >= 0.".to_string(),
            );
        }

        if l <= 2.0 * m_lat || w <= 2.0 * m_lat {
            return Err(format!(
                "La plaque doit dépasser {} mm en X et en Y pour conserver {} mm pleins sur les bords.",
                2.0 * m_lat,
                m_lat
            ));
        }

        let cx = l / 2.0;
        let cy = w / 2.0;
        let n_f = nb_couples as f64;
        let gaps_f = (nb_couples - 1) as f64;

        match self.disposition_plaque {
            DispositionPlaque::HautBas => {
                let largeur_totale_x = n_f * larg_dec + gaps_f * ecart_couples;
                let x_depart = (cx + esp_x) - largeur_totale_x / 2.0;
                let x_fin = x_depart + largeur_totale_x;
                if x_depart < m_lat || x_fin > l - m_lat {
                    return Err(format!(
                        "Les couples dépassent la longueur disponible ({m_lat} mm pleins de chaque côté)."
                    ));
                }
                if 2.0 * haut_dec + esp_y >= w {
                    return Err(
                        "La hauteur des découpes + espacement Y dépasse la largeur de la plaque."
                            .to_string(),
                    );
                }
            }
            DispositionPlaque::GaucheDroite => {
                let hauteur_totale_y = n_f * haut_dec + gaps_f * ecart_couples;
                let y_depart = (cy + esp_y) - hauteur_totale_y / 2.0;
                let y_fin = y_depart + hauteur_totale_y;
                if y_depart <= 0.0 || y_fin >= w {
                    return Err(
                        "Les couples dépassent la largeur de la plaque (pas de bord extérieur)."
                            .to_string(),
                    );
                }
                if 2.0 * larg_dec + esp_x > l - 2.0 * m_lat {
                    return Err(format!(
                        "La largeur des découpes + espacement X dépasse la longueur disponible ({m_lat} mm pleins sur les bords)."
                    ));
                }
            }
        }

        Ok(ParametresPlaque {
            longueur_plaque: l,
            largeur_plaque: w,
            largeur_decoupe: larg_dec,
            hauteur_decoupe: haut_dec,
            espacement_x: esp_x,
            espacement_y: esp_y,
            nb_couples,
            ecart_couples,
            disposition: self.disposition_plaque,
        })
    }

    fn calculer_geometrie_plaque(p: &ParametresPlaque) -> GeometriePlaque {
        let contour_ext: Polygone = vec![
            (0.0, 0.0),
            (p.longueur_plaque, 0.0),
            (p.longueur_plaque, p.largeur_plaque),
            (0.0, p.largeur_plaque),
        ];
        let mut decoupes: Vec<Polygone> = Vec::with_capacity(p.nb_couples * 2);

        let cx = p.longueur_plaque / 2.0;
        let cy = p.largeur_plaque / 2.0;
        let n_f = p.nb_couples as f64;
        let gaps_f = (p.nb_couples - 1) as f64;

        match p.disposition {
            DispositionPlaque::HautBas => {
                let y_bas_max = cy - p.espacement_y / 2.0;
                let y_bas_min = y_bas_max - p.hauteur_decoupe;

                let y_haut_min = cy + p.espacement_y / 2.0;
                let y_haut_max = y_haut_min + p.hauteur_decoupe;

                let pas_x_couple = p.largeur_decoupe + p.ecart_couples;
                let largeur_totale_x = n_f * p.largeur_decoupe + gaps_f * p.ecart_couples;
                let x_depart = (cx + p.espacement_x) - largeur_totale_x / 2.0;

                for idx in 0..p.nb_couples {
                    let x_min = x_depart + (idx as f64) * pas_x_couple;
                    let x_max = x_min + p.largeur_decoupe;

                    decoupes.push(vec![
                        (x_min, y_bas_min),
                        (x_max, y_bas_min),
                        (x_max, y_bas_max),
                        (x_min, y_bas_max),
                    ]);

                    decoupes.push(vec![
                        (x_min, y_haut_min),
                        (x_max, y_haut_min),
                        (x_max, y_haut_max),
                        (x_min, y_haut_max),
                    ]);
                }
            }
            DispositionPlaque::GaucheDroite => {
                let x_g_max = cx - p.espacement_x / 2.0;
                let x_g_min = x_g_max - p.largeur_decoupe;

                let x_d_min = cx + p.espacement_x / 2.0;
                let x_d_max = x_d_min + p.largeur_decoupe;

                let pas_y_couple = p.hauteur_decoupe + p.ecart_couples;
                let hauteur_totale_y = n_f * p.hauteur_decoupe + gaps_f * p.ecart_couples;
                let y_depart = (cy + p.espacement_y) - hauteur_totale_y / 2.0;

                for idx in 0..p.nb_couples {
                    let y_min = y_depart + (idx as f64) * pas_y_couple;
                    let y_max = y_min + p.hauteur_decoupe;

                    decoupes.push(vec![
                        (x_g_min, y_min),
                        (x_g_max, y_min),
                        (x_g_max, y_max),
                        (x_g_min, y_max),
                    ]);

                    decoupes.push(vec![
                        (x_d_min, y_min),
                        (x_d_max, y_min),
                        (x_d_max, y_max),
                        (x_d_min, y_max),
                    ]);
                }
            }
        }

        GeometriePlaque {
            contour_ext,
            decoupes,
        }
    }

    fn pousser_polyligne_dxf_fermee(out: &mut String, pts: &Polygone, layer: &str) {
        if pts.is_empty() {
            return;
        }
        out.push_str(&format!(
            "  0\nLWPOLYLINE\n  100\nAcDbEntity\n  8\n{layer}\n  100\nAcDbPolyline\n  90\n{}\n  70\n1\n",
            pts.len()
        ));
        for &(x, y) in pts {
            out.push_str(&format!("  10\n{:.4}\n  20\n{:.4}\n", x, y));
        }
    }

    fn exporter_plaque_dxf(&mut self) {
        if !self.valide_apercu_plaque {
            self.etat_plaque = MessageEtatPlaque::Avertissement(
                self.tr(
                    "Cochez d'abord 'J'ai vérifié l'aperçu de la plaque'.",
                    "Check 'I verified the plate preview' first.",
                )
                .to_string(),
            );
            return;
        }

        let params = match self.lire_dimensions_plaque() {
            Ok(p) => p,
            Err(err) => {
                self.etat_plaque = MessageEtatPlaque::Erreur(err.clone());
                self.message_statut = format!("❌ Erreur plaque : {err}");
                return;
            }
        };

        let geom = Self::calculer_geometrie_plaque(&params);
        let mut dxf = String::new();
        dxf.push_str("  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1015\n  0\nENDSEC\n");
        dxf.push_str("  0\nSECTION\n  2\nTABLES\n  0\nTABLE\n  2\nLAYER\n 70\n2\n");
        dxf.push_str("  0\nLAYER\n  2\nCONTOUR_EXTERIEUR\n 70\n0\n 62\n7\n  6\nCONTINUOUS\n");
        dxf.push_str("  0\nLAYER\n  2\nDECOUPES_INTERIEURES\n 70\n0\n 62\n3\n  6\nCONTINUOUS\n");
        dxf.push_str("  0\nENDTAB\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n");

        Self::pousser_polyligne_dxf_fermee(&mut dxf, &geom.contour_ext, "CONTOUR_EXTERIEUR");
        for dec in &geom.decoupes {
            Self::pousser_polyligne_dxf_fermee(&mut dxf, dec, "DECOUPES_INTERIEURES");
        }

        dxf.push_str("  0\nENDSEC\n  0\nEOF\n");

        let titre = self
            .tr("Enregistrer le fichier DXF de la plaque", "Save plate DXF file")
            .to_string();
        let lbl_exporte = self.tr("Exporté", "Exported").to_string();
        let lbl_err = self.tr("Erreur d'export DXF", "DXF export error").to_string();
        let q = self.resultats_async.clone();

        spawn_task(async move {
            match enregistrer_octets_fichier(
                &titre,
                "plaque_couples_decoupes.dxf",
                "Fichiers DXF",
                &["dxf"],
                dxf.into_bytes(),
            )
            .await
            {
                Ok(Some(nom)) => {
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::PlaqueExportSuccess(format!("{lbl_exporte} : {nom}")));
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::PlaqueExportError(format!("{lbl_err} : {err}")));
                    }
                }
            }
        });
    }

    fn champ_texte_plaque(ui: &mut egui::Ui, label: &str, valeur: &mut String, changed: &mut bool) {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let resp = ui.add(egui::TextEdit::singleline(valeur).desired_width(85.0_f32));
                if resp.changed() {
                    *changed = true;
                }
            });
        });
        ui.add_space(3.0_f32);
    }

    fn dessiner_rectangle_plaque_2d(
        painter: &egui::Painter,
        poly: &Polygone,
        to_pos: &impl Fn(f64, f64) -> Pos2,
        fill: Color32,
        stroke: Stroke,
    ) {
        if poly.len() < 4 {
            return;
        }
        let p0 = to_pos(poly[0].0, poly[0].1);
        let p2 = to_pos(poly[2].0, poly[2].1);
        let rect = Rect::from_two_pos(p0, p2);
        painter.rect_filled(rect, CornerRadius::ZERO, fill);
        painter.rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
    }

    fn dessiner_apercu_plaque(
        ui: &mut egui::Ui,
        params: &ParametresPlaque,
        geom: &GeometriePlaque,
        valide_apercu: bool,
        etat: &mut MessageEtatPlaque,
        hauteur_boite: f32,
    ) {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), hauteur_boite),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);

        painter.rect_filled(
            rect,
            CornerRadius::same(6),
            Color32::from_rgb(24_u8, 28_u8, 36_u8),
        );

        if rect.width() < 60.0_f32 || rect.height() < 60.0_f32 {
            return;
        }

        let marge = 40.0_f64;
        let avail_w = (rect.width() as f64 - 2.0 * marge).max(10.0);
        let avail_h = (rect.height() as f64 - 2.0 * marge).max(10.0);

        let echelle = (avail_w / params.longueur_plaque).min(avail_h / params.largeur_plaque);
        let off_x = rect.center().x as f64 - (params.longueur_plaque * echelle) / 2.0;
        let off_y = rect.center().y as f64 + (params.largeur_plaque * echelle) / 2.0;

        let to_pos = |x: f64, y: f64| -> Pos2 {
            Pos2::new((off_x + x * echelle) as f32, (off_y - y * echelle) as f32)
        };

        Self::dessiner_rectangle_plaque_2d(
            &painter,
            &geom.contour_ext,
            &to_pos,
            Color32::from_rgb(43_u8, 108_u8, 176_u8),
            Stroke::new(2.0_f32, Color32::from_rgb(144_u8, 205_u8, 244_u8)),
        );

        for dec in &geom.decoupes {
            Self::dessiner_rectangle_plaque_2d(
                &painter,
                dec,
                &to_pos,
                Color32::from_rgb(24_u8, 28_u8, 36_u8),
                Stroke::new(2.0_f32, Color32::from_rgb(251_u8, 211_u8, 141_u8)),
            );
        }

        let p_x0_y0 = to_pos(0.0, 0.0);
        let p_x1_y1 = to_pos(params.longueur_plaque, params.largeur_plaque);
        let texte_legende = format!(
            "Plaque : {} × {} mm  |  {} couple(s) ({} découpes)  |  Écart X:{} / Y:{}",
            params.longueur_plaque,
            params.largeur_plaque,
            params.nb_couples,
            geom.decoupes.len(),
            params.espacement_x,
            params.espacement_y
        );

        let texte_y = (p_x0_y0.y.max(p_x1_y1.y) + 14.0_f32).min(rect.bottom() - 12.0_f32);
        painter.text(
            Pos2::new((p_x0_y0.x + p_x1_y1.x) / 2.0_f32, texte_y),
            egui::Align2::CENTER_CENTER,
            texte_legende,
            FontId::proportional(12.5_f32),
            Color32::from_rgb(226_u8, 232_u8, 240_u8),
        );

        if !matches!(etat, MessageEtatPlaque::Succes(_)) {
            if valide_apercu {
                *etat = MessageEtatPlaque::Info("Aperçu validé — export DXF prêt.".to_string());
            } else {
                *etat = MessageEtatPlaque::Avertissement(
                    "Cochez 'J'ai vérifié l'aperçu de la plaque' pour activer l'export."
                        .to_string(),
                );
            }
        }
    }

    fn afficher_fenetre_popup_plaque(&mut self, ctx: &egui::Context) {
        if !self.plaque_active || !self.fenetre_plaque_ouverte {
            return;
        }

        let mut open = self.fenetre_plaque_ouverte;
        let titre_fenetre = self.tr(
            "📐 Aperçu Plaque — Couples de Découpes Alignées",
            "📐 Plate Preview — Aligned Cutout Pairs",
        );
        egui::Window::new(titre_fenetre)
            .open(&mut open)
            .default_size([760.0_f32, 460.0_f32])
            .resizable(true)
            .show(ctx, |ui| {
                match self.lire_dimensions_plaque() {
                    Ok(params) => {
                        let geom = Self::calculer_geometrie_plaque(&params);
                        let h_canvas = (ui.available_height() - 90.0_f32).max(180.0_f32);
                        Self::dessiner_apercu_plaque(
                            ui,
                            &params,
                            &geom,
                            self.valide_apercu_plaque,
                            &mut self.etat_plaque,
                            h_canvas,
                        );
                    }
                    Err(err) => {
                        self.etat_plaque = MessageEtatPlaque::Erreur(err.clone());
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 200.0_f32),
                            egui::Sense::hover(),
                        );
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(
                            rect,
                            CornerRadius::same(6),
                            Color32::from_rgb(24_u8, 28_u8, 36_u8),
                        );
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("Aperçu indisponible :\n{err}"),
                            FontId::proportional(14.0_f32),
                            Color32::from_rgb(245_u8, 101_u8, 101_u8),
                        );
                    }
                }

                ui.add_space(8.0_f32);
                ui.separator();
                ui.horizontal(|ui| {
                    let lbl_check = self.tr(
                        "J'ai vérifié l'aperçu de la plaque",
                        "I verified the plate preview",
                    );
                    if ui
                        .checkbox(&mut self.valide_apercu_plaque, lbl_check)
                        .changed()
                        && !matches!(self.etat_plaque, MessageEtatPlaque::Erreur(_))
                    {
                        self.etat_plaque = if self.valide_apercu_plaque {
                            MessageEtatPlaque::Info(
                                self.tr(
                                    "Aperçu validé — export DXF prêt.",
                                    "Preview verified — DXF export ready.",
                                )
                                .to_string(),
                            )
                        } else {
                            MessageEtatPlaque::Avertissement(
                                self.tr(
                                    "Cochez 'J'ai vérifié l'aperçu de la plaque' pour activer l'export.",
                                    "Check 'I verified the plate preview' to enable export.",
                                )
                                .to_string(),
                            )
                        };
                    }

                    if ui
                        .add_enabled(
                            self.valide_apercu_plaque,
                            egui::Button::new(self.tr(
                                "📁 Exporter Plaque en DXF...",
                                "📁 Export Plate to DXF...",
                            )),
                        )
                        .clicked()
                    {
                        self.exporter_plaque_dxf();
                    }
                });

                let (msg_p, col_p) = match &self.etat_plaque {
                    MessageEtatPlaque::Info(m) => (m.as_str(), Color32::from_rgb(66, 153, 225)),
                    MessageEtatPlaque::Succes(m) => (m.as_str(), Color32::from_rgb(72, 187, 120)),
                    MessageEtatPlaque::Avertissement(m) => (m.as_str(), Color32::from_rgb(236, 201, 75)),
                    MessageEtatPlaque::Erreur(m) => (m.as_str(), Color32::from_rgb(245, 101, 101)),
                };
                ui.colored_label(col_p, msg_p);
            });
        self.fenetre_plaque_ouverte = open;
    }

    fn synchroniser_berceaux_planche(&mut self) {
        self.planche_travail_active = true;
        self.berceau_actif = true;
        for idx in 0..self.nb_couples {
            let h = self.hauteurs[idx];
            let dy = self.decalage_y_profil[idx];
            let bas_couple_y = (h * 0.5_f32) + dy;
            self.supports_h[idx] = (self.planche_travail_y - bas_couple_y).clamp(5.0_f32, 500.0_f32);
        }
    }

    fn aligner_berceaux_sur_planche(&mut self, tous_les_couples: bool) {
        self.planche_travail_active = true;
        self.berceau_actif = true;

        let indices: Vec<usize> = if tous_les_couples {
            (0..self.nb_couples).collect()
        } else {
            vec![self.couple_actif]
        };

        for idx in indices {
            let h = self.hauteurs[idx];
            let dy = self.decalage_y_profil[idx];
            let bas_couple_y = (h * 0.5_f32) + dy;
            let hauteur_requise = (self.planche_travail_y - bas_couple_y).clamp(5.0_f32, 500.0_f32);
            self.supports_h[idx] = hauteur_requise;
        }

        self.message_statut = if tous_les_couples {
            format!(
                "{} (Y={:.1} mm)",
                self.tr("✅ Tous les berceaux posés sur la planche", "✅ All cradles aligned on board"),
                self.planche_travail_y
            )
        } else {
            format!(
                "{} C{} (h={:.1} mm)",
                self.tr("✅ Berceau posé sur la planche", "✅ Cradle aligned on board"),
                self.couple_actif + 1,
                self.supports_h[self.couple_actif]
            )
        };
    }

    fn lancer_chargement_image(&self, est_plan: bool) {
        let q = self.resultats_async.clone();
        let lbl_ok = if est_plan {
            self.tr("✅ Image Dessus chargée", "✅ Top image loaded").to_string()
        } else {
            self.tr("✅ Image Profil chargée", "✅ Side image loaded").to_string()
        };
        let lbl_err = self.tr("❌ Impossible d'ouvrir l'image", "❌ Failed to open image").to_string();

        spawn_task(async move {
            let Some(handle) = rfd::AsyncFileDialog::new()
                .add_filter("Images", &["jpg", "jpeg", "bmp", "png"])
                .pick_file()
                .await
            else {
                return;
            };

            let bytes = handle.read().await;
            let nom = {
                let n = handle.file_name();
                if n.is_empty() {
                    "blueprint".to_string()
                } else {
                    n
                }
            };
            #[cfg(not(target_arch = "wasm32"))]
            let path = Some(handle.path().to_path_buf());
            #[cfg(target_arch = "wasm32")]
            let path: Option<PathBuf> = None;

            match image::load_from_memory(&bytes) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::ImageLoaded {
                            est_plan,
                            nom: nom.clone(),
                            path,
                            size,
                            rgba: rgba.into_raw(),
                        });
                        queue.push_back(AsyncResult::Status(format!(
                            "{lbl_ok} : {nom} ({}x{})",
                            size[0], size[1]
                        )));
                    }
                }
                Err(e) => {
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::Status(format!("{lbl_err} : {e}")));
                    }
                }
            }
        });
    }

    fn serialiser_projet(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("NB_COUPLES={}\n", self.nb_couples));
        out.push_str(&format!("NB_LISSES={}\n", self.nb_lisses));
        out.push_str(&format!("LARGEUR_ENCOCHE={}\n", self.largeur_encoche));
        out.push_str(&format!("PROFONDEUR_ENCOCHE={}\n", self.profondeur_encoche));
        out.push_str(&format!("BERCEAU_ACTIF={}\n", self.berceau_actif));
        out.push_str(&format!("BERCEAU_AUTO_PLANCHE={}\n", self.berceau_auto_planche));
        out.push_str(&format!("ENCOCHE_MILIEU_ACTIF={}\n", self.encoche_milieu_actif));
        out.push_str(&format!("ENCOCHE_MILIEU_LARGEUR={}\n", self.encoche_milieu_largeur));
        out.push_str(&format!("ENCOCHE_MILIEU_LONGUEUR={}\n", self.encoche_milieu_longueur));
        out.push_str(&format!("PLAQUE_ACTIVE={}\n", self.plaque_active));
        out.push_str(&format!("SYNC_PLAQUE_COUPLES={}\n", self.sync_plaque_couples));
        out.push_str(&format!("PLAQUE_LONGUEUR={}\n", self.s_longueur_plaque));
        out.push_str(&format!("PLAQUE_LARGEUR={}\n", self.s_largeur_plaque));
        out.push_str(&format!("PLAQUE_DECOUPE_LARG={}\n", self.s_largeur_decoupe));
        out.push_str(&format!("PLAQUE_DECOUPE_HAUT={}\n", self.s_hauteur_decoupe));
        out.push_str(&format!("PLAQUE_ESPACE_X={}\n", self.s_espacement_x));
        out.push_str(&format!("PLAQUE_ESPACE_Y={}\n", self.s_espacement_y));
        out.push_str(&format!("PLAQUE_NB_COUPLES={}\n", self.s_nb_couples_plaque));
        out.push_str(&format!("PLAQUE_ECART_COUPLES={}\n", self.s_ecart_couples_plaque));
        out.push_str(&format!("PLAQUE_DISPOSITION={}\n", self.disposition_plaque.to_str()));
        out.push_str(&format!("PLANCHE_TRAVAIL_ACTIF={}\n", self.planche_travail_active));
        out.push_str(&format!("PLANCHE_TRAVAIL_Y={}\n", self.planche_travail_y));
        out.push_str(&format!("PLANCHE_TRAVAIL_EPAISSEUR={}\n", self.planche_travail_epaisseur));
        out.push_str(&format!("CRUTCH_ACTIF={}\n", self.crutch_actif));
        out.push_str(&format!("CRUTCH_Y={}\n", self.crutch_y));
        out.push_str(&format!("CRUTCH_LARGEUR={}\n", self.crutch_largeur));
        out.push_str(&format!("CRUTCH_EPAISSEUR={}\n", self.crutch_epaisseur));
        out.push_str(&format!("EPAISSEUR_BOIS_COUPLE={}\n", self.epaisseur_bois_couple));

        if let Some(p) = &self.profil_image_path {
            out.push_str(&format!("PROFIL_IMG_PATH={}\n", p.to_string_lossy()));
        }
        out.push_str(&format!("PROFIL_IMG_OPACITE={}\n", self.profil_opacite_image));
        out.push_str(&format!("PROFIL_IMG_ECHELLE={}\n", self.profil_image_echelle));
        out.push_str(&format!("PROFIL_IMG_OFFSET_X={}\n", self.profil_image_offset.x));
        out.push_str(&format!("PROFIL_IMG_OFFSET_Y={}\n", self.profil_image_offset.y));

        if let Some(p) = &self.plan_image_path {
            out.push_str(&format!("PLAN_IMG_PATH={}\n", p.to_string_lossy()));
        }
        out.push_str(&format!("PLAN_IMG_OPACITE={}\n", self.plan_opacite_image));
        out.push_str(&format!("PLAN_IMG_ECHELLE={}\n", self.plan_image_echelle));
        out.push_str(&format!("PLAN_IMG_OFFSET_X={}\n", self.plan_image_offset.x));
        out.push_str(&format!("PLAN_IMG_OFFSET_Y={}\n", self.plan_image_offset.y));
        out.push_str(&format!("MEME_ECHELLE_BLUEPRINT={}\n", self.meme_echelle_blueprint));

        for i in 0..self.nb_couples {
            out.push_str(&format!(
                "COUPLE={}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{:.1}\n",
                self.positions_x[i],
                self.largeurs[i],
                self.hauteurs[i],
                self.decalage_y_profil[i],
                self.decalage_y_plan[i],
                self.types_formes[i].to_str(),
                self.supports_h[i],
                self.supports_largeurs[i],
                self.berceau_env_hauteurs[i],
                self.legere_active[i],
                self.legere_taille[i],
            ));
        }
        out
    }

    fn appliquer_projet_texte(&mut self, contenu: &str) {
        let mut pos_x = Vec::new();
        let mut larg = Vec::new();
        let mut haut = Vec::new();
        let mut dy_p = Vec::new();
        let mut dy_d = Vec::new();
        let mut formes = Vec::new();
        let mut sup_h = Vec::new();
        let mut sup_l = Vec::new();
        let mut env_h = Vec::new();
        let mut leg_act = Vec::new();
        let mut leg_t = Vec::new();

        self.profil_image_path = None;
        self.plan_image_path = None;

        for line in contenu.lines() {
            if let Some(val) = line.strip_prefix("NB_LISSES=") {
                if let Ok(v) = val.trim().parse() { self.nb_lisses = v; }
            } else if let Some(val) = line.strip_prefix("LARGEUR_ENCOCHE=") {
                if let Ok(v) = val.trim().parse() { self.largeur_encoche = v; }
            } else if let Some(val) = line.strip_prefix("PROFONDEUR_ENCOCHE=") {
                if let Ok(v) = val.trim().parse() { self.profondeur_encoche = v; }
            } else if let Some(val) = line.strip_prefix("BERCEAU_ACTIF=") {
                if let Ok(v) = val.trim().parse() { self.berceau_actif = v; }
            } else if let Some(val) = line.strip_prefix("BERCEAU_AUTO_PLANCHE=") {
                if let Ok(v) = val.trim().parse() { self.berceau_auto_planche = v; }
            } else if let Some(val) = line.strip_prefix("ENCOCHE_MILIEU_ACTIF=") {
                if let Ok(v) = val.trim().parse() { self.encoche_milieu_actif = v; }
            } else if let Some(val) = line.strip_prefix("ENCOCHE_MILIEU_LARGEUR=") {
                if let Ok(v) = val.trim().parse() { self.encoche_milieu_largeur = v; }
            } else if let Some(val) = line.strip_prefix("ENCOCHE_MILIEU_LONGUEUR=") {
                if let Ok(v) = val.trim().parse() { self.encoche_milieu_longueur = v; }
            } else if let Some(val) = line.strip_prefix("PLAQUE_ACTIVE=") {
                if let Ok(v) = val.trim().parse() {
                    self.plaque_active = v;
                    if v { self.fenetre_plaque_ouverte = true; }
                }
            } else if let Some(val) = line.strip_prefix("SYNC_PLAQUE_COUPLES=") {
                if let Ok(v) = val.trim().parse() { self.sync_plaque_couples = v; }
            } else if let Some(val) = line.strip_prefix("PLAQUE_LONGUEUR=") {
                self.s_longueur_plaque = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_LARGEUR=") {
                self.s_largeur_plaque = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_DECOUPE_LARG=") {
                self.s_largeur_decoupe = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_DECOUPE_HAUT=") {
                self.s_hauteur_decoupe = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_ESPACE_X=") {
                self.s_espacement_x = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_ESPACE_Y=") {
                self.s_espacement_y = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_NB_COUPLES=") {
                self.s_nb_couples_plaque = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_ECART_COUPLES=") {
                self.s_ecart_couples_plaque = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("PLAQUE_DISPOSITION=") {
                self.disposition_plaque = DispositionPlaque::from_str(val);
            } else if let Some(val) = line.strip_prefix("PLANCHE_TRAVAIL_ACTIF=") {
                if let Ok(v) = val.trim().parse() { self.planche_travail_active = v; }
            } else if let Some(val) = line.strip_prefix("PLANCHE_TRAVAIL_Y=") {
                if let Ok(v) = val.trim().parse() { self.planche_travail_y = v; }
            } else if let Some(val) = line.strip_prefix("PLANCHE_TRAVAIL_EPAISSEUR=") {
                if let Ok(v) = val.trim().parse() { self.planche_travail_epaisseur = v; }
            } else if let Some(val) = line.strip_prefix("CRUTCH_ACTIF=") {
                if let Ok(v) = val.trim().parse() { self.crutch_actif = v; }
            } else if let Some(val) = line.strip_prefix("CRUTCH_Y=") {
                if let Ok(v) = val.trim().parse() { self.crutch_y = v; }
            } else if let Some(val) = line.strip_prefix("CRUTCH_LARGEUR=") {
                if let Ok(v) = val.trim().parse() { self.crutch_largeur = v; }
            } else if let Some(val) = line.strip_prefix("CRUTCH_EPAISSEUR=") {
                if let Ok(v) = val.trim().parse() { self.crutch_epaisseur = v; }
            } else if let Some(val) = line.strip_prefix("EPAISSEUR_BOIS_COUPLE=") {
                if let Ok(v) = val.trim().parse() { self.epaisseur_bois_couple = v; }
            } else if let Some(val) = line.strip_prefix("PROFIL_IMG_OPACITE=") {
                if let Ok(v) = val.trim().parse() { self.profil_opacite_image = v; }
            } else if let Some(val) = line.strip_prefix("PROFIL_IMG_ECHELLE=") {
                if let Ok(v) = val.trim().parse() { self.profil_image_echelle = v; }
            } else if let Some(val) = line.strip_prefix("PROFIL_IMG_OFFSET_X=") {
                if let Ok(v) = val.trim().parse() { self.profil_image_offset.x = v; }
            } else if let Some(val) = line.strip_prefix("PROFIL_IMG_OFFSET_Y=") {
                if let Ok(v) = val.trim().parse() { self.profil_image_offset.y = v; }
            } else if let Some(val) = line.strip_prefix("PLAN_IMG_OPACITE=") {
                if let Ok(v) = val.trim().parse() { self.plan_opacite_image = v; }
            } else if let Some(val) = line.strip_prefix("PLAN_IMG_ECHELLE=") {
                if let Ok(v) = val.trim().parse() { self.plan_image_echelle = v; }
            } else if let Some(val) = line.strip_prefix("PLAN_IMG_OFFSET_X=") {
                if let Ok(v) = val.trim().parse() { self.plan_image_offset.x = v; }
            } else if let Some(val) = line.strip_prefix("PLAN_IMG_OFFSET_Y=") {
                if let Ok(v) = val.trim().parse() { self.plan_image_offset.y = v; }
            } else if let Some(val) = line.strip_prefix("MEME_ECHELLE_BLUEPRINT=") {
                if let Ok(v) = val.trim().parse() { self.meme_echelle_blueprint = v; }
            } else if let Some(val) = line.strip_prefix("COUPLE=") {
                let parts: Vec<&str> = val.split('|').collect();
                if parts.len() >= 8 {
                    let h_val: f32 = parts[2].parse().unwrap_or(200.0);
                    pos_x.push(parts[0].parse().unwrap_or(0.0));
                    larg.push(parts[1].parse().unwrap_or(200.0));
                    haut.push(h_val);
                    dy_p.push(parts[3].parse().unwrap_or(0.0));
                    dy_d.push(parts[4].parse().unwrap_or(0.0));
                    formes.push(TypeForme::from_str(parts[5]));
                    sup_h.push(parts[6].parse().unwrap_or(40.0));
                    sup_l.push(parts[7].parse().unwrap_or(220.0));
                    env_h.push(if parts.len() >= 9 { parts[8].parse().unwrap_or(h_val * 0.4) } else { h_val * 0.4 });
                    leg_act.push(if parts.len() >= 10 { parts[9].parse().unwrap_or(false) } else { false });
                    leg_t.push(if parts.len() >= 11 { parts[10].parse().unwrap_or(150.0) } else { 150.0 });
                }
            }
        }

        if !pos_x.is_empty() {
            self.nb_couples = pos_x.len();
            self.positions_x = pos_x;
            self.largeurs = larg;
            self.hauteurs = haut;
            self.decalage_y_profil = dy_p;
            self.decalage_y_plan = dy_d;
            self.types_formes = formes;
            self.supports_h = sup_h;
            self.supports_largeurs = sup_l;
            self.berceau_env_hauteurs = env_h;
            self.legere_active = leg_act;
            self.legere_taille = leg_t;
            self.couple_actif = 0;
        }
        self.synchroniser_plaque_depuis_couples();
        self.on_parametre_plaque_change();
    }

    fn lancer_sauvegarde_projet(&self) {
        let data = self.serialiser_projet().into_bytes();
        let titre = self.tr("Sauvegarder le projet", "Save project").to_string();
        let lbl_ok = self.tr("✅ Projet sauvegardé", "✅ Project saved").to_string();
        let lbl_err = self.tr("❌ Erreur sauvegarde", "❌ Save error").to_string();
        let q = self.resultats_async.clone();

        spawn_task(async move {
            match enregistrer_octets_fichier(
                &titre,
                "projet_fuselage.rcproj",
                "Projet RC",
                &["rcproj"],
                data,
            )
            .await
            {
                Ok(Some(nom)) => {
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::Status(format!("{lbl_ok} : {nom}")));
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::Status(format!("{lbl_err} : {e}")));
                    }
                }
            }
        });
    }

    fn lancer_chargement_projet(&self) {
        let q = self.resultats_async.clone();
        let lbl_ok = self.tr("✅ Projet chargé", "✅ Project loaded").to_string();
        let lbl_err = self.tr("❌ Erreur chargement", "❌ Load error").to_string();

        spawn_task(async move {
            let Some(handle) = rfd::AsyncFileDialog::new()
                .add_filter("Projet RC", &["rcproj"])
                .pick_file()
                .await
            else {
                return;
            };

            let bytes = handle.read().await;
            let nom = {
                let n = handle.file_name();
                if n.is_empty() {
                    "projet_fuselage.rcproj".to_string()
                } else {
                    n
                }
            };

            match String::from_utf8(bytes) {
                Ok(texte) => {
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::ProjectLoaded(texte));
                        queue.push_back(AsyncResult::Status(format!("{lbl_ok} : {nom}")));
                    }
                }
                Err(e) => {
                    if let Ok(mut queue) = q.lock() {
                        queue.push_back(AsyncResult::Status(format!("{lbl_err} : {e}")));
                    }
                }
            }
        });
    }

    fn generer_dxf_tous_les_couples(&self) -> String {
        let mut pieces = Vec::new();
        let mut curseur_x = 0.0_f32;
        let espacement = 30.0_f32;

        for i in 0..self.nb_couples {
            let l = self.largeurs[i];
            let h = self.hauteurs[i];
            let pts_bruts = calculer_points_couple(
                self.types_formes[i],
                l,
                h,
                self.nb_lisses,
                self.largeur_encoche,
                self.profondeur_encoche,
                self.crutch_actif,
                self.crutch_y - self.decalage_y_profil[i],
                self.crutch_largeur,
                self.crutch_epaisseur,
            );
            let centre_x = curseur_x + l / 2.0_f32;

            let mut contours = vec![pts_bruts
                .into_iter()
                .map(|p| egui::Pos2::new(p.x + centre_x, p.y))
                .collect()];

            if self.legere_active[i] {
                let pts_all = calculer_points_allegement(self.types_formes[i], l, h, self.legere_taille[i]);
                if !pts_all.is_empty() {
                    contours.push(
                        pts_all
                            .into_iter()
                            .map(|p| egui::Pos2::new(p.x + centre_x, p.y))
                            .collect(),
                    );
                }
            }

            let h_txt = (l.min(h) * 0.10_f32).clamp(4.0_f32, 16.0_f32);
            pieces.push(PieceDxf {
                contours,
                label: format!("C{} (X={}mm)", i + 1, self.positions_x[i] as i32),
                label_pos: egui::Pos2::new(centre_x, -h * 0.35_f32),
                hauteur_texte: h_txt,
            });

            curseur_x += l + espacement;
        }

        format_dxf_multi_mm(&pieces)
    }

    fn generer_dxf_tous_les_berceaux(&self) -> String {
        let mut pieces = Vec::new();
        let mut curseur_x = 0.0_f32;
        let espacement = 30.0_f32;
        let prefix_berceau = self.tr("BERCEAU", "CRADLE");

        for i in 0..self.nb_couples {
            let sup_h = self.supports_h[i];
            if sup_h <= 0.0_f32 {
                continue;
            }
            let l = self.largeurs[i];
            let h = self.hauteurs[i];
            let sup_l = self.supports_largeurs[i].max(l);
            let env_h = self.berceau_env_hauteurs[i];
            let dy = self.decalage_y_profil[i];
            let pts_bruts = calculer_points_berceau(
                self.types_formes[i],
                l,
                h,
                sup_h,
                sup_l,
                env_h,
                dy,
                self.encoche_milieu_actif,
                self.encoche_milieu_largeur,
                self.encoche_milieu_longueur,
            );

            let min_x = pts_bruts.iter().fold(f32::MAX, |m, p| m.min(p.x));
            let max_x = pts_bruts.iter().fold(f32::MIN, |m, p| m.max(p.x));
            let base_y = (h / 2.0_f32) + dy + sup_h.max(5.0_f32);
            let largeur_reelle = (max_x - min_x).max(sup_l);
            let decalage_x = curseur_x - min_x;

            let contours = vec![pts_bruts
                .into_iter()
                .map(|p| egui::Pos2::new(p.x + decalage_x, p.y))
                .collect()];

            let centre_x = curseur_x + largeur_reelle / 2.0_f32;
            let pos_y_texte = base_y - sup_h * 0.5_f32;
            let h_txt = (sup_h * 0.35_f32).clamp(4.0_f32, 14.0_f32);

            pieces.push(PieceDxf {
                contours,
                label: format!("{} C{} (X={}mm)", prefix_berceau, i + 1, self.positions_x[i] as i32),
                label_pos: egui::Pos2::new(centre_x, pos_y_texte),
                hauteur_texte: h_txt,
            });

            curseur_x += largeur_reelle + espacement;
        }

        format_dxf_multi_mm(&pieces)
    }

    fn traiter_resultats_async(&mut self, ctx: &egui::Context) {
        let mut items = Vec::new();
        if let Ok(mut queue) = self.resultats_async.lock() {
            while let Some(item) = queue.pop_front() {
                items.push(item);
            }
        }

        for item in items {
            match item {
                AsyncResult::Status(msg) => {
                    self.message_statut = msg;
                }
                AsyncResult::PlaqueExportSuccess(msg) => {
                    self.etat_plaque = MessageEtatPlaque::Succes(msg.clone());
                    self.message_statut = format!("✅ {msg}");
                }
                AsyncResult::PlaqueExportError(msg) => {
                    self.etat_plaque = MessageEtatPlaque::Erreur(msg.clone());
                    self.message_statut = format!("❌ {msg}");
                }
                AsyncResult::ProjectLoaded(texte) => {
                    self.appliquer_projet_texte(&texte);
                }
                AsyncResult::ImageLoaded {
                    est_plan,
                    nom,
                    path,
                    size,
                    rgba,
                } => {
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                    if est_plan {
                        let tex = ctx.load_texture("fond_plan", color_image, egui::TextureOptions::default());
                        self.plan_image_texture = Some(tex);
                        self.plan_image_path = path;
                        self.plan_image_offset = egui::Vec2::ZERO;
                        self.plan_opacite_image = self.plan_opacite_image.max(0.7_f32);
                        let lbl = self.tr("✅ Image Dessus chargée", "✅ Top image loaded");
                        self.message_statut = format!("{lbl} : {nom} ({}x{})", size[0], size[1]);
                    } else {
                        let tex = ctx.load_texture("fond_profil", color_image, egui::TextureOptions::default());
                        self.profil_image_texture = Some(tex);
                        self.profil_image_path = path;
                        self.profil_image_offset = egui::Vec2::ZERO;
                        self.profil_opacite_image = self.profil_opacite_image.max(0.7_f32);
                        let lbl = self.tr("✅ Image Profil chargée", "✅ Side image loaded");
                        self.message_statut = format!("{lbl} : {nom} ({}x{})", size[0], size[1]);
                    }
                }
            }
        }
    }
}

fn calculer_points_couple(
    type_f: TypeForme,
    l_mm: f32,
    h_mm: f32,
    nb_lisses: usize,
    larg_encoche_mm: f32,
    prof_encoche_mm: f32,
    crutch_actif: bool,
    crutch_y_rel: f32,
    crutch_larg: f32,
    crutch_ep: f32,
) -> Vec<egui::Pos2> {
    let mut points_mm = Vec::new();
    match type_f {
        TypeForme::Ovale | TypeForme::Rond => {
            let rx = (l_mm / 2.0_f32).max(1.0_f32);
            let ry = (h_mm / 2.0_f32).max(1.0_f32);
            let half_dtheta = ((larg_encoche_mm / 2.0_f32) / rx).min(std::f32::consts::PI / (nb_lisses as f32) * 0.4_f32);
            let mut angles_notches = Vec::new();
            for i in 0..nb_lisses {
                angles_notches.push((i as f32) * std::f32::consts::TAU / (nb_lisses as f32));
            }
            for i in 0..nb_lisses {
                let theta_c = angles_notches[i];
                let theta_next = angles_notches[(i + 1) % nb_lisses];
                let theta_L = theta_c - half_dtheta;
                let theta_R = theta_c + half_dtheta;
                let nx = theta_c.cos() / rx;
                let ny = theta_c.sin() / ry;
                let n_len = (nx * nx + ny * ny).sqrt();
                let (in_x, in_y) = if n_len > 0.0_f32 { (-nx / n_len, -ny / n_len) } else { (0.0_f32, -1.0_f32) };
                let e_l = egui::Pos2::new(rx * theta_L.cos(), ry * theta_L.sin());
                let i_l = egui::Pos2::new(e_l.x + in_x * prof_encoche_mm, e_l.y + in_y * prof_encoche_mm);
                let e_r = egui::Pos2::new(rx * theta_R.cos(), ry * theta_R.sin());
                let i_r = egui::Pos2::new(e_r.x + in_x * prof_encoche_mm, e_r.y + in_y * prof_encoche_mm);
                points_mm.push(e_l); points_mm.push(i_l); points_mm.push(i_r); points_mm.push(e_r);
                let mut delta_theta = (theta_next - half_dtheta) - theta_R;
                if delta_theta < 0.0_f32 { delta_theta += std::f32::consts::TAU; }
                for s in 1..16 {
                    let th = theta_R + delta_theta * (s as f32 / 16.0_f32);
                    points_mm.push(egui::Pos2::new(rx * th.cos(), ry * th.sin()));
                }
            }
        }
        TypeForme::Rectangle | TypeForme::Carre => {
            let half_w = l_mm / 2.0_f32;
            let half_h = h_mm / 2.0_f32;
            let lisses_par_cote = (nb_lisses / 4).max(1);
            let spacing_w = l_mm / (lisses_par_cote as f32 + 1.0_f32);
            let spacing_h = h_mm / (lisses_par_cote as f32 + 1.0_f32);

            points_mm.push(egui::Pos2::new(-half_w, -half_h));
            for k in 1..=lisses_par_cote {
                let x = -half_w + (k as f32) * spacing_w;
                points_mm.push(egui::Pos2::new(x - larg_encoche_mm / 2.0_f32, -half_h));
                points_mm.push(egui::Pos2::new(x - larg_encoche_mm / 2.0_f32, -half_h + prof_encoche_mm));
                points_mm.push(egui::Pos2::new(x + larg_encoche_mm / 2.0_f32, -half_h + prof_encoche_mm));
                points_mm.push(egui::Pos2::new(x + larg_encoche_mm / 2.0_f32, -half_h));
            }
            points_mm.push(egui::Pos2::new(half_w, -half_h));

            for k in 1..=lisses_par_cote {
                let y = -half_h + (k as f32) * spacing_h;
                points_mm.push(egui::Pos2::new(half_w, y - larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(half_w - prof_encoche_mm, y - larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(half_w - prof_encoche_mm, y + larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(half_w, y + larg_encoche_mm / 2.0_f32));
            }
            points_mm.push(egui::Pos2::new(half_w, half_h));

            for k in (1..=lisses_par_cote).rev() {
                let x = -half_w + (k as f32) * spacing_w;
                points_mm.push(egui::Pos2::new(x + larg_encoche_mm / 2.0_f32, half_h));
                points_mm.push(egui::Pos2::new(x + larg_encoche_mm / 2.0_f32, half_h - prof_encoche_mm));
                points_mm.push(egui::Pos2::new(x - larg_encoche_mm / 2.0_f32, half_h - prof_encoche_mm));
                points_mm.push(egui::Pos2::new(x - larg_encoche_mm / 2.0_f32, half_h));
            }
            points_mm.push(egui::Pos2::new(-half_w, half_h));

            for k in (1..=lisses_par_cote).rev() {
                let y = -half_h + (k as f32) * spacing_h;
                points_mm.push(egui::Pos2::new(-half_w, y + larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(-half_w + prof_encoche_mm, y + larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(-half_w + prof_encoche_mm, y - larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(-half_w, y - larg_encoche_mm / 2.0_f32));
            }
        }
        TypeForme::CarreDemiCercle => {
            let rx = (l_mm / 2.0_f32).max(1.0_f32);
            let h_rect = (h_mm - rx).max(10.0_f32);
            let bottom_y = h_mm / 2.0_f32;
            let shoulder_y = bottom_y - h_rect;

            let n_arc = (nb_lisses / 2).max(2);
            let mut notch_angles = Vec::new();
            for k in 0..n_arc {
                let th = std::f32::consts::PI * (1.0_f32 - ((k + 1) as f32) / ((n_arc + 1) as f32));
                notch_angles.push(th);
            }

            let mut current_th = std::f32::consts::PI;
            points_mm.push(egui::Pos2::new(rx * current_th.cos(), shoulder_y - rx * current_th.sin()));

            let half_dth = ((larg_encoche_mm / 2.0_f32) / rx).min(0.15_f32);

            for &th_c in &notch_angles {
                let th_left = th_c + half_dth;
                let th_right = th_c - half_dth;

                for s in 1..=3 {
                    let th = current_th + (th_left - current_th) * (s as f32 / 3.0_f32);
                    points_mm.push(egui::Pos2::new(rx * th.cos(), shoulder_y - rx * th.sin()));
                }

                let p_el = egui::Pos2::new(rx * th_left.cos(), shoulder_y - rx * th_left.sin());
                let in_l = egui::Pos2::new(-th_c.cos(), th_c.sin());
                let p_il = egui::Pos2::new(p_el.x + in_l.x * prof_encoche_mm, p_el.y + in_l.y * prof_encoche_mm);

                let p_er = egui::Pos2::new(rx * th_right.cos(), shoulder_y - rx * th_right.sin());
                let p_ir = egui::Pos2::new(p_er.x + in_l.x * prof_encoche_mm, p_er.y + in_l.y * prof_encoche_mm);

                points_mm.push(p_el);
                points_mm.push(p_il);
                points_mm.push(p_ir);
                points_mm.push(p_er);

                current_th = th_right;
            }

            for s in 1..=3 {
                let th = current_th + (0.0_f32 - current_th) * (s as f32 / 3.0_f32);
                points_mm.push(egui::Pos2::new(rx * th.cos(), shoulder_y - rx * th.sin()));
            }

            let n_flank = (nb_lisses / 4).max(1);
            let spacing_flank = h_rect / (n_flank as f32 + 1.0_f32);
            for k in 1..=n_flank {
                let y = shoulder_y + (k as f32) * spacing_flank;
                points_mm.push(egui::Pos2::new(rx, y - larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(rx - prof_encoche_mm, y - larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(rx - prof_encoche_mm, y + larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(rx, y + larg_encoche_mm / 2.0_f32));
            }
            points_mm.push(egui::Pos2::new(rx, bottom_y));

            let n_bot = (nb_lisses / 4).max(1);
            let spacing_bot = (2.0_f32 * rx) / (n_bot as f32 + 1.0_f32);
            for k in 1..=n_bot {
                let x = rx - (k as f32) * spacing_bot;
                points_mm.push(egui::Pos2::new(x + larg_encoche_mm / 2.0_f32, bottom_y));
                points_mm.push(egui::Pos2::new(x + larg_encoche_mm / 2.0_f32, bottom_y - prof_encoche_mm));
                points_mm.push(egui::Pos2::new(x - larg_encoche_mm / 2.0_f32, bottom_y - prof_encoche_mm));
                points_mm.push(egui::Pos2::new(x - larg_encoche_mm / 2.0_f32, bottom_y));
            }
            points_mm.push(egui::Pos2::new(-rx, bottom_y));

            for k in (1..=n_flank).rev() {
                let y = shoulder_y + (k as f32) * spacing_flank;
                points_mm.push(egui::Pos2::new(-rx, y + larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(-rx + prof_encoche_mm, y + larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(-rx + prof_encoche_mm, y - larg_encoche_mm / 2.0_f32));
                points_mm.push(egui::Pos2::new(-rx, y - larg_encoche_mm / 2.0_f32));
            }
            points_mm.push(egui::Pos2::new(-rx, shoulder_y));
        }
    }

    if crutch_actif && crutch_larg > 0.1_f32 && crutch_ep > 0.1_f32 && points_mm.len() >= 3 {
        let half_ep = crutch_ep / 2.0_f32;
        let y_top = crutch_y_rel - half_ep;
        let y_bot = crutch_y_rel + half_ep;

        let min_y = points_mm.iter().fold(f32::MAX, |m, p| m.min(p.y));
        let max_y = points_mm.iter().fold(f32::MIN, |m, p| m.max(p.y));

        if y_bot > min_y + 1.0_f32 && y_top < max_y - 1.0_f32 {
            let mut poly = points_mm;

            if let (Some(xr_top), Some(xr_bot)) = (
                trouver_x_bord(&poly, y_top, true),
                trouver_x_bord(&poly, y_bot, true),
            ) {
                let x_in = xr_top.min(xr_bot) - crutch_larg;
                if x_in > 5.0_f32 {
                    poly = inserer_encoche_laterale(
                        poly,
                        y_top,
                        y_bot,
                        true,
                        vec![
                            egui::Pos2::new(xr_top, y_top),
                            egui::Pos2::new(x_in, y_top),
                            egui::Pos2::new(x_in, y_bot),
                            egui::Pos2::new(xr_bot, y_bot),
                        ],
                    );
                }
            }

            if let (Some(xl_top), Some(xl_bot)) = (
                trouver_x_bord(&poly, y_top, false),
                trouver_x_bord(&poly, y_bot, false),
            ) {
                let x_in = xl_top.max(xl_bot) + crutch_larg;
                if x_in < -5.0_f32 {
                    poly = inserer_encoche_laterale(
                        poly,
                        y_top,
                        y_bot,
                        false,
                        vec![
                            egui::Pos2::new(xl_bot, y_bot),
                            egui::Pos2::new(x_in, y_bot),
                            egui::Pos2::new(x_in, y_top),
                            egui::Pos2::new(xl_top, y_top),
                        ],
                    );
                }
            }

            return poly;
        }
    }

    points_mm
}

fn trouver_x_bord(poly: &[egui::Pos2], y: f32, droite: bool) -> Option<f32> {
    let mut best_x = if droite { f32::MIN } else { f32::MAX };
    let mut found = false;
    let n = poly.len();
    for i in 0..n {
        let p1 = poly[i];
        let p2 = poly[(i + 1) % n];
        if (p1.y <= y && p2.y >= y) || (p2.y <= y && p1.y >= y) {
            let dy = p2.y - p1.y;
            let x = if dy.abs() < 1e-5 {
                if droite { p1.x.max(p2.x) } else { p1.x.min(p2.x) }
            } else {
                let t = (y - p1.y) / dy;
                p1.x + t * (p2.x - p1.x)
            };
            if droite {
                if x > 0.0_f32 && x > best_x {
                    best_x = x;
                    found = true;
                }
            } else if x < 0.0_f32 && x < best_x {
                best_x = x;
                found = true;
            }
        }
    }
    if found { Some(best_x) } else { None }
}

fn inserer_encoche_laterale(
    poly: Vec<egui::Pos2>,
    y_top: f32,
    y_bot: f32,
    droite: bool,
    encoche_pts: Vec<egui::Pos2>,
) -> Vec<egui::Pos2> {
    let n = poly.len();
    if n < 3 {
        return poly;
    }

    let mut cut_idx = None;
    for i in 0..n {
        let p1 = poly[i];
        let p2 = poly[(i + 1) % n];
        let y_mid = 0.5_f32 * (p1.y + p2.y);
        let x_mid = 0.5_f32 * (p1.x + p2.x);
        let in_band = y_mid >= y_top && y_mid <= y_bot;
        let on_side = if droite { x_mid > 0.0_f32 } else { x_mid < 0.0_f32 };
        if in_band && on_side {
            cut_idx = Some(i);
            break;
        }
    }

    let start_i = match cut_idx {
        Some(idx) => idx,
        None => {
            let y_center = 0.5_f32 * (y_top + y_bot);
            let mut best = 0;
            let mut best_d = f32::MAX;
            for (i, p) in poly.iter().enumerate() {
                if (droite && p.x > 0.0_f32) || (!droite && p.x < 0.0_f32) {
                    let d = (p.y - y_center).abs();
                    if d < best_d {
                        best_d = d;
                        best = i;
                    }
                }
            }
            best
        }
    };

    let mut out = Vec::with_capacity(n + 6);
    for k in 0..n {
        let idx = (start_i + 1 + k) % n;
        let p = poly[idx];
        let in_band = p.y >= y_top && p.y <= y_bot;
        let on_side = if droite { p.x > 0.0_f32 } else { p.x < 0.0_f32 };
        if !(in_band && on_side) {
            out.push(p);
        }
    }
    out.extend(encoche_pts);
    out
}

fn calculer_points_allegement(type_f: TypeForme, l_mm: f32, h_mm: f32, taille_trou: f32) -> Vec<egui::Pos2> {
    let mut points = Vec::new();
    let inner_l = taille_trou.clamp(2.0_f32, (l_mm - 10.0_f32).max(2.0_f32));
    let inner_h = taille_trou.clamp(2.0_f32, (h_mm - 10.0_f32).max(2.0_f32));

    match type_f {
        TypeForme::Ovale | TypeForme::Rond => {
            let rx = inner_l / 2.0_f32;
            let ry = inner_h / 2.0_f32;
            let steps = 48;
            for s in 0..steps {
                let th = (s as f32 / steps as f32) * std::f32::consts::TAU;
                points.push(egui::Pos2::new(rx * th.cos(), ry * th.sin()));
            }
        }
        TypeForme::Rectangle | TypeForme::Carre => {
            let hw = inner_l / 2.0_f32;
            let hh = inner_h / 2.0_f32;
            points.push(egui::Pos2::new(-hw, -hh));
            points.push(egui::Pos2::new(hw, -hh));
            points.push(egui::Pos2::new(hw, hh));
            points.push(egui::Pos2::new(-hw, hh));
        }
        TypeForme::CarreDemiCercle => {
            let rx = (inner_l / 2.0_f32).max(2.0_f32);
            let h_rect = (inner_h - rx).max(10.0_f32);
            let bottom_y = inner_h / 2.0_f32;
            let shoulder_y = bottom_y - h_rect;

            let steps = 24;
            for s in 0..=steps {
                let th = std::f32::consts::PI * (1.0_f32 - s as f32 / steps as f32);
                points.push(egui::Pos2::new(rx * th.cos(), shoulder_y - rx * th.sin()));
            }
            points.push(egui::Pos2::new(rx, bottom_y));
            points.push(egui::Pos2::new(-rx, bottom_y));
            points.push(egui::Pos2::new(-rx, shoulder_y));
        }
    }
    points
}

fn calculer_points_berceau(
    type_f: TypeForme,
    l_mm: f32,
    h_mm: f32,
    support_h_mm: f32,
    support_l_mm: f32,
    env_h: f32,
    dy: f32,
    encoche_milieu_actif: bool,
    encoche_milieu_largeur: f32,
    encoche_milieu_longueur: f32,
) -> Vec<egui::Pos2> {
    let mut points_mm = Vec::new();
    let env_clamped = env_h.clamp(0.0_f32, h_mm);
    let marge_bord = 15.0_f32;

    let (half_sup, base_y) = match type_f {
        TypeForme::Ovale | TypeForme::Rond => {
            let rx = (l_mm / 2.0_f32).max(1.0_f32);
            let ry = (h_mm / 2.0_f32).max(1.0_f32);
            let by = ry + dy + support_h_mm.max(5.0_f32);

            let y_seuil = ry - env_clamped;
            let sin_val = (y_seuil / ry).clamp(-1.0_f32, 1.0_f32);
            let theta_droite = sin_val.asin();
            let theta_gauche = std::f32::consts::PI - theta_droite;

            let x_bord = rx * theta_droite.cos().abs();
            let hs = (support_l_mm / 2.0_f32).max(x_bord + marge_bord);

            if env_clamped > 0.1_f32 {
                points_mm.push(egui::Pos2::new(-hs, y_seuil + dy));
            }
            let steps = 64;
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let theta = theta_gauche + t * (theta_droite - theta_gauche);
                let x = rx * theta.cos();
                let y = ry * theta.sin() + dy;
                points_mm.push(egui::Pos2::new(x, y));
            }
            if env_clamped > 0.1_f32 {
                points_mm.push(egui::Pos2::new(hs, y_seuil + dy));
            }
            (hs, by)
        }
        TypeForme::Rectangle | TypeForme::Carre => {
            let half_w = l_mm / 2.0_f32;
            let half_h = h_mm / 2.0_f32;
            let by = half_h + dy + support_h_mm.max(5.0_f32);
            let hs = (support_l_mm / 2.0_f32).max(half_w + marge_bord);
            let top_env_y = half_h - env_clamped + dy;

            if env_clamped > 0.1_f32 {
                points_mm.push(egui::Pos2::new(-hs, top_env_y));
                points_mm.push(egui::Pos2::new(-half_w, top_env_y));
            }
            points_mm.push(egui::Pos2::new(-half_w, half_h + dy));
            points_mm.push(egui::Pos2::new(half_w, half_h + dy));
            if env_clamped > 0.1_f32 {
                points_mm.push(egui::Pos2::new(half_w, top_env_y));
                points_mm.push(egui::Pos2::new(hs, top_env_y));
            }
            (hs, by)
        }
        TypeForme::CarreDemiCercle => {
            let rx = (l_mm / 2.0_f32).max(1.0_f32);
            let h_rect = (h_mm - rx).max(10.0_f32);
            let bottom_y = h_mm / 2.0_f32;
            let shoulder_y = bottom_y - h_rect;
            let by = bottom_y + dy + support_h_mm.max(5.0_f32);
            let hs = (support_l_mm / 2.0_f32).max(rx + marge_bord);

            if env_clamped <= h_rect {
                let top_env_y = bottom_y - env_clamped + dy;
                if env_clamped > 0.1_f32 {
                    points_mm.push(egui::Pos2::new(-hs, top_env_y));
                    points_mm.push(egui::Pos2::new(-rx, top_env_y));
                }
                points_mm.push(egui::Pos2::new(-rx, bottom_y + dy));
                points_mm.push(egui::Pos2::new(rx, bottom_y + dy));
                if env_clamped > 0.1_f32 {
                    points_mm.push(egui::Pos2::new(rx, top_env_y));
                    points_mm.push(egui::Pos2::new(hs, top_env_y));
                }
            } else {
                let h_in_dome = (env_clamped - h_rect).min(rx);
                let sin_val = (h_in_dome / rx).clamp(0.0_f32, 1.0_f32);
                let th_right = sin_val.asin();
                let th_left = std::f32::consts::PI - th_right;
                let y_cut = shoulder_y - h_in_dome + dy;

                points_mm.push(egui::Pos2::new(-hs, y_cut));

                let steps = 16;
                for s in 0..=steps {
                    let th = th_left + (std::f32::consts::PI - th_left) * (s as f32 / steps as f32);
                    points_mm.push(egui::Pos2::new(rx * th.cos(), shoulder_y - rx * th.sin() + dy));
                }
                points_mm.push(egui::Pos2::new(-rx, bottom_y + dy));
                points_mm.push(egui::Pos2::new(rx, bottom_y + dy));
                for s in 0..=steps {
                    let th = th_right * (s as f32 / steps as f32);
                    points_mm.push(egui::Pos2::new(rx * th.cos(), shoulder_y - rx * th.sin() + dy));
                }

                points_mm.push(egui::Pos2::new(hs, y_cut));
            }
            (hs, by)
        }
    };

    points_mm.push(egui::Pos2::new(half_sup, base_y));

    if encoche_milieu_actif && encoche_milieu_largeur > 0.5_f32 && encoche_milieu_longueur > 0.5_f32 {
        let hw = (encoche_milieu_largeur / 2.0_f32).min((half_sup - 2.0_f32).max(0.5_f32));
        let notch_top_y = base_y - encoche_milieu_longueur;
        points_mm.push(egui::Pos2::new(hw, base_y));
        points_mm.push(egui::Pos2::new(hw, notch_top_y));
        points_mm.push(egui::Pos2::new(-hw, notch_top_y));
        points_mm.push(egui::Pos2::new(-hw, base_y));
    }

    points_mm.push(egui::Pos2::new(-half_sup, base_y));

    points_mm
}

impl eframe::App for CoupleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.traiter_resultats_async(ctx);

        if self.meme_echelle_blueprint {
            self.plan_image_echelle = self.profil_image_echelle;
        }
        if self.berceau_auto_planche {
            self.synchroniser_berceaux_planche();
        }

        let mut plaque_changed = false;
        let mut sync_from_plaque = false;

        egui::SidePanel::left("panneau_gauche").default_width(430.0_f32).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.tr("Langue :", "Language:"));
                    ui.selectable_value(&mut self.langue, Langue::Francais, "Français");
                    ui.selectable_value(&mut self.langue, Langue::Anglais, "English");
                });
                ui.separator();

                ui.heading(self.tr("✈️ Concepteur de Couples RC (4m)", "✈️ RC Bulkhead Designer (4m)"));
                ui.separator();

                ui.horizontal(|ui| {
                    if ui.button(self.tr("💾 Sauvegarder Projet", "💾 Save Project")).clicked() {
                        self.lancer_sauvegarde_projet();
                    }
                    if ui.button(self.tr("📂 Charger Projet", "📂 Load Project")).clicked() {
                        self.lancer_chargement_projet();
                    }
                });
                if !self.message_statut.is_empty() {
                    ui.colored_label(egui::Color32::LIGHT_GREEN, &self.message_statut);
                }
                ui.separator();

                ui.horizontal(|ui| {
                    ui.label(self.tr("Nombre total de couples :", "Total number of bulkheads:"));
                    let mut nb = self.nb_couples;
                    if ui.add(egui::Slider::new(&mut nb, 2..=25)).changed() {
                        self.redimensionner_nb_couples(nb);
                    }
                });
                ui.separator();

                if ui.button(self.tr("🪄 Interpoler automatiquement (Nez ➔ Queue)", "🪄 Auto-interpolate (Nose ➔ Tail)")).clicked() && self.nb_couples > 2 {
                    let l_s = self.largeurs[0];
                    let l_e = *self.largeurs.last().unwrap();
                    let h_s = self.hauteurs[0];
                    let h_e = *self.hauteurs.last().unwrap();
                    let s_s = self.supports_largeurs[0];
                    let s_e = *self.supports_largeurs.last().unwrap();
                    let e_s = self.berceau_env_hauteurs[0];
                    let e_e = *self.berceau_env_hauteurs.last().unwrap();
                    let n_f = (self.nb_couples - 1) as f32;
                    for i in 1..(self.nb_couples - 1) {
                        let t = (i as f32) / n_f;
                        self.largeurs[i] = (l_s + (l_e - l_s) * t).max(10.0_f32);
                        self.hauteurs[i] = (h_s + (h_e - h_s) * t).max(10.0_f32);
                        self.supports_largeurs[i] = (s_s + (s_e - s_s) * t).max(20.0_f32);
                        self.berceau_env_hauteurs[i] = (e_s + (e_e - e_s) * t).clamp(0.0_f32, self.hauteurs[i]);
                    }
                }

                ui.separator();
                ui.label(self.tr("Sélectionner le couple actif :", "Select active bulkhead:"));
                ui.horizontal_wrapped(|ui| {
                    for i in 0..self.nb_couples {
                        if ui.add(egui::SelectableLabel::new(self.couple_actif == i, format!("C{}", i + 1))).clicked() {
                            self.couple_actif = i;
                        }
                    }
                });
                ui.separator();

                ui.collapsing(
                    self.tr("📋 Tableau global (X, L, H, Dy Profil, Dy Plan)", "📋 Global Table (X, W, H, Dy Side, Dy Top)"),
                    |ui| {
                        let label_w = self.tr("L:", "W:");
                        let label_dyp = self.tr("DyP:", "DyS:");
                        let label_dyd = self.tr("DyD:", "DyT:");
                        for i in 0..self.nb_couples {
                            ui.push_id(i, |ui| {
                                ui.horizontal(|ui| {
                                    let active = self.couple_actif == i;
                                    if ui.selectable_label(active, format!("C{}", i + 1)).clicked() {
                                        self.couple_actif = i;
                                    }
                                    ui.label("X:");
                                    ui.add(egui::DragValue::new(&mut self.positions_x[i]).speed(5.0).suffix("mm"));
                                    ui.label(label_w);
                                    ui.add(egui::DragValue::new(&mut self.largeurs[i]).speed(1.0).suffix("mm"));
                                    ui.label("H:");
                                    ui.add(egui::DragValue::new(&mut self.hauteurs[i]).speed(1.0).suffix("mm"));
                                    ui.label(label_dyp);
                                    ui.add(egui::DragValue::new(&mut self.decalage_y_profil[i]).speed(0.5).suffix("mm"));
                                    ui.label(label_dyd);
                                    ui.add(egui::DragValue::new(&mut self.decalage_y_plan[i]).speed(0.5).suffix("mm"));
                                });
                            });
                        }
                    },
                );

                ui.separator();
                let label_nb_lisses = self.tr("Nombre d'encoches", "Number of notches");
                let label_larg_enc = self.tr("Largeur encoche (mm)", "Notch width (mm)");
                let label_prof_enc = self.tr("Profondeur encoche (mm)", "Notch depth (mm)");
                ui.add(egui::Slider::new(&mut self.nb_lisses, 4..=20).text(label_nb_lisses));
                ui.add(egui::Slider::new(&mut self.largeur_encoche, 1.0_f32..=30.0_f32).text(label_larg_enc));
                ui.add(egui::Slider::new(&mut self.profondeur_encoche, 1.0_f32..=30.0_f32).text(label_prof_enc));
                ui.separator();

                // --- SECTION : PLAQUE AVEC COUPLES DE DÉCOUPES ALIGNÉES ---
                ui.heading(self.tr(
                    "📐 Plaque avec couples de découpes alignées",
                    "📐 Plate with aligned cutout pairs",
                ));
                let lbl_plaque = self.tr(
                    "Afficher et préparer la plaque DXF",
                    "Show and prepare DXF plate",
                );
                if ui.checkbox(&mut self.plaque_active, lbl_plaque).changed() && self.plaque_active {
                    self.fenetre_plaque_ouverte = true;
                }
                if self.plaque_active {
                    if ui
                        .button(self.tr(
                            "🪟 Ouvrir la fenêtre aperçu plaque",
                            "🪟 Open plate preview window",
                        ))
                        .clicked()
                    {
                        self.fenetre_plaque_ouverte = true;
                    }

                    let lbl_sync = self.tr(
                        "🔗 Synchroniser plaque avec les couples & encoches",
                        "🔗 Sync plate with bulkheads & notches",
                    );
                    if ui
                        .checkbox(&mut self.sync_plaque_couples, lbl_sync)
                        .changed()
                        && self.sync_plaque_couples
                    {
                        self.synchroniser_plaque_depuis_couples();
                    }

                    Self::champ_texte_plaque(
                        ui,
                        self.tr("Longueur plaque (X, mm) :", "Plate length (X, mm):"),
                        &mut self.s_longueur_plaque,
                        &mut plaque_changed,
                    );
                    Self::champ_texte_plaque(
                        ui,
                        self.tr("Largeur plaque (Y, mm) :", "Plate width (Y, mm):"),
                        &mut self.s_largeur_plaque,
                        &mut plaque_changed,
                    );

                    let mut c_larg_dec = false;
                    Self::champ_texte_plaque(
                        ui,
                        self.tr(
                            "Largeur découpe (mm) [⟷ Encoche] :",
                            "Cutout width (mm) [⟷ Notch]:",
                        ),
                        &mut self.s_largeur_decoupe,
                        &mut c_larg_dec,
                    );

                    let mut c_haut_dec = false;
                    Self::champ_texte_plaque(
                        ui,
                        self.tr(
                            "Hauteur découpe (mm) [⟷ Long. encoche] :",
                            "Cutout height (mm) [⟷ Notch len]:",
                        ),
                        &mut self.s_hauteur_decoupe,
                        &mut c_haut_dec,
                    );

                    Self::champ_texte_plaque(
                        ui,
                        self.tr("Espacement X (mm) :", "Spacing X (mm):"),
                        &mut self.s_espacement_x,
                        &mut plaque_changed,
                    );

                    Self::champ_texte_plaque(
                        ui,
                        self.tr("Espacement Y (mm) :", "Spacing Y (mm):"),
                        &mut self.s_espacement_y,
                        &mut plaque_changed,
                    );

                    let mut c_nb_couples = false;
                    Self::champ_texte_plaque(
                        ui,
                        self.tr(
                            "Nombre de couples [⟷ Nb total] :",
                            "Number of pairs [⟷ Total]:",
                        ),
                        &mut self.s_nb_couples_plaque,
                        &mut c_nb_couples,
                    );

                    let mut c_ecart_couples = false;
                    Self::champ_texte_plaque(
                        ui,
                        self.tr(
                            "Écart entre couples (mm) [⟷ Pos. X] :",
                            "Gap between pairs (mm) [⟷ Pos. X]:",
                        ),
                        &mut self.s_ecart_couples_plaque,
                        &mut c_ecart_couples,
                    );

                    if c_larg_dec || c_haut_dec || c_nb_couples || c_ecart_couples {
                        plaque_changed = true;
                        sync_from_plaque = true;
                    }

                    ui.label(format!(
                        "{} : {} mm min.",
                        self.tr("Bords latéraux pleins", "Solid side margins"),
                        MARGE_LATERALE_MM
                    ));
                    let lbl_hb = self.tr(
                        "Couples haut/bas alignés en X",
                        "Top/bottom pairs aligned in X",
                    );
                    if ui
                        .radio_value(&mut self.disposition_plaque, DispositionPlaque::HautBas, lbl_hb)
                        .clicked()
                    {
                        plaque_changed = true;
                    }
                    let lbl_gd = self.tr(
                        "Couples gauche/droite alignés en Y",
                        "Left/right pairs aligned in Y",
                    );
                    if ui
                        .radio_value(
                            &mut self.disposition_plaque,
                            DispositionPlaque::GaucheDroite,
                            lbl_gd,
                        )
                        .clicked()
                    {
                        plaque_changed = true;
                    }

                    let lbl_verif = self.tr(
                        "J'ai vérifié l'aperçu de la plaque",
                        "I verified the plate preview",
                    );
                    if ui
                        .checkbox(&mut self.valide_apercu_plaque, lbl_verif)
                        .changed()
                        && !matches!(self.etat_plaque, MessageEtatPlaque::Erreur(_))
                    {
                        self.etat_plaque = if self.valide_apercu_plaque {
                            MessageEtatPlaque::Info(
                                self.tr(
                                    "Aperçu validé — export DXF prêt.",
                                    "Preview verified — DXF export ready.",
                                )
                                .to_string(),
                            )
                        } else {
                            MessageEtatPlaque::Avertissement(
                                self.tr(
                                    "Cochez 'J'ai vérifié l'aperçu de la plaque' pour activer l'export.",
                                    "Check 'I verified the plate preview' to enable export.",
                                )
                                .to_string(),
                            )
                        };
                    }

                    if ui
                        .add_enabled(
                            self.valide_apercu_plaque,
                            egui::Button::new(self.tr(
                                "📁 Exporter Plaque en DXF...",
                                "📁 Export Plate to DXF...",
                            )),
                        )
                        .clicked()
                    {
                        self.exporter_plaque_dxf();
                    }

                    let (msg_p, col_p) = match &self.etat_plaque {
                        MessageEtatPlaque::Info(m) => (m.as_str(), Color32::from_rgb(66, 153, 225)),
                        MessageEtatPlaque::Succes(m) => (m.as_str(), Color32::from_rgb(72, 187, 120)),
                        MessageEtatPlaque::Avertissement(m) => (m.as_str(), Color32::from_rgb(236, 201, 75)),
                        MessageEtatPlaque::Erreur(m) => (m.as_str(), Color32::from_rgb(245, 101, 101)),
                    };
                    ui.colored_label(col_p, msg_p);
                }
                ui.separator();

                ui.heading(self.tr("🪵 Faux-châssis (Crutch)", "🪵 Crutch Frame"));
                let label_crutch_actif = self.tr(
                    "Activer le faux-châssis (encoches latérales)",
                    "Enable crutch frame (side notches)"
                );
                ui.checkbox(&mut self.crutch_actif, label_crutch_actif);
                if self.crutch_actif {
                    let label_crutch_y = self.tr("Position verticale Y (mm)", "Vertical position Y (mm)");
                    let label_crutch_l = self.tr("Largeur baguette Crutch (mm)", "Crutch strip width (mm)");
                    let label_crutch_ep = self.tr("Épaisseur Crutch (mm)", "Crutch thickness (mm)");
                    let label_ep_bois = self.tr("Épaisseur couples (encoches DXF)", "Bulkhead thickness (DXF notches)");
                    ui.add(egui::Slider::new(&mut self.crutch_y, -400.0_f32..=400.0_f32).text(label_crutch_y));
                    ui.add(egui::Slider::new(&mut self.crutch_largeur, 3.0_f32..=50.0_f32).text(label_crutch_l));
                    ui.add(egui::Slider::new(&mut self.crutch_epaisseur, 2.0_f32..=30.0_f32).text(label_crutch_ep));
                    ui.add(egui::Slider::new(&mut self.epaisseur_bois_couple, 1.5_f32..=15.0_f32).text(label_ep_bois));
                }
                ui.separator();

                ui.heading(self.tr("📏 Planche de travail (Vues 1 & 2D)", "📏 Workbench Board (Views 1 & 2D)"));
                let label_aff_planche = self.tr("Afficher la planche de travail", "Show workbench board");
                ui.checkbox(&mut self.planche_travail_active, label_aff_planche);
                if self.planche_travail_active {
                    let label_y_planche = self.tr("Position Y planche (mm)", "Board Y position (mm)");
                    let label_ep_planche = self.tr("Épaisseur planche (mm)", "Board thickness (mm)");
                    ui.add(
                        egui::Slider::new(&mut self.planche_travail_y, -600.0_f32..=800.0_f32)
                            .text(label_y_planche),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.planche_travail_epaisseur, 2.0_f32..=60.0_f32)
                            .text(label_ep_planche),
                    );
                }
                let btn_auto_planche_txt = if self.berceau_auto_planche {
                    self.tr("🧲 Berceaux auto sur planche : ACTIVÉ", "🧲 Auto cradles on board: ON")
                } else {
                    self.tr("🧲 Berceaux auto sur planche : DÉSACTIVÉ", "🧲 Auto cradles on board: OFF")
                };
                if ui.button(btn_auto_planche_txt).clicked() {
                    self.berceau_auto_planche = !self.berceau_auto_planche;
                    if self.berceau_auto_planche {
                        self.synchroniser_berceaux_planche();
                    }
                }
                ui.separator();

                ui.heading(self.tr("✂️ Encoche au milieu du berceau", "✂️ Center Cradle Notch"));
                let label_enc_mil_actif = self.tr(
                    "Activer l'encoche au milieu du berceau",
                    "Enable notch in middle of cradle"
                );
                ui.checkbox(&mut self.encoche_milieu_actif, label_enc_mil_actif);
                if self.encoche_milieu_actif {
                    let label_enc_mil_l = self.tr("Largeur encoche milieu (mm)", "Center notch width (mm)");
                    let label_enc_mil_p = self.tr("Longueur encoche milieu (mm)", "Center notch length (mm)");
                    ui.add(egui::Slider::new(&mut self.encoche_milieu_largeur, 2.0_f32..=150.0_f32).text(label_enc_mil_l));
                    ui.add(egui::Slider::new(&mut self.encoche_milieu_longueur, 2.0_f32..=150.0_f32).text(label_enc_mil_p));
                }
                ui.separator();

                ui.heading(self.tr("📐 Mesure en mm (Vues 1, 2 & 3)", "📐 Measure in mm (Views 1, 2 & 3)"));
                let txt_mesure = if self.mesure_active {
                    self.tr("⏹️ Arrêter mesure", "⏹️ Stop measuring")
                } else {
                    self.tr("📐 Mesurer (2 clics)", "📐 Measure (2 clicks)")
                };
                ui.horizontal(|ui| {
                    if ui.button(txt_mesure).clicked() {
                        self.mesure_active = !self.mesure_active;
                        if self.mesure_active {
                            self.calib_profil_actif = false;
                            self.calib_plan_actif = false;
                            self.calib_profil_p1 = None;
                            self.calib_plan_p1 = None;
                            self.mesure_p1 = None;
                            self.mesure_p2 = None;
                            self.mesure_dist_mm = None;
                            self.mesure_vue = None;
                        }
                    }
                    if ui.button(self.tr("🗑️ Effacer", "🗑️ Clear")).clicked() {
                        self.mesure_p1 = None;
                        self.mesure_p2 = None;
                        self.mesure_dist_mm = None;
                        self.mesure_vue = None;
                    }
                });
                if let Some(d_mm) = self.mesure_dist_mm {
                    let vue_txt = match self.mesure_vue {
                        Some(1) => self.tr("Vue 1", "View 1"),
                        Some(2) => self.tr("Vue 2", "View 2"),
                        Some(3) => self.tr("Vue 3", "View 3"),
                        _ => "",
                    };
                    ui.colored_label(egui::Color32::CYAN, format!("{:.1} mm ({})", d_mm, vue_txt));
                } else if self.mesure_active {
                    ui.colored_label(
                        egui::Color32::CYAN,
                        self.tr("Cliquez 2 points sur Vue 1, 2 ou 3...", "Click 2 points on View 1, 2 or 3..."),
                    );
                }
                ui.separator();

                ui.heading(self.tr("🖼️ Blueprints Avion (4000mm)", "🖼️ Aircraft Blueprints (4000mm)"));
                if ui.button(self.tr("📁 Charger Blueprint PROFIL (Hauteur)", "📁 Load SIDE Blueprint (Height)")).clicked() {
                    self.lancer_chargement_image(false);
                }
                if self.profil_image_texture.is_some() {
                    let label_op_p = self.tr("Opacité Profil", "Side Opacity");
                    let label_ec_p = self.tr("Échelle Profil", "Side Scale");
                    let label_depl_p = self.tr("🖐️ Déplacer image Profil (clic gauche)", "🖐️ Move Side image (left drag)");
                    let label_ox_p = self.tr("Offset X Profil (mm)", "Side X Offset (mm)");
                    let label_oy_p = self.tr("Offset Y Profil (mm)", "Side Y Offset (mm)");
                    ui.add(egui::Slider::new(&mut self.profil_opacite_image, 0.0_f32..=1.0_f32).text(label_op_p));
                    ui.add(egui::Slider::new(&mut self.profil_image_echelle, 0.01_f32..=5.0_f32).text(label_ec_p));
                    ui.checkbox(&mut self.mode_deplacement_profil, label_depl_p);
                    ui.add(egui::Slider::new(&mut self.profil_image_offset.x, -5000.0_f32..=5000.0_f32).text(label_ox_p));
                    ui.add(egui::Slider::new(&mut self.profil_image_offset.y, -2000.0_f32..=2000.0_f32).text(label_oy_p));

                    ui.horizontal(|ui| {
                        ui.label(self.tr("Longueur réelle (mm) :", "Known length (mm):"));
                        ui.add(egui::DragValue::new(&mut self.calib_profil_mm).speed(10.0).range(1.0_f32..=50000.0_f32));
                    });
                    let txt_calib_p = if self.calib_profil_actif {
                        self.tr("⏹️ Annuler calibration Profil", "⏹️ Cancel Side calibration")
                    } else {
                        self.tr("📏 Calibrer Profil (2 clics)", "📏 Calibrate Side (2 clicks)")
                    };
                    if ui.button(txt_calib_p).clicked() {
                        self.calib_profil_actif = !self.calib_profil_actif;
                        self.calib_profil_p1 = None;
                        if self.calib_profil_actif {
                            self.calib_plan_actif = false;
                            self.calib_plan_p1 = None;
                            self.mesure_active = false;
                            self.message_statut = self.tr(
                                "📏 Cliquez 2 points sur l'image Profil...",
                                "📏 Click 2 points on Side image..."
                            ).to_string();
                        }
                    }

                    if ui.button(self.tr("❌ Retirer image Profil", "❌ Remove Side image")).clicked() {
                        self.profil_image_texture = None;
                        self.profil_image_path = None;
                        self.mode_deplacement_profil = false;
                        self.calib_profil_actif = false;
                        self.calib_profil_p1 = None;
                    }
                }

                ui.add_space(5.0_f32);

                if ui.button(self.tr("📁 Charger Blueprint DESSUS (Largeur)", "📁 Load TOP Blueprint (Width)")).clicked() {
                    self.lancer_chargement_image(true);
                }
                if self.plan_image_texture.is_some() {
                    let label_meme_echelle = self.tr("🔗 Même échelle que Profil", "🔗 Same scale as Side");
                    let label_op_d = self.tr("Opacité Plan Dessus", "Top View Opacity");
                    let label_ec_d = self.tr("Échelle Plan Dessus", "Top View Scale");
                    let label_depl_d = self.tr("🖐️ Déplacer image Plan (clic gauche)", "🖐️ Move Top image (left drag)");
                    let label_ox_d = self.tr("Offset X Plan (mm)", "Top X Offset (mm)");
                    let label_oy_d = self.tr("Offset Y Plan (mm)", "Top Y Offset (mm)");
                    ui.checkbox(&mut self.meme_echelle_blueprint, label_meme_echelle);
                    ui.add(egui::Slider::new(&mut self.plan_opacite_image, 0.0_f32..=1.0_f32).text(label_op_d));
                    if !self.meme_echelle_blueprint {
                        ui.add(egui::Slider::new(&mut self.plan_image_echelle, 0.01_f32..=5.0_f32).text(label_ec_d));
                    }
                    ui.checkbox(&mut self.mode_deplacement_plan, label_depl_d);
                    ui.add(egui::Slider::new(&mut self.plan_image_offset.x, -5000.0_f32..=5000.0_f32).text(label_ox_d));
                    ui.add(egui::Slider::new(&mut self.plan_image_offset.y, -2000.0_f32..=2000.0_f32).text(label_oy_d));

                    ui.horizontal(|ui| {
                        ui.label(self.tr("Longueur réelle (mm) :", "Known length (mm):"));
                        ui.add(egui::DragValue::new(&mut self.calib_plan_mm).speed(10.0).range(1.0_f32..=50000.0_f32));
                    });
                    let txt_calib_d = if self.calib_plan_actif {
                        self.tr("⏹️ Annuler calibration Dessus", "⏹️ Cancel Top calibration")
                    } else {
                        self.tr("📏 Calibrer Dessus (2 clics)", "📏 Calibrate Top (2 clicks)")
                    };
                    if ui.button(txt_calib_d).clicked() {
                        self.calib_plan_actif = !self.calib_plan_actif;
                        self.calib_plan_p1 = None;
                        if self.calib_plan_actif {
                            self.calib_profil_actif = false;
                            self.calib_profil_p1 = None;
                            self.meme_echelle_blueprint = false;
                            self.mesure_active = false;
                            self.message_statut = self.tr(
                                "📏 Cliquez 2 points sur l'image Dessus...",
                                "📏 Click 2 points on Top image..."
                            ).to_string();
                        }
                    }

                    if ui.button(self.tr("❌ Retirer image Plan", "❌ Remove Top image")).clicked() {
                        self.plan_image_texture = None;
                        self.plan_image_path = None;
                        self.mode_deplacement_plan = false;
                        self.calib_plan_actif = false;
                        self.calib_plan_p1 = None;
                    }
                }

                ui.separator();
                ui.heading(self.tr("🧭 Navigation & Zoom Vues", "🧭 View Navigation & Zoom"));
                let label_zoom_vues = self.tr("Zoom vues Profil/Plan", "Side/Top view zoom");
                let label_scroll_vues = self.tr("Défilement Gauche ↔ Droite", "Scroll Left ↔ Right");
                ui.add(egui::Slider::new(&mut self.profil_zoom, 0.05_f32..=5.0_f32).text(label_zoom_vues));
                ui.add(egui::Slider::new(&mut self.profil_pan.x, -3000.0_f32..=1000.0_f32).text(label_scroll_vues));

                ui.horizontal(|ui| {
                    if ui.button(self.tr("⬅️ Gauche (-150)", "⬅️ Left (-150)")).clicked() { self.profil_pan.x += 150.0_f32; }
                    if ui.button(self.tr("🎯 Centrer tout", "🎯 Center all")).clicked() {
                        self.profil_pan = egui::Vec2::ZERO;
                        self.pan_2d = egui::Vec2::ZERO;
                        self.zoom_2d_mult = 1.0_f32;
                    }
                    if ui.button(self.tr("Droite (+150) ➡️", "Right (+150) ➡️")).clicked() { self.profil_pan.x -= 150.0_f32; }
                });

                ui.separator();
                ui.heading(format!(
                    "{} C{} — {}",
                    self.tr("Couple", "Bulkhead"),
                    self.couple_actif + 1,
                    self.tr("Édition détaillée", "Detailed Editing")
                ));

                ui.horizontal_wrapped(|ui| {
                    for f in [
                        TypeForme::Ovale,
                        TypeForme::Rectangle,
                        TypeForme::Carre,
                        TypeForme::Rond,
                        TypeForme::CarreDemiCercle,
                    ] {
                        ui.selectable_value(&mut self.types_formes[self.couple_actif], f, f.label(self.langue));
                    }
                });

                let f_actuelle = self.types_formes[self.couple_actif];
                if f_actuelle == TypeForme::Carre || f_actuelle == TypeForme::Rond {
                    self.hauteurs[self.couple_actif] = self.largeurs[self.couple_actif];
                    self.supports_largeurs[self.couple_actif] = self.largeurs[self.couple_actif] + 30.0_f32;
                }

                let label_pos_x = self.tr("Position X (mm)", "X Position (mm)");
                let label_larg_dim = self.tr("Largeur / Diamètre", "Width / Diameter");
                let label_haut_dim = self.tr("Hauteur", "Height");
                ui.add(egui::Slider::new(&mut self.positions_x[self.couple_actif], 0.0_f32..=4000.0_f32).text(label_pos_x));
                let dim = ui.add(egui::Slider::new(&mut self.largeurs[self.couple_actif], 10.0_f32..=800.0_f32).text(label_larg_dim));
                if dim.changed() && (f_actuelle == TypeForme::Carre || f_actuelle == TypeForme::Rond) {
                    self.hauteurs[self.couple_actif] = self.largeurs[self.couple_actif];
                }
                if f_actuelle != TypeForme::Carre && f_actuelle != TypeForme::Rond {
                    ui.add(egui::Slider::new(&mut self.hauteurs[self.couple_actif], 10.0_f32..=800.0_f32).text(label_haut_dim));
                }

                let h_max_couple = self.hauteurs[self.couple_actif];
                if self.berceau_env_hauteurs[self.couple_actif] > h_max_couple {
                    self.berceau_env_hauteurs[self.couple_actif] = h_max_couple;
                }

                ui.separator();
                ui.heading(self.tr("📏 Réglages Berceau & Positions", "📏 Cradle & Position Settings"));
                let btn_berceau_txt = if self.berceau_actif {
                    self.tr("🟢 Berceau & Position : ACTIVÉ (Cliquer pour désactiver)", "🟢 Cradle & Position: ON (Click to disable)")
                } else {
                    self.tr("⚪ Berceau & Position : DÉSACTIVÉ (Cliquer pour activer)", "⚪ Cradle & Position: OFF (Click to enable)")
                };
                if ui.button(btn_berceau_txt).clicked() {
                    self.berceau_actif = !self.berceau_actif;
                    if !self.berceau_actif {
                        self.berceau_auto_planche = false;
                    }
                }
                if self.berceau_actif {
                    let label_sup_h = self.tr("Hauteur berceau (mm)", "Cradle height (mm)");
                    let label_sup_l = self.tr("Largeur berceau (mm)", "Cradle width (mm)");
                    let label_env_h = self.tr("Hauteur d'enveloppement (mm)", "Wrap height (mm)");
                    ui.add_enabled(
                        !self.berceau_auto_planche,
                        egui::Slider::new(&mut self.supports_h[self.couple_actif], 5.0_f32..=500.0_f32).text(label_sup_h),
                    );
                    ui.add(egui::Slider::new(&mut self.supports_largeurs[self.couple_actif], 20.0_f32..=1000.0_f32).text(label_sup_l));
                    ui.add(egui::Slider::new(&mut self.berceau_env_hauteurs[self.couple_actif], 0.0_f32..=h_max_couple).text(label_env_h));

                    ui.horizontal(|ui| {
                        if ui.button(self.tr("📌 Poser C (Vue 2D)", "📌 Snap C (2D View)")).clicked() {
                            self.aligner_berceaux_sur_planche(false);
                        }
                        if ui.button(self.tr("📌 Poser TOUS (Vue 2D)", "📌 Snap ALL (2D View)")).clicked() {
                            self.aligner_berceaux_sur_planche(true);
                        }
                    });
                }
                let label_dy_p = self.tr("Décalage vertical (Vue Profil)", "Vertical offset (Side View)");
                let label_dy_d = self.tr("Décalage vertical (Vue Dessus)", "Vertical offset (Top View)");
                ui.add(egui::Slider::new(&mut self.decalage_y_profil[self.couple_actif], -200.0_f32..=200.0_f32).text(label_dy_p));
                ui.add(egui::Slider::new(&mut self.decalage_y_plan[self.couple_actif], -200.0_f32..=200.0_f32).text(label_dy_d));

                ui.separator();
                ui.heading(self.tr("🕳️ Allègement intérieur", "🕳️ Weight Reduction Cutout"));
                let label_allegement = format!(
                    "{} C{}",
                    self.tr("Activer allègement pour", "Enable cutout for"),
                    self.couple_actif + 1
                );
                ui.checkbox(&mut self.legere_active[self.couple_actif], label_allegement);
                if self.legere_active[self.couple_actif] {
                    let label_trou = self.tr("Taille du trou (mm)", "Cutout size (mm)");
                    ui.add(egui::Slider::new(&mut self.legere_taille[self.couple_actif], 2.0_f32..=300.0_f32).text(label_trou));
                }

                ui.separator();
                ui.heading(self.tr("📤 Exports DXF (avec repérage gravé)", "📤 DXF Exports (with engraved labels)"));

                ui.horizontal_wrapped(|ui| {
                    if ui.button(format!("📁 DXF {} C{}", self.tr("Couple", "Bulkhead"), self.couple_actif + 1)).clicked() {
                        let l = self.largeurs[self.couple_actif];
                        let h = self.hauteurs[self.couple_actif];
                        let h_txt = (l.min(h) * 0.10_f32).clamp(4.0_f32, 16.0_f32);
                        let label = format!("C{} (X={}mm)", self.couple_actif + 1, self.positions_x[self.couple_actif] as i32);

                        let pts_c = calculer_points_couple(
                            f_actuelle, l, h, self.nb_lisses,
                            self.largeur_encoche, self.profondeur_encoche,
                            self.crutch_actif, self.crutch_y - self.decalage_y_profil[self.couple_actif],
                            self.crutch_largeur, self.crutch_epaisseur,
                        );
                        let mut contours = vec![pts_c];
                        if self.legere_active[self.couple_actif] {
                            let pts_all = calculer_points_allegement(f_actuelle, l, h, self.legere_taille[self.couple_actif]);
                            if !pts_all.is_empty() { contours.push(pts_all); }
                        }

                        let dxf_str = format_dxf_contours_mm(
                            &contours, &label,
                            egui::Pos2::new(0.0_f32, -h * 0.35_f32), h_txt,
                        );
                        let nom_defaut = format!("couple_C{}.dxf", self.couple_actif + 1);
                        let titre = self.tr("Enregistrer le couple DXF", "Save bulkhead DXF").to_string();
                        let lbl_ok = self.tr("✅ Exporté", "✅ Exported").to_string();
                        let lbl_err = self.tr("❌ Erreur export", "❌ Export error").to_string();
                        let q = self.resultats_async.clone();

                        spawn_task(async move {
                            match enregistrer_octets_fichier(&titre, &nom_defaut, "DXF", &["dxf"], dxf_str.into_bytes()).await {
                                Ok(Some(nom)) => {
                                    if let Ok(mut queue) = q.lock() {
                                        queue.push_back(AsyncResult::Status(format!("{lbl_ok} : {nom}")));
                                    }
                                }
                                Ok(None) => {}
                                Err(e) => {
                                    if let Ok(mut queue) = q.lock() {
                                        queue.push_back(AsyncResult::Status(format!("{lbl_err} : {e}")));
                                    }
                                }
                            }
                        });
                    }

                    if self.berceau_actif
                        && self.supports_h[self.couple_actif] > 0.0_f32
                        && ui.button(format!("📁 DXF {} C{}", self.tr("Berceau", "Cradle"), self.couple_actif + 1)).clicked()
                    {
                        let dy = self.decalage_y_profil[self.couple_actif];
                        let h = self.hauteurs[self.couple_actif];
                        let sup_h = self.supports_h[self.couple_actif];
                        let pts_s = calculer_points_berceau(
                            f_actuelle, self.largeurs[self.couple_actif], h, sup_h,
                            self.supports_largeurs[self.couple_actif], self.berceau_env_hauteurs[self.couple_actif],
                            dy, self.encoche_milieu_actif, self.encoche_milieu_largeur, self.encoche_milieu_longueur,
                        );
                        let base_y = (h / 2.0_f32) + dy + sup_h.max(5.0_f32);
                        let h_txt = (sup_h * 0.35_f32).clamp(4.0_f32, 14.0_f32);
                        let label = format!(
                            "{} C{} (X={}mm)",
                            self.tr("BERCEAU", "CRADLE"),
                            self.couple_actif + 1,
                            self.positions_x[self.couple_actif] as i32
                        );
                        let contours = vec![pts_s];
                        let dxf_str = format_dxf_contours_mm(
                            &contours, &label,
                            egui::Pos2::new(0.0_f32, base_y - sup_h * 0.5_f32), h_txt,
                        );
                        let nom_defaut = format!("berceau_support_C{}.dxf", self.couple_actif + 1);
                        let titre = self.tr("Enregistrer le berceau DXF", "Save cradle DXF").to_string();
                        let lbl_ok = self.tr("✅ Exporté", "✅ Exported").to_string();
                        let lbl_err = self.tr("❌ Erreur export", "❌ Export error").to_string();
                        let q = self.resultats_async.clone();

                        spawn_task(async move {
                            match enregistrer_octets_fichier(&titre, &nom_defaut, "DXF", &["dxf"], dxf_str.into_bytes()).await {
                                Ok(Some(nom)) => {
                                    if let Ok(mut queue) = q.lock() {
                                        queue.push_back(AsyncResult::Status(format!("{lbl_ok} : {nom}")));
                                    }
                                }
                                Ok(None) => {}
                                Err(e) => {
                                    if let Ok(mut queue) = q.lock() {
                                        queue.push_back(AsyncResult::Status(format!("{lbl_err} : {e}")));
                                    }
                                }
                            }
                        });
                    }
                });

                ui.add_space(4.0_f32);

                if ui.button(self.tr("📦 Exporter TOUS les couples dans 1 DXF", "📦 Export ALL bulkheads to 1 DXF")).clicked() {
                    let dxf_str = self.generer_dxf_tous_les_couples();
                    let titre = self.tr("Exporter tous les couples DXF", "Export all bulkheads DXF").to_string();
                    let lbl_ok = format!("{} {}", self.nb_couples, self.tr("couples exportés", "bulkheads exported"));
                    let lbl_err = self.tr("❌ Erreur", "❌ Error").to_string();
                    let q = self.resultats_async.clone();

                    spawn_task(async move {
                        match enregistrer_octets_fichier(&titre, "tous_les_couples.dxf", "DXF", &["dxf"], dxf_str.into_bytes()).await {
                            Ok(Some(_)) => {
                                if let Ok(mut queue) = q.lock() {
                                    queue.push_back(AsyncResult::Status(lbl_ok));
                                }
                            }
                            Ok(None) => {}
                            Err(e) => {
                                if let Ok(mut queue) = q.lock() {
                                    queue.push_back(AsyncResult::Status(format!("{lbl_err} : {e}")));
                                }
                            }
                        }
                    });
                }

                if self.berceau_actif
                    && ui.button(self.tr("📦 Exporter TOUS les berceaux dans 1 DXF", "📦 Export ALL berceaux to 1 DXF")).clicked()
                {
                    let dxf_str = self.generer_dxf_tous_les_berceaux();
                    let titre = self.tr("Exporter tous les berceaux DXF", "Export all cradles DXF").to_string();
                    let lbl_ok = self.tr("✅ Berceaux exportés", "✅ Cradles exported").to_string();
                    let lbl_err = self.tr("❌ Erreur", "❌ Error").to_string();
                    let q = self.resultats_async.clone();

                    spawn_task(async move {
                        match enregistrer_octets_fichier(&titre, "tous_les_berceaux.dxf", "DXF", &["dxf"], dxf_str.into_bytes()).await {
                            Ok(Some(_)) => {
                                if let Ok(mut queue) = q.lock() {
                                    queue.push_back(AsyncResult::Status(lbl_ok));
                                }
                            }
                            Ok(None) => {}
                            Err(e) => {
                                if let Ok(mut queue) = q.lock() {
                                    queue.push_back(AsyncResult::Status(format!("{lbl_err} : {e}")));
                                }
                            }
                        }
                    });
                }
                ui.add_space(20.0_f32);
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let f_actuelle = self.types_formes[self.couple_actif];
                let l_mm = self.largeurs[self.couple_actif];
                let h_mm = self.hauteurs[self.couple_actif];
                let sup_h = self.supports_h[self.couple_actif];
                let sup_l = self.supports_largeurs[self.couple_actif];
                let env_h = self.berceau_env_hauteurs[self.couple_actif];
                let dy_profil = self.decalage_y_profil[self.couple_actif];

                // VUE 1 : PROFIL
                if self.vue_maximisee.is_none() || self.vue_maximisee == Some(1) {
                    ui.horizontal(|ui| {
                        ui.heading(self.tr(
                            "1. Vue de Côté / Profil (Hauteur & Longueur du Fuselage 4m)",
                            "1. Side View / Profile (4m Fuselage Height & Length)"
                        ));
                        if self.vue_maximisee == Some(1) {
                            if ui.button(self.tr("🗗 Réduire", "🗗 Restore")).clicked() { self.vue_maximisee = None; }
                        } else {
                            if ui.button(self.tr("🗖 Agrandir", "🗖 Maximize")).clicked() { self.vue_maximisee = Some(1); }
                        }
                    });

                    let hauteur_peinture = if self.vue_maximisee == Some(1) { 650.0 } else { 320.0 };
                    let (resp1, painter1) = ui.allocate_painter(egui::Vec2::new(ui.available_width(), hauteur_peinture), egui::Sense::click_and_drag());
                    let rect1 = resp1.rect;

                    if resp1.hovered() {
                        let s = ctx.input(|i| i.raw_scroll_delta.y);
                        if s != 0.0 { self.profil_zoom = (self.profil_zoom * if s > 0.0 { 1.1 } else { 0.9 }).clamp(0.05, 5.0); }
                    }
                    if resp1.drag_started_by(egui::PointerButton::Secondary) || resp1.drag_started_by(egui::PointerButton::Middle) {
                        self.en_deplacement_pan = true;
                    }
                    if self.en_deplacement_pan {
                        if ctx.input(|i| i.pointer.button_down(egui::PointerButton::Secondary) || i.pointer.button_down(egui::PointerButton::Middle)) {
                            self.profil_pan += resp1.drag_delta();
                        } else {
                            self.en_deplacement_pan = false;
                        }
                    }

                    let ox = rect1.left() + 50.0_f32 + self.profil_pan.x;
                    let oy = rect1.center().y + self.profil_pan.y;
                    let scale = self.profil_zoom.max(0.01_f32);

                    if self.calib_profil_actif {
                        if resp1.clicked_by(egui::PointerButton::Primary) {
                            if let Some(pos) = resp1.interact_pointer_pos() {
                                if let Some(p1) = self.calib_profil_p1 {
                                    let dist_px = pos.distance(p1);
                                    if dist_px > 2.0_f32 && self.calib_profil_mm > 0.0_f32 {
                                        let new_echelle = (self.calib_profil_mm / (dist_px / scale)).clamp(0.01_f32, 5.0_f32);
                                        self.profil_image_echelle = new_echelle;
                                        self.message_statut = format!(
                                            "{} : {:.4} ({:.1} mm)",
                                            self.tr("✅ Échelle Profil calibrée", "✅ Side scale calibrated"),
                                            new_echelle,
                                            self.calib_profil_mm
                                        );
                                    }
                                    self.calib_profil_p1 = None;
                                    self.calib_profil_actif = false;
                                } else {
                                    self.calib_profil_p1 = Some(pos);
                                }
                            }
                        }
                    } else if self.mesure_active && resp1.clicked_by(egui::PointerButton::Primary) {
                        if let Some(pos) = resp1.interact_pointer_pos() {
                            if self.mesure_vue != Some(1) {
                                self.mesure_vue = Some(1);
                                self.mesure_p1 = Some(pos);
                                self.mesure_p2 = None;
                                self.mesure_dist_mm = None;
                            } else if let Some(p1) = self.mesure_p1 {
                                let dist_px = pos.distance(p1);
                                let denom = (self.profil_image_echelle * scale).max(0.0001_f32);
                                self.mesure_dist_mm = Some(dist_px / denom);
                                self.mesure_p2 = Some(pos);
                                self.mesure_p1 = None;
                            } else {
                                self.mesure_p1 = Some(pos);
                                self.mesure_p2 = None;
                            }
                        }
                    } else if self.mode_deplacement_profil && resp1.dragged_by(egui::PointerButton::Primary) {
                        self.profil_image_offset += resp1.drag_delta() / scale;
                    }

                    painter1.rect_filled(rect1, 0.0_f32, egui::Color32::from_rgb(11, 25, 44));

                    if let Some(tex) = &self.profil_image_texture {
                        let sz = tex.size_vec2() * self.profil_image_echelle * scale;
                        painter1.image(
                            tex.id(),
                            egui::Rect::from_min_size(
                                egui::pos2(
                                    ox + self.profil_image_offset.x * scale,
                                    oy + self.profil_image_offset.y * scale - sz.y * 0.5,
                                ),
                                sz,
                            ),
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE.linear_multiply(self.profil_opacite_image),
                        );
                    }

                    if let Some(p1) = self.calib_profil_p1 {
                        painter1.circle_filled(p1, 5.0_f32, egui::Color32::YELLOW);
                        if let Some(hover_pos) = resp1.hover_pos() {
                            painter1.line_segment([p1, hover_pos], egui::Stroke::new(1.5_f32, egui::Color32::YELLOW));
                        }
                    }

                    painter1.hline(rect1.x_range(), oy, egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(50, 90, 160)));

                    for (i, &x) in self.positions_x.iter().enumerate() {
                        let sx = ox + x * scale;
                        let h = self.hauteurs[i];
                        let dy_p = self.decalage_y_profil[i];
                        let cy = oy + dy_p * scale;
                        let col = if i == self.couple_actif { egui::Color32::from_rgb(255, 0, 127) } else { couleur_couple(i) };
                        painter1.line_segment([egui::Pos2::new(sx, cy - h*0.5*scale), egui::Pos2::new(sx, cy + h*0.5*scale)], egui::Stroke::new(2.0_f32, col));
                        painter1.circle_filled(egui::Pos2::new(sx, cy), 3.0, col);
                        painter1.text(egui::Pos2::new(sx, cy - (h*0.5)*scale - 14.0), egui::Align2::CENTER_BOTTOM, format!("C{}", i + 1), egui::FontId::proportional(11.0), couleur_couple(i));

                        if self.berceau_actif {
                            let sup_h_i = self.supports_h[i];
                            if sup_h_i > 0.0_f32 {
                                let sup_l_i = self.supports_largeurs[i].max(self.largeurs[i] + 20.0_f32);
                                let bottom_couple_y = cy + (h * 0.5_f32) * scale;
                                let base_berceau_y = bottom_couple_y + sup_h_i * scale;
                                let half_w_berceau = (sup_l_i * 0.5_f32) * scale;
                                let env_h_i = self.berceau_env_hauteurs[i].min(h) * scale;
                                let top_berceau_y = bottom_couple_y - env_h_i;

                                let col_berceau = if i == self.couple_actif {
                                    egui::Color32::from_rgb(255, 165, 0)
                                } else {
                                    egui::Color32::from_rgb(200, 120, 40)
                                };

                                painter1.line_segment(
                                    [egui::Pos2::new(sx, bottom_couple_y), egui::Pos2::new(sx, base_berceau_y)],
                                    egui::Stroke::new(2.5_f32, col_berceau),
                                );
                                painter1.line_segment(
                                    [
                                        egui::Pos2::new(sx - half_w_berceau * 0.35_f32, base_berceau_y),
                                        egui::Pos2::new(sx + half_w_berceau * 0.35_f32, base_berceau_y),
                                    ],
                                    egui::Stroke::new(2.5_f32, col_berceau),
                                );
                                if env_h_i > 0.5_f32 {
                                    painter1.line_segment(
                                        [egui::Pos2::new(sx, bottom_couple_y), egui::Pos2::new(sx, top_berceau_y)],
                                        egui::Stroke::new(1.5_f32, col_berceau),
                                    );
                                }
                            }
                        }
                    }

                    if self.planche_travail_active {
                        let planche_top_y = oy + self.planche_travail_y * scale;
                        let planche_ep_px = (self.planche_travail_epaisseur * scale).max(2.0_f32);
                        let planche_rect = egui::Rect::from_min_max(
                            egui::pos2(rect1.left(), planche_top_y),
                            egui::pos2(rect1.right(), planche_top_y + planche_ep_px),
                        );
                        painter1.rect_filled(
                            planche_rect,
                            0.0_f32,
                            egui::Color32::from_rgba_unmultiplied(185, 130, 65, 115),
                        );
                        painter1.hline(
                            rect1.x_range(),
                            planche_top_y,
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(235, 175, 90)),
                        );
                        painter1.text(
                            egui::pos2(rect1.right() - 10.0_f32, planche_top_y - 4.0_f32),
                            egui::Align2::RIGHT_BOTTOM,
                            format!(
                                "{} (Y={:.0} mm)",
                                self.tr("Planche de travail", "Workbench"),
                                self.planche_travail_y
                            ),
                            egui::FontId::proportional(11.0_f32),
                            egui::Color32::from_rgb(245, 195, 115),
                        );
                    }

                    if self.mesure_vue == Some(1) {
                        dessiner_mesure_vue(&painter1, &resp1, self.mesure_active, self.mesure_p1, self.mesure_p2, self.mesure_dist_mm);
                    }
                    ui.add_space(15.0);
                }

                // VUE 2 : PLAN / DESSUS
                if self.vue_maximisee.is_none() || self.vue_maximisee == Some(2) {
                    ui.horizontal(|ui| {
                        ui.heading(self.tr(
                            "2. Vue de Dessus / Plan (Largeur & Envergure)",
                            "2. Top View / Plan (Width & Span)"
                        ));
                        if self.vue_maximisee == Some(2) {
                            if ui.button(self.tr("🗗 Réduire", "🗗 Restore")).clicked() { self.vue_maximisee = None; }
                        } else {
                            if ui.button(self.tr("🗖 Agrandir", "🗖 Maximize")).clicked() { self.vue_maximisee = Some(2); }
                        }
                    });

                    let hauteur_peinture2 = if self.vue_maximisee == Some(2) { 650.0 } else { 300.0 };
                    let (resp2, painter2) = ui.allocate_painter(egui::Vec2::new(ui.available_width(), hauteur_peinture2), egui::Sense::click_and_drag());
                    let rect2 = resp2.rect;

                    if resp2.hovered() {
                        let s = ctx.input(|i| i.raw_scroll_delta.y);
                        if s != 0.0 { self.profil_zoom = (self.profil_zoom * if s > 0.0 { 1.1 } else { 0.9 }).clamp(0.05, 5.0); }
                    }
                    if resp2.drag_started_by(egui::PointerButton::Secondary) || resp2.drag_started_by(egui::PointerButton::Middle) {
                        self.en_deplacement_pan = true;
                    }
                    if self.en_deplacement_pan {
                        if ctx.input(|i| i.pointer.button_down(egui::PointerButton::Secondary) || i.pointer.button_down(egui::PointerButton::Middle)) {
                            self.profil_pan += resp2.drag_delta();
                        } else {
                            self.en_deplacement_pan = false;
                        }
                    }

                    let ox2 = rect2.left() + 50.0_f32 + self.profil_pan.x;
                    let oy2 = rect2.center().y;
                    let scale = self.profil_zoom.max(0.01_f32);

                    if self.calib_plan_actif {
                        if resp2.clicked_by(egui::PointerButton::Primary) {
                            if let Some(pos) = resp2.interact_pointer_pos() {
                                if let Some(p1) = self.calib_plan_p1 {
                                    let dist_px = pos.distance(p1);
                                    if dist_px > 2.0_f32 && self.calib_plan_mm > 0.0_f32 {
                                        let new_echelle = (self.calib_plan_mm / (dist_px / scale)).clamp(0.01_f32, 5.0_f32);
                                        self.plan_image_echelle = new_echelle;
                                        self.message_statut = format!(
                                            "{} : {:.4} ({:.1} mm)",
                                            self.tr("✅ Échelle Dessus calibrée", "✅ Top scale calibrated"),
                                            new_echelle,
                                            self.calib_plan_mm
                                        );
                                    }
                                    self.calib_plan_p1 = None;
                                    self.calib_plan_actif = false;
                                } else {
                                    self.calib_plan_p1 = Some(pos);
                                }
                            }
                        }
                    } else if self.mesure_active && resp2.clicked_by(egui::PointerButton::Primary) {
                        if let Some(pos) = resp2.interact_pointer_pos() {
                            if self.mesure_vue != Some(2) {
                                self.mesure_vue = Some(2);
                                self.mesure_p1 = Some(pos);
                                self.mesure_p2 = None;
                                self.mesure_dist_mm = None;
                            } else if let Some(p1) = self.mesure_p1 {
                                let dist_px = pos.distance(p1);
                                let denom = (self.plan_image_echelle * scale).max(0.0001_f32);
                                self.mesure_dist_mm = Some(dist_px / denom);
                                self.mesure_p2 = Some(pos);
                                self.mesure_p1 = None;
                            } else {
                                self.mesure_p1 = Some(pos);
                                self.mesure_p2 = None;
                            }
                        }
                    } else if self.mode_deplacement_plan && resp2.dragged_by(egui::PointerButton::Primary) {
                        self.plan_image_offset += resp2.drag_delta() / scale;
                    }

                    painter2.rect_filled(rect2, 0.0_f32, egui::Color32::from_rgb(22, 35, 50));

                    let etat_debug = if self.plan_image_texture.is_some() { "TEX: OK" } else { "TEX: NONE" };
                    painter2.text(
                        rect2.min + egui::vec2(10.0_f32, 8.0_f32),
                        egui::Align2::LEFT_TOP,
                        format!(
                            "{} | zoom={:.2} | img_scale={:.3} | off=({:.0},{:.0})",
                            etat_debug,
                            scale,
                            self.plan_image_echelle,
                            self.plan_image_offset.x,
                            self.plan_image_offset.y
                        ),
                        egui::FontId::proportional(11.0_f32),
                        egui::Color32::YELLOW,
                    );

                    if let Some(tex) = &self.plan_image_texture {
                        let sz = tex.size_vec2() * self.plan_image_echelle * scale;
                        let r_plan = egui::Rect::from_min_size(
                            egui::pos2(
                                ox2 + self.plan_image_offset.x * scale,
                                oy2 + self.plan_image_offset.y * scale - sz.y * 0.5_f32,
                            ),
                            sz,
                        );
                        let r_draw = if r_plan.intersects(rect2) {
                            r_plan
                        } else {
                            egui::Rect::from_center_size(rect2.center(), egui::vec2(160.0_f32, 100.0_f32))
                        };
                        painter2.image(
                            tex.id(),
                            r_draw,
                            egui::Rect::from_min_max(egui::pos2(0.0_f32, 0.0_f32), egui::pos2(1.0_f32, 1.0_f32)),
                            egui::Color32::WHITE.linear_multiply(self.plan_opacite_image.max(0.35_f32)),
                        );
                    }

                    if let Some(p1) = self.calib_plan_p1 {
                        painter2.circle_filled(p1, 5.0_f32, egui::Color32::YELLOW);
                        if let Some(hover_pos) = resp2.hover_pos() {
                            painter2.line_segment([p1, hover_pos], egui::Stroke::new(1.5_f32, egui::Color32::YELLOW));
                        }
                    }

                    painter2.hline(rect2.x_range(), oy2, egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(80, 120, 180)));

                    for (i, &x) in self.positions_x.iter().enumerate() {
                        let sx = ox2 + x * scale;
                        let w = self.largeurs[i];
                        let dy_d = self.decalage_y_plan[i];
                        let cy_plan = oy2 + dy_d * scale;
                        let col = if i == self.couple_actif { egui::Color32::from_rgb(255, 0, 127) } else { couleur_couple(i) };
                        painter2.line_segment([egui::Pos2::new(sx, cy_plan - w*0.5*scale), egui::Pos2::new(sx, cy_plan + w*0.5*scale)], egui::Stroke::new(2.0_f32, col));
                        painter2.circle_filled(egui::Pos2::new(sx, cy_plan), 3.0, col);
                    }

                    if self.mesure_vue == Some(2) {
                        dessiner_mesure_vue(&painter2, &resp2, self.mesure_active, self.mesure_p1, self.mesure_p2, self.mesure_dist_mm);
                    }
                    ui.add_space(15.0);
                }

                // VUE 3 : ÉDITEUR 2D DU COUPLE & BERCEAU
                if self.vue_maximisee.is_none() || self.vue_maximisee == Some(3) {
                    ui.horizontal(|ui| {
                        let titre_vue3 = if self.berceau_actif {
                            format!(
                                "3. {} — {} C{} ({}) & {}",
                                self.tr("Vue 2D Détaillée", "Detailed 2D View"),
                                self.tr("Couple", "Bulkhead"),
                                self.couple_actif + 1,
                                f_actuelle.label(self.langue),
                                self.tr("Berceau", "Cradle")
                            )
                        } else {
                            format!(
                                "3. {} — {} C{} ({})",
                                self.tr("Vue 2D Détaillée", "Detailed 2D View"),
                                self.tr("Couple", "Bulkhead"),
                                self.couple_actif + 1,
                                f_actuelle.label(self.langue),
                            )
                        };
                        ui.heading(titre_vue3);

                        let txt_btn_auto_2d = if self.berceau_auto_planche {
                            self.tr("🧲 Berceaux auto : ACTIVÉ", "🧲 Auto cradles: ON")
                        } else {
                            self.tr("🧲 Berceaux auto : DÉSACTIVÉ", "🧲 Auto cradles: OFF")
                        };
                        if ui.button(txt_btn_auto_2d).clicked() {
                            self.berceau_auto_planche = !self.berceau_auto_planche;
                            if self.berceau_auto_planche {
                                self.synchroniser_berceaux_planche();
                                self.message_statut = self.tr(
                                    "✅ Mode berceaux auto sur planche activé",
                                    "✅ Auto cradles on board enabled"
                                ).to_string();
                            }
                        }

                        if self.vue_maximisee == Some(3) {
                            if ui.button(self.tr("🗗 Réduire", "🗗 Restore")).clicked() { self.vue_maximisee = None; }
                        } else {
                            if ui.button(self.tr("🗖 Agrandir", "🗖 Maximize")).clicked() { self.vue_maximisee = Some(3); }
                        }
                        ui.separator();
                        if ui.button(self.tr("⬆️ Haut", "⬆️ Up")).clicked() { self.pan_2d.y += 40.0_f32; }
                        if ui.button(self.tr("⬇️ Bas", "⬇️ Down")).clicked() { self.pan_2d.y -= 40.0_f32; }
                        if ui.button(self.tr("🎯 Centrer", "🎯 Center")).clicked() {
                            self.pan_2d = egui::Vec2::ZERO;
                            self.zoom_2d_mult = 1.0_f32;
                        }
                    });

                    let hauteur_peinture3 = if self.vue_maximisee == Some(3) { 650.0 } else { 380.0 };
                    let (resp3, painter3) = ui.allocate_painter(egui::Vec2::new(ui.available_width(), hauteur_peinture3), egui::Sense::click_and_drag());
                    let rect3 = resp3.rect;

                    if resp3.hovered() {
                        let s = ctx.input(|i| i.raw_scroll_delta.y);
                        if s != 0.0_f32 {
                            self.zoom_2d_mult = (self.zoom_2d_mult * if s > 0.0_f32 { 1.1_f32 } else { 0.9_f32 }).clamp(0.2_f32, 5.0_f32);
                        }
                    }
                    if resp3.drag_started_by(egui::PointerButton::Secondary) || resp3.drag_started_by(egui::PointerButton::Middle) {
                        self.en_deplacement_pan_2d = true;
                    }
                    if self.en_deplacement_pan_2d {
                        if ctx.input(|i| i.pointer.button_down(egui::PointerButton::Secondary) || i.pointer.button_down(egui::PointerButton::Middle)) {
                            self.pan_2d += resp3.drag_delta();
                        } else {
                            self.en_deplacement_pan_2d = false;
                        }
                    }

                    let center3 = rect3.center() + self.pan_2d;

                    let max_dim = if self.berceau_actif {
                        sup_l.max(l_mm + 40.0_f32).max(h_mm + sup_h).max(10.0_f32)
                    } else {
                        (l_mm + 40.0_f32).max(h_mm + 40.0_f32).max(10.0_f32)
                    };
                    let available_space = rect3.width().min(rect3.height()) * 0.70_f32;
                    let echelle_2d = ((available_space / max_dim) * self.zoom_2d_mult).clamp(0.1_f32, 10.0_f32);

                    if self.mesure_active && resp3.clicked_by(egui::PointerButton::Primary) {
                        if let Some(pos) = resp3.interact_pointer_pos() {
                            if self.mesure_vue != Some(3) {
                                self.mesure_vue = Some(3);
                                self.mesure_p1 = Some(pos);
                                self.mesure_p2 = None;
                                self.mesure_dist_mm = None;
                            } else if let Some(p1) = self.mesure_p1 {
                                let dist_px = pos.distance(p1);
                                self.mesure_dist_mm = Some(dist_px / echelle_2d.max(0.0001_f32));
                                self.mesure_p2 = Some(pos);
                                self.mesure_p1 = None;
                            } else {
                                self.mesure_p1 = Some(pos);
                                self.mesure_p2 = None;
                            }
                        }
                    }

                    painter3.rect_filled(rect3, 0.0_f32, egui::Color32::from_rgb(18, 30, 49));
                    painter3.hline(rect3.x_range(), center3.y, egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(50, 70, 100)));
                    painter3.vline(center3.x, rect3.y_range(), egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(50, 70, 100)));

                    if self.planche_travail_active {
                        let planche_top_2d = center3.y + self.planche_travail_y * echelle_2d;
                        let planche_ep_2d = (self.planche_travail_epaisseur * echelle_2d).max(2.0_f32);
                        let planche_rect_2d = egui::Rect::from_min_max(
                            egui::pos2(rect3.left(), planche_top_2d),
                            egui::pos2(rect3.right(), planche_top_2d + planche_ep_2d),
                        );
                        painter3.rect_filled(
                            planche_rect_2d,
                            0.0_f32,
                            egui::Color32::from_rgba_unmultiplied(185, 130, 65, 100),
                        );
                        painter3.hline(
                            rect3.x_range(),
                            planche_top_2d,
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(235, 175, 90)),
                        );
                        painter3.text(
                            egui::pos2(rect3.right() - 10.0_f32, planche_top_2d - 4.0_f32),
                            egui::Align2::RIGHT_BOTTOM,
                            format!(
                                "{} (Y={:.0} mm)",
                                self.tr("Planche de travail", "Workbench"),
                                self.planche_travail_y
                            ),
                            egui::FontId::proportional(11.0_f32),
                            egui::Color32::from_rgb(245, 195, 115),
                        );
                    }

                    let pts_c = calculer_points_couple(
                        f_actuelle, l_mm, h_mm, self.nb_lisses,
                        self.largeur_encoche, self.profondeur_encoche,
                        self.crutch_actif, self.crutch_y - dy_profil,
                        self.crutch_largeur, self.crutch_epaisseur,
                    );

                    if self.berceau_actif {
                        let pts_s = calculer_points_berceau(
                            f_actuelle, l_mm, h_mm, sup_h, sup_l, env_h, dy_profil,
                            self.encoche_milieu_actif, self.encoche_milieu_largeur, self.encoche_milieu_longueur,
                        );

                        let s_screen: Vec<egui::Pos2> = pts_s.iter().map(|p| egui::Pos2::new(center3.x + p.x * echelle_2d, center3.y + p.y * echelle_2d)).collect();
                        painter3.add(egui::Shape::Path(egui::epaint::PathShape {
                            points: s_screen,
                            closed: true,
                            fill: egui::Color32::TRANSPARENT,
                            stroke: egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(220, 140, 40)).into(),
                        }));
                    }

                    let col_couple = couleur_couple(self.couple_actif);
                    let c_screen: Vec<egui::Pos2> = pts_c.iter().map(|p| egui::Pos2::new(center3.x + p.x * echelle_2d, center3.y + (p.y + dy_profil) * echelle_2d)).collect();
                    painter3.add(egui::Shape::Path(egui::epaint::PathShape {
                        points: c_screen,
                        closed: true,
                        fill: egui::Color32::TRANSPARENT,
                        stroke: egui::Stroke::new(2.5_f32, col_couple).into(),
                    }));

                    if self.legere_active[self.couple_actif] {
                        let pts_all = calculer_points_allegement(f_actuelle, l_mm, h_mm, self.legere_taille[self.couple_actif]);
                        if !pts_all.is_empty() {
                            let all_screen: Vec<egui::Pos2> = pts_all.iter().map(|p| egui::Pos2::new(center3.x + p.x * echelle_2d, center3.y + (p.y + dy_profil) * echelle_2d)).collect();
                            painter3.add(egui::Shape::Path(egui::epaint::PathShape {
                                points: all_screen,
                                closed: true,
                                fill: egui::Color32::from_rgba_unmultiplied(255, 100, 100, 30),
                                stroke: egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(255, 150, 150)).into(),
                            }));
                        }
                    }

                    if self.mesure_vue == Some(3) {
                        dessiner_mesure_vue(&painter3, &resp3, self.mesure_active, self.mesure_p1, self.mesure_p2, self.mesure_dist_mm);
                    }
                }

                // VUE 4 : APERÇU PLAQUE AVEC COUPLES DE DÉCOUPES ALIGNÉES
                if self.plaque_active && self.vue_maximisee.is_none() {
                    ui.add_space(15.0_f32);
                    ui.horizontal(|ui| {
                        ui.heading(self.tr(
                            "4. Aperçu Plaque avec Couples de Découpes Alignées",
                            "4. Plate Preview with Aligned Cutout Pairs",
                        ));
                        if ui
                            .button(self.tr("🪟 Fenêtre pop-up", "🪟 Pop-up window"))
                            .clicked()
                        {
                            self.fenetre_plaque_ouverte = true;
                        }
                    });
                    match self.lire_dimensions_plaque() {
                        Ok(params) => {
                            let geom = Self::calculer_geometrie_plaque(&params);
                            Self::dessiner_apercu_plaque(
                                ui,
                                &params,
                                &geom,
                                self.valide_apercu_plaque,
                                &mut self.etat_plaque,
                                240.0_f32,
                            );
                        }
                        Err(err) => {
                            self.etat_plaque = MessageEtatPlaque::Erreur(err.clone());
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 160.0_f32),
                                egui::Sense::hover(),
                            );
                            let painter = ui.painter_at(rect);
                            painter.rect_filled(
                                rect,
                                CornerRadius::same(4),
                                Color32::from_rgb(30_u8, 30_u8, 30_u8),
                            );
                            painter.text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("Aperçu indisponible :\n{err}"),
                                FontId::proportional(14.0_f32),
                                Color32::from_rgb(245, 101_u8, 101_u8),
                            );
                        }
                    }
                }
            });
        });

        self.afficher_fenetre_popup_plaque(ctx);

        if sync_from_plaque {
            self.synchroniser_couples_depuis_plaque();
        } else if self.sync_plaque_couples {
            self.synchroniser_plaque_depuis_couples();
        }

        if plaque_changed {
            self.on_parametre_plaque_change();
            ctx.request_repaint();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1400.0_f32, 950.0_f32]),
        ..Default::default()
    };
    eframe::run_native(
        "Concepteur de Couples RC",
        options,
        Box::new(|_cc| Ok(Box::<CoupleApp>::default())),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document");

        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("Failed to find the_canvas_id")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id should be a HtmlCanvasElement");

        let start_result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|_cc| Ok(Box::<CoupleApp>::default())),
            )
            .await;

        if let Some(loading_text) = document.get_element_by_id("loading_text") {
            match start_result {
                Ok(_) => {
                    loading_text.remove();
                }
                Err(e) => {
                    loading_text.set_inner_html(&format!(
                        "<p> Erreur au démarrage : {:?} </p>",
                        e
                    ));
                }
            }
        }
    });
}