use eframe::egui;
use reqwest::blocking::Client;
use serde::Deserialize;
use std::{collections::{HashMap, HashSet}, sync::mpsc::{self, Receiver, Sender}};
use std::thread;

const API: &str = "https://segra.tv/api";
const BG: egui::Color32 = egui::Color32::from_rgb(21, 35, 47);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(23, 31, 42);
const SURFACE_HI: egui::Color32 = egui::Color32::from_rgb(19, 39, 51);
const GOLD: egui::Color32 = egui::Color32::from_rgb(254, 203, 0);
const MUTED: egui::Color32 = egui::Color32::from_rgb(157, 177, 190);
const WHITE: egui::Color32 = egui::Color32::from_rgb(241, 247, 249);
const CLIP_ID: &str = "b352a3e4-6922-45d9-915b-d78e1369d5b8";
const CLIP_NANO_ID: &str = "43MaiygUPxd8";
const CLIP_URL: &str = "https://cdn.segra.tv/videos/83c39d1e-38cf-4016-8fad-7b596b8c9f1b/b352a3e4-6922-45d9-915b-d78e1369d5b8.mp4";
const CLIP_THUMB: &str = "https://cdn.segra.tv/thumbnails/83c39d1e-38cf-4016-8fad-7b596b8c9f1b/b352a3e4-6922-45d9-915b-d78e1369d5b8.jpg";

#[derive(Clone, Debug, Deserialize)]
struct Game { name: String, #[serde(default)] igdb: Option<Igdb> }
#[derive(Clone, Debug, Deserialize)]
struct Igdb { #[serde(default)] name: String, #[serde(default)] cover_image_id: Option<String> }
#[derive(Clone, Debug, Deserialize)]
struct User { #[serde(default)] username: Option<String>, #[serde(default)] email: Option<String> }
#[derive(Clone)]
enum ResultMsg { Games(Vec<Game>), Cover(String, Vec<u8>), People(Vec<Person>), Auth(Option<User>), Clip(ClipData), Commented(Comment), Liked(bool), Info(String), Error(String) }
#[derive(Clone, Debug, Deserialize)]
struct ClipData { #[serde(default)] title: String, #[serde(default)] views: u64, #[serde(default)] user_has_liked: bool, #[serde(default)] comments: Vec<Comment>, #[serde(default)] likes_count: Vec<Count> }
#[derive(Clone, Debug, Deserialize)]
struct Comment { #[serde(default)] content: String, #[serde(default)] profiles: Option<CommentUser> }
#[derive(Clone, Debug, Deserialize)]
struct CommentUser { #[serde(default)] username: String }
#[derive(Clone, Debug, Deserialize)]
struct Count { #[serde(default)] count: u64 }
#[derive(Clone, Debug, Deserialize)]
struct Person { id: String, username: String }
#[derive(Clone, Copy, PartialEq)]
enum Tab { Home, Games, Clips, People, Account }

struct SegraApp {
    tx: Sender<ResultMsg>, rx: Receiver<ResultMsg>,
    tab: Tab, query: String, email: String, password: String, people_query: String, clip_id: String,
    games: Vec<Game>, people: Vec<Person>, covers: HashMap<String, egui::TextureHandle>,
    requested_covers: HashSet<String>, user: Option<User>, status: String, busy: bool,
    home_loaded: bool, api: Client, logo: egui::TextureHandle, clip: Option<ClipData>, comment: String, thumbnail: Option<egui::TextureHandle>,
}

fn load_logo(cc: &eframe::CreationContext<'_>) -> egui::TextureHandle {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = SURFACE;
    visuals.selection.bg_fill = GOLD;
    visuals.selection.stroke = egui::Stroke::new(1.0, BG);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.inactive.bg_fill = SURFACE_HI;
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(31, 48, 61);
    visuals.widgets.active.bg_fill = GOLD;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, WHITE);
    cc.egui_ctx.set_visuals(visuals);
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("segra-roboto".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/Roboto-Regular.ttf"))));
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segra-roboto".into());
    cc.egui_ctx.set_fonts(fonts);
    let decoded = image::load_from_memory(include_bytes!("../assets/segra-logo.png"))
        .expect("decode Segra logo")
        .into_rgba8();
    let (width, height) = decoded.dimensions();
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        decoded.as_raw(),
    );
    cc.egui_ctx
        .load_texture("segra-logo", image, egui::TextureOptions::LINEAR)
}

fn client() -> Result<Client, String> {
    Client::builder().cookie_store(true).user_agent("SegraAndroid/1.0.1").build().map_err(|e| e.to_string())
}
fn request_games(api: Client, q: String) -> Result<Vec<Game>, String> {
    let mut req = api.get(format!("{API}/games")).query(&[("limit", "30"), ("offset", "0")]);
    if !q.trim().is_empty() { req = req.query(&[("q", q.as_str())]); }
    let value: serde_json::Value = req.send().map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?.json().map_err(|e| e.to_string())?;
    let items = value.get("games").or_else(|| value.get("data")).cloned().unwrap_or(value);
    serde_json::from_value(items).map_err(|e| e.to_string())
}
fn request_people(api: Client, q: String) -> Result<Vec<Person>, String> {
    let value: serde_json::Value = api.get(format!("{API}/users/search")).query(&[("q", q)]).send().map_err(|e|e.to_string())?.error_for_status().map_err(|e|e.to_string())?.json().map_err(|e|e.to_string())?;
    serde_json::from_value(value).map_err(|e|e.to_string())
}
fn post_auth(api: Client, email: String, password: String, login: bool) -> ResultMsg {
    let run = || -> Result<Option<User>, String> {
        let response = api.post(format!("{API}/auth/{}", if login { "login" } else { "register" }))
            .json(&serde_json::json!({"email":email,"password":password})).send().map_err(|e| e.to_string())?;
        let code = response.status();
        let body: serde_json::Value = response.json().unwrap_or_default();
        if !code.is_success() { return Err(body.get("error").and_then(|v| v.as_str()).unwrap_or("Sign-in failed").to_string()); }
        if let Some(u) = body.get("user") { return serde_json::from_value(u.clone()).map(Some).map_err(|e| e.to_string()); }
        Ok(None)
    };
    match run() { Ok(Some(u)) => ResultMsg::Auth(Some(u)), Ok(None) => ResultMsg::Info("Check your email for a verification link.".into()), Err(e) => ResultMsg::Error(e) }
}

impl SegraApp {
    fn load_games(&mut self) {
        self.busy = true; self.status = "Loading games…".into();
        let tx = self.tx.clone(); let q = self.query.clone(); let api=self.api.clone();
        thread::spawn(move || { let result = request_games(api,q); let _ = tx.send(match result { Ok(v) => ResultMsg::Games(v), Err(e) => ResultMsg::Error(e) }); });
    }
    fn login(&mut self, login: bool) {
        self.busy = true; self.status = if login {"Signing in…"} else {"Creating account…"}.into();
        let tx = self.tx.clone(); let e = self.email.clone(); let p = self.password.clone(); let api=self.api.clone();
        thread::spawn(move || { let msg = post_auth(api,e,p,login); let _ = tx.send(msg); });
    }
    fn search_people(&mut self) {
        if self.people_query.trim().is_empty() { self.status="Enter a username to search.".into(); return; }
        self.busy=true; self.status="Searching people…".into();
        let tx=self.tx.clone(); let api=self.api.clone(); let q=self.people_query.clone();
        thread::spawn(move || { let _=tx.send(match request_people(api,q) { Ok(v)=>ResultMsg::People(v),Err(e)=>ResultMsg::Error(e) }); });
    }
    fn logout(&mut self) {
        self.busy = true; let tx = self.tx.clone(); let api=self.api.clone();
        thread::spawn(move || { let result = (|| -> Result<(),String> { api.post(format!("{API}/auth/logout")).send().map_err(|e|e.to_string())?.error_for_status().map_err(|e|e.to_string())?; Ok(()) })(); let _=tx.send(match result {Ok(())=>ResultMsg::Auth(None),Err(e)=>ResultMsg::Error(e)}); });
    }
    fn delete_clip(&mut self) {
        self.busy=true; self.status="Deleting clip…".into();
        let tx=self.tx.clone(); let api=self.api.clone(); let id=self.clip_id.trim().to_string();
        thread::spawn(move || { let result=api.delete(format!("{API}/videos/{id}")).send().map_err(|e|e.to_string()).and_then(|r|r.error_for_status().map(|_|()).map_err(|e|e.to_string())); let _=tx.send(match result {Ok(())=>ResultMsg::Info("Clip deleted.".into()),Err(e)=>ResultMsg::Error(e)}); });
    }

    fn load_clip(&mut self) {
        let tx=self.tx.clone(); let api=self.api.clone();
        thread::spawn(move || {
            let result=(|| -> Result<ClipData,String> { api.get(format!("{API}/videos/{CLIP_ID}")).send().map_err(|e|e.to_string())?.error_for_status().map_err(|e|e.to_string())?.json().map_err(|e|e.to_string()) })();
            let _=tx.send(match result {Ok(v)=>ResultMsg::Clip(v),Err(e)=>ResultMsg::Error(e)});
        });
    }
    fn toggle_like(&mut self) {
        if self.user.is_none() { self.status="Sign in to like this clip.".into(); return; }
        let liked=self.clip.as_ref().map(|v|v.user_has_liked).unwrap_or(false);
        let tx=self.tx.clone();let api=self.api.clone();
        thread::spawn(move || {let r=if liked {api.delete(format!("{API}/videos/{CLIP_ID}/like")).send()} else {api.post(format!("{API}/videos/{CLIP_ID}/like")).send()};let _=tx.send(match r.and_then(|r|r.error_for_status()) {Ok(_)=>ResultMsg::Liked(!liked),Err(e)=>ResultMsg::Error(e.to_string())});});
    }
    fn post_comment(&mut self) {
        let content=self.comment.trim().to_string(); if content.is_empty(){return;} if self.user.is_none(){self.status="Sign in to comment.".into();return;}
        self.busy=true;let tx=self.tx.clone();let api=self.api.clone();
        thread::spawn(move || {let r=api.post(format!("{API}/videos/{CLIP_ID}/comments")).json(&serde_json::json!({"content":content})).send().map_err(|e|e.to_string()).and_then(|r|r.error_for_status().map_err(|e|e.to_string())).and_then(|r|r.json::<Comment>().map_err(|e|e.to_string()));let _=tx.send(match r {Ok(v)=>ResultMsg::Commented(v),Err(e)=>ResultMsg::Error(e)});});
    }

    fn queue_covers(&mut self, games: &[Game]) {
        let missing: Vec<String> = games.iter().filter_map(|game| {
            game.igdb.as_ref()?.cover_image_id.as_ref().filter(|id| self.requested_covers.insert((*id).clone())).cloned()
        }).collect();
        if missing.is_empty() { return; }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let Ok(http) = Client::builder().user_agent("SegraAndroid/1.0.1").build() else { return; };
            for cover_id in missing {
                let url = format!("https://images.igdb.com/igdb/image/upload/t_cover_big/{cover_id}.jpg");
                if let Ok(response) = http.get(url).send().and_then(|response| response.error_for_status()) {
                    if let Ok(bytes) = response.bytes() { let _ = tx.send(ResultMsg::Cover(cover_id, bytes.to_vec())); }
                }
            }
        });
    }

    fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading(egui::RichText::new(title).size(21.0).strong().color(WHITE));
                ui.label(egui::RichText::new(subtitle).size(12.0).color(MUTED));
            });
        });
        ui.add_space(10.0);
    }

    fn game_card(&self, ui: &mut egui::Ui, game: &Game, width: f32) {
        let title = game.igdb.as_ref().map(|g| g.name.as_str()).filter(|s| !s.is_empty()).unwrap_or(&game.name);
        egui::Frame::new().fill(SURFACE).stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(60, 68, 78)))
            .corner_radius(egui::CornerRadius::same(14)).inner_margin(egui::Margin::same(9)).show(ui, |ui| {
                ui.set_width(width);
                let image_size = egui::vec2(width, width * 0.62);
                if let Some(cover_id) = game.igdb.as_ref().and_then(|g| g.cover_image_id.as_ref()) {
                    if let Some(texture) = self.covers.get(cover_id) {
                        ui.add(egui::Image::new(texture).fit_to_exact_size(image_size).corner_radius(egui::CornerRadius::same(10)));
                    } else {
                        Self::cover_placeholder(ui, title, image_size);
                    }
                } else {
                    Self::cover_placeholder(ui, title, image_size);
                }
                ui.add_space(7.0);
                ui.label(egui::RichText::new(title).strong().color(WHITE).size(14.0));
                ui.label(egui::RichText::new("Explore community").color(MUTED).size(11.0));
            });
    }

    fn cover_placeholder(ui: &mut egui::Ui, title: &str, size: egui::Vec2) {
        let colors = [
            egui::Color32::from_rgb(28, 90, 89), egui::Color32::from_rgb(39, 65, 106),
            egui::Color32::from_rgb(78, 54, 93), egui::Color32::from_rgb(37, 88, 108),
        ];
        let slot = title.bytes().fold(0usize, |sum, b| sum.wrapping_add(b as usize)) % colors.len();
        egui::Frame::new().fill(colors[slot]).corner_radius(egui::CornerRadius::same(10)).show(ui, |ui| {
            ui.set_min_size(size);
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(title.chars().take(2).collect::<String>().to_uppercase()).size(29.0).strong().color(GOLD));
            });
        });
    }
}

impl eframe::App for SegraApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx=ui.ctx().clone();
        while let Ok(msg)=self.rx.try_recv(){ self.busy=false; match msg {
            ResultMsg::Games(v)=>{self.queue_covers(&v);self.games=v;self.status=format!("{} games",self.games.len());},
            ResultMsg::Cover(id,bytes)=>if let Ok(img)=image::load_from_memory(&bytes){let d=img.resize_to_fill(480,300,image::imageops::FilterType::Triangle).to_rgba8();let ci=egui::ColorImage::from_rgba_unmultiplied([d.width() as usize,d.height() as usize],d.as_raw());let texture=ctx.load_texture(format!("cover-{id}"),ci,egui::TextureOptions::LINEAR);if id=="__clip__"{self.thumbnail=Some(texture);}else{self.covers.insert(id,texture);}},
            ResultMsg::People(v)=>{self.people=v;self.status=format!("{} people",self.people.len());},
            ResultMsg::Auth(u)=>{self.user=u;self.password.clear();self.status=if self.user.is_some(){"Signed in"}else{"Signed out"}.into();},
            ResultMsg::Clip(v)=>{self.clip=Some(v);self.status="Clip ready".into();},
            ResultMsg::Commented(c)=>{if let Some(v)=&mut self.clip{v.comments.insert(0,c);}self.comment.clear();self.status="Comment posted".into();},
            ResultMsg::Liked(v)=>{if let Some(c)=&mut self.clip{c.user_has_liked=v;}self.status=if v{"Liked clip"}else{"Like removed"}.into();self.load_clip();},
            ResultMsg::Info(s)=>self.status=s,ResultMsg::Error(s)=>self.status=s,
        }}
        if !self.home_loaded {self.home_loaded=true;self.load_games();self.load_clip();}
        egui::Frame::new().fill(SURFACE).inner_margin(egui::Margin::symmetric(14,10)).show(ui,|ui|{
            ui.horizontal(|ui|{
                ui.add(egui::Image::new(&self.logo).fit_to_exact_size(egui::vec2(38.,38.)));
                ui.vertical(|ui|{ui.label(egui::RichText::new("SEGRA").strong().size(18.).color(WHITE));ui.label(egui::RichText::new("PLAY · SHARE · CONNECT").size(9.).color(GOLD));});
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.add(egui::Button::new("Account").corner_radius(egui::CornerRadius::same(12))).clicked(){self.tab=Tab::Account;}});
            });
            ui.add_space(8.);
            ui.horizontal(|ui|{let r=ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search games and communities").desired_width(ui.available_width()-72.));if (r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)))||ui.button("Search").clicked(){self.tab=Tab::Games;self.load_games();}});
        });
        egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(14,14)).show(ui,|ui|{
            egui::ScrollArea::vertical().show(ui,|ui|match self.tab{
                Tab::Home=>{
                    egui::Frame::new().fill(SURFACE).stroke(egui::Stroke::new(1.,egui::Color32::from_rgb(60,68,78))).corner_radius(egui::CornerRadius::same(20)).inner_margin(egui::Margin::same(20)).show(ui,|ui|{
                        ui.label(egui::RichText::new("YOUR NEXT GAME STARTS HERE").size(10.).strong().color(GOLD));ui.add_space(7.);ui.label(egui::RichText::new("Play. Share.\nFind your people.").size(29.).strong().color(WHITE));ui.add_space(8.);ui.label(egui::RichText::new("Discover communities and clips from games you love.").size(13.).color(MUTED));ui.add_space(14.);ui.horizontal(|ui|{if ui.button(egui::RichText::new("Explore games  →").strong().color(BG)).clicked(){self.tab=Tab::Games;self.load_games();}if ui.button("Watch featured clip").clicked(){self.tab=Tab::Clips;}});
                    });
                    ui.add_space(20.);Self::section_title(ui,"Popular games","Find your next community");
                    let games=self.games.iter().take(8).cloned().collect::<Vec<_>>();for pair in games.chunks(2){ui.horizontal(|ui|{let w=(ui.available_width()-46.)/2.;for game in pair{self.game_card(ui,game,w);}});ui.add_space(10.);}
                    if !self.status.is_empty(){ui.label(egui::RichText::new(&self.status).size(11.).color(MUTED));}
                },
                Tab::Games=>{
                    Self::section_title(ui,"Explore games","Browse Segra communities");
                    ui.horizontal(|ui|{let r=ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search games").desired_width(ui.available_width()-72.));if (r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)))||ui.button("Search").clicked(){self.load_games();}});ui.add_space(12.);
                    let games=self.games.clone();for pair in games.chunks(2){ui.horizontal(|ui|{let w=(ui.available_width()-46.)/2.;for game in pair{self.game_card(ui,game,w);}});ui.add_space(10.);}if !self.status.is_empty(){ui.label(egui::RichText::new(&self.status).color(MUTED));}
                },
                Tab::Clips=>{
                    Self::section_title(ui,"Featured clip","From the Segra community");
                    egui::Frame::new().fill(SURFACE).stroke(egui::Stroke::new(1.,egui::Color32::from_rgb(60,68,78))).corner_radius(egui::CornerRadius::same(18)).inner_margin(egui::Margin::same(12)).show(ui,|ui|{
                        if let Some(t)=&self.thumbnail{ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(ui.available_width(),ui.available_width()*0.56)).corner_radius(egui::CornerRadius::same(12)));}else{egui::Frame::new().fill(SURFACE_HI).corner_radius(egui::CornerRadius::same(12)).show(ui,|ui|{ui.set_min_size(egui::vec2(ui.available_width(),180.));ui.centered_and_justified(|ui|{ui.label(egui::RichText::new("▶  SEGRA CLIP").size(18.).strong().color(GOLD));});});}
                        ui.add_space(10.);ui.label(egui::RichText::new(self.clip.as_ref().map(|v|v.title.as_str()).unwrap_or("Perfect Electric")).size(20.).strong().color(WHITE));ui.label(egui::RichText::new("@IamStarky  ·  TEKKEN 8").size(12.).color(MUTED));ui.add_space(12.);
                        ui.horizontal_wrapped(|ui|{let liked=self.clip.as_ref().map(|v|v.user_has_liked).unwrap_or(false);if ui.button(if liked{"♥  Liked"}else{"♡  Like"}).clicked(){self.toggle_like();}let likes=self.clip.as_ref().and_then(|v|v.likes_count.first()).map(|v|v.count).unwrap_or(0);ui.label(egui::RichText::new(format!("{likes} likes")).color(MUTED));if ui.add(egui::Button::new("▶  Watch").fill(SURFACE_HI)).clicked(){ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://segra.tv/video/{CLIP_NANO_ID}/perfect-electric")));}if ui.add(egui::Button::new(egui::RichText::new("⬇  Download clip").color(BG)).fill(GOLD)).clicked(){ui.ctx().open_url(egui::OpenUrl::new_tab(CLIP_URL));}});
                        ui.add_space(12.);ui.separator();ui.label(egui::RichText::new("Comments").strong().size(16.).color(WHITE));ui.horizontal(|ui|{ui.add(egui::TextEdit::singleline(&mut self.comment).hint_text("Write a comment…").desired_width(ui.available_width()-92.));if ui.button("Comment").clicked(){self.post_comment();}});
                        let comments=self.clip.as_ref().map(|v|v.comments.clone()).unwrap_or_default();if comments.is_empty(){ui.label(egui::RichText::new("No comments yet. Start the conversation.").color(MUTED));}for c in comments.iter().take(20){ui.add_space(6.);ui.label(egui::RichText::new(format!("@{}",c.profiles.as_ref().map(|p|p.username.as_str()).unwrap_or("Segra user"))).strong().color(GOLD));ui.label(egui::RichText::new(&c.content).color(WHITE));}
                    });
                    if let Some(c)=&self.clip{ui.add_space(8.);ui.label(egui::RichText::new(format!("{} views · Like and comment require sign-in",c.views)).size(11.).color(MUTED));}
                },
                Tab::People=>{
                    Self::section_title(ui,"Find your people","Search Segra creators");ui.horizontal(|ui|{let r=ui.add(egui::TextEdit::singleline(&mut self.people_query).hint_text("Search usernames").desired_width(ui.available_width()-72.));if (r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)))||ui.button("Search").clicked(){self.search_people();}});ui.add_space(12.);let people=self.people.clone();for p in people{egui::Frame::new().fill(SURFACE).corner_radius(egui::CornerRadius::same(14)).inner_margin(egui::Margin::same(14)).show(ui,|ui|{ui.label(egui::RichText::new(format!("◎  @{}",p.username)).strong().size(16.).color(WHITE));ui.label(egui::RichText::new(format!("Segra creator · {}",p.id)).size(11.).color(MUTED));});ui.add_space(8.);}if !self.status.is_empty(){ui.label(egui::RichText::new(&self.status).color(MUTED));}
                },
                Tab::Account=>{
                    Self::section_title(ui,"Your account","Sign in to join the conversation");egui::Frame::new().fill(SURFACE).corner_radius(egui::CornerRadius::same(18)).inner_margin(egui::Margin::same(16)).show(ui,|ui|{if let Some(user)=&self.user{ui.label(egui::RichText::new(format!("Signed in as {}",user.username.as_deref().or(user.email.as_deref()).unwrap_or("Segra user"))).strong().color(WHITE));ui.add_space(12.);if ui.button("Log out").clicked(){self.logout();}ui.separator();ui.label(egui::RichText::new("Manage your clips").strong().color(WHITE));ui.add(egui::TextEdit::singleline(&mut self.clip_id).hint_text("Clip ID").desired_width(ui.available_width()));if ui.button("Delete my clip").clicked()&&!self.clip_id.trim().is_empty(){self.delete_clip();}}else{ui.add(egui::TextEdit::singleline(&mut self.email).hint_text("Email address").desired_width(ui.available_width()));ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text("Password").desired_width(ui.available_width()));ui.add_space(8.);ui.horizontal(|ui|{if ui.button("Log in").clicked(){self.login(true);}if ui.button("Create account").clicked(){self.login(false);}});ui.add_space(8.);ui.label(egui::RichText::new("Registration may require email confirmation.").size(11.).color(MUTED));}});if !self.status.is_empty(){ui.add_space(8.);ui.label(egui::RichText::new(&self.status).color(MUTED));}
                }
            });
        });
        egui::Frame::new().fill(SURFACE).inner_margin(egui::Margin::symmetric(8,8)).show(ui,|ui|{
            ui.columns(4,|columns|{let items=[("⌂  Home",Tab::Home),("▦  Games",Tab::Games),("▶  Clips",Tab::Clips),("◎  People",Tab::People)];for (column,(label,tab)) in columns.iter_mut().zip(items){let selected=self.tab==tab;if column.add_sized([column.available_width(),40.],egui::Button::new(egui::RichText::new(label).color(if selected{BG}else{MUTED})).selected(selected).corner_radius(egui::CornerRadius::same(12))).clicked(){self.tab=tab;if tab==Tab::Clips&&self.clip.is_none(){self.load_clip();}}}});
        });
        if self.thumbnail.is_none(){let tx=self.tx.clone();let ctx=ctx.clone();let api=self.api.clone();self.thumbnail=Some(ctx.load_texture("clip-thumbnail-loading",egui::ColorImage::example(),egui::TextureOptions::LINEAR));thread::spawn(move||{if let Ok(bytes)=api.get(CLIP_THUMB).send().and_then(|r|r.error_for_status()).and_then(|r|r.bytes()){let _=tx.send(ResultMsg::Cover("__clip__".into(),bytes.to_vec()));}});}
    }
}
#[cfg(not(target_os = "android"))]
fn start() -> eframe::Result {
    let (tx,rx)=mpsc::channel();
    let options=eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([420.,820.]).with_min_inner_size([320.,500.]), ..Default::default() };
    let api=client().expect("HTTP client");
    eframe::run_native("Segra",options,Box::new(move |cc| {
        let logo = load_logo(cc);
        Ok(Box::new(SegraApp{tx,rx,tab:Tab::Home,query:String::new(),email:String::new(),password:String::new(),people_query:String::new(),clip_id:String::new(),games:vec![],people:vec![],user:None,status:"Ready".into(),busy:false,home_loaded:false,covers:HashMap::new(),requested_covers:HashSet::new(),api,logo,clip:None,comment:String::new(),thumbnail:None}))
    }))
}

#[cfg(target_os="android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let options=eframe::NativeOptions { android_app:Some(app), ..Default::default() };
    let (tx,rx)=mpsc::channel();
    let api=client().expect("HTTP client");
    let result=eframe::run_native("Segra",options,Box::new(move |cc| {
        let logo = load_logo(cc);
        Ok(Box::new(SegraApp{tx,rx,tab:Tab::Home,query:String::new(),email:String::new(),password:String::new(),people_query:String::new(),clip_id:String::new(),games:vec![],people:vec![],user:None,status:"Ready".into(),busy:false,home_loaded:false,covers:HashMap::new(),requested_covers:HashSet::new(),api,logo,clip:None,comment:String::new(),thumbnail:None}))
    }));
    if let Err(e)=result { log::error!("Native Segra UI failed: {e}"); }
}

#[cfg(not(target_os="android"))]
pub fn main() { let _=start(); }
