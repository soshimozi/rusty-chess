use std::{collections::HashMap, fs::File, io::BufReader};
use serde::Deserialize;
use rand::prelude::*;
use chess::{Board, Piece, Color, Square, CastleRights, ALL_SQUARES};
use byteorder::{BigEndian, ReadBytesExt}; // Needed for read_u64, read_u32, etc.

use super::polyglot_keys::RANDOM_KEYS;


#[derive(Debug, Deserialize)]
pub struct PolyglotEntry  {
    pub move16: u16,
    pub weight: u16,
    pub learn: u32,
}

pub fn read_polyglot_book(path: &str) -> std::io::Result<HashMap<u64, Vec<PolyglotEntry>>> {
    use std::fs::File;
    use std::io::{BufReader, Read};
    use byteorder::{BigEndian, ReadBytesExt};

    let mut file = BufReader::new(File::open(path)?);
    let mut book: HashMap<u64, Vec<PolyglotEntry>> = HashMap::new();
    
    while let Ok(zobrist) = file.read_u64::<BigEndian>() {
        let move16 = file.read_u16::<BigEndian>()?;
        let weight = file.read_u16::<BigEndian>()?;
        let learn = file.read_u32::<BigEndian>()?;

        let entry = PolyglotEntry {
            move16,
            weight,
            learn,
        };

        book.entry(zobrist).or_default().push(entry);
    }

    Ok(book)
}


// pub fn compute_polyglot_hash(board: &Board) -> u64 {
//     let mut hash: u64 = 0;

//     // Pieces on board
//     for sq in ALL_SQUARES {
//         if let Some(piece) = board.piece_on(sq) {
//             let color = board.color_on(sq).unwrap();
//             let index = piece_index(piece, color, sq);
//             hash ^= RANDOM_KEYS[index];
//         }
//     }

    // match board.castle_rights(Color::White) {
    //     CastleRights::Both | CastleRights::KingSide => {
    //         hash ^= RANDOM_KEYS[768];
    //     }
    //     _ => {}
    // }

    // match board.castle_rights(Color::White) {
    //     CastleRights::Both | CastleRights::QueenSide => {
    //         hash ^= RANDOM_KEYS[769];
    //     }
    //     _ => {}
    // }

    // match board.castle_rights(Color::Black) {
    //     CastleRights::Both | CastleRights::KingSide => {
    //         hash ^= RANDOM_KEYS[770];
    //     }
    //     _ => {}
    // }

    // match board.castle_rights(Color::Black) {
    //     CastleRights::Both | CastleRights::QueenSide => {
    //         hash ^= RANDOM_KEYS[771];
    //     }
    //     _ => {}
    // }

//     // En passant
//     if let Some(ep_sq) = board.en_passant() {
//         let file = ep_sq.get_file();
//         let rank = ep_sq.get_rank();
//         let rank_index = rank.to_index();

//         // Only include en passant if there's a pawn that could actually capture
//         let check_rank = if board.side_to_move() == Color::White { 4 } else { 3 };
//         if rank_index == check_rank {
//             let left = ep_sq.left();
//             let right = ep_sq.right();
//             if left.map_or(false, |sq| board.piece_on(sq) == Some(Piece::Pawn)) ||
//                right.map_or(false, |sq| board.piece_on(sq) == Some(Piece::Pawn)) {
//                 hash ^= RANDOM_KEYS[772 + file.to_index()];
//             }
//         }
//     }

//     // Side to move
//     if board.side_to_move() == Color::White {
//         // do nothing
//     } else {
//         hash ^= RANDOM_KEYS[780];
//     }

//     hash
// }

// fn piece_index(piece: Piece, color: Color, square: Square) -> usize {
//     let piece_type = match piece {
//         Piece::Pawn => 0,
//         Piece::Knight => 1,
//         Piece::Bishop => 2,
//         Piece::Rook => 3,
//         Piece::Queen => 4,
//         Piece::King => 5,
//     };
//     let color_index = match color {
//         Color::White => 0,
//         Color::Black => 1,
//     };
//     64 * (6 * color_index + piece_type) + square.to_index()
// }


pub fn compute_polyglot_hash(board: &Board) -> u64 {
    let mut hash = 0;

    // 1. Piece positions
    for square in ALL_SQUARES {
        if let Some(piece) = board.piece_on(square) {
            let piece_index = polyglot_piece_index(piece, board.color_on(square).unwrap());
            let square_index = square.to_index();
            hash ^= RANDOM_KEYS[64 * piece_index + square_index];
        }
    }

    // 2. Castling rights
    let w_rights = board.castle_rights(Color::White);
    let b_rights = board.castle_rights(Color::Black);

    if matches!(w_rights, CastleRights::Both | CastleRights::KingSide) {
        hash ^= RANDOM_KEYS[768];
    }
    if matches!(w_rights, CastleRights::Both | CastleRights::QueenSide) {
        hash ^= RANDOM_KEYS[769];
    }
    if matches!(b_rights, CastleRights::Both | CastleRights::KingSide) {
        hash ^= RANDOM_KEYS[770];
    }
    if matches!(b_rights, CastleRights::Both | CastleRights::QueenSide) {
        hash ^= RANDOM_KEYS[771];
    }

    // 3. En passant (only if a pawn could capture)
    if let Some(ep_sq) = board.en_passant() {
        let file_idx = ep_sq.get_file().to_index();
        let ep_rank = ep_sq.get_rank().to_index();

        let attacker_rank = match board.side_to_move() {
            Color::White => 4, // rank 5
            Color::Black => 3, // rank 4
        };

        if ep_rank == attacker_rank {
            let left = ep_sq.left();
            let right = ep_sq.right();

            let has_attacker = [left, right]
                .into_iter()
                .flatten()
                .any(|s| board.piece_on(s) == Some(Piece::Pawn) && board.color_on(s) == Some(board.side_to_move()));

            if has_attacker {
                hash ^= RANDOM_KEYS[772 + file_idx];
            }
        }
    }

    // 4. Side to move (White adds key)
    if board.side_to_move() == Color::White {
        hash ^= RANDOM_KEYS[780];
    }

    hash
}

fn polyglot_piece_index(kind: Piece, color: Color) -> usize {
    let base = match kind {
        Piece::Pawn => 0,
        Piece::Knight => 1,
        Piece::Bishop => 2,
        Piece::Rook => 3,
        Piece::Queen => 4,
        Piece::King => 5,
    };
    base * match color {
        Color::White => 1,
        Color::Black => 2,
    }
}


