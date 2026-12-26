//! Masaüstü arayüzü: uygulama durumu, eylemler, menüler ve kısayollar.

mod canvas;
mod context;
mod icons;
mod panels;
mod looks;
pub mod modeler;
pub use looks::Scope;
mod view3d;

use crate::ops::{self, Op};
use crate::ai::{self, AiSettings};
use crate::constraints::{analyze, Issue};
use crate::doors_windows::OpeningKind;
use crate::edit::{self, Item};
use crate::export::{self, Paper, SheetOptions};
use crate::furniture::FurnitureKind;
use crate::geometry::pt;
use crate::planner::{self, block_letter, Alternative, Frame, PlanInput, PlanMode};
use crate::project::{floor_name, Floor, History, Project, Unit, APP_NAME, APP_VERSION, FILE_EXT, MAX_FLOORS, PUBLISHER};
use crate::walls::WallKind;
use icons::{Icon, Ribbon};
use eframe::egui::{self, Color32, Key, Modifiers, RichText};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

pub use canvas::Camera2D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pan,
    Wall,
    /// Üç noktalı yay duvar.
    ArcWall,
    /// Merkez ve yarıçapla daire duvar.
    CircleWall,
    Line,
    Rectangle,
    Square,
    Circle,
    Polygon,
    Dimension,
    /// Üç noktalı açı ölçüsü (tepe, iki kol).
    Angle,
    Trim,
    Extend,
    Opening(OpeningKind),
    Furniture(FurnitureKind),
    /// Ayarlardaki boyutlarla kolon yerleştirir.
    Column,
    /// İki noktayla kiriş çizer.
    Beam,
    /// İki çizgi/duvar arasına veya çokgen köşesine yuvarlak köşe.
    Fillet,
    /// Köşeye pah.
    Chamfer,
    /// İki çizgiyi kesişimde tamamlar.
    Corner,
}

/// Menü satırı: tıklanınca menüyü kapatır.
pub(crate) fn menu_item(ui: &mut egui::Ui, icon: Icon, text: &str, shortcut: &str) -> bool {
    let clicked = icons::button(ui, icon, text, shortcut, false).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

impl Tool {
    pub fn label(self) -> String {
        match self {
            Tool::Select => "Seç".into(),
            Tool::Pan => "Kaydır".into(),
            Tool::Wall => "Duvar".into(),
            Tool::ArcWall => "Yay duvar".into(),
            Tool::CircleWall => "Daire duvar".into(),
            Tool::Line => "Çizgi".into(),
            Tool::Rectangle => "Dikdörtgen".into(),
            Tool::Square => "Kare".into(),
            Tool::Circle => "Çember".into(),
            Tool::Polygon => "Çokgen".into(),
            Tool::Dimension => "Ölçü".into(),
            Tool::Angle => "Açı ölçüsü".into(),
            Tool::Trim => "Kes".into(),
            Tool::Extend => "Uzat".into(),
            Tool::Opening(k) => k.label().into(),
            Tool::Furniture(k) => k.label().into(),
            Tool::Column => "Kolon".into(),
            Tool::Beam => "Kiriş".into(),
            Tool::Fillet => "Yuvarlat".into(),
            Tool::Chamfer => "Pah".into(),
            Tool::Corner => "Köşe".into(),
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Tool::Select => "Tıkla: seç · Shift: çoklu · Boşta sürükle: kutu seçimi · Sürükle: taşı · R: döndür · Del: sil",
            Tool::Pan => "Sürükleyerek tuvali kaydırın",
            Tool::Wall => "Noktaları tıklayın · Boyu klavyeden yazıp Enter · Shift: dik çizim · Sağ tık/Esc: bitir",
            Tool::ArcWall => "Başlangıç, bitiş, sonra yayın geçeceği nokta (veya yarıçap yazıp Enter)",
            Tool::CircleWall => "Merkezi tıklayın, sonra yarıçapı tıklayın veya yazıp Enter",
            Tool::Line => "İki nokta tıklayın",
            Tool::Rectangle | Tool::Square => "İki karşı köşeyi tıklayın",
            Tool::Circle => "Merkez, sonra yarıçap noktası",
            Tool::Polygon => "Köşeleri tıklayın · Enter veya ilk köşe: kapat",
            Tool::Dimension => "İki ölçü noktası, sonra ölçü çizgisinin yeri",
            Tool::Angle => "Önce açının tepe noktası, sonra iki kolun ucu, en son yayın yeri (kapı vb. açıları için)",
            Tool::Trim => "Silinecek duvar/çizgi parçasına tıklayın",
            Tool::Extend => "Uzatılacak duvar/çizginin ucuna yakın tıklayın",
            Tool::Opening(_) => "Bir duvarın üzerine tıklayın · Esc: bitir",
            Tool::Furniture(_) => "Yerleştirmek için tıklayın · R: döndür · Esc: bitir",
            Tool::Column => "Kolon yerine tıklayın (boyut: Plan sekmesi → Taşıyıcı sistem) · R: döndür · Esc: bitir",
            Tool::Beam => "Kirişin iki ucunu tıklayın (genişlik ve derinlik: Plan sekmesi → Taşıyıcı sistem)",
            Tool::Fillet => "Çokgen/dikdörtgenin köşesine tıklayın ya da iki çizgi/duvar tıklayın (korunacak taraflara) · yarıçap üstteki Ölçü kutusunda",
            Tool::Chamfer => "Çokgen/dikdörtgenin köşesine tıklayın ya da iki çizgi/duvar tıklayın (korunacak taraflara) · pah uzaklığı üstteki Ölçü kutusunda",
            Tool::Corner => "İki çizgi/duvarı korunacak taraflarından tıklayın; kesişimde tamamlanır",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Plan,
    Model,
    Modeler,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeftTab {
    Plan,
    Library,
    Assistant,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RightTab {
    Properties,
    Report,
    Cost,
    Check,
}

#[derive(Clone, Copy, Debug)]
pub enum Pending {
    New,
    Open,
    Close,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ExportKind {
    Pdf,
    Svg,
    Dxf,
    Png,
    Jpg,
    Csv,
}

pub struct Layers {
    pub furniture: bool,
    pub columns: bool,
    pub beams: bool,
    pub labels: bool,
    pub room_fill: bool,
    pub dims: bool,
}

/// Kullanıcının onayını bekleyen düzenleme işlemleri.
pub struct PendingOps {
    pub floor: usize,
    /// (uygulanacak mı, işlem)
    pub items: Vec<(bool, Op)>,
    pub all_floors: bool,
}

pub struct EvApp {
    pub project: Project,
    history: History,
    committed: Project,
    committed_json: String,
    saved_json: String,
    pub path: Option<PathBuf>,
    pub floor: usize,
    pub tool: Tool,
    pub selection: Vec<Item>,
    pub view: View,
    pub camera: Camera2D,
    pub left_tab: LeftTab,
    pub right_tab: RightTab,
    pub layers: Layers,
    pub status: String,
    pub coord_input: String,
    pub(crate) canvas: canvas::CanvasState,
    pub(crate) view3d: view3d::View3DState,
    /// Eevee benzeri hızlı önizleme ayarları ve gölge önbelleği.
    pub(crate) realistic: crate::preview::Settings,
    pub(crate) preview_cache: crate::preview::Cache,
    pub modeler: modeler::ModelerState,
    pub alternatives: Vec<Alternative>,
    pub chosen: Option<usize>,
    pub plan_messages: Vec<String>,
    pub assistant_text: String,
    pub(crate) assistant_log: Vec<(bool, String)>,
    pub(crate) assistant_parsed: Option<crate::assistant::Parsed>,
    /// Asistan sekmesinde yapay zekâ mı, çevrimdışı komut mu?
    pub assistant_ai: bool,
    pub ai: AiSettings,
    pub ai_text: String,
    pub(crate) ai_history: Vec<ai::Turn>,
    pub(crate) ai_reply: Option<PlanInput>,
    /// Onay bekleyen çizim değişiklikleri.
    pub pending_ops: Option<PendingOps>,
    /// Son uygulanan değişikliklerin dökümü.
    pub ops_report: Option<String>,
    /// Plan sekmesinde ayarları gösterilen blok.
    pub edit_block: usize,
    pub(crate) ai_error: Option<String>,
    pub(crate) ai_pending: Option<Receiver<Result<String, String>>>,
    /// Web: dosya seçiciden gelen doku ve onu isteyen düzenleyici.
    pub(crate) texture_salt: String,
    pub(crate) picked_texture: Option<crate::finish::Finish>,
    pub(crate) ai_file: Option<PathBuf>,
    pub(crate) rotate_angle: f64,
    pub(crate) wall_kind: Option<WallKind>,
    pub(crate) rect_as_walls: bool,
    pub(crate) issues: Vec<Issue>,
    pending: Option<Pending>,
    pub show_info: bool,
    pub show_about: bool,
    preview: Option<Preview>,
    autosave_path: Option<PathBuf>,
    last_autosave: f64,
    autosaved_json: String,
    recovery: Option<PathBuf>,
    allow_close: bool,
    /// Koyu tema açık mı (tercih, proje dosyasından ayrı saklanır).
    pub dark: bool,
    revision: u64,
    title: String,
}

struct Preview {
    paper: Paper,
    scale: f64,
    floor: usize,
    page: usize,
    texture: Option<(String, egui::TextureHandle, String)>,
}

fn autosave_file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("EvPlaniTasarimcisi").join(format!("otomatik_yedek.{FILE_EXT}")))
}

fn json(p: &Project) -> String {
    serde_json::to_string(p).unwrap_or_default()
}

impl Default for EvApp {
    fn default() -> Self {
        let project = Project::default();
        let j = json(&project);
        Self {
            committed: project.clone(),
            committed_json: j.clone(),
            saved_json: j,
            project,
            history: History::default(),
            path: None,
            floor: 0,
            tool: Tool::Select,
            selection: Vec::new(),
            view: View::Plan,
            camera: Camera2D::default(),
            left_tab: LeftTab::Plan,
            right_tab: RightTab::Properties,
            layers: Layers { furniture: true, columns: true, beams: true, labels: true, room_fill: true, dims: true },
            status: "Hoş geldiniz. Soldaki girdileri belirleyip “Plan oluştur”a basın veya çizim araçlarını kullanın.".into(),
            coord_input: String::new(),
            canvas: Default::default(),
            view3d: Default::default(),
            realistic: Default::default(),
            preview_cache: Default::default(),
            modeler: Default::default(),
            alternatives: Vec::new(),
            chosen: None,
            plan_messages: Vec::new(),
            assistant_text: String::new(),
            assistant_log: Vec::new(),
            assistant_parsed: None,
            assistant_ai: true,
            ai: AiSettings::default(),
            ai_text: String::new(),
            ai_history: Vec::new(),
            ai_reply: None,
            pending_ops: None,
            ops_report: None,
            edit_block: 0,
            ai_error: None,
            ai_pending: None,
            texture_salt: String::new(),
            picked_texture: None,
            ai_file: None,
            rotate_angle: 45.0,
            wall_kind: None,
            rect_as_walls: true,
            issues: Vec::new(),
            pending: None,
            show_info: false,
            show_about: false,
            preview: None,
            autosave_path: None,
            last_autosave: 0.0,
            autosaved_json: String::new(),
            recovery: None,
            allow_close: false,
            dark: false,
            revision: 1,
            title: String::new(),
        }
    }
}

impl EvApp {
    /// Masaüstü başlangıcı: yazı tipi, tema, otomatik yedek ve isteğe bağlı dosya.
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>) -> Self {
        setup_style(&cc.egui_ctx);
        let mut app = Self::default();
        app.autosave_path = autosave_file();
        app.ai_file = app.autosave_path.as_ref().map(|p| p.with_file_name("yapay_zeka.json"));
        if let Some(p) = &app.ai_file {
            app.ai = AiSettings::load(p);
        }
        if let Some(p) = app.autosave_path.as_ref().map(|p| p.with_file_name("dil.txt")) {
            if let Ok(c) = std::fs::read_to_string(p) {
                crate::i18n::set_lang(crate::i18n::Lang::from_code(&c));
            }
        }
        app.dark = app.theme_file().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|s| s.trim() == "koyu");
        app.load_keymap();
        app.recovery = app.autosave_path.clone().filter(|p| p.exists());
        if let Some(path) = open {
            app.open_path(&path);
        }
        app
    }

    /// Arayüz dilini değiştirir ve sonraki açılış için hatırlar.
    pub fn set_language(&mut self, lang: crate::i18n::Lang) {
        crate::i18n::set_lang(lang);
        if let Some(path) = self.autosave_path.as_ref().map(|p| p.with_file_name("dil.txt")) {
            let _ = path.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(path, lang.code());
        }
        self.status = crate::i18n::pick("Dil: Türkçe", "Language: English").to_string();
    }

    fn theme_file(&self) -> Option<PathBuf> {
        self.autosave_path.as_ref().map(|p| p.with_file_name("tema.txt"))
    }

    /// Temayı değiştirir ve sonraki açılış için hatırlar.
    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
        self.status = if dark { "Koyu tema açıldı.".into() } else { "Açık tema açıldı.".into() };
        if let Some(path) = self.theme_file() {
            let _ = path.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(path, if dark { "koyu" } else { "acik" });
        }
    }

    pub fn current(&self) -> &Floor {
        &self.project.floors[self.floor.min(self.project.floors.len() - 1)]
    }

    /// Geçmişe en son alınan haliyle etkin kat.
    pub(crate) fn committed_floor(&self) -> Floor {
        self.committed.floors.get(self.floor).cloned().unwrap_or_default()
    }

    pub fn current_mut(&mut self) -> &mut Floor {
        let i = self.floor.min(self.project.floors.len() - 1);
        &mut self.project.floors[i]
    }

    pub fn unit(&self) -> Unit {
        self.project.settings.unit
    }

    pub fn is_dirty(&self) -> bool {
        self.committed_json != self.saved_json
    }

    /// Projede bir değişiklik olduysa geri alma yığınına ekler.
    pub fn commit(&mut self) {
        let now = json(&self.project);
        if now != self.committed_json {
            self.history.push(&self.committed);
            self.committed = self.project.clone();
            self.committed_json = now;
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.issues = analyze(&self.project);
    }

    /// Geometri değiştiren işlem: oda etiketlerini de güncel tutar.
    pub fn edit_geometry(&mut self, f: impl FnOnce(&mut Floor, &mut dyn FnMut() -> u64)) {
        let floor = self.floor;
        let before = self.current().clone();
        let mut fl = before.clone();
        let project = &mut self.project;
        f(&mut fl, &mut || project.new_id());
        project.floors[floor] = fl;
        edit::sync_rooms(&mut self.project, floor, &before);
        self.commit();
    }

    pub fn undo(&mut self) {
        self.commit();
        if self.history.undo(&mut self.project) {
            self.after_history("Geri alındı.");
        } else {
            self.status = "Geri alınacak işlem yok.".into();
        }
    }

    pub fn redo(&mut self) {
        self.commit();
        if self.history.redo(&mut self.project) {
            self.after_history("Yinelendi.");
        } else {
            self.status = "Yinelenecek işlem yok.".into();
        }
    }

    fn after_history(&mut self, msg: &str) {
        self.committed = self.project.clone();
        self.committed_json = json(&self.project);
        self.floor = self.floor.min(self.project.floors.len() - 1);
        self.selection.clear();
        self.model_prune();
        self.canvas.reset();
        self.changed();
        self.status = msg.into();
    }

    fn replace_project(&mut self, project: Project, path: Option<PathBuf>) {
        self.project = project;
        self.path = path;
        self.history.clear();
        self.committed = self.project.clone();
        self.committed_json = json(&self.project);
        self.saved_json = self.committed_json.clone();
        self.floor = 0;
        self.selection.clear();
        self.alternatives.clear();
        self.chosen = None;
        self.plan_messages.clear();
        self.assistant_parsed = None;
        self.assistant_log.clear();
        self.ai_history.clear();
        self.ai_reply = None;
        self.ai_pending = None;
        self.pending_ops = None;
        self.ops_report = None;
        self.canvas.reset();
        self.camera.fit_requested = true;
        self.view3d.reset();
        self.modeler = Default::default();
        self.changed();
    }

    pub fn new_project(&mut self) {
        self.replace_project(Project::default(), None);
        self.status = "Yeni proje oluşturuldu.".into();
    }

    pub fn open_path(&mut self, path: &Path) {
        match Project::load(path) {
            Ok(p) => {
                // Yedek veya başka uzantılı dosyanın üzerine doğrudan kaydedilmez.
                let target = path.extension().is_some_and(|e| e == FILE_EXT) && Some(path) != self.autosave_path.as_deref();
                self.replace_project(p, target.then(|| path.to_path_buf()));
                self.status = format!("Açıldı: {}", path.display());
            }
            Err(e) => self.status = e,
        }
    }

    pub fn save_to(&mut self, path: PathBuf) -> bool {
        self.commit();
        match self.project.save(&path) {
            Ok(()) => {
                self.saved_json = self.committed_json.clone();
                self.status = format!("Kaydedildi: {}", path.display());
                self.path = Some(path);
                self.clear_autosave();
                true
            }
            Err(e) => {
                self.status = e;
                false
            }
        }
    }

    pub fn save(&mut self) -> bool {
        match self.path.clone() {
            Some(p) => self.save_to(p),
            None => self.save_as(),
        }
    }

    pub fn save_as(&mut self) -> bool {
        let name = format!("{}.{FILE_EXT}", safe_name(&self.project.name));
        match crate::platform::save_dialog("Ev planı projesi", &[FILE_EXT], name) {
            Some(p) => self.save_to(p),
            None => {
                self.status = "Kaydetme iptal edildi.".into();
                false
            }
        }
    }

    fn open_dialog(&mut self) {
        if let Some(p) = crate::platform::pick_dialog(crate::platform::Pick::Project, "Ev planı projesi", &[FILE_EXT, "json", "bak"]) {
            self.open_path(&p);
        }
    }

    /// Web sürümünde tarayıcıdan gelen proje dosyasını açar.
    pub fn open_bytes(&mut self, name: &str, bytes: &[u8]) {
        match std::str::from_utf8(bytes).map_err(|e| format!("Dosya okunamadı: {e}")).and_then(Project::from_json) {
            Ok(p) => {
                self.replace_project(p, None);
                self.status = format!("Açıldı: {name}");
            }
            Err(e) => self.status = e,
        }
    }

    /// Kaydedilmemiş değişiklik varsa önce onay ister.
    pub fn request(&mut self, what: Pending) {
        self.commit();
        if self.is_dirty() {
            self.pending = Some(what);
        } else {
            self.perform(what);
        }
    }

    fn perform(&mut self, what: Pending) {
        match what {
            Pending::New => self.new_project(),
            Pending::Open => self.open_dialog(),
            Pending::Close => self.allow_close = true,
        }
    }

    fn clear_autosave(&mut self) {
        if let Some(p) = &self.autosave_path {
            let _ = std::fs::remove_file(p);
        }
        self.autosaved_json.clear();
    }

    fn autosave(&mut self, time: f64) {
        if time - self.last_autosave < 60.0 || self.recovery.is_some() {
            return;
        }
        self.last_autosave = time;
        let Some(path) = self.autosave_path.clone() else { return };
        if self.is_dirty() && self.autosaved_json != self.committed_json {
            let done = path.parent().map(std::fs::create_dir_all).transpose().is_ok() && std::fs::write(&path, &self.committed_json).is_ok();
            if done {
                self.autosaved_json = self.committed_json.clone();
                self.status = "Otomatik yedek alındı.".into();
            }
        }
    }

    // ------------------------------------------------------------ Planlama

    /// Girdilerden alternatifleri üretir ve en yüksek puanlıyı uygular.
    pub fn generate_plan(&mut self) {
        self.commit();
        let mut input = self.project.input.clone();
        let target = input.only_active_floor.then_some(self.floor);
        let mut notes = Vec::new();
        if let Some(k) = target {
            if input.mode == PlanMode::House {
                input.floors = 1;
                input.add_stair |= self.project.floors.len() > 1;
                if self.project.floors.len() > 1 {
                    notes.push("Katlar ayrı tasarlandığında merdivenlerin üst üste geldiğini kontrol edin.".to_string());
                }
            } else if let Err(message) = self.keep_outline(&mut input, k) {
                self.plan_messages = vec![message.clone()];
                self.alternatives.clear();
                self.chosen = None;
                self.status = message;
                return;
            }
        }
        let project = &mut self.project;
        match planner::generate(&input, 4, &mut || project.new_id()) {
            Ok(mut r) => {
                r.alternatives.iter_mut().for_each(|a| a.target = target);
                self.plan_messages = notes;
                self.plan_messages.extend(r.warnings);
                self.alternatives = r.alternatives;
                self.apply_alternative(0);
            }
            Err(e) => {
                self.plan_messages = e.clone();
                self.alternatives.clear();
                self.chosen = None;
                self.status = e.first().cloned().unwrap_or_default();
            }
        }
    }

    /// Tek apartman katı yeniden üretilirken dış ölçüleri (ve blok yerlerini) korur.
    fn keep_outline(&self, input: &mut PlanInput, k: usize) -> Result<(), String> {
        let floors = &self.project.floors;
        let existing: std::collections::BTreeSet<u32> = floors.iter().flat_map(|f| f.rooms.iter().map(|r| r.block)).filter(|b| *b > 0).collect();
        let many = input.block_count() > 1;
        if (many && existing.len() != input.block_count()) || (!many && !existing.is_empty()) {
            return Err("Blok sayısı mevcut plandan farklı; “Tüm bina” seçeneğiyle üretin.".into());
        }
        if !many {
            // Diğer bir apartman katının dış ölçüsü korunur.
            input.frame = floors.iter().enumerate().filter(|(i, _)| *i != k).find_map(|(_, f)| Frame::of(f));
            input.block_floors = 1;
            return Ok(());
        }
        for i in 0..input.block_count() {
            let number = i as u32 + 1;
            // Başka katlar öncelikli; yoksa etkin katın kendisi.
            let keep = (0..floors.len())
                .filter(|f| *f != k)
                .chain([k])
                .find_map(|f| Frame::of_block(&floors[f], number).zip(Frame::corner_of(&floors[f], number)));
            let height = floors.iter().rposition(|f| f.rooms.iter().any(|r| r.block == number)).map_or(0, |h| h + 1);
            let skip = k >= height;
            if !skip && keep.is_none() {
                return Err(format!("{} blok ölçüsü okunamadı; “Tüm bina” ile üretin.", block_letter(number)));
            }
            match i.checked_sub(1) {
                Some(j) => (input.extra_blocks[j].keep, input.extra_blocks[j].skip) = (keep, skip),
                None => (input.first_keep, input.first_skip) = (keep, skip),
            }
        }
        Ok(())
    }

    pub fn apply_alternative(&mut self, i: usize) {
        let Some(a) = self.alternatives.get(i) else { return };
        let (title, total, target, mut floors) = (a.title.clone(), a.score.total, a.target, a.floors.clone());
        match target.filter(|k| *k < self.project.floors.len()) {
            Some(k) => {
                let mut floor = floors.remove(0);
                if k > 0 {
                    let project = &mut self.project;
                    floor = planner::copy_to_upper(&floor, k, &mut || project.new_id());
                }
                floor.name = floor_name(k);
                self.project.floors[k] = floor;
                self.floor = k;
            }
            None => {
                self.project.floors = floors;
                self.floor = 0;
            }
        }
        self.status = format!("{title} uygulandı: {} (puan {total:.0}/100). Ctrl+Z ile geri alabilirsiniz.", target.map_or("tüm bina".into(), floor_name));
        self.chosen = Some(i);
        self.selection.clear();
        self.canvas.reset();
        self.camera.fit_requested = true;
        self.view3d.refit();
        self.commit();
    }

    pub fn auto_furnish(&mut self, clear: bool) {
        let mut added = 0;
        self.edit_geometry(|f, id| {
            if clear {
                f.furniture.retain(|x| x.kind.is_stairs() || x.kind == FurnitureKind::Column || x.kind == FurnitureKind::Beam);
            }
            added = planner::furnish::furnish_floor(f, id);
        });
        self.status = format!("{added} nesne yerleştirildi.");
    }

    pub fn mirror_plan(&mut self) {
        let mut b = crate::geometry::Bounds::empty();
        for f in &self.project.floors {
            for w in &f.walls {
                b.add(w.a);
                b.add(w.b);
            }
        }
        if !b.is_valid() {
            return;
        }
        let axis = b.center().x;
        self.project.floors.iter_mut().for_each(|f| edit::mirror_floor(f, axis));
        self.commit();
        self.status = "Plan yatayda aynalandı.".into();
    }

    pub fn add_floor(&mut self) {
        if self.floors_full() {
            return;
        }
        let base = self.project.floors[self.project.floors.len() - 1].clone();
        let mut f = Floor { name: floor_name(self.project.floors.len()), ..Default::default() };
        let mut map = std::collections::HashMap::new();
        for w in base.walls.iter().filter(|w| w.kind == WallKind::Exterior) {
            let mut w = w.clone();
            let id = self.project.new_id();
            map.insert(w.id, id);
            w.id = id;
            f.walls.push(w);
        }
        for o in base.openings.iter().filter(|o| o.kind.is_window()) {
            if let Some(w) = map.get(&o.wall) {
                let mut o = o.clone();
                o.wall = *w;
                o.id = self.project.new_id();
                f.openings.push(o);
            }
        }
        for s in base.furniture.iter().filter(|x| x.kind.is_stairs() || x.kind == FurnitureKind::Column) {
            let mut s = s.clone();
            s.id = self.project.new_id();
            f.furniture.push(s);
        }
        self.project.floors.push(f);
        self.floor = self.project.floors.len() - 1;
        let empty = Floor::default();
        edit::sync_rooms(&mut self.project, self.floor, &empty);
        self.selection.clear();
        self.commit();
        self.status = "Kat eklendi (alt katın dış duvarları kopyalandı). Merdiven ve iç duvarları düzenleyin.".into();
    }

    pub fn remove_floor(&mut self) {
        if self.project.floors.len() <= 1 {
            return;
        }
        self.project.floors.remove(self.floor);
        for (i, f) in self.project.floors.iter_mut().enumerate() {
            f.name = floor_name(i);
        }
        self.floor = self.floor.min(self.project.floors.len() - 1);
        self.selection.clear();
        self.commit();
    }

    // ------------------------------------------------------------ Yapay zekâ

    /// Yazılan isteği arka planda sağlayıcıya gönderir.
    pub fn ai_send(&mut self) {
        let text = self.ai_text.trim().to_string();
        if text.is_empty() || self.ai_pending.is_some() {
            return;
        }
        if let Some(m) = self.ai.missing() {
            self.status = m.into();
            return;
        }
        self.commit();
        self.ai_text.clear();
        self.ai_reply = None;
        self.pending_ops = None;
        self.ops_report = None;
        self.ai_history.push((true, text));
        let settings = self.ai.clone();
        let context = ai::context(&self.project, self.floor);
        // Son birkaç tur yeterli; ilk ileti kullanıcıdan olmalı.
        let mut start = self.ai_history.len().saturating_sub(9);
        while !self.ai_history[start].0 {
            start += 1;
        }
        let history = self.ai_history[start..].to_vec();
        let (tx, rx) = std::sync::mpsc::channel();
        #[cfg(target_arch = "wasm32")]
        {
            let _ = tx.send(ai::send(&settings, &context, &history));
        }
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            let _ = tx.send(ai::send(&settings, &context, &history));
        });
        self.ai_pending = Some(rx);
        self.save_ai_settings();
    }

    /// Yapay zekâdan etkin katı incelemesini ister.
    pub fn ai_review(&mut self) {
        if self.current().room_views().is_empty() {
            self.status = "Denetlenecek bir plan yok; önce plan oluşturun veya oda çizin.".into();
            return;
        }
        let typed = std::mem::replace(&mut self.ai_text, ai::REVIEW_REQUEST.to_string());
        self.ai_send();
        self.ai_text = typed;
    }

    pub(crate) fn offer_ops(&mut self, ops: Vec<Op>) {
        self.pending_ops = (!ops.is_empty()).then(|| PendingOps { floor: self.floor, items: ops.into_iter().map(|o| (true, o)).collect(), all_floors: false });
    }

    /// İşaretli değişiklikleri çizime uygular; tek adımda geri alınabilir.
    pub fn apply_ops(&mut self) {
        let Some(pending) = self.pending_ops.take() else { return };
        if pending.floor >= self.project.floors.len() {
            self.status = "Öneri artık geçerli değil: kat silinmiş.".into();
            return;
        }
        let list: Vec<Op> = pending.items.into_iter().filter(|i| i.0).map(|i| i.1).collect();
        self.commit();
        let report = ops::apply(&mut self.project, pending.floor, &list, pending.all_floors);
        self.floor = pending.floor;
        self.selection.clear();
        self.canvas.reset();
        self.commit();
        self.status = match (report.done.len(), report.failed.len()) {
            (0, _) => "Değişiklik uygulanamadı; plan aynı kaldı.".into(),
            (n, 0) => format!("{n} değişiklik uygulandı. Ctrl+Z ile geri alabilirsiniz."),
            (n, f) => format!("{n} değişiklik uygulandı, {f} tanesi uygulanamadı. Ctrl+Z ile geri alabilirsiniz."),
        };
        self.ops_report = Some(report.text());
    }

    pub fn ai_cancel(&mut self) {
        self.ai_pending = None;
        if let Some((true, text)) = self.ai_history.pop() {
            self.ai_text = text;
        }
        self.status = "İstek iptal edildi.".into();
    }

    pub(crate) fn save_ai_settings(&mut self) {
        if let Some(p) = &self.ai_file {
            if let Err(e) = self.ai.save(p) {
                self.status = format!("Yapay zekâ ayarları kaydedilemedi: {e}");
            }
        }
    }

    fn ai_poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.ai_pending else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
                return;
            }
            Err(TryRecvError::Disconnected) => Err("İstek yarıda kaldı.".into()),
        };
        self.ai_pending = None;
        self.ai_receive(result);
        ctx.request_repaint();
    }

    /// Sağlayıcıdan gelen sonucu işler.
    pub fn ai_receive(&mut self, result: Result<String, String>) {
        match result {
            Ok(text) => {
                let reply = ai::parse_reply(&text, &self.project.input);
                // Geçmişe ham yanıt girer ki model önceki önerisini görsün.
                self.ai_history.push((false, text));
                self.ai_reply = reply.input;
                self.offer_ops(reply.ops);
                self.status = "Yapay zekâ yanıtı alındı.".into();
            }
            Err(e) => {
                if let Some((true, text)) = self.ai_history.pop() {
                    self.ai_text = text;
                }
                self.status = e.clone();
                self.ai_error = Some(e);
                return;
            }
        }
        self.ai_error = None;
    }

    /// Önerilen programı aktarır; `generate` ise planı da üretir.
    pub fn ai_apply(&mut self, generate: bool) {
        let Some(input) = self.ai_reply.take() else { return };
        self.commit();
        self.project.input = input;
        if generate {
            self.generate_plan();
        } else {
            self.status = "Girdiler aktarıldı; gözden geçirip “Plan oluştur”a basın.".into();
        }
        self.left_tab = LeftTab::Plan;
    }

    fn floors_full(&mut self) -> bool {
        let full = self.project.floors.len() >= MAX_FLOORS;
        if full {
            self.status = format!("En fazla {MAX_FLOORS} kat desteklenir.");
        }
        full
    }

    fn copy_floor(&mut self, from: usize, to: usize) -> Floor {
        let source = self.project.floors[from].clone();
        let project = &mut self.project;
        planner::copy_to_upper(&source, to, &mut || project.new_id())
    }

    /// Etkin katın tam kopyasını en üste yeni kat olarak ekler.
    pub fn duplicate_floor(&mut self) {
        if self.floors_full() {
            return;
        }
        let from = self.floor;
        let to = self.project.floors.len();
        let f = self.copy_floor(from, to);
        self.project.floors.push(f);
        self.floor = to;
        self.selection.clear();
        self.canvas.reset();
        self.commit();
        self.status = format!("{} kopyalandı: {}. Artık bağımsız düzenlenebilir.", floor_name(from), floor_name(to));
    }

    /// Etkin katı üstündeki bütün katlara kopyalar.
    pub fn copy_floor_up(&mut self) {
        let from = self.floor;
        for to in from + 1..self.project.floors.len() {
            let f = self.copy_floor(from, to);
            self.project.floors[to] = f;
        }
        self.selection.clear();
        self.commit();
        self.status = format!("{} üstteki {} kata kopyalandı.", floor_name(from), self.project.floors.len() - 1 - from);
    }

    pub fn clear_floor(&mut self) {
        let k = self.floor;
        self.project.floors[k] = Floor { name: floor_name(k), ..Default::default() };
        self.selection.clear();
        self.canvas.reset();
        self.commit();
        self.status = format!("{} boşaltıldı.", floor_name(k));
    }

    // ------------------------------------------------------------ Seçim eylemleri

    pub fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let sel = std::mem::take(&mut self.selection);
        self.edit_geometry(|f, _| edit::delete(f, &sel));
        self.status = format!("{} nesne silindi.", sel.len());
    }

    pub fn duplicate_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let sel = self.selection.clone();
        let step = (self.project.settings.grid_step * 5.0).max(500.0);
        let mut new = Vec::new();
        self.edit_geometry(|f, id| new = edit::duplicate(f, &sel, pt(step, step), id));
        self.status = format!("{} nesne kopyalandı.", new.len());
        self.selection = new;
    }

    pub fn rotate_selection(&mut self, deg: f64) {
        if let Tool::Furniture(_) = self.tool {
            self.canvas.ghost_rot = (self.canvas.ghost_rot + deg).rem_euclid(360.0);
            return;
        }
        if self.selection.is_empty() {
            return;
        }
        let sel = self.selection.clone();
        let center = edit::selection_center(self.current(), &sel);
        self.edit_geometry(|f, _| edit::rotate(f, &sel, center, deg));
    }

    pub fn scale_selection(&mut self, k: f64) {
        if self.selection.is_empty() || !(0.05..=20.0).contains(&k) {
            return;
        }
        let sel = self.selection.clone();
        let center = edit::selection_center(self.current(), &sel);
        self.edit_geometry(|f, _| crate::shapeedit::scale(f, &sel, center, k));
        self.status = format!("Seçim ×{k:.2} ölçeklendi.");
    }

    pub fn select_all(&mut self) {
        self.selection = edit::all_items(self.current());
        self.tool = Tool::Select;
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.canvas.reset();
        self.view = View::Plan;
        if tool != Tool::Select {
            self.selection.clear();
        }
    }

    // ------------------------------------------------------------ Dışa aktarma

    pub fn sheet_options(&self) -> SheetOptions {
        let mut o = SheetOptions::from_project(&self.project);
        o.draw.furniture = self.layers.furniture;
        o.draw.columns = self.layers.columns;
        o.draw.beams = self.layers.beams;
        o.draw.labels = self.layers.labels;
        o.draw.room_fill = self.layers.room_fill;
        o.draw.auto_dims = self.layers.dims;
        o
    }

    pub fn export_to(&mut self, kind: ExportKind, path: &Path, opt: &SheetOptions) {
        self.commit();
        let p = &self.project;
        let r = match kind {
            ExportKind::Pdf => export::export_pdf(p, opt, path),
            ExportKind::Svg => export::export_svg(p, self.floor, opt, path),
            ExportKind::Dxf => export::export_dxf(p, self.floor, opt, path),
            ExportKind::Png | ExportKind::Jpg => export::export_image(p, self.floor, opt, 200.0, path),
            ExportKind::Csv => export::export_csv(p, path),
        };
        self.status = match r {
            Ok(()) => format!("Dışa aktarıldı: {}", path.display()),
            Err(e) => e,
        };
    }

    fn export_dialog(&mut self, kind: ExportKind, opt: &SheetOptions) {
        let (label, ext) = match kind {
            ExportKind::Pdf => ("PDF", "pdf"),
            ExportKind::Svg => ("SVG", "svg"),
            ExportKind::Dxf => ("DXF", "dxf"),
            ExportKind::Png => ("PNG", "png"),
            ExportKind::Jpg => ("JPG", "jpg"),
            ExportKind::Csv => ("CSV", "csv"),
        };
        let name = format!("{}.{ext}", safe_name(&self.project.name));
        if let Some(p) = crate::platform::save_dialog(label, &[ext], name) {
            self.export_to(kind, &p, opt);
        }
    }

    // ------------------------------------------------------------ Arayüz

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // Kısayol düzenleyici tuş beklerken hiçbir kısayol çalışmaz.
        if self.modeler.key_editor.capture.is_some() {
            return;
        }
        let cmd = Modifiers::COMMAND;
        let key = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if key(cmd, Key::N) {
            self.request(Pending::New);
        }
        if key(cmd, Key::O) {
            self.request(Pending::Open);
        }
        if key(cmd | Modifiers::SHIFT, Key::S) {
            self.save_as();
        }
        if key(cmd, Key::S) {
            self.save();
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        // Çizim sürerken rakamlar ölçü girişidir (araç ve görünüm kısayollarından önce).
        self.typed_input(ctx);
        if key(cmd | Modifiers::SHIFT, Key::Z) || key(cmd, Key::Y) {
            self.redo();
        }
        if key(cmd, Key::Z) {
            self.undo();
        }
        // 3B Modelleme tuşları (Ctrl+A, Ctrl+D, Del, Esc, F ...) Kısayol düzenleyiciden yönetilir.
        if self.view != View::Modeler {
            if key(cmd, Key::A) {
                self.select_all();
            }
            if key(cmd, Key::D) {
                self.duplicate_selection();
            }
        }
        // Ctrl+C / Ctrl+V sistem panosu olayları olarak gelir.
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::Copy if self.view == View::Plan && !self.selection.is_empty() => {
                    self.canvas.clipboard = self.selection.clone();
                    ctx.copy_text("evplan-secim".into());
                    self.status = "Seçim kopyalandı (Ctrl+V ile yapıştırın).".into();
                }
                egui::Event::Paste(_) if self.view == View::Plan && !self.canvas.clipboard.is_empty() => {
                    self.selection = self.canvas.clipboard.clone();
                    self.duplicate_selection();
                }
                _ => {}
            }
        }
        // Düzenleme ve araç tuşları yalnız 2B planda; 3B’de W/A/S/D yürüme içindir.
        if self.view == View::Plan {
        if key(Modifiers::NONE, Key::Delete) || key(Modifiers::NONE, Key::Backspace) {
            self.delete_selection();
        }
        if key(Modifiers::NONE, Key::Escape) {
            if self.canvas.busy() {
                self.canvas.reset();
            } else if self.tool != Tool::Select {
                self.set_tool(Tool::Select);
            } else {
                self.selection.clear();
            }
        }
        if key(Modifiers::NONE, Key::Enter) {
            self.finish_polygon();
        }
        for (k, t) in [
            (Key::V, Tool::Select),
            (Key::H, Tool::Pan),
            (Key::W, Tool::Wall),
            (Key::Y, Tool::ArcWall),
            (Key::O, Tool::CircleWall),
            (Key::L, Tool::Line),
            (Key::D, Tool::Rectangle),
            (Key::K, Tool::Square),
            (Key::C, Tool::Circle),
            (Key::P, Tool::Polygon),
            (Key::M, Tool::Dimension),
            (Key::G, Tool::Angle),
            (Key::T, Tool::Trim),
            (Key::E, Tool::Extend),
            (Key::U, Tool::Column),
            (Key::B, Tool::Beam),
            (Key::J, Tool::Fillet),
            (Key::N, Tool::Chamfer),
            (Key::I, Tool::Corner),
        ] {
            if key(Modifiers::NONE, k) {
                self.set_tool(t);
            }
        }
        if key(Modifiers::SHIFT, Key::R) {
            self.rotate_selection(-90.0);
        }
        if key(Modifiers::NONE, Key::R) {
            self.rotate_selection(90.0);
        }
        }
        if key(Modifiers::NONE, Key::G) {
            self.project.settings.grid_visible = !self.project.settings.grid_visible;
        }
        if self.view != View::Modeler && key(Modifiers::NONE, Key::F) {
            self.camera.fit_requested = true;
            self.view3d.refit();
            self.modeler.refit();
        }
        if key(Modifiers::NONE, Key::Num4) {
            self.view = View::Modeler;
        }
        if key(Modifiers::NONE, Key::Num2) {
            self.view = View::Plan;
        }
        if key(Modifiers::NONE, Key::Num3) {
            self.view = View::Model;
        }
    }

    pub(super) fn file_menu(&mut self, ui: &mut egui::Ui) {
        if menu_item(ui, Icon::New, "Yeni proje", "Ctrl+N") {
            self.request(Pending::New);
        }
        if menu_item(ui, Icon::Open, "Aç…", "Ctrl+O") {
            self.request(Pending::Open);
        }
        if menu_item(ui, Icon::Save, "Kaydet", "Ctrl+S") {
            self.save();
        }
        if menu_item(ui, Icon::SaveAs, "Farklı kaydet…", "Ctrl+Shift+S") {
            self.save_as();
        }
        ui.separator();
        if menu_item(ui, Icon::Info, "Proje bilgileri…", "") {
            self.show_info = true;
        }
        if menu_item(ui, Icon::Print, "Yazdırma önizlemesi…", "") {
            self.open_preview();
        }
        icons::submenu(ui, Icon::Export, "Dışa aktar", |ui| {
            for (text, kind) in [
                ("PDF (tüm katlar + raporlar)…", ExportKind::Pdf),
                ("SVG (etkin kat)…", ExportKind::Svg),
                ("DXF (etkin kat)…", ExportKind::Dxf),
                ("PNG görseli…", ExportKind::Png),
                ("JPG görseli…", ExportKind::Jpg),
                ("Metraj ve maliyet CSV…", ExportKind::Csv),
            ] {
                if menu_item(ui, Icon::Export, text, "") {
                    let opt = self.sheet_options();
                    self.export_dialog(kind, &opt);
                }
            }
        });
        ui.separator();
        if menu_item(ui, Icon::Exit, "Çıkış", "") {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub(super) fn edit_menu(&mut self, ui: &mut egui::Ui) {
        if menu_item(ui, Icon::Undo, "Geri al", "Ctrl+Z") {
            self.undo();
        }
        if menu_item(ui, Icon::Redo, "Yinele", "Ctrl+Y") {
            self.redo();
        }
        ui.separator();
        if menu_item(ui, Icon::SelectAll, "Tümünü seç", "Ctrl+A") {
            self.select_all();
        }
        if menu_item(ui, Icon::Duplicate, "Çoğalt", "Ctrl+D") {
            self.duplicate_selection();
        }
        if menu_item(ui, Icon::Rotate, "Döndür 90°", "R") {
            self.rotate_selection(90.0);
        }
        if menu_item(ui, Icon::Delete, "Sil", "Del") {
            self.delete_selection();
        }
        ui.separator();
        if menu_item(ui, Icon::Mirror, "Planı aynala", "") {
            self.mirror_plan();
        }
    }

    pub(super) fn view_menu(&mut self, ui: &mut egui::Ui) {
        if menu_item(ui, Icon::Plan, "2B plan", "2") {
            self.view = View::Plan;
        }
        if menu_item(ui, Icon::Model, "3B model", "3") {
            self.view = View::Model;
        }
        if menu_item(ui, Icon::Model, "3B modelleme", "4") {
            self.view = View::Modeler;
        }
        if menu_item(ui, Icon::Fit, "Ekrana sığdır", "F") {
            self.camera.fit_requested = true;
            self.view3d.refit();
            self.modeler.refit();
        }
        ui.separator();
        ui.checkbox(&mut self.project.settings.grid_visible, "Izgara (G)");
        self.grid_style_ui(ui, false);
        ui.checkbox(&mut self.layers.furniture, "Mobilyalar");
        ui.checkbox(&mut self.layers.columns, "Kolonlar");
        ui.checkbox(&mut self.layers.beams, "Kirişler");
        ui.checkbox(&mut self.layers.labels, "Oda etiketleri");
        ui.checkbox(&mut self.layers.room_fill, "Zemin renkleri");
        ui.checkbox(&mut self.layers.dims, "Otomatik dış ölçüler");
        ui.separator();
        let mut dark = self.dark;
        if ui.checkbox(&mut dark, "Koyu tema").changed() {
            self.set_dark(dark);
        }
        ui.separator();
        ui.label("Dil / Language");
        let cur = crate::i18n::lang();
        if ui.radio(cur == crate::i18n::Lang::Tr, "Türkçe").clicked() && cur != crate::i18n::Lang::Tr {
            self.set_language(crate::i18n::Lang::Tr);
        }
        if ui.radio(cur == crate::i18n::Lang::En, "English").clicked() && cur != crate::i18n::Lang::En {
            self.set_language(crate::i18n::Lang::En);
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Dosya", |ui| self.file_menu(ui));
            ui.menu_button("Düzen", |ui| self.edit_menu(ui));
            ui.menu_button("Görünüm", |ui| self.view_menu(ui));
            ui.menu_button("Yardım", |ui| {
                if menu_item(ui, Icon::Help, "Hakkında ve kısayollar", "") {
                    self.show_about = true;
                }
            });
            ui.separator();
            for (view, icon, text) in [(View::Plan, Icon::Plan, "2B Plan"), (View::Model, Icon::Model, "3B Model"), (View::Modeler, Icon::Duplicate, "3B Modelleme")] {
                if icons::button(ui, icon, text, "", self.view == view).clicked() {
                    self.view = view;
                }
            }
            ui.separator();
            let name = format!("{}{}", self.project.name, if self.is_dirty() { " •" } else { "" });
            ui.label(RichText::new(name).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("Yayıncı: {PUBLISHER}")).small().color(Color32::GRAY));
                let (icon, text) = if self.dark { (Icon::Sun, "Açık tema") } else { (Icon::Moon, "Koyu tema") };
                if icons::button(ui, icon, text, "", false).clicked() {
                    self.set_dark(!self.dark);
                }
            });
        });
    }

    fn tool_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.add(Ribbon::new(Icon::New, "Yeni")).on_hover_text("Ctrl+N").clicked() {
                self.request(Pending::New);
            }
            if ui.add(Ribbon::new(Icon::Open, "Aç")).on_hover_text("Ctrl+O").clicked() {
                self.request(Pending::Open);
            }
            if ui.add(Ribbon::new(Icon::Save, "Kaydet")).on_hover_text("Ctrl+S").clicked() {
                self.save();
            }
            ui.separator();
            if ui.add_enabled(self.history.can_undo(), Ribbon::new(Icon::Undo, "Geri")).on_hover_text("Ctrl+Z").clicked() {
                self.undo();
            }
            if ui.add_enabled(self.history.can_redo(), Ribbon::new(Icon::Redo, "İleri")).on_hover_text("Ctrl+Y").clicked() {
                self.redo();
            }
            ui.separator();
            if self.view == View::Modeler {
                if ui.add(Ribbon::new(Icon::Fit, "Sığdır")).on_hover_text("F").clicked() {
                    self.modeler.refit();
                }
                return;
            }
            for (t, k) in [
                (Tool::Select, "V"),
                (Tool::Pan, "H"),
                (Tool::Wall, "W"),
                (Tool::ArcWall, "Y"),
                (Tool::CircleWall, "O"),
                (Tool::Line, "L"),
                (Tool::Rectangle, "D"),
                (Tool::Square, "K"),
                (Tool::Circle, "C"),
                (Tool::Polygon, "P"),
                (Tool::Dimension, "M"),
                (Tool::Angle, "G"),
                (Tool::Trim, "T"),
                (Tool::Extend, "E"),
                (Tool::Column, "U"),
                (Tool::Beam, "B"),
                (Tool::Fillet, "J"),
                (Tool::Chamfer, "N"),
                (Tool::Corner, "I"),
            ] {
                if ui.add(Ribbon::new(Icon::of(t), &t.label()).selected(self.tool == t)).on_hover_text(format!("{} ({k})", t.hint())).clicked() {
                    self.set_tool(t);
                }
            }
            ui.separator();
            if ui.add(Ribbon::new(Icon::Fit, "Sığdır")).on_hover_text("F").clicked() {
                self.camera.fit_requested = true;
                self.view3d.refit();
            }
            ui.separator();
            if ui.add(Ribbon::new(Icon::Ai, "Yapay zekâ").selected(self.left_tab == LeftTab::Assistant && self.assistant_ai)).on_hover_text("Yapay zekâ asistanını aç").clicked() {
                self.left_tab = LeftTab::Assistant;
                self.assistant_ai = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            let modeling = self.view == View::Modeler;
            let s = &mut self.project.settings;
            icons::mark(ui, Icon::Ruler);
            ui.label("Birim");
            egui::ComboBox::from_id_salt("unit").width(50.0).selected_text(s.unit.label()).show_ui(ui, |ui| {
                for u in Unit::ALL {
                    ui.selectable_value(&mut s.unit, u, u.label());
                }
            });
            if icons::button(ui, Icon::Grid, "Izgara", "", s.grid_visible).clicked() {
                s.grid_visible = !s.grid_visible;
            }
            if icons::button(ui, Icon::GridSnap, "Izgaraya yakala", "", s.grid_snap).clicked() {
                s.grid_snap = !s.grid_snap;
            }
            if icons::button(ui, Icon::ObjectSnap, "Nesneye yakala", "", s.object_snap).clicked() {
                s.object_snap = !s.object_snap;
            }
            let mut step = s.unit.from_mm(s.grid_step);
            icons::mark(ui, Icon::Step);
            ui.label("Adım");
            if ui.add(egui::DragValue::new(&mut step).speed(s.unit.from_mm(10.0)).suffix(format!(" {}", s.unit.label()))).changed() {
                s.grid_step = s.unit.to_mm(step).clamp(10.0, 5000.0);
            }
            ui.separator();
            if modeling {
                return;
            }
            match self.tool {
                Tool::Wall | Tool::ArcWall | Tool::CircleWall => {
                    let mut t = s.unit.from_mm(s.wall_thickness);
                    icons::mark(ui, Icon::Thickness);
                    ui.label("Duvar kalınlığı");
                    if ui.add(egui::DragValue::new(&mut t).speed(s.unit.from_mm(5.0)).suffix(format!(" {}", s.unit.label()))).changed() {
                        s.wall_thickness = s.unit.to_mm(t).clamp(50.0, 600.0);
                    }
                    egui::ComboBox::from_id_salt("wkind").selected_text(self.wall_kind.map_or("İç duvar (kalınlık yukarıdan)", WallKind::label)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.wall_kind, None, "İç duvar (kalınlık yukarıdan)");
                        ui.selectable_value(&mut self.wall_kind, Some(WallKind::Exterior), "Dış duvar (25 cm)");
                        ui.selectable_value(&mut self.wall_kind, Some(WallKind::Railing), "Korkuluk");
                        ui.selectable_value(&mut self.wall_kind, Some(WallKind::Garden), "Site duvarı (bahçe)");
                    });
                }
                Tool::Fillet | Tool::Chamfer => {
                    let mut v = s.unit.from_mm(s.corner_size);
                    icons::mark(ui, Icon::Thickness);
                    ui.label(if self.tool == Tool::Fillet { "Yarıçap" } else { "Pah uzaklığı" });
                    if ui.add(egui::DragValue::new(&mut v).speed(s.unit.from_mm(10.0)).suffix(format!(" {}", s.unit.label()))).changed() {
                        s.corner_size = s.unit.to_mm(v).clamp(10.0, 20_000.0);
                    }
                }
                Tool::Rectangle | Tool::Square => {
                    if icons::button(ui, Icon::Wall, "Duvar olarak çiz", "", self.rect_as_walls).clicked() {
                        self.rect_as_walls = !self.rect_as_walls;
                    }
                }
                Tool::Select if !self.selection.is_empty() => {
                    ui.label(format!("{} seçili", self.selection.len()));
                    ui.add(egui::DragValue::new(&mut self.rotate_angle).suffix("°").range(-360.0..=360.0));
                    if icons::button(ui, Icon::Rotate, "Döndür", "", false).clicked() {
                        self.rotate_selection(self.rotate_angle);
                    }
                    if icons::button(ui, Icon::Duplicate, "Kopyala", "", false).clicked() {
                        self.duplicate_selection();
                    }
                    if icons::button(ui, Icon::Delete, "Sil", "", false).clicked() {
                        self.delete_selection();
                    }
                }
                _ => {}
            }
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let u = self.unit();
            if self.view == View::Plan {
                let c = self.canvas.cursor;
                ui.monospace(format!("X {:>8}  Y {:>8}", u.format(c.x), u.format(-c.y)));
                ui.label(RichText::new(self.canvas.snap.label()).color(Color32::from_rgb(200, 110, 20)));
                ui.separator();
                ui.label("Giriş:");
                let hint = if self.tool == Tool::Select { "@dx;dy (seçimi taşı)" } else { "x;y · @dx;dy · @boy<açı · boy" };
                let r = ui.add(egui::TextEdit::singleline(&mut self.coord_input).hint_text(hint).desired_width(190.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.submit_coord();
                    r.request_focus();
                }
                ui.separator();
                ui.label(format!("%{:.0}", self.camera.zoom / Camera2D::BASE * 100.0));
            }
            ui.separator();
            let errors = self.issues.iter().filter(|i| i.severity == crate::constraints::Severity::Error).count();
            let warnings = self.issues.iter().filter(|i| i.severity == crate::constraints::Severity::Warning).count();
            let color = if errors > 0 { Color32::from_rgb(222, 68, 58) } else if warnings > 0 { Color32::from_rgb(196, 122, 12) } else { Color32::from_rgb(52, 158, 92) };
            if ui.add(egui::Label::new(RichText::new(format!("{errors} hata · {warnings} uyarı")).color(color)).sense(egui::Sense::click())).clicked() {
                self.right_tab = RightTab::Check;
            }
            ui.separator();
            ui.add(egui::Label::new(&self.status).truncate());
        });
    }

    pub fn open_preview(&mut self) {
        self.commit();
        self.preview = Some(Preview { paper: Paper::A3, scale: self.project.settings.scale, floor: self.floor, page: 0, texture: None });
    }

    fn preview_window(&mut self, ctx: &egui::Context) {
        let Some(mut pv) = self.preview.take() else { return };
        let mut open = true;
        let mut export_now = false;
        let base = self.sheet_options();
        egui::Window::new("Yazdırma önizlemesi").open(&mut open).default_size([760.0, 600.0]).collapsible(false).show(ctx, |ui| {
            let reports = export::report_pages(&self.project);
            let sheets = export::plan_sheets(&self.project);
            let total = sheets.len() + reports.len();
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("paper").width(50.0).selected_text(pv.paper.label()).show_ui(ui, |ui| {
                    for p in Paper::ALL {
                        ui.selectable_value(&mut pv.paper, p, p.label());
                    }
                });
                egui::ComboBox::from_id_salt("scale").width(70.0).selected_text(format!("1:{:.0}", pv.scale)).show_ui(ui, |ui| {
                    for s in export::SCALES {
                        ui.selectable_value(&mut pv.scale, s, format!("1:{s:.0}"));
                    }
                });
                if ui.button("◀").clicked() {
                    pv.page = pv.page.saturating_sub(1);
                }
                ui.label(format!("Sayfa {} / {total}", pv.page + 1));
                if ui.button("▶").clicked() {
                    pv.page = (pv.page + 1).min(total - 1);
                }
                if ui.button("PDF olarak kaydet…").clicked() {
                    export_now = true;
                }
            });
            pv.page = pv.page.min(total - 1);
            pv.floor = sheets.get(pv.page).map_or(self.project.floors.len() - 1, |s| s.0);
            let key = format!("{}-{}-{}-{}", pv.page, pv.paper.label(), pv.scale, self.revision);
            if pv.texture.as_ref().is_none_or(|t| t.0 != key) {
                let opt = SheetOptions { paper: pv.paper, scale: pv.scale, ..base };
                let (page, note) = if pv.page < sheets.len() {
                    let (page, used) = export::sheet(&self.project, sheets[pv.page].0, sheets[pv.page].1, &opt);
                    let note = if (used - pv.scale).abs() > 0.1 { format!("1:{:.0} kâğıda sığmadı; 1:{used:.0} kullanılacak.", pv.scale) } else { String::new() };
                    (page, note)
                } else {
                    let mut reports = reports;
                    (reports.remove(pv.page - sheets.len()), String::new())
                };
                if let Ok(pm) = export::raster::render(&page.prims, page.width, page.height, 4.0) {
                    let img = egui::ColorImage::from_rgba_unmultiplied([pm.width() as usize, pm.height() as usize], pm.data());
                    pv.texture = Some((key, ui.ctx().load_texture("preview", img, egui::TextureOptions::LINEAR), note));
                }
            }
            if let Some((_, tex, note)) = &pv.texture {
                if !note.is_empty() {
                    ui.colored_label(Color32::from_rgb(196, 122, 12), note);
                }
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(egui::Image::new(tex).max_size(ui.available_size()).maintain_aspect_ratio(true));
                });
            }
        });
        if export_now {
            let opt = SheetOptions { paper: pv.paper, scale: pv.scale, ..base };
            self.export_dialog(ExportKind::Pdf, &opt);
        }
        if open {
            self.preview = Some(pv);
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(path) = self.recovery.clone() {
            egui::Modal::new(egui::Id::new("recover")).show(ctx, |ui| {
                ui.heading("Kurtarılabilir çalışma bulundu");
                ui.label("Son oturumdan kaydedilmemiş bir otomatik yedek var.");
                ui.horizontal(|ui| {
                    if ui.button("Geri yükle").clicked() {
                        self.open_path(&path);
                        if self.status.starts_with("Açıldı") {
                            self.saved_json.clear();
                            self.status = "Otomatik yedek geri yüklendi. Kalıcı olması için kaydedin.".into();
                        }
                        self.recovery = None;
                    }
                    if ui.button("Sil").clicked() {
                        self.clear_autosave();
                        self.recovery = None;
                    }
                });
            });
        }
        if let Some(what) = self.pending {
            egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
                ui.heading("Kaydedilmemiş değişiklikler");
                ui.label("Devam etmeden önce projeyi kaydetmek ister misiniz?");
                ui.horizontal(|ui| {
                    if ui.button("Kaydet").clicked() && self.save() {
                        self.pending = None;
                        self.perform(what);
                    }
                    if ui.button("Kaydetme").clicked() {
                        self.pending = None;
                        self.clear_autosave();
                        self.perform(what);
                    }
                    if ui.button("Vazgeç").clicked() {
                        self.pending = None;
                    }
                });
            });
        }
        let mut open = self.show_info;
        egui::Window::new("Proje bilgileri").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("info").num_columns(2).show(ui, |ui| {
                ui.label("Proje adı");
                ui.text_edit_singleline(&mut self.project.name);
                ui.end_row();
                ui.label("İşveren");
                ui.text_edit_singleline(&mut self.project.client);
                ui.end_row();
                ui.label("Oluşturan");
                ui.text_edit_singleline(&mut self.project.creator);
                ui.end_row();
                ui.label("Yayıncı");
                ui.label(PUBLISHER);
                ui.end_row();
                ui.label("Notlar");
                ui.text_edit_multiline(&mut self.project.notes);
                ui.end_row();
            });
        });
        self.show_info = open;
        let mut open = self.show_about;
        egui::Window::new("Hakkında").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.heading(APP_NAME);
            ui.label(format!("Sürüm {APP_VERSION}"));
            ui.label(format!("Yayıncı ve oluşturucu: {PUBLISHER}"));
            ui.separator();
            ui.strong("Kısayollar");
            egui::Grid::new("keys").striped(true).num_columns(2).show(ui, |ui| {
                for (k, v) in [
                    ("Ctrl+N / O / S", "Yeni / Aç / Kaydet"),
                    ("Ctrl+Z / Y", "Geri al / Yinele"),
                    ("Ctrl+A / C / V / D", "Tümünü seç / Kopyala / Yapıştır / Çoğalt"),
                    ("V H W L", "Seç, Kaydır, Duvar, Çizgi"),
                    ("Y / O", "Yay duvar / Daire duvar"),
                    ("Rakam + Enter", "Çizerken boy veya yarıçap"),
                    ("D K C P", "Dikdörtgen, Kare, Çember, Çokgen"),
                    ("M T E", "Ölçü, Kes, Uzat"),
                    ("R / Shift+R", "90° döndür"),
                    ("G / F", "Izgara / Ekrana sığdır"),
                    ("2 / 3 / 4", "2B plan / 3B model / 3B modelleme"),
                    ("Fare tekeri", "Yakınlaştır"),
                    ("Orta tuş sürükle", "Tuvali kaydır"),
                ] {
                    ui.monospace(k);
                    ui.label(v);
                    ui.end_row();
                }
            });
            ui.separator();
            ui.label(RichText::new(crate::constraints::DISCLAIMER).small());
            ui.label(RichText::new("DejaVu Sans yazı tipi kendi lisansıyla dağıtılır (assets/DejaVu-LICENSE.txt).").small());
        });
        self.show_about = open;
    }

    /// Tüm arayüzü çizer (testlerden de çağrılır).
    /// Web sürümünde tarayıcı dosya seçicisinden gelenleri işler.
    fn poll_picked(&mut self, ctx: &egui::Context) {
        use crate::platform::{pick_waiting, take_picked, Pick};
        if let Some((name, bytes)) = take_picked(Pick::Project) {
            self.open_bytes(&name, &bytes);
        }
        if let Some((name, bytes)) = take_picked(Pick::Image) {
            match self.add_texture_bytes(&name, &bytes) {
                Ok(f) => self.picked_texture = Some(f),
                Err(e) => self.status = e,
            }
        }
        if pick_waiting() {
            egui::Area::new(egui::Id::new("pick_wait")).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).order(egui::Order::Foreground).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.heading("Dosya seç");
                    ui.label("Dosya seçiciyi açmak için ekrana bir kez daha dokunun.");
                });
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        if self.picked_texture.is_some() {
            ctx.request_repaint();
        }
    }

    /// Küçük ekranlarda (telefon/tablet) arayüzü ekrana sığacak şekilde küçültür.
    #[cfg(target_arch = "wasm32")]
    fn auto_scale(&self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        let width = ctx.screen_rect().width() * zoom;
        let target = (width / 1100.0).clamp(0.5, 1.0);
        if (target - zoom).abs() > 0.03 {
            ctx.set_zoom_factor(target);
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        self.auto_scale(ctx);
        self.poll_picked(ctx);
        if ctx.style().visuals.dark_mode != self.dark {
            ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            self.commit();
            if self.is_dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending = Some(Pending::Close);
            } else if self.recovery.is_none() {
                self.clear_autosave();
            }
        }
        if self.pending.is_none() && self.recovery.is_none() {
            self.shortcuts(ctx);
        }
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            self.menu_bar(ui);
            self.tool_bar(ui);
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| self.status_bar(ui));
        if self.view == View::Modeler {
            egui::SidePanel::left("model_left").default_width(270.0).width_range(230.0..=420.0).show(ctx, |ui| self.model_left(ui));
            egui::SidePanel::right("model_right").default_width(190.0).width_range(150.0..=480.0).show(ctx, |ui| self.model_right(ui));
        } else {
            egui::SidePanel::left("left").default_width(270.0).width_range(230.0..=420.0).show(ctx, |ui| self.left_panel(ui));
            egui::SidePanel::right("right").default_width(310.0).width_range(260.0..=560.0).show(ctx, |ui| self.right_panel(ui));
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.view {
            View::Plan => self.canvas_ui(ui),
            View::Model => self.view3d_ui(ui),
            View::Modeler => self.modeler_ui(ui),
        });
        self.preview_window(ctx);
        self.dialogs(ctx);
        self.ai_poll(ctx);

        // Sürükleme ve yazım bittiğinde değişikliği geçmişe al.
        let interacting = ctx.input(|i| i.pointer.any_down()) || ctx.wants_keyboard_input() || self.canvas.dragging();
        if !interacting {
            self.commit();
        }
        let title = format!("{}{} — {} · {PUBLISHER}", self.project.name, if self.is_dirty() { " *" } else { "" }, crate::i18n::t(APP_NAME));
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

pub fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    let t = t.trim();
    if t.is_empty() {
        "proje".into()
    } else {
        t.to_string()
    }
}

pub fn setup_style(ctx: &egui::Context) {
    crate::i18n::install();
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("dejavu".into(), std::sync::Arc::new(egui::FontData::from_static(crate::export::font::FONT)));
    // Türkçe karakter ve simgeler için yedek yazı tipi.
    for family in fonts.families.values_mut() {
        family.push("dejavu".into());
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(7.0, 3.0);
    });
}

impl eframe::App for EvApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let time = ctx.input(|i| i.time);
        self.autosave(time);
        self.show(ctx);
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
    }
}
