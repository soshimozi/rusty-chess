use anyhow::{Result, anyhow};

use chess::{Board, ChessMove, Color, Piece, Square, BoardStatus, MoveGen, Game, File, Rank, ALL_SQUARES};
use std::str::FromStr;
use bevy::prelude::*;

#[derive(Component)]
pub struct ChessGame {
  game: Game,
  history: Vec<(Board, ChessMove)>,
  move_count: u32
}

impl ChessGame {
  pub fn new() -> Self {
    Self {
      game: Game::new(),
      history: vec![],
      move_count: 0
    }
  }

  pub fn from_fen(fen: &str) -> Result<Self> {
      Game::from_str(fen)
          .map(|g| Self { game: g, history: vec![], move_count: 0 })
          .map_err(|e| anyhow!("FEN parse error: {}", e))
  }

  pub fn to_fen(&self) -> String {
    self.game.current_position().to_string()
  }

  pub fn current_turn(&self) -> Color {
    self.game.current_position().side_to_move()
  }

  pub fn make_move(&mut self, mv: ChessMove) -> bool {
    if self.game.current_position().legal(mv) {
      // self.board = self.board.make_move_new(mv);
      self.history.push((self.board(), mv));
      self.game.make_move(mv);

      self.move_count = self.move_count + 1;
      
      true
    } else {
      false
    }
  }

  pub fn undo(&mut self) -> bool {
    if let Some((prev_board, last_move)) = self.history.pop() {
      
      let prev_board_str = prev_board.to_string();

      if let Ok(new_game) = Game::from_str(&prev_board_str) {
        self.move_count -= 1;
        self.game = new_game;
      }

      true
    }
    else {
      false
    }
  }

  pub fn all_legal_moves(&self) -> Vec<ChessMove> {
    let moves = MoveGen::new_legal(&self.game.current_position());
    moves.collect()
  }

  pub fn all_legal_moves_for_square(&self, sq: Square) -> Vec<ChessMove> {
   
    self.all_legal_moves()
      .into_iter()
      .filter(|m| m.get_dest() == sq)
      .collect()
  }


  pub fn is_game_over(&self) -> bool {
    matches!(
      self.game.current_position().status(),
      BoardStatus::Checkmate | BoardStatus::Stalemate
    )
  }

  pub fn is_castling(&self, mv: &ChessMove) -> bool {
    matches!(
      (mv.get_source(), mv.get_dest()),
      (Square::E1, Square::G1) |
      (Square::E1, Square::C1) |
      (Square::E8, Square::G8) |
      (Square::E8, Square::C8)
    )
  }

  pub fn is_promotion(&self, mv: &ChessMove) -> bool {
    mv.get_promotion().is_some()
  }

  pub fn board(&self) -> Board {
    self.game.current_position()
  }

  pub fn history(&self) -> &Vec<(Board, ChessMove)> {
    &self.history
  }

  pub fn format_move_to_san(board: &Board, mv: ChessMove) -> String {
      let from = mv.get_source();
      let to = mv.get_dest();

      let piece = board.piece_on(from).unwrap();
      let color = board.color_on(from).unwrap();

      if piece == Piece::King {
          let file_diff = to.get_file().to_index() as i8 - from.get_file().to_index() as i8;
          if file_diff.abs() == 2 {
              let mut san = if file_diff > 0 { "O-O" } else { "O-O-O" }.to_string();
              let modifier = if board.make_move_new(mv).status() == BoardStatus::Checkmate {
                  '#'
              } else if board.make_move_new(mv).checkers().popcnt() > 0 {
                  '+'
              } else {
                char::default()      
              };

              san.push(modifier);
              return san;
          }
      }    

      let mut ambiguous_pieces: Vec<Square> = vec![];

      for sq in ALL_SQUARES {
          if sq == from {
              continue;
          }

          if board.piece_on(sq) == Some(piece) && board.color_on(sq) == Some(color) {
              let candidate = ChessMove::new(sq, to, None);
              if board.legal(candidate) {
                  ambiguous_pieces.push(sq);
              }
          }
      }

      let piece_string = piece.to_string(color);
      let piece_char = match piece {
          Piece::Pawn => "",
          _ => &piece_string,
      };

      let capture = board.piece_on(to).is_some()
      || (piece == Piece::Pawn && from.get_file() != to.get_file())
          && Some(to) == board.en_passant();    

      let capture_str = if capture { "x" } else { "" };
      let suffix = if board.make_move_new(mv).status() == BoardStatus::Checkmate {
          "#"
      } else if board.make_move_new(mv).checkers().popcnt() > 0 {
          "+"
      } else {
          ""
      };

      // Disambiguation
      let disambiguator = if ambiguous_pieces.is_empty() {
          String::new()
      } else {
          let need_file = ambiguous_pieces.iter().any(|sq| sq.get_file() != from.get_file());
          let need_rank = ambiguous_pieces.iter().any(|sq| sq.get_rank() != from.get_rank());
          
          let file_char = ChessGame::file_to_char(from.get_file());
          let rank_char = ChessGame::rank_to_char(from.get_rank());

          match (need_file, need_rank) {
              (true, false) => file_char.to_string(),
              (false, true) => rank_char.to_string(),
              (true, true) => format!("{}{}", file_char, rank_char),
              _ => String::new(),
          }
      };

      let dest = to.to_string();

      if piece == Piece::Pawn {
          let pawn_disambig = if capture {
              let file_char = ChessGame::file_to_char(from.get_file());
              format!("{}x{}", file_char, dest)
          } else {
              dest.clone()
          };
          format!("{}{}", pawn_disambig, suffix)
      } else {
          format!("{}{}{}{}{}", piece_char, disambiguator, capture_str, dest, suffix)
      }

  }


  fn file_to_char(file: File) -> char {
      // Files go from a-h, indexed 0-7
      (b'a' + file.to_index() as u8) as char
  }

  fn rank_to_char(rank: Rank) -> char {
      // Ranks go from 1-8, indexed 0-7
      (b'1' + rank.to_index() as u8) as char
  }

  pub fn parse_uci_move(uci: &str) -> Option<ChessMove> {
      
      if uci.len() < 4 {
          return None;
      }

      let from = Square::from_str(&uci[0..2]).ok()?;
      let to = Square::from_str(&uci[2..4]).ok()?;

      let promotion = if uci.len() == 5 {
          match uci.chars().nth(4)? {
              'q' => Some(Piece::Queen),
              'r' => Some(Piece::Rook),
              'b' => Some(Piece::Bishop),
              'n' => Some(Piece::Knight),
              _ => None,
          }
      } else {
          None
      };

      let mv = ChessMove::new(from, to, promotion);

      // Optional: check legality if desired (board must be passed in)
      Some(mv)
  }

  
  pub fn legal_move_uci(&self, uci: &str)  -> Option<ChessMove> {

    if let Some(m) =  ChessGame::parse_uci_move(uci) {
      if self.board().legal(m) {
        Some(m)
      } else {
        None
      }
    } else {
      None
    }

  }

}

