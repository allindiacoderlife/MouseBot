//! Time-bounded game-tree search for deterministic local opponents.

use std::time::{Duration, Instant};

/// Trait implemented by deterministic turn-based board states.
pub trait GameState: Clone {
    type Move: Clone;
    fn legal_moves(&self) -> Vec<Self::Move>;
    fn apply(&self, mv: &Self::Move) -> Self;
    fn evaluate(&self) -> i32;
    fn is_terminal(&self) -> bool;
}

/// Selects the best move within `budget` using iterative-deepening negamax with alpha-beta pruning.
pub fn best_bounded_move<G: GameState>(
    state: &G,
    max_depth: u8,
    budget: Duration,
) -> Option<G::Move> {
    let moves = state.legal_moves();
    if moves.is_empty() || state.is_terminal() {
        return None;
    }
    let deadline = Instant::now() + budget;
    let mut best = moves[0].clone();

    for depth in 1..=max_depth {
        let mut depth_best = None;
        let mut best_score = i32::MIN + 1;
        for mv in &moves {
            if Instant::now() >= deadline {
                return Some(best);
            }
            let child = state.apply(mv);
            let score = -alphabeta(&child, depth - 1, i32::MIN + 1, i32::MAX, deadline);
            if score > best_score {
                best_score = score;
                depth_best = Some(mv.clone());
            }
        }
        if let Some(m) = depth_best {
            best = m;
        }
    }
    Some(best)
}

fn alphabeta<G: GameState>(
    state: &G,
    depth: u8,
    mut alpha: i32,
    beta: i32,
    deadline: Instant,
) -> i32 {
    if depth == 0 || state.is_terminal() || Instant::now() >= deadline {
        return state.evaluate();
    }
    let moves = state.legal_moves();
    if moves.is_empty() {
        return state.evaluate();
    }
    let mut best = i32::MIN + 1;
    for mv in moves {
        let child = state.apply(&mv);
        let score = -alphabeta(&child, depth - 1, -beta, -alpha, deadline);
        best = best.max(score);
        alpha = alpha.max(score);
        if alpha >= beta {
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct Nim(u8);

    impl GameState for Nim {
        type Move = u8;
        fn legal_moves(&self) -> Vec<u8> {
            (1..=2).filter(|&k| k <= self.0).collect()
        }
        fn apply(&self, mv: &u8) -> Self {
            Nim(self.0 - mv)
        }
        fn evaluate(&self) -> i32 {
            if self.0 == 0 { -100 } else { 0 }
        }
        fn is_terminal(&self) -> bool {
            self.0 == 0
        }
    }

    #[test]
    fn picks_winning_nim_move_within_budget() {
        let mv = best_bounded_move(&Nim(2), 4, Duration::from_millis(50)).unwrap();
        assert_eq!(mv, 2);
    }
}
