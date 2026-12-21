use super::*;
use super::{bot::{BotSource, run_cpu}, history_list::history_moves};
use std::time::Duration;

#[test]
fn hint_position_matches_full_replay_after_seeking_in_both_directions() {
    for size in [9, 15, 19] {
        let mut game = Game { board: Board::with_size(size), mode: Mode::TwoPlayers, ..Game::default() };
        for p in [0, 1, size, size+1, 2*size+3, 4, size*size-1, size*size-2] {
            assert!(game.place(p));
        }
        let live = game.board.clone();
        for ply in [7, 6, 5, 5, 2, 0, 1, 2, 7, 8, 4] {
            drop(game.review_at(ply));
            let mut expected = Board::with_size(size);
            for &(p, side) in &game.history[..ply] {
                assert!(expected.put(p, side));
            }
            let actual = game.review.as_ref().map_or(&game.board, |(_, b)| b);
            assert_eq!(actual, &expected);
            assert_eq!(game.board, live);
        }
    }
}

#[test]
fn new_game_uses_selected_size_and_rejects_stale_bot_reply() {
    let mut game = Game { mode: Mode::TwoPlayers, next_board_size: 19, ..Game::default() };
    drop(game.update(Message::Play(112)));
    assert_eq!(game.board.size(), 15);
    let previous = game.generation;
    drop(game.update(Message::New));
    game.thinking = true;
    drop(game.update(Message::Done(previous, Some(BotReply {
        pos: 4, source: BotSource::Forced,
    }))));
    assert!(game.thinking);
    game.thinking = false;
    assert_eq!(game.board.size(), 19);
    assert!(game.history.is_empty());
    drop(game.update(Message::Play(360)));
    assert_eq!(game.board.at(360), Some(Side::X));
    assert!(game.status.get(Language::Vi).contains("19, 19"));
    drop(game.update(Message::Undo));
    assert_eq!(game.board.count(), 0);
}

#[test]
fn fullscreen_keeps_the_position_and_turn() {
    let mut game = Game {
        mode: Mode::TwoPlayers,
        ..Game::default()
    };
    drop(game.update(Message::Play(112)));
    drop(game.update(Message::Fullscreen(true)));
    assert!(game.fullscreen);
    drop(game.update(Message::Play(113)));
    drop(game.update(Message::Fullscreen(false)));
    assert!(!game.fullscreen);
    assert_eq!(game.turn, Side::X);
    assert_eq!(game.history, vec![(112, Side::X), (113, Side::O)]);
}

#[test]
fn replay_stops_and_resumes_at_the_visible_move_then_returns_to_live() {
    let mut game = Game {
        mode: Mode::TwoPlayers,
        ..Game::default()
    };
    drop(game.update(Message::ReplayStart));
    assert!(game.replay_started.is_none());
    for position in [112, 113, 127] {
        drop(game.update(Message::Play(position)));
    }
    let history = game.history.clone();

    drop(game.update(Message::ReplayStart));
    let first = game.replay_started.unwrap();
    assert!(game.visible_history().is_empty());
    drop(game.update(Message::ReplayTick(first)));
    assert_eq!(game.visible_history(), &history[..1]);

    drop(game.update(Message::ReplayStop));
    drop(game.update(Message::ReplayTick(first)));
    assert_eq!(game.visible_history(), &history[..1]);
    drop(game.update(Message::ReplayStart));
    let resumed = game.replay_started.unwrap();
    assert_eq!(game.visible_history(), &history[..1]);
    drop(game.update(Message::ReplayTick(first)));
    assert_eq!(game.visible_history(), &history[..1]);
    drop(game.update(Message::ReplayTick(resumed)));
    assert_eq!(game.visible_history(), &history[..2]);
    drop(game.update(Message::ReplayTick(resumed)));
    assert!(game.replay_started.is_none() && game.review.is_none());
    assert_eq!(game.visible_history(), &history);
}

#[test]
fn manual_review_and_new_game_cancel_automatic_replay() {
    let mut game = Game {
        mode: Mode::TwoPlayers,
        ..Game::default()
    };
    for position in [112, 113, 127] {
        drop(game.update(Message::Play(position)));
    }
    drop(game.update(Message::ReplayStart));
    let started = game.replay_started.unwrap();
    drop(game.update(Message::Review(2)));
    drop(game.update(Message::ReplayTick(started)));
    assert!(game.replay_started.is_none());
    assert_eq!(game.visible_history().len(), 2);

    drop(game.update(Message::ReplayStart));
    let started = game.replay_started.unwrap();
    drop(game.update(Message::New));
    drop(game.update(Message::ReplayTick(started)));
    assert!(game.replay_started.is_none() && game.review.is_none());
    assert!(game.history.is_empty());
}

#[test]
fn saved_settings_use_the_theme_and_ignore_legacy_placement() {
    let defaults: DisplaySettings = serde_json::from_str("{}").unwrap();
    assert_eq!(defaults.appearance, Appearance::Neon);
    for (theme, legacy) in [
        (Appearance::Classic, "Cell"),
        (Appearance::Neon, "Intersection"),
    ] {
        let old = serde_json::json!({ "appearance": theme, "placement": legacy });
        let restored: DisplaySettings = serde_json::from_value(old).unwrap();
        assert_eq!(restored.appearance, theme);
        assert_eq!(
            serde_json::to_value(restored).unwrap(),
            serde_json::json!({ "appearance": theme })
        );
    }
}
#[tokio::test(flavor = "current_thread")]
async fn cancelled_cpu_work_is_skipped() {
    let cancel = Arc::new(AtomicBool::new(true));
    assert_eq!(run_cpu(cancel, |_| 42).await, None);
}
#[tokio::test(flavor = "current_thread")]
async fn heavy_cpu_work_is_serialized() {
    use std::sync::atomic::AtomicUsize;
    let active = Arc::new(AtomicUsize::new(0));
    let worker = |active: Arc<AtomicUsize>| async move {
        run_cpu(Arc::new(AtomicBool::new(false)), move |_| {
            assert_eq!(active.fetch_add(1, Ordering::SeqCst), 0);
            std::thread::sleep(Duration::from_millis(10));
            assert_eq!(active.fetch_sub(1, Ordering::SeqCst), 1);
        })
        .await
    };
    let (a, b) = tokio::join!(worker(active.clone()), worker(active.clone()));
    assert_eq!((a, b), (Some(()), Some(())));
    assert_eq!(active.load(Ordering::SeqCst), 0);
}
#[tokio::test(flavor = "current_thread")]
async fn cancellation_during_cpu_work_discards_result() {
    let cancel = Arc::new(AtomicBool::new(false));
    assert_eq!(
        run_cpu(cancel, |flag| {
            flag.store(true, Ordering::Relaxed);
            42
        })
        .await,
        None
    );
}
#[test]
fn engine_thinking_keeps_turn_heading_and_explicit_status() {
    let mut g = Game::default();
    assert_eq!(g.heading(), "Lượt X");
    drop(g.play(112));
    assert!(g.thinking);
    assert_eq!(g.heading(), "Lượt O");
    assert_eq!(g.status.get(Language::Vi), "Bot Rust đang suy nghĩ…");
    drop(g.reset());
    g.human = Side::O;
    drop(g.start_ai());
    assert!(g.thinking);
    assert_eq!(g.heading(), "Lượt X");
    assert_eq!(g.status.get(Language::Vi), "Bot Rust đang suy nghĩ…");
    g.mode = Mode::AiProvider;
    assert_eq!(g.heading(), "X đang suy nghĩ");
}

#[test]
fn english_renders_the_current_match_and_connection_result() {
    let mut game = Game { mode: Mode::TwoPlayers, ..Game::default() };
    drop(game.update(Message::Play(112)));
    let revision = game.test_revision;
    drop(game.update(Message::TestDone(
        revision,
        Err(LocalizedText::new("Quá thời gian chờ", "Timed out")),
    )));
    assert_eq!(game.heading(), "Lượt O");

    game.display.language = Language::En;
    assert_eq!(game.heading(), "Turn O");
    assert_eq!(game.status.get(Language::En), "Played at 08, 08");
    assert_eq!(game.connection.get(Language::En), "Error: Timed out");
    assert_eq!(game.history, [(112, Side::X)]);
    drop(game.view());

    game.display.language = Language::Vi;
    assert_eq!(game.heading(), "Lượt O");
    assert_eq!(game.connection.get(Language::Vi), "Lỗi: Quá thời gian chờ");
}

#[test]
fn engine_result_keeps_stats_and_coordinate_without_repeating_the_badge() {
    let mut game = Game::default();
    drop(game.play(112));
    let reply = BotReply {
        pos: 113,
        source: BotSource::Engine {
            result: engine::SearchResult {
                pos: 113,
                depth: 6,
                nodes: 123456,
                elapsed_ms: 1700,
                kind: engine::SearchKind::Strategic,
                tactical_nodes: 0,
                qnodes: 0,
                proven_plies: None,
            },
            fallback: None,
        },
    };
    drop(game.update(Message::Done(game.generation, Some(reply))));
    assert_eq!(
        game.status.get(Language::Vi),
        format!("Sâu 6 · 123456 nút · 1700 ms · {}", coordinate(113, N))
    );
    assert_eq!(
        game.status.get(Language::En),
        format!("Depth 6 · 123456 nodes · 1700 ms · {}", coordinate(113, N))
    );
}

#[test]
fn move_history_contains_every_move_newest_first() {
    let mut history = Vec::new();
    assert!(history_moves(&history).next().is_none());
    for n in 1..=N * N {
        history.push((n - 1, if n % 2 == 1 { Side::X } else { Side::O }));
        let moves: Vec<_> = history_moves(&history).collect();
        assert_eq!(moves.len(), n);
        for (i, &(number, p, s)) in moves.iter().enumerate() {
            assert_eq!(number, n - i);
            assert_eq!((p, s), history[number - 1]);
        }
    }
}
#[test]
fn history_coordinates_are_one_based() {
    assert_eq!(coordinate(0, N), "01, 01");
    assert_eq!(coordinate(112, N), "08, 08");
    assert_eq!(coordinate(224, N), "15, 15");
}
#[test]
fn depth_changes_preserve_the_active_turn_and_survive_new_games() {
    let mut game = Game::default();
    assert_eq!(game.max_depth, 12);
    drop(game.update(Message::Play(112)));
    let id = game.generation;
    for depth in 0..=21 {
        drop(game.update(Message::DepthChanged(depth)));
        assert_eq!(game.max_depth, depth.clamp(1, 20));
    }
    drop(game.update(Message::DepthChanged(5)));
    assert_eq!(game.board.count(), 1);
    assert_eq!(game.generation, id);
    assert!(game.thinking && !game.cancel.load(Ordering::Relaxed));
    drop(game.update(Message::New));
    assert_eq!(game.max_depth, 5);
    drop(game.update(Message::Mode(Mode::TwoPlayers)));
    drop(game.update(Message::Mode(Mode::Engine)));
    assert_eq!(game.max_depth, 5);
}
#[tokio::test(flavor = "current_thread")]
async fn offline_bot_uses_selected_depth() {
    let mut board = Board::default();
    assert!(board.put(112, Side::X));
    for depth in [1, 2] {
        let reply = run_bot(
            board.clone(),
            Side::O,
            Mode::Engine,
            provider::Config::default(),
            depth,
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
        assert!(board.empty(reply.pos));
        assert!(
            reply.source.label(Language::Vi, Mode::Engine).contains(&format!("Sâu {depth} ·")),
            "{:?}",
            reply.source
        );
    }
}
#[test]
fn stale_result_does_not_change_board() {
    let mut g = Game::default();
    let id = g.generation;
    drop(g.reset());
    drop(g.update(Message::Done(
        id,
        Some(BotReply {
            pos: 0,
            source: BotSource::Forced,
        }),
    )));
    assert_eq!(g.board.count(), 0);
}
#[test]
fn undo_pair_and_turn() {
    let mut g = Game::default();
    g.place(112);
    g.place(113);
    drop(g.undo());
    assert_eq!(g.board.count(), 0);
    assert_eq!(g.turn, Side::X);
}

#[test]
fn provider_change_resets_endpoint_and_rejects_stale_connection_test() {
    let mut g = Game::default();
    g.config.base = "http://localhost:9999".into();
    g.config.model = "old".into();
    let previous = g.test_revision;
    drop(g.update(Message::Provider(provider::Provider::OpenAiCompatible)));
    assert_eq!(g.config.base, "http://127.0.0.1:8080");
    assert!(g.config.model.is_empty());
    assert_ne!(g.test_revision, previous);
    drop(g.update(Message::TestDone(previous, Ok(LocalizedText::new("cũ", "stale")))));
    assert_eq!(g.connection.get(Language::Vi), "Chưa kiểm tra");
}
#[tokio::test(flavor = "current_thread")]
async fn provider_forced_move_bypasses_invalid_endpoint() {
    for opponent in [Side::X, Side::O] {
        let mut b = Board::default();
        for pos in 0..4 {
            assert!(b.put(pos, opponent));
        }
        let config = provider::Config {
            base: "invalid".into(),
            ..provider::Config::default()
        };
        let reply = run_bot(
            b,
            Side::X,
            Mode::AiProvider,
            config,
            engine::MAX_DEPTH,
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
        assert_eq!(reply.pos, 4);
        assert!(matches!(reply.source, BotSource::Forced));
    }
}
#[tokio::test(flavor = "current_thread")]
async fn provider_http_failure_falls_back_to_real_rust_engine() {
    for p in provider::Provider::ALL {
        let server =
            provider::mock::serve("503 Service Unavailable", "", "{}".into(), Duration::ZERO);
        let mut b = Board::default();
        assert!(b.put(112, Side::X));
        let reply = run_bot(
            b.clone(),
            Side::O,
            Mode::AiProvider,
            server.config(p),
            1,
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
        assert!(b.empty(reply.pos));
        let vi = reply.source.label(Language::Vi, Mode::AiProvider);
        let en = reply.source.label(Language::En, Mode::AiProvider);
        assert!(vi.contains("Máy chủ AI HTTP 503"));
        assert!(vi.contains("Rust Expert · sâu 1 ·"));
        assert!(en.contains("AI server HTTP 503"));
        assert!(en.contains("Rust Expert · depth 1 ·"));
        assert!(server.join().line.starts_with("POST "));
    }
}
#[tokio::test(flavor = "current_thread")]
async fn provider_cancel_in_flight_discards_reply_without_fallback() {
    let p = provider::Provider::OpenAiCompatible;
    let server = provider::mock::serve(
        "200 OK",
        "",
        provider::mock::reply(p, r#"{"row":8,"col":8}"#),
        Duration::from_secs(2),
    );
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = async {
        tokio::time::timeout(Duration::from_secs(5), async {
            while !server.arrived.load(Ordering::Acquire) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("provider request did not reach fixture");
        cancel.store(true, Ordering::Relaxed);
    };
    let (reply, ()) = tokio::join!(
        run_bot(
            Board::default(),
            Side::X,
            Mode::AiProvider,
            server.config(p),
            engine::MAX_DEPTH,
            cancel.clone()
        ),
        stop
    );
    assert!(reply.is_none());
    server.join();
}
