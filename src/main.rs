use chess::{Board, ChessMove, Game, Piece, Square, ALL_SQUARES, BoardStatus, File, Rank};
use anyhow::Result;

mod game;
mod polyglot_keys;
mod stockfish;
mod polyglot_book;

use stockfish::Stockfish;
use std::io::{self, Write};

use bevy::prelude::*;
use bevy_ascii_terminal::*;

use game::chess_game::*;

#[derive(Event)]
struct Restart;


// fn format_history(history: &Vec<(Board, ChessMove)>) -> String {

//     let mut history_string = String::new();

//     for (i, item) in history.iter().enumerate() {

//         if item.0.side_to_move() == Color::White {
//             let turn_string = format!("{}.", (i / 2) + 1);
//             history_string.push_str(&turn_string);
//         }

//         let move_string= &ChessGame::format_move_to_san(&item.0, item.1);
//         history_string.push_str(move_string);
//         history_string.push(' ');
//     }

//     history_string
// }

// fn game_loop() -> Result<()> {

//     let engine = Stockfish::new("stockfish/stockfish-windows-x86-64-avx2")?;
//     engine.set_option("Threads", "2")?;


//     //let mut game = Game::new();
//     let mut game = ChessGame::new();

//     println!("{}", &game.board());

//     let hash = polyglot_book::compute_polyglot_hash(&game.board());
//     println!("hash: {}", hash);

//     let mut turn = 1;

//     loop { 
//         let history_string = format_history(&game.history());

//         println!("{}", history_string);
//         print_board(&game.board());

//         if game.is_game_over() {
//             let status = game.board().status();
//             println!("Game over {:?}", status);
//             break;
//         }

//         let side_to_move = match game.current_turn() {
//             Color::White => "White",
//             Color::Black => "Black"
//         };

//         println!("{} to move", side_to_move);

//         io::stdout().flush().unwrap();
//         let mut input = String::new();
//         io::stdin().read_line(&mut input).unwrap();

//         let trimmed = input.trim();
//         if trimmed.eq_ignore_ascii_case("exit") {
//             println!("Goodbye!");
//             break;
//         }

//         let think_time = 5;

//         println!("{side_to_move} thinking for {think_time}s");

//         let fen = game.board().to_string();
//         let elo = 2200;
//         let time_ms = think_time * 1000;
//         let search = engine.search_adaptive(&fen.to_string(), elo, time_ms)?; //search_best_move_ms(&fen.to_string(), think_time * 1000)?;

//         let next_move = &search.bestmove;

//         if let Some(mv) = game.legal_move_uci(&next_move) {
//             game.make_move(mv);
//         } else {
//             println!("Invalid move.");
//         }


//     }

//    Ok(())

// }


// fn print_board(board: &Board) {
//     let mut board_str = String::new();
//     board_str.push_str("  ┌─────────────────┐\n");

//     for rank in (0..8).rev() {
//         board_str.push_str(&format!("{} │", rank + 1));
//         for file in 0..8 {
//             let square = Square::make_square(chess::Rank::from_index(rank), chess::File::from_index(file));
//             let piece = board.piece_on(square);
//             let color = board.color_on(square);
//             let symbol = match (piece, color) {
//                 (Some(p), Some(c)) => {
//                     let ch = p.to_string(c);
//                     if c == Color::White {
//                         ch.to_uppercase()
//                     } else {
//                         ch.to_lowercase()
//                     }
//                 }
//                 _ => ".".to_string(),
//             };
//             board_str.push_str(&format!(" {}", symbol));
//         }
//         board_str.push_str(" │\n");
//     }

//     board_str.push_str("  └─────────────────┘\n");
//     board_str.push_str("    a b c d e f g h\n");
//     println!("{}", board_str);
// }



const BOARD_SIZE: usize = 8;
const TILE_SIZE: usize = 9;
const PIECE_OFFSET: usize = 3; // for centering 3x3 piece in 9x9 square

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bevy ASCII Chess".into(),
                resolution: (800., 800.).into(),
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    // Board terminal: 8x8 tiles of 9x9 chars = 72x72
    let mut term = Terminal::new([BOARD_SIZE * TILE_SIZE, BOARD_SIZE * TILE_SIZE]);

    for rank in 0..BOARD_SIZE {
        for file in 0..BOARD_SIZE {
            let is_light = (file + rank) % 2 == 0;
            let bg = if is_light { Color::rgb(0.9, 0.9, 0.9) } else { Color::rgb(0.2, 0.2, 0.2) };
            let x0 = file * TILE_SIZE;
            let y0 = rank * TILE_SIZE;

            // Fill the tile
            for dx in 0..TILE_SIZE {
                for dy in 0..TILE_SIZE {
                    term.put_tile(
                        [x0 + dx, y0 + dy],
                        Tile {
                            glyph: ' ',
                            fg_color: Color::WHITE.to_linear(),
                            bg_color: bg.to_linear(),
                            ..Default::default()
                        },
                    );
                }
            }

            // Draw a test piece (Unicode king) in the center
            if rank == 0 && file == 4 {
                let piece = '♔'; // white king
                term.put_tile(
                    [x0 + PIECE_OFFSET, y0 + PIECE_OFFSET],
                    Tile {
                        glyph: piece, // or any other piece
                        fg_color: Color::WHITE.to_linear(),
                        bg_color: bg.to_linear(),
                        ..Default::default()
                    },
                );                
                                // term.put_char([x0 + PIECE_OFFSET, y0 + PIECE_OFFSET], piece, Color::BLACK, bg);
            }
            if rank == 7 && file == 4 {
                let piece = '♚'; // black king
                // term.put_char([x0 + PIECE_OFFSET, y0 + PIECE_OFFSET], piece, Color::WHITE, bg);
                term.put_tile(
                    [x0 + PIECE_OFFSET, y0 + PIECE_OFFSET],
                    Tile {
                        glyph: piece, // or any other piece
                        fg_color: Color::BLACK.to_linear(),
                        bg_color: bg.to_linear(),
                        ..Default::default()
                    },
                );                
            }
        }
    }

    //commands.spawn(Camera2dBundle::default());
    commands.spawn(TerminalCamera::new());
}
// fn setup(mut commands: Commands) {
//     commands.spawn((
//         Terminal::new([12, 1]).with_string([0, 0], "Hello world!".fg(color::BLUE)),
//         TerminalBorder::single_line(),
//     ));
//     commands.spawn(TerminalCamera::new());
// }