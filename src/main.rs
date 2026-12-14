#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use caro_iced::{board, engine};
mod ollama;
mod ui_board;

use board::{Board, N, Outcome, Side};
use iced::{Element, Length, Task, Theme, Size, Color, Font};
use iced::widget::{button, column, container, pick_list, row, scrollable, text, text_input, canvas};
use std::{sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::Duration};

fn main() -> iced::Result {
    iced::application(Game::default, Game::update, Game::view)
        .title("Caro Iced — Đấu AI")
        .theme(Theme::Dark)
        .default_font(Font::with_name("Fira Sans"))
        .window(iced::window::Settings {
            size: Size::new(1040.0, 760.0), min_size: Some(Size::new(780.0, 580.0)), ..Default::default()
        }).centered().run()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode { Engine, Ollama, TwoPlayers }
impl Mode {
    const ALL: [Self;3] = [Self::Engine, Self::Ollama, Self::TwoPlayers];
}
impl std::fmt::Display for Mode {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self { Self::Engine=>"Bot Rust (offline)",Self::Ollama=>"AI Ollama",Self::TwoPlayers=>"Hai người" })
    }
}
#[derive(Debug,Clone)]
struct BotReply { pos:usize, source:String }
#[derive(Debug,Clone)]
enum Message {
    Play(usize), New, Undo, SwapSide, Mode(Mode),
    Base(String), Model(String), Test, TestDone(u64,Result<String,String>),
    Done(u64, Option<BotReply>), Retry, Coordinate(String), PlayCoordinate,
}
struct Game {
    board:Board, history:Vec<(usize,Side)>, turn:Side, human:Side, mode:Mode,
    outcome:Outcome, win:Vec<usize>, thinking:bool, generation:u64, cancel:Arc<AtomicBool>,
    config:ollama::Config, status:String, connection:String, test_revision:u64, coordinate:String,
}
impl Default for Game {
    fn default()->Self { Self {
        board:Board::default(),history:Vec::new(),turn:Side::X,human:Side::X,mode:Mode::Engine,
        outcome:Outcome::Playing,win:Vec::new(),thinking:false,generation:0,cancel:Arc::new(AtomicBool::new(false)),
        config:ollama::Config::default(),status:"Sẵn sàng. Bạn đi trước.".into(),connection:"Chưa kiểm tra".into(),test_revision:0,coordinate:String::new(),
    }}
}
fn coordinate(p:usize)->String { format!("{:02}, {:02}",p/N+1,p%N+1) }
fn parse_coord(s:&str)->Option<usize> {
    let (r,c)=s.split_once(',')?;
    let r=r.trim().parse::<usize>().ok()?; let c=c.trim().parse::<usize>().ok()?;
    if (1..=N).contains(&r) && (1..=N).contains(&c) { Some((r-1)*N+c-1) } else {None}
}
impl Game {
    fn ai_turn(&self)->bool { self.mode!=Mode::TwoPlayers && self.turn!=self.human && self.outcome==Outcome::Playing }
    fn human_turn(&self)->bool { self.outcome==Outcome::Playing && !self.thinking && !self.ai_turn() }
    fn stop(&mut self) {
        self.cancel.store(true,Ordering::Relaxed);
        self.cancel=Arc::new(AtomicBool::new(false)); self.generation=self.generation.wrapping_add(1); self.thinking=false;
    }
    fn reset(&mut self)->Task<Message> {
        self.stop(); self.board=Board::default(); self.history.clear(); self.turn=Side::X;
        self.outcome=Outcome::Playing; self.win.clear(); self.coordinate.clear(); self.status="Ván mới".into();
        self.start_ai()
    }
    fn place(&mut self,p:usize)->bool {
        if self.outcome!=Outcome::Playing || !self.board.put(p,self.turn) { return false; }
        self.history.push((p,self.turn)); self.outcome=self.board.outcome(p,self.turn);
        self.win=self.board.winning_line(p,self.turn); self.turn=self.turn.other(); true
    }
    fn play(&mut self,p:usize)->Task<Message> {
        if !self.human_turn() { return Task::none(); }
        if self.place(p) { self.status=format!("Đã đánh tại {}",coordinate(p)); self.coordinate.clear(); self.start_ai() }
        else { self.status="Ô này không hợp lệ hoặc đã có quân.".into(); Task::none() }
    }
    fn can_undo(&self)->bool {
        if self.mode==Mode::TwoPlayers { !self.history.is_empty() }
        else { self.history.iter().any(|&(_,s)|s==self.human) }
    }
    fn undo(&mut self)->Task<Message> {
        if !self.can_undo() {return Task::none();}
        self.stop();
        while let Some((p,s))=self.history.pop() {
            self.board.remove(p);
            if self.mode==Mode::TwoPlayers || s==self.human {break;}
        }
        self.turn=if self.history.len()%2==0 {Side::X} else {Side::O};
        self.outcome=Outcome::Playing; self.win.clear(); self.status="Đã hoàn tác".into();
        self.start_ai()
    }
    fn start_ai(&mut self)->Task<Message> {
        if !self.ai_turn() || self.thinking {return Task::none();}
        self.thinking=true; self.generation=self.generation.wrapping_add(1);
        self.cancel=Arc::new(AtomicBool::new(false));
        let (board,side,mode,config,cancel,id)=(self.board.clone(),self.turn,self.mode,self.config.clone(),self.cancel.clone(),self.generation);
        self.status=if mode==Mode::Ollama {"AI Ollama đang xử lý…".into()} else {"Bot Rust đang suy nghĩ…".into()};
        Task::perform(async move { run_bot(board,side,mode,config,cancel).await },move |reply|Message::Done(id,reply))
    }
    fn invalidate_connection(&mut self) { self.test_revision=self.test_revision.wrapping_add(1); self.connection="Chưa kiểm tra".into(); }
    fn update(&mut self,message:Message)->Task<Message> {
        match message {
            Message::Play(p)=>self.play(p), Message::New=>self.reset(), Message::Undo=>self.undo(),
            Message::SwapSide=>{self.human=self.human.other();self.reset()},
            Message::Mode(m)=>{if m==self.mode {Task::none()}else{self.mode=m;self.reset()}},
            Message::Base(s)=>{self.config.base=s;self.invalidate_connection();Task::none()},
            Message::Model(s)=>{self.config.model=s;self.invalidate_connection();Task::none()},
            Message::Coordinate(s)=>{self.coordinate=s;Task::none()},
            Message::PlayCoordinate=>{
                if let Some(p)=parse_coord(&self.coordinate){self.play(p)}else{self.status="Nhập hàng,cột từ 1–15, ví dụ 8,8".into();Task::none()}
            },
            Message::Test=>{
                self.test_revision=self.test_revision.wrapping_add(1);let id=self.test_revision;let config=self.config.clone();
                self.connection="Đang kiểm tra…".into();
                Task::perform(async move {ollama::test(&config).await},move |r|Message::TestDone(id,r))
            },
            Message::TestDone(id,r)=>{if id==self.test_revision {self.connection=match r{Ok(s)=>s,Err(s)=>format!("Lỗi: {s}")};}Task::none()},
            Message::Retry=>self.start_ai(),
            Message::Done(id,reply)=>{
                if id!=self.generation || !self.thinking || !self.ai_turn(){return Task::none();}
                self.thinking=false;
                match reply {
                    Some(r) if self.place(r.pos)=>{self.status=format!("{} · {}",r.source,coordinate(r.pos));},
                    _=>{self.status="Không lấy được nước đi. Chọn Thử lại hoặc Ván mới.".into();}
                }
                Task::none()
            }
        }
    }
    fn heading(&self)->String {
        match self.outcome {
            Outcome::Draw=>"Hòa cờ".into(),
            Outcome::Won(s) if self.mode==Mode::TwoPlayers=>format!("{} chiến thắng!",s.mark()),
            Outcome::Won(s) if s==self.human=>"Bạn chiến thắng!".into(),
            Outcome::Won(_)=>"AI chiến thắng!".into(),
            Outcome::Playing if self.thinking=>format!("{} đang suy nghĩ",self.turn.mark()),
            Outcome::Playing if self.ai_turn()=>"Đang chờ AI".into(),
            Outcome::Playing=>format!("Lượt {}",self.turn.mark()),
        }
    }
    fn view(&self)->Element<'_,Message> {
        let teal=Color::from_rgb8(82,215,187);
        let muted=Color::from_rgb8(165,180,200);
        let top=row![column![text("CARO  /  AI ARENA").size(28).color(teal),text("15 × 15  •  Freestyle Gomoku  •  v0.2").size(14).color(muted)].spacing(4).width(Length::Fill),
            button("Ván mới").padding([10,18]).on_press(Message::New)].align_y(iced::Alignment::Center).spacing(14);
        let board=canvas(ui_board::BoardView{board:&self.board,last:self.history.last().map(|x|x.0),win:&self.win,interactive:self.human_turn()})
            .width(Length::Fill).height(Length::Fill);
        let left=column![board, text("Chọn một ô trống. Đường thắng được tô xanh.").size(13).color(muted)].spacing(8).width(Length::Fill).height(Length::Fill);
        let undo=button("Hoàn tác").padding(9).on_press_maybe(self.can_undo().then_some(Message::Undo));
        let swap=button("Đổi bên · ván mới").padding(9).on_press_maybe((self.mode!=Mode::TwoPlayers).then_some(Message::SwapSide));
        let mut settings=column![text("TRẬN ĐẤU").size(13).color(teal),text(self.heading()).size(24),
            text(self.status.as_str()).size(14).color(muted),text(format!("{} / {} nước",self.board.count(),N*N)).size(13),
            row![undo,swap].spacing(8),
            text("Đối thủ (đổi = ván mới)").size(14).color(muted),pick_list(Mode::ALL,Some(self.mode),Message::Mode).width(Length::Fill),
        ].spacing(10);
        if self.mode!=Mode::TwoPlayers {
            settings=settings.push(text(format!("Bạn: {}   |   AI: {}",self.human.mark(),self.human.other().mark())).size(15))
                .push(text(if self.mode==Mode::Ollama {"Bot dự phòng: Expert"}else{"Expert · Rất khó"}).size(16).color(teal))
                .push(text(format!("Tối đa {} ply · ngân sách {:.1} giây",engine::MAX_DEPTH,engine::BUDGET_MS as f32/1000.0)).size(13).color(muted));
        }
        if self.mode==Mode::Ollama {
            settings=settings.push(text("KẾT NỐI OLLAMA").size(13).color(teal))
                .push(text_input("http://127.0.0.1:11434",&self.config.base).on_input(Message::Base).padding(8))
                .push(text_input("Tên model",&self.config.model).on_input(Message::Model).padding(8))
                .push(button("Kiểm tra kết nối").padding(8).on_press(Message::Test))
                .push(text(self.connection.as_str()).size(13).color(muted));
        }
        if self.ai_turn() && !self.thinking {settings=settings.push(button("Thử lại AI").on_press(Message::Retry).padding(8));}
        settings=settings.push(text("ĐÁNH BẰNG TỌA ĐỘ").size(13).color(teal))
            .push(row![text_input("8,8",&self.coordinate).on_input(Message::Coordinate).on_submit(Message::PlayCoordinate).padding(8),button("Đánh").padding(8).on_press_maybe(self.human_turn().then_some(Message::PlayCoordinate))].spacing(6))
            .push(text("Hàng, cột: 1–15 · X đi trước").size(12).color(muted));
        let recent=self.history.iter().rev().take(6).enumerate().map(|(i,(p,s))|format!("#{:02}  {}  {}",self.history.len()-i,s.mark(),coordinate(*p))).collect::<Vec<_>>().join("\n");
        settings=settings.push(text("NƯỚC GẦN ĐÂY").size(13).color(teal)).push(text(if recent.is_empty(){"Chưa có nước đi".into()}else{recent}).size(14).color(muted));
        let panel=container(scrollable(settings).height(Length::Fill)).width(290).height(Length::Fill).padding(14).style(container::rounded_box);
        container(column![top,row![left,panel].spacing(20).height(Length::Fill)].spacing(16)).padding(20).width(Length::Fill).height(Length::Fill).into()
    }
}
// Serialize heavy CPU work across reset/undo/mode changes. The gate is
// acquired exclusively on the blocking pool, not on the UI/async executor.
async fn run_cpu<T:Send+'static>(cancel:Arc<AtomicBool>,work:impl FnOnce(&AtomicBool)->T+Send+'static)->Option<T>{
    static ENGINE_GATE:Mutex<()>=Mutex::new(());
    tokio::task::spawn_blocking(move||{
        if cancel.load(Ordering::Relaxed){return None;}
        let _guard=ENGINE_GATE.lock().unwrap_or_else(|poisoned|poisoned.into_inner());
        if cancel.load(Ordering::Relaxed){return None;}
        let value=work(&cancel);
        (!cancel.load(Ordering::Relaxed)).then_some(value)
    }).await.ok().flatten()
}

async fn run_bot(board:Board,side:Side,mode:Mode,config:ollama::Config,cancel:Arc<AtomicBool>)->Option<BotReply> {
    if cancel.load(Ordering::Relaxed){return None;}
    let mut fallback=String::new();
    if mode==Mode::Ollama {
        let snapshot=board.clone();
        let (forced,allowed)=run_cpu(cancel.clone(),move|flag|{
            let forced=engine::forced(&snapshot,side);
            let allowed=if forced.is_none() && !flag.load(Ordering::Relaxed){
                engine::candidates(&snapshot,side,12)
            }else{Vec::new()};
            (forced,allowed)
        }).await?;
        if let Some(pos)=forced {return Some(BotReply{pos,source:"Rust · thắng/chặn bắt buộc".into()});}
        if cancel.load(Ordering::Relaxed){return None;}
        let cancel_wait=async {while !cancel.load(Ordering::Relaxed){tokio::time::sleep(Duration::from_millis(80)).await;}};
        match tokio::select!{result=ollama::choose(&config,&board,side,&allowed)=>result, _=cancel_wait=>return None} {
            Ok(pos)=>return Some(BotReply{pos,source:format!("Ollama · {}",config.model.trim())}),
            Err(e)=>fallback=format!("{e} → "),
        }
    }
    let result=run_cpu(cancel,move|flag|engine::best_move(&board,side,flag)).await.flatten()?;
    Some(BotReply{pos:result.pos,source:format!("{fallback}Rust Expert · sâu {} · {} nút · {} ms",result.depth,result.nodes,result.elapsed_ms)})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test(flavor="current_thread")]
    async fn cancelled_cpu_work_is_skipped(){
        let cancel=Arc::new(AtomicBool::new(true));
        assert_eq!(run_cpu(cancel,|_| 42).await,None);
    }
    #[tokio::test(flavor="current_thread")]
    async fn heavy_cpu_work_is_serialized(){
        use std::sync::atomic::AtomicUsize;
        let active=Arc::new(AtomicUsize::new(0));
        let worker=|active:Arc<AtomicUsize>| async move {
            run_cpu(Arc::new(AtomicBool::new(false)),move|_|{
                assert_eq!(active.fetch_add(1,Ordering::SeqCst),0);
                std::thread::sleep(Duration::from_millis(10));
                assert_eq!(active.fetch_sub(1,Ordering::SeqCst),1);
            }).await
        };
        let (a,b)=tokio::join!(worker(active.clone()),worker(active.clone()));
        assert_eq!((a,b),(Some(()),Some(())));
        assert_eq!(active.load(Ordering::SeqCst),0);
    }
    #[tokio::test(flavor="current_thread")]
    async fn cancellation_during_cpu_work_discards_result(){
        let cancel=Arc::new(AtomicBool::new(false));
        assert_eq!(run_cpu(cancel,|flag|{flag.store(true,Ordering::Relaxed);42}).await,None);
    }
    #[test] fn coordinate_is_one_based(){assert_eq!(parse_coord(" 8,8 "),Some(112));assert_eq!(parse_coord("15,15"),Some(224));for s in ["0,1","16,1","a,1","1,2,3"]{assert!(parse_coord(s).is_none());}}
    #[test] fn stale_result_does_not_change_board(){let mut g=Game::default();let id=g.generation;drop(g.reset());drop(g.update(Message::Done(id,Some(BotReply{pos:0,source:"old".into()}))));assert_eq!(g.board.count(),0);}
    #[test] fn undo_pair_and_turn(){let mut g=Game::default();g.place(112);g.place(113);drop(g.undo());assert_eq!(g.board.count(),0);assert_eq!(g.turn,Side::X);}
}
