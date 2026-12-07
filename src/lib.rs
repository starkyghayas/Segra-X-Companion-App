use eframe::egui;
use reqwest::blocking::Client;
use serde::Deserialize;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const API: &str = "https://segra.tv/api";

#[derive(Clone, Debug, Deserialize)]
struct Game { name: String, #[serde(default)] igdb: Option<Igdb> }
#[derive(Clone, Debug, Deserialize)]
struct Igdb { #[serde(default)] name: String }
#[derive(Clone, Debug, Deserialize)]
struct User { #[serde(default)] username: Option<String>, #[serde(default)] email: Option<String> }
#[derive(Clone)]
enum ResultMsg { Games(Vec<Game>), People(Vec<Person>), Auth(Option<User>), Info(String), Error(String) }
#[derive(Clone, Debug, Deserialize)]
struct Person { id: String, username: String }
#[derive(Clone, Copy, PartialEq)]
enum Tab { Home, Games, People, Account }

struct SegraApp {
    tx: Sender<ResultMsg>, rx: Receiver<ResultMsg>,
    tab: Tab, query: String, email: String, password: String, people_query: String, clip_id: String,
    games: Vec<Game>, people: Vec<Person>, user: Option<User>, status: String, busy: bool, api: Client,
}

fn client() -> Result<Client, String> {
    Client::builder().cookie_store(true).user_agent("SegraAndroid/1.0").build().map_err(|e| e.to_string())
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
        self.busy = true; self.status = "Searching Segra…".into();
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
}

impl eframe::App for SegraApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.rx.try_recv() { self.busy=false; match msg {
            ResultMsg::Games(v)=>{self.games=v;self.status=format!("{} games",self.games.len());},
            ResultMsg::People(v)=>{self.people=v;self.status=format!("{} people",self.people.len());},
            ResultMsg::Auth(u)=>{self.user=u;self.password.clear();self.status=if self.user.is_some(){"Signed in"}else{"Signed out"}.into();},
            ResultMsg::Info(s)=>self.status=s, ResultMsg::Error(s)=>self.status=s,
        }}
        egui::Panel::top("header").show(ui,|ui|{
            ui.horizontal(|ui| { ui.heading(egui::RichText::new("SEGRA").color(egui::Color32::from_rgb(80,215,177))); ui.label("TV  ·  Community for gaming clips"); });
            ui.separator(); ui.horizontal_wrapped(|ui| { for (label,tab) in [("Home",Tab::Home),("Games",Tab::Games),("People",Tab::People),("Account",Tab::Account)] { if ui.selectable_label(self.tab==tab,label).clicked(){self.tab=tab;} } });
        });
        egui::CentralPanel::default().show(ui,|ui| match self.tab {
            Tab::Home => { ui.add_space(20.); ui.heading("Your gaming community"); ui.label("Discover games and creators on Segra."); ui.add_space(12.); if ui.button("Browse games").clicked(){self.tab=Tab::Games;self.load_games();} ui.add_space(18.); ui.label("This native app connects directly to Segra’s official APIs."); },
            Tab::Games => { ui.heading("Explore games"); ui.horizontal(|ui| { let r=ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search games…").desired_width(ui.available_width()-90.)); if r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)){self.load_games();} if ui.button("Search").clicked(){self.load_games();} }); ui.label(&self.status); egui::ScrollArea::vertical().show(ui,|ui| for game in &self.games { ui.group(|ui| { ui.strong(game.igdb.as_ref().filter(|g|!g.name.is_empty()).map(|g|g.name.as_str()).unwrap_or(&game.name)); ui.label(&game.name); }); }); },
            Tab::People => { ui.heading("Find people"); ui.horizontal(|ui| { let r=ui.add(egui::TextEdit::singleline(&mut self.people_query).hint_text("Search Segra usernames").desired_width(ui.available_width()-90.)); if r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)){self.search_people();} if ui.button("Search").clicked(){self.search_people();} }); ui.label(&self.status); egui::ScrollArea::vertical().show(ui,|ui| for p in &self.people { ui.group(|ui| { ui.strong(format!("@{}",p.username)); ui.label(format!("Segra profile · {}",p.id)); }); }); },
            Tab::Account => { ui.heading("Segra account"); if let Some(user)=&self.user { ui.label(format!("Signed in as {}",user.username.as_deref().or(user.email.as_deref()).unwrap_or("Segra user"))); if ui.button("Log out").clicked(){self.logout();} ui.separator(); ui.label("Delete one of your clips"); ui.add(egui::TextEdit::singleline(&mut self.clip_id).hint_text("Clip ID").desired_width(ui.available_width())); if ui.button("Delete clip").clicked() && !self.clip_id.trim().is_empty(){self.delete_clip();} } else { ui.label("Sign in with your Segra email and password."); ui.add(egui::TextEdit::singleline(&mut self.email).hint_text("Email").desired_width(ui.available_width())); ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text("Password (minimum 6 characters)").desired_width(ui.available_width())); ui.horizontal(|ui| { if ui.button("Log in").clicked(){self.login(true);} if ui.button("Create account").clicked(){self.login(false);} }); ui.label("Registration may require email confirmation on Segra."); } ui.add_space(8.); ui.label(&self.status); },
        });
        egui::Panel::bottom("footer").show(ui,|ui| { ui.horizontal(|ui| { ui.label(if self.busy {"Working…"} else {"Connected to segra.tv"}); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.hyperlink_to("segra.tv","https://segra.tv/");}); }); });
    }
}

fn start() -> eframe::Result {
    let (tx,rx)=mpsc::channel();
    let options=eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([420.,820.]).with_min_inner_size([320.,500.]), ..Default::default() };
    let api=client().expect("HTTP client");
    eframe::run_native("Segra",options,Box::new(move |_cc|Ok(Box::new(SegraApp{tx,rx,tab:Tab::Home,query:String::new(),email:String::new(),password:String::new(),people_query:String::new(),clip_id:String::new(),games:vec![],people:vec![],user:None,status:"Ready".into(),busy:false,api}))))
}

#[cfg(target_os="android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let options=eframe::NativeOptions { android_app:Some(app), ..Default::default() };
    let (tx,rx)=mpsc::channel();
    let api=client().expect("HTTP client");
    let result=eframe::run_native("Segra",options,Box::new(move |_cc|Ok(Box::new(SegraApp{tx,rx,tab:Tab::Home,query:String::new(),email:String::new(),password:String::new(),people_query:String::new(),clip_id:String::new(),games:vec![],people:vec![],user:None,status:"Ready".into(),busy:false,api}))));
    if let Err(e)=result { log::error!("Native Segra UI failed: {e}"); }
}

#[cfg(not(target_os="android"))]
pub fn main() { let _=start(); }
