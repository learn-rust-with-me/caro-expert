//! Background bot turns, provider fallback, and cancellation.
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use caro_iced::{
    board::{Board, Side},
    engine,
};

use super::Mode;
use crate::provider;

#[derive(Debug, Clone)]
pub(crate) struct BotReply {
    pub(super) pos: usize,
    pub(super) source: String,
}

// Serialize heavy CPU work across reset/undo/mode changes. The gate is
// acquired exclusively on the blocking pool, not on the UI/async executor.
pub(super) async fn run_cpu<T: Send + 'static>(
    cancel: Arc<AtomicBool>,
    work: impl FnOnce(&AtomicBool) -> T + Send + 'static,
) -> Option<T> {
    static ENGINE_GATE: Mutex<()> = Mutex::new(());
    tokio::task::spawn_blocking(move || {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let _guard = ENGINE_GATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let value = work(&cancel);
        (!cancel.load(Ordering::Relaxed)).then_some(value)
    })
    .await
    .ok()
    .flatten()
}

pub(super) async fn run_bot(
    board: Board,
    side: Side,
    mode: Mode,
    config: provider::Config,
    max_depth: u8,
    cancel: Arc<AtomicBool>,
) -> Option<BotReply> {
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    let mut fallback = String::new();
    let board = if mode == Mode::AiProvider {
        let (board, forced, allowed) = run_cpu(cancel.clone(), move |flag| {
            let forced = engine::forced(&board, side);
            let allowed = if forced.is_none() && !flag.load(Ordering::Relaxed) {
                engine::candidates(&board, side, 12)
            } else {
                Vec::new()
            };
            (board, forced, allowed)
        })
        .await?;
        if let Some(pos) = forced {
            return Some(BotReply {
                pos,
                source: "Rust · thắng/chặn bắt buộc".into(),
            });
        }
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let cancel_wait = async {
            while !cancel.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(80)).await;
            }
        };
        use iced::futures::future::{Either, select};
        let request = provider::choose(&config, &board, side, &allowed);
        let reply = match select(std::pin::pin!(cancel_wait), std::pin::pin!(request)).await {
            Either::Left(_) => return None,
            Either::Right((result, _)) => result,
        };
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        match reply {
            Ok(pos) => {
                return Some(BotReply {
                    pos,
                    source: format!("{} · {}", config.provider, config.model.trim()),
                });
            }
            Err(e) => fallback = format!("{}: {e} → ", config.provider),
        }
        board
    } else {
        board
    };
    let result = run_cpu(cancel, move |flag| {
        engine::best_move_with_depth(&board, side, flag, max_depth)
    })
    .await
    .flatten()?;
    Some(BotReply {
        pos: result.pos,
        source: format!(
            "{fallback}Rust Expert · sâu {} · {} nút · {} ms",
            result.depth, result.nodes, result.elapsed_ms
        ),
    })
}
