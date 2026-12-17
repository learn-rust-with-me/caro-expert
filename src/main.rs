#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use caro_iced::{board, engine};
mod provider;
mod ui_board;
mod arena_theme;

use board::{Board, N, Outcome, Side};
use iced::{Element, Length, Task, Size, Font};
use iced::widget::{button, column, container, pick_list, row, scrollable, slider, text, text_input, canvas};
use std::{sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::Duration};

fn main() -> iced::Result {
    iced::application(Game::default, Game::update, Game::view)
        .title("CARO / AI ARENA — Đấu AI")
        .theme(arena_theme::theme())
        .default_font(Font::with_name("Fira Sans"))
        .window(iced::window::Settings {
            size: Size::new(1200.0, 840.0), min_size: Some(Size::new(900.0, 620.0)), ..Default::default()
        }).centered().run()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode { Engine, AiProvider, TwoPlayers }
impl Mode {
    const ALL: [Self;3] = [Self::Engine, Self::AiProvider, Self::TwoPlayers];
}
impl std::fmt::Display for Mode {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self { Self::Engine=>"Bot Rust (offline)",Self::AiProvider=>"AI Provider (local)",Self::TwoPlayers=>"Hai người" })
    }
}
#[derive(Debug,Clone)]
struct BotReply { pos:usize, source:String }
#[derive(Debug,Clone)]
enum Message {
    Play(usize), New, Undo, SwapSide, Mode(Mode),
    Provider(provider::Provider), ProviderTimeout(provider::RequestTimeout),
    Base(String), Model(String), Test, TestDone(u64,Result<String,String>),
    Done(u64, Option<BotReply>), Retry, DepthChanged(u8),
}
struct Game {
    board:Board, history:Vec<(usize,Side)>, turn:Side, human:Side, mode:Mode,
    outcome:Outcome, win:Vec<usize>, thinking:bool, generation:u64, cancel:Arc<AtomicBool>,
    config:provider::Config, status:String, connection:String, test_revision:u64, max_depth:u8,
}
impl Default for Game {
    fn default()->Self { Self {
        board:Board::default(),history:Vec::new(),turn:Side::X,human:Side::X,mode:Mode::Engine,
        outcome:Outcome::Playing,win:Vec::new(),thinking:false,generation:0,cancel:Arc::new(AtomicBool::new(false)),
        config:provider::Config::default(),status:"Sẵn sàng. Bạn đi trước.".into(),connection:"Chưa kiểm tra".into(),test_revision:0,max_depth:engine::MAX_DEPTH,
    }}
}
fn coordinate(p:usize)->String { format!("{:02}, {:02}",p/N+1,p%N+1) }
// Newest first, left to right. Only real moves from this game are shown.
fn recent_moves(history:&[(usize,Side)]) -> Vec<(usize,usize,Side)> {
    history.iter().enumerate().rev().take(6)
        .map(|(i,&(p,side))|(i+1,p,side)).collect()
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
        self.outcome=Outcome::Playing; self.win.clear(); self.status="Ván mới".into();
        self.start_ai()
    }
    fn place(&mut self,p:usize)->bool {
        if self.outcome!=Outcome::Playing || !self.board.put(p,self.turn) { return false; }
        self.history.push((p,self.turn)); self.outcome=self.board.outcome(p,self.turn);
        self.win=self.board.winning_line(p,self.turn); self.turn=self.turn.other(); true
    }
    fn play(&mut self,p:usize)->Task<Message> {
        if !self.human_turn() { return Task::none(); }
        if self.place(p) { self.status=format!("Đã đánh tại {}",coordinate(p)); self.start_ai() }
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
        self.status=if mode==Mode::AiProvider {format!("{} đang xử lý…", config.provider)} else {"Bot Rust đang suy nghĩ…".into()};
        let max_depth=self.max_depth;
        Task::perform(async move { run_bot(board,side,mode,config,max_depth,cancel).await },move |reply|Message::Done(id,reply))
    }
    fn invalidate_connection(&mut self) { self.test_revision=self.test_revision.wrapping_add(1); self.connection="Chưa kiểm tra".into(); }
    fn update(&mut self,message:Message)->Task<Message> {
        match message {
            Message::Play(p)=>self.play(p), Message::New=>self.reset(), Message::Undo=>self.undo(),
            Message::SwapSide=>{self.human=self.human.other();self.reset()},
            Message::Mode(m)=>{if m==self.mode {Task::none()}else{self.mode=m;self.reset()}},
            Message::Provider(p)=>{
                if p!=self.config.provider {
                    // Never silently carry another dialect's endpoint/model.
                    self.config=provider::Config::for_provider(p);
                    self.invalidate_connection();
                }
                Task::none()
            },
            Message::ProviderTimeout(t)=>{self.config.timeout=t;self.invalidate_connection();Task::none()},
            Message::Base(s)=>{self.config.base=s;self.invalidate_connection();Task::none()},
            Message::Model(s)=>{self.config.model=s;self.invalidate_connection();Task::none()},
            Message::DepthChanged(depth)=>{self.max_depth=depth.clamp(1,engine::MAX_DEPTH);Task::none()},
            Message::Test=>{
                self.test_revision=self.test_revision.wrapping_add(1);let id=self.test_revision;let config=self.config.clone();
                self.connection="Đang kiểm tra…".into();
                Task::perform(async move {provider::test(&config).await},move |r|Message::TestDone(id,r))
            },
            Message::TestDone(id,r)=>{if id==self.test_revision {self.connection=match r{Ok(s)=>s,Err(s)=>format!("Lỗi: {s}")};}Task::none()},
            Message::Retry=>self.start_ai(),
            Message::Done(id,reply)=>{
                if id!=self.generation || !self.thinking || !self.ai_turn(){return Task::none();}
                self.thinking=false;
                match reply {
                    Some(r) if self.place(r.pos)=>{
                        // The Engine picker and EXPERT badge already identify the bot.
                        // Keep the result on one line so the counter stays above the buttons.
                        let pos = coordinate(r.pos);
                        self.status = match (self.mode, r.source.strip_prefix("Rust Expert · sâu ")) {
                            (Mode::Engine, Some(stats)) => format!("Sâu {stats} · {pos}"),
                            _ => format!("{} · {pos}", r.source),
                        };
                    },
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
            // Keep the Engine turn on one line. Its status below already
            // says the bot is thinking. Wrapping here shifts every control.
            Outcome::Playing if self.thinking && self.mode==Mode::Engine=>format!("Lượt {}",self.turn.mark()),
            Outcome::Playing if self.thinking=>format!("{} đang suy nghĩ",self.turn.mark()),
            Outcome::Playing if self.ai_turn()=>"Đang chờ AI".into(),
            Outcome::Playing=>format!("Lượt {}",self.turn.mark()),
        }
    }
    fn view(&self)->Element<'_,Message> {
        use arena_theme as a;
        use iced::widget::{rule, space};

        let brand=row![
            text("CARO").size(28).font(a::bold()).color(a::CYAN),
            text("/").size(25).font(a::bold()).color(a::GRID_EDGE),
            text("AI ARENA").size(28).font(a::bold()).color(a::PINK)
        ].spacing(9).align_y(iced::Alignment::Center);
        let top=row![
            brand,
            text("15 × 15   /   Freestyle Gomoku").size(14).color(a::MUTED),
            space::horizontal(),
            button(text("Ván mới").font(a::bold()).size(15))
                .padding([10,20]).style(a::primary).on_press(Message::New)
        ].spacing(18).align_y(iced::Alignment::Center).width(Length::Fill);
        let header=column![top,container(space::horizontal()).width(Length::Fill)
            .height(2).style(a::accent)].spacing(9);

        let board=canvas(ui_board::BoardView {
            board:&self.board,last:self.history.last().map(|x|x.0),
            win:&self.win,interactive:self.human_turn(),
        }).width(Length::Fill).height(Length::Fill);
        let left=container(board).width(Length::Fill).height(Length::Fill)
            .padding(10).style(a::board_panel);

        let undo=button(container(text("Hoàn tác").size(14)).center_x(Length::Fill))
            .padding([10,6]).width(Length::FillPortion(4))
            .style(a::secondary).on_press_maybe(self.can_undo().then_some(Message::Undo));
        let swap=button(container(text("Đổi bên · ván mới").size(14)).center_x(Length::Fill))
            .padding([10,6]).width(Length::FillPortion(5))
            .style(a::secondary).on_press_maybe((self.mode!=Mode::TwoPlayers).then_some(Message::SwapSide));
        let heading_color=match self.outcome {
            Outcome::Won(_)=>a::WIN, Outcome::Draw=>a::AMBER,
            Outcome::Playing=>a::side_color(self.turn),
        };
        let mut settings=column![
            text("TRẬN ĐẤU").size(13).font(a::bold()).color(a::CYAN),
            text(self.heading()).size(34).font(a::bold()).color(heading_color),
            // A wrapped result can leave ink past its measured advance.
            // Damage the full row when it shrinks back to a single line.
            container(text(self.status.as_str()).size(14).color(a::MUTED))
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(a::PANEL.into()),
                    ..Default::default()
                }),
            row![
                // Keep the changing count near the turn and status damage.
                text("Nước đã đi").size(14).color(a::MUTED),
                text(format!("{} / {}",self.board.count(),N*N)).size(16).color(a::TEXT),
            ].spacing(8).align_y(iced::Alignment::Center),
            row![undo,swap].spacing(8),
            rule::horizontal(1).style(a::divider),
            row![
                text("CHỌN ĐỐI THỦ").size(13).font(a::bold()).color(a::CYAN),
                space::horizontal(),
                text("Đổi để tạo ván mới").size(12).color(a::MUTED),
            ].align_y(iced::Alignment::Center),
            pick_list(Mode::ALL,Some(self.mode),Message::Mode)
                .width(Length::Fill).padding(10).style(a::select),
        ].spacing(9).width(Length::Fill);
        if self.mode!=Mode::TwoPlayers {
            let sides=row![
                text("Bạn:").size(14).color(a::MUTED),
                text(self.human.mark()).size(19).font(a::bold()).color(a::side_color(self.human)),
                text("|").size(14).color(a::GRID_EDGE),
                text("AI:").size(14).color(a::MUTED),
                text(self.human.other().mark()).size(19).font(a::bold()).color(a::side_color(self.human.other())),
            ].spacing(8).align_y(iced::Alignment::Center);
            let badge=container(text("EXPERT").font(a::bold()).size(13).color(a::PINK))
                .padding([5,11]).style(a::badge);
            let label=if self.mode==Mode::AiProvider {"ĐỘ SÂU BOT DỰ PHÒNG"} else {"ĐỘ SÂU TÌM KIẾM"};
            let budget=format!("{:.1} giây / lượt",engine::BUDGET_MS as f32/1000.0).replace('.',",");
            let depth=column![
                row![
                    text(label).size(13).font(a::bold()).color(a::CYAN),
                    space::horizontal(),
                    text(format!("{} ply",self.max_depth)).size(16).font(a::bold()).color(a::TEXT),
                ].align_y(iced::Alignment::Center),
                slider(1..=engine::MAX_DEPTH,self.max_depth,Message::DepthChanged)
                    .step(1u8).default(engine::MAX_DEPTH).height(24).style(a::depth_slider),
                row![
                    text("1 ply").size(13).color(a::MUTED),
                    space::horizontal(),
                    text(budget).size(13).color(a::MUTED),
                    space::horizontal(),
                    text(format!("{} ply",engine::MAX_DEPTH)).size(13).color(a::MUTED),
                ],
            ].spacing(4);
            settings=settings.push(row![sides,space::horizontal(),badge].align_y(iced::Alignment::Center))
                .push(rule::horizontal(1).style(a::divider))
                .push(depth);
        }
        if self.mode==Mode::AiProvider {
            settings=settings.push(rule::horizontal(1).style(a::divider))
                .push(text("KẾT NỐI AI CỤC BỘ").size(13).font(a::bold()).color(a::CYAN))
                .push(pick_list(provider::Provider::ALL,Some(self.config.provider),Message::Provider)
                    .width(Length::Fill).padding(10).style(a::select))
                .push(text_input("http://127.0.0.1:port",&self.config.base).on_input(Message::Base).padding(9).style(a::input))
                .push(text_input("Tên model",&self.config.model).on_input(Message::Model).padding(9).style(a::input))
                .push(text("Timeout HTTP (không gồm Rust fallback)").size(12).color(a::MUTED))
                .push(pick_list(provider::RequestTimeout::ALL,Some(self.config.timeout),Message::ProviderTimeout)
                    .width(Length::Fill).padding(9).style(a::select))
                .push(text("Chỉ dùng máy chủ tin cậy. Đổi provider đặt lại URL/model; cấu hình áp dụng lượt sau.").size(12).color(a::MUTED))
                .push(button("Kiểm tra kết nối").padding(9).style(a::secondary).on_press(Message::Test))
                .push(text(self.connection.as_str()).size(13).color(a::MUTED));
        }
        if self.ai_turn() && !self.thinking {
            settings=settings.push(button("Thử lại AI").on_press(Message::Retry).padding(9).style(a::primary));
        }

        let mut recent=column![text("NƯỚC GẦN ĐÂY").size(13).font(a::bold()).color(a::AMBER)].spacing(8);
        if self.history.is_empty() {
            recent=recent.push(text("Chưa có nước đi").size(14).color(a::MUTED));
        }
        for pair in recent_moves(&self.history).chunks(2) {
            let mut moves=row![].spacing(12);
            for &(number,pos,side) in pair {
                moves=moves.push(row![
                    text(format!("#{number:02}")).size(13).width(37).color(a::MUTED),
                    text(side.mark()).size(15).font(a::bold()).color(a::side_color(side)),
                    text(coordinate(pos)).size(14).color(a::TEXT),
                ].spacing(6).align_y(iced::Alignment::Center).width(Length::Fill));
            }
            recent=recent.push(moves);
        }
        // Leave a dedicated gutter even when the scroll thumb is hidden.
        // The settings should never move sideways when a game grows longer.
        settings=settings.push(container(recent).padding(12).width(Length::Fill).style(a::history))
            .padding(iced::Padding { right:16.0,..Default::default() });
        // Mark the handoff to the player. Changing the panel border also
        // repaints the whole panel when variable-width Engine stats appear
        // or clear, so their damage edge cannot bisect the buttons below.
        let returned = self.mode == Mode::Engine && self.board.count() > 0 && self.human_turn();
        let panel=container(scrollable(settings).height(Length::Fill).width(Length::Fill))
            .width(320).height(Length::Fill).padding(16).style(move |theme| {
                let mut style = a::panel(theme);
                if returned {
                    style.border.color = a::side_color(self.human);
                }
                style
            });
        let footer=container(row![
            container(text("i").font(a::bold()).size(15).color(a::CYAN)).padding([2,8]).style(a::info),
            text("Chọn ô trống trên bàn cờ để đánh.").size(14).color(a::TEXT),
            space::horizontal(),
            text("Nước cuối").font(a::bold()).size(13).color(a::AMBER),
            text("·").size(13).color(a::MUTED),
            text("Đường thắng").font(a::bold()).size(13).color(a::WIN),
            text(" /  v0.2.0").size(12).color(a::MUTED),
        ].spacing(9).align_y(iced::Alignment::Center))
            .width(Length::Fill).padding([9,14]).style(a::footer);
        container(column![header,row![left,panel].spacing(18).height(Length::Fill),footer].spacing(14))
            .padding(20).width(Length::Fill).height(Length::Fill).style(a::backdrop).into()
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

async fn run_bot(board:Board,side:Side,mode:Mode,config:provider::Config,max_depth:u8,cancel:Arc<AtomicBool>)->Option<BotReply> {
    if cancel.load(Ordering::Relaxed){return None;}
    let mut fallback=String::new();
    if mode==Mode::AiProvider {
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
        let reply=tokio::select!{biased; _=cancel_wait=>return None, result=provider::choose(&config,&board,side,&allowed)=>result};
        if cancel.load(Ordering::Relaxed){return None;}
        match reply {
            Ok(pos)=>return Some(BotReply{pos,source:format!("{} · {}",config.provider,config.model.trim())}),
            Err(e)=>fallback=format!("{}: {e} → ",config.provider),
        }
    }
    let result=run_cpu(cancel,move|flag|engine::best_move_with_depth(&board,side,flag,max_depth)).await.flatten()?;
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
    #[test]
    fn engine_thinking_keeps_turn_heading_and_explicit_status() {
        let mut g = Game::default();
        assert_eq!(g.heading(), "Lượt X");
        drop(g.play(112));
        assert!(g.thinking);
        assert_eq!(g.heading(), "Lượt O");
        assert_eq!(g.status, "Bot Rust đang suy nghĩ…");
        drop(g.reset());
        g.human = Side::O;
        drop(g.start_ai());
        assert!(g.thinking);
        assert_eq!(g.heading(), "Lượt X");
        assert_eq!(g.status, "Bot Rust đang suy nghĩ…");
        g.mode = Mode::AiProvider;
        assert_eq!(g.heading(), "X đang suy nghĩ");
    }

    #[test]
    fn engine_result_keeps_stats_and_coordinate_without_repeating_the_badge() {
        let mut game = Game::default();
        drop(game.play(112));
        let reply = BotReply {
            pos: 113,
            source: "Rust Expert · sâu 6 · 123456 nút · 1700 ms".into(),
        };
        drop(game.update(Message::Done(game.generation, Some(reply))));
        assert_eq!(game.status, format!("Sâu 6 · 123456 nút · 1700 ms · {}", coordinate(113)));
    }

    #[test]
    fn recent_moves_use_real_numbers_in_newest_first_pairs() {
        let mut history=Vec::new();
        assert!(recent_moves(&history).is_empty());
        for n in 1..=N*N {
            history.push((n-1,if n%2==1 {Side::X}else{Side::O}));
            let moves=recent_moves(&history);
            assert_eq!(moves.len(),n.min(6));
            for (i,&(number,p,s)) in moves.iter().enumerate() {
                assert_eq!(number,n-i);
                assert_eq!((p,s),history[number-1]);
            }
        }
    }
    #[test]
    fn history_coordinates_are_one_based() {
        assert_eq!(coordinate(0),"01, 01");
        assert_eq!(coordinate(112),"08, 08");
        assert_eq!(coordinate(224),"15, 15");
    }
    #[test]
    fn depth_changes_preserve_the_active_turn_and_survive_new_games() {
        let mut game=Game::default();
        assert_eq!(game.max_depth,12);
        drop(game.update(Message::Play(112)));
        let id=game.generation;
        for depth in 0..=13 {
            drop(game.update(Message::DepthChanged(depth)));
            assert_eq!(game.max_depth,depth.clamp(1,12));
        }
        drop(game.update(Message::DepthChanged(5)));
        assert_eq!(game.board.count(),1);
        assert_eq!(game.generation,id);
        assert!(game.thinking && !game.cancel.load(Ordering::Relaxed));
        drop(game.update(Message::New));
        assert_eq!(game.max_depth,5);
        drop(game.update(Message::Mode(Mode::TwoPlayers)));
        drop(game.update(Message::Mode(Mode::Engine)));
        assert_eq!(game.max_depth,5);
    }
    #[tokio::test(flavor="current_thread")]
    async fn offline_bot_uses_selected_depth() {
        let mut board=Board::default();
        assert!(board.put(112,Side::X));
        for depth in [1,2] {
            let reply=run_bot(board.clone(),Side::O,Mode::Engine,provider::Config::default(),
                depth,Arc::new(AtomicBool::new(false))).await.unwrap();
            assert!(board.empty(reply.pos));
            assert!(reply.source.contains(&format!("sâu {depth} ·")),"{}",reply.source);
        }
    }
    #[test] fn stale_result_does_not_change_board(){let mut g=Game::default();let id=g.generation;drop(g.reset());drop(g.update(Message::Done(id,Some(BotReply{pos:0,source:"old".into()}))));assert_eq!(g.board.count(),0);}
    #[test] fn undo_pair_and_turn(){let mut g=Game::default();g.place(112);g.place(113);drop(g.undo());assert_eq!(g.board.count(),0);assert_eq!(g.turn,Side::X);}

    #[test]
    fn provider_change_resets_endpoint_and_rejects_stale_connection_test() {
        let mut g=Game::default();
        g.config.base="http://localhost:9999".into();
        g.config.model="old".into();
        let previous=g.test_revision;
        drop(g.update(Message::Provider(provider::Provider::OpenAiCompatible)));
        assert_eq!(g.config.base,"http://127.0.0.1:8080");
        assert!(g.config.model.is_empty());
        assert_ne!(g.test_revision,previous);
        drop(g.update(Message::TestDone(previous,Ok("stale".into()))));
        assert_eq!(g.connection,"Chưa kiểm tra");
    }
    #[tokio::test(flavor="current_thread")]
    async fn provider_forced_move_bypasses_invalid_endpoint() {
        for opponent in [Side::X,Side::O] {
            let mut b=Board::default();
            for pos in 0..4 {assert!(b.put(pos,opponent));}
            let config=provider::Config{base:"invalid".into(),..provider::Config::default()};
            let reply=run_bot(b,Side::X,Mode::AiProvider,config,engine::MAX_DEPTH,Arc::new(AtomicBool::new(false))).await.unwrap();
            assert_eq!(reply.pos,4);
            assert!(reply.source.contains("bắt buộc"));
        }
    }
    #[tokio::test(flavor="current_thread")]
    async fn provider_http_failure_falls_back_to_real_rust_engine() {
        for p in provider::Provider::ALL {
            let server=provider::mock::serve("503 Service Unavailable","","{}".into(),Duration::ZERO);
            let mut b=Board::default();
            assert!(b.put(112,Side::X));
            let reply=run_bot(b.clone(),Side::O,Mode::AiProvider,server.config(p),1,Arc::new(AtomicBool::new(false))).await.unwrap();
            assert!(b.empty(reply.pos));
            assert!(reply.source.contains("HTTP 503"));
            assert!(reply.source.contains("Rust Expert · sâu 1 ·"));
            assert!(server.join().line.starts_with("POST "));
        }
    }
    #[tokio::test(flavor="current_thread")]
    async fn provider_cancel_in_flight_discards_reply_without_fallback() {
        let p=provider::Provider::OpenAiCompatible;
        let server=provider::mock::serve("200 OK","",provider::mock::reply(p,r#"{"row":8,"col":8}"#),Duration::from_secs(2));
        let cancel=Arc::new(AtomicBool::new(false));
        let stop=async {
            tokio::time::timeout(Duration::from_secs(5),async {
                while !server.arrived.load(Ordering::Acquire) {tokio::time::sleep(Duration::from_millis(5)).await;}
            }).await.expect("provider request did not reach fixture");
            cancel.store(true,Ordering::Relaxed);
        };
        let (reply,())=tokio::join!(run_bot(Board::default(),Side::X,Mode::AiProvider,server.config(p),engine::MAX_DEPTH,cancel.clone()),stop);
        assert!(reply.is_none());
        server.join();
    }
}
