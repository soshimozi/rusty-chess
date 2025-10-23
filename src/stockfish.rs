use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use anyhow::{Result, Context};
use rand::seq::SliceRandom;
use rand::thread_rng;

use rand::prelude::IndexedMutRandom;


#[derive(Debug, Clone)]
pub enum EvalScore {
  Cp(i32),    // Centipawn score
  Mate(i32),  // Mate in N
  Unknown
}

#[derive(Debug, Clone)]
pub struct EvalResult {
  pub bestmove: String,
  pub score: EvalScore,
  pub pv: Vec<String>,  
}

use std::fmt;

impl fmt::Display for EvalScore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalScore::Cp(cp) => write!(f, "{} cp", cp),
            EvalScore::Mate(n) => write!(f, "mate in {}", n),
            EvalScore::Unknown => write!(f, "unknown"),
        }
    }
}

impl fmt::Display for EvalResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.bestmove, self.score)
    }
}

pub struct Stockfish { 
  child: Child,
  stdin: Arc<Mutex<ChildStdin>>,
  stdout: Arc<Mutex<BufReader<ChildStdout>>>,
}

impl Stockfish {

  pub fn new(path: &str) -> Result<Self> {

    let mut child = Command::new(path)
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .spawn()
      .with_context(|| format!("Failed to launch Stockfish at '{}'", path))?;

    let stdin = Arc::new(Mutex::new(child.stdin.take().context("No stdin")?));
    let stdout = Arc::new(Mutex::new(BufReader::new(child.stdout.take().context("No stdout")?)));

    let sf = Stockfish { child, stdin, stdout };
    sf.init()?;
    Ok(sf)
  }
  
  fn init(&self) -> Result<()> {
    println!("inti called");
    self.send_and_wait("uci", "uciok")?;
    self.send_and_wait("isready", "readyok")?;
    println!("init exiting");
    Ok(())
  }

  pub fn send(&self, command: &str) -> Result<()> {
    let mut stdin = self.stdin.lock().unwrap();
    writeln!(stdin, "{command}")?;
    stdin.flush()?;
    Ok(())
  }

  pub fn read_until(&self, wait_for: &str) -> Result<Vec<String>> {
    let mut stdout = self.stdout.lock().unwrap();
    let mut lines = vec![];

    for line in stdout.by_ref().lines() {
      let line = line?;
      lines.push(line.clone());
      if line.contains(wait_for) {
        break;
      }
    }

    Ok(lines)
  }

  pub fn send_and_wait(&self, command: &str, wait_for: &str) -> Result<Vec<String>> {
    self.send(command)?;
    self.read_until(wait_for)
  }

  pub fn set_option(&self, name: &str, value: &str) -> Result<()> {
    self.send(&format!("setoption name {name} value {value}"))?;
    self.send_and_wait("isready", "readyok")?;
    Ok(())
  }

  pub fn position_startpos(&self) -> Result<()> {
    self.send("position startpos")
  }

  pub fn position_fen(&self, fen: &str) -> Result<()> {
    self.send(&format!("position fen {fen}"))
  }

  pub fn search_best_move_by_depth(&self, fen: &str, depth: u32) -> Result<EvalResult> {
      self.set_option("MultiPV", "1")?;
      self.position_fen(fen)?;
      self.send_and_wait("isready", "readyok")?;
      self.send(&format!("go depth {}", depth))?;

      let mut score = EvalScore::Unknown;
      let mut pv = vec![];
      let mut bestmove = "none".to_string();

      let mut stdout = self.stdout.lock().unwrap();
      for line in stdout.by_ref().lines() {
          let line = line?;

          if line.starts_with("info depth") && line.contains(" pv ") {
              let (s, p) = Self::parse_score_and_pv(&line);
              score = s;
              pv = p;
          } else if line.starts_with("bestmove") {
              let parts: Vec<&str> = line.split_whitespace().collect();
              if parts.len() >= 2 {
                  bestmove = parts[1].to_string();
              }
              break;
          }
      }

      Ok(EvalResult { bestmove, score, pv })
  }  

  pub fn search_best_move_ms(&self, fen: &str, time_ms: u32) -> Result<EvalResult> {
      self.position_fen(fen)?;
      self.send_and_wait("isready", "readyok")?;
      self.send(&format!("go movetime {time_ms}"))?;

      let mut score = EvalScore::Unknown;
      let mut pv = vec![];
      let mut bestmove = "none".to_string();

      let mut stdout = self.stdout.lock().unwrap();
      for line in stdout.by_ref().lines() {
          let line = line?;

          if line.starts_with("info depth") && line.contains(" pv ") {
              let (s, p) = Self::parse_score_and_pv(&line);
              score = s;
              pv = p;
          } else if line.starts_with("bestmove") {
              let parts: Vec<&str> = line.split_whitespace().collect();
              if parts.len() >= 2 {
                  bestmove = parts[1].to_string();
              }
              break;
          }
      }

      Ok(EvalResult { bestmove, score, pv })
  }

  pub fn search_best_move_by_depth_with_noise(&self, fen: &str, depth: u32, noise: f32) -> Result<EvalResult> {
      self.set_option("MultiPV", &noise.to_string())?;
      self.position_fen(fen)?;
      self.send_and_wait("isready", "readyok")?;
      self.send(&format!("go depth {}", depth))?;

      let mut results = vec![];

      let mut stdout = self.stdout.lock().unwrap();
      for line in stdout.by_ref().lines() {
          let line = line?;
          if line.starts_with("info depth") && line.contains(" pv ") {
              let (score, pv) = Self::parse_score_and_pv(&line);
              if let Some(bestmove) = pv.get(0).cloned() {
                  results.push(EvalResult { bestmove, score, pv });
              }
          } else if line.starts_with("bestmove") {
              break;
          }
      }

      // Reset MultiPV to 1
      self.set_option("MultiPV", "1")?;

      if results.is_empty() {
          return Ok(EvalResult {
              bestmove: "none".to_string(),
              score: EvalScore::Unknown,
              pv: vec![],
          });
      }

      // Pick a random move from top N (noise)
      let mut rng = thread_rng();
      let choice = results.choose_mut(&mut rng).cloned().unwrap();
      Ok(choice)
  }  

  pub fn search_adaptive(&self, fen: &str, elo: u32, time_ms: u32) -> Result<EvalResult> {
      const MIN_ELO: u32 = 1350;

      if elo < MIN_ELO {
          // Simulate weak play with multipv + noise + depth
          self.set_option("UCI_LimitStrength", "true")?;
          self.set_option("UCI_Elo", &MIN_ELO.to_string())?;
          self.set_option("MultiPV", "5")?;

          let noise = ((MIN_ELO - elo).min(550) as f32) / 550.0;

          // Map thinking time to approximate depth (crude example):
          let depth = match time_ms {
              0..=200 => 4,
              201..=500 => 5,
              501..=1000 => 6,
              _ => 7,
          };

          return self.search_best_move_by_depth_with_noise(fen, depth, noise);
      }

      // For stronger players, use actual ELO + thinking time
      self.set_option("UCI_LimitStrength", "true")?;
      self.set_option("UCI_Elo", &elo.to_string())?;
      self.set_option("MultiPV", "1")?;
      self.search_best_move_ms(fen, time_ms)
  }  


  fn parse_score_line(line: &str) -> EvalScore {
      let parts: Vec<&str> = line.split_whitespace().collect();
      let mut i = 0;
      while i < parts.len() {
          if parts[i] == "score" && i + 2 < parts.len() {
              match parts[i + 1] {
                  "cp" => {
                      if let Ok(v) = parts[i + 2].parse::<i32>() {
                          return EvalScore::Cp(v);
                      }
                  }
                  "mate" => {
                      if let Ok(v) = parts[i + 2].parse::<i32>() {
                          return EvalScore::Mate(v);
                      }
                  }
                  _ => {}
              }
          }
          i += 1;
      }
      EvalScore::Unknown
  }

  fn parse_score_and_pv(line: &str) -> (EvalScore, Vec<String>) {
      let parts: Vec<&str> = line.split_whitespace().collect();
      let mut score = EvalScore::Unknown;
      let mut pv = vec![];

      let mut i = 0;
      while i < parts.len() {
          match parts[i] {
              "score" if i + 2 < parts.len() => {
                  match parts[i + 1] {
                      "cp" => {
                          if let Ok(v) = parts[i + 2].parse::<i32>() {
                              score = EvalScore::Cp(v);
                          }
                          i += 3;
                      }
                      "mate" => {
                          if let Ok(v) = parts[i + 2].parse::<i32>() {
                              score = EvalScore::Mate(v);
                          }
                          i += 3;
                      }
                      _ => i += 1,
                  }
              }
              "pv" => {
                  pv = parts[i + 1..].iter().map(|s| s.to_string()).collect();
                  break;
              }
              _ => i += 1,
          }
      }

      (score, pv)
  }

  pub fn quit(&mut self) {
    let _ = self.send("quit");
    let _ = self.child.kill();
  }

}

impl Drop for Stockfish {
  fn drop(&mut self) {
    self.quit();
  }
}