//! Pure-Rust Tic-Tac-Toe minimax solver (0 LLM calls per move).

/// A Tic-Tac-Toe cell state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Empty,
    X,
    O,
}

impl Cell {
    /// Returns the opposing mark.
    #[must_use]
    pub fn opponent(self) -> Self {
        match self {
            Cell::X => Cell::O,
            Cell::O => Cell::X,
            Cell::Empty => Cell::Empty,
        }
    }
}

const WIN_LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

/// Returns the winning mark if either player has 3 in a row.
#[must_use]
pub fn winner(board: &[Cell; 9]) -> Option<Cell> {
    for [a, b, c] in WIN_LINES {
        if board[a] != Cell::Empty && board[a] == board[b] && board[b] == board[c] {
            return Some(board[a]);
        }
    }
    None
}

/// Returns the optimal 0-based cell index `(0..9)` for `player` using minimax.
#[must_use]
pub fn best_move(board: &[Cell; 9], player: Cell) -> Option<usize> {
    if player == Cell::Empty || winner(board).is_some() {
        return None;
    }
    let mut best_score = i32::MIN;
    let mut best_idx = None;
    for i in 0..9 {
        if board[i] == Cell::Empty {
            let mut next = *board;
            next[i] = player;
            let score = -negamax(&next, player.opponent(), 0);
            if score > best_score {
                best_score = score;
                best_idx = Some(i);
            }
        }
    }
    best_idx
}

fn negamax(board: &[Cell; 9], player: Cell, depth: i32) -> i32 {
    if let Some(w) = winner(board) {
        return if w == player { 10 - depth } else { depth - 10 };
    }
    if board.iter().all(|&c| c != Cell::Empty) {
        return 0;
    }
    let mut best = i32::MIN;
    for i in 0..9 {
        if board[i] == Cell::Empty {
            let mut next = *board;
            next[i] = player;
            best = best.max(-negamax(&next, player.opponent(), depth + 1));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_immediate_win_and_blocks_threat() {
        use Cell::{Empty as E, O, X};
        let win_board = [X, X, E, O, O, E, E, E, E];
        assert_eq!(best_move(&win_board, X), Some(2));

        let block_board = [O, O, E, X, E, E, E, X, E];
        assert_eq!(best_move(&block_board, X), Some(2));
    }
}
