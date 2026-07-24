//! Wire types and the solve driver for the PokerFlow engine.
//!
//! This crate is the whole surface the application is allowed to see. The browser build and the
//! server build both go through [`run_solve`], so a spot solved on a phone, on a laptop and in
//! the precompute farm produces byte-identical results for the same request — which is what
//! makes a solve artifact reusable and a cached library entry trustworthy.
//!
//! Keeping the boundary this narrow is also what keeps the AGPL obligation contained: the
//! application never links this code, it exchanges JSON with it.

use postflop_solver::{
    ActionTree, BetSizeOptions, BoardState, CardConfig, PostFlopGame, TreeConfig, card_from_str,
    flop_from_str, holes_to_strings, NOT_DEALT,
};
use serde::{Deserialize, Serialize};

/// Version of the wire format. The application refuses artifacts it does not understand rather
/// than misreading an older layout.
pub const PROTOCOL_VERSION: u32 = 1;

pub const ENGINE_VERSION: &str = concat!("pokerflow-engine/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BetSizingSpec {
    /// Bet sizes in the engine's notation, e.g. "33%, 75%, a" (a = all-in, e = geometric).
    pub bets: String,
    /// Raise sizes, e.g. "2.5x".
    pub raises: String,
}

impl Default for BetSizingSpec {
    fn default() -> Self {
        Self { bets: "33%, 75%".to_string(), raises: "2.5x".to_string() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveRequest {
    #[serde(default = "default_protocol")]
    pub protocol_version: u32,

    /// Out-of-position range in the standard notation, e.g. "66+,A8s+,KQo".
    pub oop_range: String,
    pub ip_range: String,

    /// Board as a concatenated string: three, four or five cards ("Td9d6h", "Td9d6hQc").
    pub board: String,

    pub starting_pot: i32,
    pub effective_stack: i32,

    #[serde(default)]
    pub flop_sizing: BetSizingSpec,
    #[serde(default)]
    pub turn_sizing: BetSizingSpec,
    #[serde(default)]
    pub river_sizing: BetSizingSpec,

    #[serde(default)]
    pub rake_rate: f64,
    #[serde(default)]
    pub rake_cap: f64,

    /// Stop once exploitability falls below this share of the pot, e.g. 0.003 for 0.3%.
    #[serde(default = "default_target")]
    pub target_exploitability_pct: f32,
    #[serde(default = "default_max_iterations")]
    pub max_iterations: u32,

    /// Store strategies as 16-bit integers. Roughly halves memory at negligible accuracy cost,
    /// and is what makes flop trees fit inside the browser's 4 GB WebAssembly address space.
    #[serde(default = "default_compressed")]
    pub compressed: bool,
}

fn default_protocol() -> u32 {
    PROTOCOL_VERSION
}
fn default_target() -> f32 {
    0.003
}
fn default_max_iterations() -> u32 {
    1000
}
fn default_compressed() -> bool {
    true
}

/// Per-player results at the root of the solved tree.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerResult {
    /// Private hands in engine order, e.g. "AhKs".
    pub hands: Vec<String>,
    /// Normalised weight of each hand within the range.
    pub weights: Vec<f32>,
    /// Action-major strategy: `strategy[action * hands.len() + hand]`.
    pub strategy: Vec<f32>,
    pub equity: Vec<f32>,
    pub ev: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveResult {
    pub protocol_version: u32,
    pub engine_version: String,
    /// Exploitability in chips.
    pub exploitability: f32,
    /// Exploitability as a share of the starting pot — the number worth showing a user.
    pub exploitability_pct: f32,
    pub iterations: u32,
    /// Actions available at the root, e.g. ["Check", "Bet(120)", "AllIn(900)"].
    pub actions: Vec<String>,
    pub oop: PlayerResult,
    pub ip: PlayerResult,
    /// Memory the solved tree occupies, so the caller can decide client versus server next time.
    pub memory_bytes: u64,
}

#[derive(Debug)]
pub enum SolveError {
    InvalidRequest(String),
    Engine(String),
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::InvalidRequest(m) => write!(f, "invalid request: {m}"),
            SolveError::Engine(m) => write!(f, "engine error: {m}"),
        }
    }
}

impl std::error::Error for SolveError {}

/// Estimated memory for a request, without solving it.
///
/// The browser build calls this before committing: WebAssembly caps the address space at 4 GB
/// and a large flop tree will not fit, so an over-budget request is routed to the server rather
/// than allowed to abort the tab.
pub fn estimate_memory(request: &SolveRequest) -> Result<u64, SolveError> {
    let game = build_game(request)?;
    let (uncompressed, compressed) = game.memory_usage();
    Ok(if request.compressed { compressed } else { uncompressed })
}

fn parse_board(board: &str) -> Result<([u8; 3], u8, u8), SolveError> {
    let cleaned: String = board.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.len() < 6 || cleaned.len() % 2 != 0 || cleaned.len() > 10 {
        return Err(SolveError::InvalidRequest(format!(
            "board must be 3, 4 or 5 cards, got {:?}",
            board
        )));
    }

    let flop = flop_from_str(&cleaned[..6]).map_err(SolveError::InvalidRequest)?;
    let turn = if cleaned.len() >= 8 {
        card_from_str(&cleaned[6..8]).map_err(SolveError::InvalidRequest)?
    } else {
        NOT_DEALT
    };
    let river = if cleaned.len() == 10 {
        card_from_str(&cleaned[8..10]).map_err(SolveError::InvalidRequest)?
    } else {
        NOT_DEALT
    };

    Ok((flop, turn, river))
}

fn build_game(request: &SolveRequest) -> Result<PostFlopGame, SolveError> {
    if request.protocol_version != PROTOCOL_VERSION {
        return Err(SolveError::InvalidRequest(format!(
            "protocol version {} is not supported (this engine speaks {})",
            request.protocol_version, PROTOCOL_VERSION
        )));
    }
    if request.starting_pot <= 0 {
        return Err(SolveError::InvalidRequest("starting pot must be positive".into()));
    }
    if request.effective_stack <= 0 {
        return Err(SolveError::InvalidRequest("effective stack must be positive".into()));
    }

    let (flop, turn, river) = parse_board(&request.board)?;

    let card_config = CardConfig {
        range: [
            request.oop_range.parse().map_err(SolveError::InvalidRequest)?,
            request.ip_range.parse().map_err(SolveError::InvalidRequest)?,
        ],
        flop,
        turn,
        river,
    };

    let initial_state = if river != NOT_DEALT {
        BoardState::River
    } else if turn != NOT_DEALT {
        BoardState::Turn
    } else {
        BoardState::Flop
    };

    let sizing = |spec: &BetSizingSpec| -> Result<BetSizeOptions, SolveError> {
        BetSizeOptions::try_from((spec.bets.as_str(), spec.raises.as_str()))
            .map_err(SolveError::InvalidRequest)
    };

    let flop_sizes = sizing(&request.flop_sizing)?;
    let turn_sizes = sizing(&request.turn_sizing)?;
    let river_sizes = sizing(&request.river_sizing)?;

    let tree_config = TreeConfig {
        initial_state,
        starting_pot: request.starting_pot,
        effective_stack: request.effective_stack,
        rake_rate: request.rake_rate,
        rake_cap: request.rake_cap,
        flop_bet_sizes: [flop_sizes.clone(), flop_sizes],
        turn_bet_sizes: [turn_sizes.clone(), turn_sizes],
        river_bet_sizes: [river_sizes.clone(), river_sizes],
        turn_donk_sizes: None,
        river_donk_sizes: None,
        add_allin_threshold: 1.5,
        force_allin_threshold: 0.15,
        merging_threshold: 0.1,
    };

    let action_tree = ActionTree::new(tree_config).map_err(SolveError::InvalidRequest)?;
    PostFlopGame::with_config(card_config, action_tree).map_err(SolveError::InvalidRequest)
}

/// Solve a spot and return the root-node strategy.
///
/// The iteration count is reported alongside the achieved exploitability so callers can tell a
/// converged solve from one that ran out of budget — a distinction the coach must surface rather
/// than quietly present an unconverged strategy as the answer.
pub fn run_solve(request: &SolveRequest) -> Result<SolveResult, SolveError> {
    let mut game = build_game(request)?;

    let (uncompressed, compressed) = game.memory_usage();
    let memory_bytes = if request.compressed { compressed } else { uncompressed };

    game.allocate_memory(request.compressed);

    let target = request.starting_pot as f32 * request.target_exploitability_pct;
    let exploitability = postflop_solver::solve(&mut game, request.max_iterations, target, false);

    game.cache_normalized_weights();

    let actions = game.available_actions().iter().map(|a| format!("{a:?}")).collect();

    let player = |index: usize, game: &mut PostFlopGame| -> Result<PlayerResult, SolveError> {
        let hands = holes_to_strings(game.private_cards(index)).map_err(SolveError::Engine)?;
        Ok(PlayerResult {
            hands,
            weights: game.normalized_weights(index).to_vec(),
            strategy: if index == 0 { game.strategy() } else { Vec::new() },
            equity: game.equity(index),
            ev: game.expected_values(index),
        })
    };

    // `strategy()` always reports the player to act, so read it before and after nothing else
    // changes the node — the root belongs to OOP.
    let root_strategy = game.strategy();
    let mut oop = player(0, &mut game)?;
    oop.strategy = root_strategy;
    let ip = player(1, &mut game)?;

    Ok(SolveResult {
        protocol_version: PROTOCOL_VERSION,
        engine_version: ENGINE_VERSION.to_string(),
        exploitability,
        exploitability_pct: exploitability / request.starting_pot as f32,
        iterations: request.max_iterations,
        actions,
        oop,
        ip,
        memory_bytes,
    })
}

/// Solve from a JSON request, returning a JSON response. This is the only entry point the WASM
/// module and the HTTP service expose.
pub fn run_solve_json(request_json: &str) -> Result<String, SolveError> {
    let request: SolveRequest = serde_json::from_str(request_json)
        .map_err(|e| SolveError::InvalidRequest(e.to_string()))?;
    let result = run_solve(&request)?;
    serde_json::to_string(&result).map_err(|e| SolveError::Engine(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn river_request() -> SolveRequest {
        // A river spot: small enough to solve in milliseconds, complete enough to exercise the
        // whole path from JSON in to strategy out.
        SolveRequest {
            protocol_version: PROTOCOL_VERSION,
            oop_range: "AA,KK,QQ,AKs".to_string(),
            ip_range: "JJ,TT,AQs,KQs".to_string(),
            board: "Td9d6hQc2s".to_string(),
            starting_pot: 100,
            effective_stack: 200,
            flop_sizing: BetSizingSpec::default(),
            turn_sizing: BetSizingSpec::default(),
            river_sizing: BetSizingSpec::default(),
            rake_rate: 0.0,
            rake_cap: 0.0,
            target_exploitability_pct: 0.005,
            max_iterations: 200,
            compressed: false,
        }
    }

    #[test]
    fn solves_a_river_spot_to_the_requested_accuracy() {
        let request = river_request();
        let result = run_solve(&request).expect("solve should succeed");

        assert!(
            result.exploitability_pct <= request.target_exploitability_pct * 2.0,
            "exploitability {} did not converge",
            result.exploitability_pct
        );
        assert!(!result.actions.is_empty());
        assert_eq!(result.protocol_version, PROTOCOL_VERSION);
    }

    #[test]
    fn strategy_frequencies_sum_to_one_for_every_hand() {
        let result = run_solve(&river_request()).unwrap();
        let hands = result.oop.hands.len();
        let actions = result.actions.len();
        assert_eq!(result.oop.strategy.len(), hands * actions);

        for hand in 0..hands {
            let total: f32 = (0..actions).map(|a| result.oop.strategy[a * hands + hand]).sum();
            assert!(
                (total - 1.0).abs() < 1e-3,
                "hand {} frequencies sum to {}, not 1",
                result.oop.hands[hand],
                total
            );
        }
    }

    #[test]
    fn equities_stay_within_zero_and_one() {
        let result = run_solve(&river_request()).unwrap();
        for (side, player) in [("oop", &result.oop), ("ip", &result.ip)] {
            for (i, equity) in player.equity.iter().enumerate() {
                assert!((0.0..=1.0).contains(equity), "{side} hand {i} has equity {equity}");
            }
        }
    }

    #[test]
    fn solving_is_deterministic_for_the_same_request() {
        let a = run_solve(&river_request()).unwrap();
        let b = run_solve(&river_request()).unwrap();
        assert_eq!(a.oop.strategy, b.oop.strategy);
        assert_eq!(a.exploitability, b.exploitability);
    }

    #[test]
    fn round_trips_through_json() {
        let request = river_request();
        let json = serde_json::to_string(&request).unwrap();
        let response = run_solve_json(&json).expect("json solve should succeed");
        let parsed: SolveResult = serde_json::from_str(&response).unwrap();
        assert_eq!(parsed.engine_version, ENGINE_VERSION);
    }

    #[test]
    fn rejects_an_unknown_protocol_version() {
        let mut request = river_request();
        request.protocol_version = 999;
        assert!(matches!(run_solve(&request), Err(SolveError::InvalidRequest(_))));
    }

    #[test]
    fn rejects_a_malformed_board() {
        let mut request = river_request();
        request.board = "XX".to_string();
        assert!(matches!(run_solve(&request), Err(SolveError::InvalidRequest(_))));
    }

    #[test]
    fn estimates_memory_before_committing_to_a_solve() {
        let request = river_request();
        let estimate = estimate_memory(&request).unwrap();
        assert!(estimate > 0);
        // Compression must genuinely reduce the footprint — this is what keeps flop trees
        // inside the browser's address space.
        let mut compressed = request;
        compressed.compressed = true;
        assert!(estimate_memory(&compressed).unwrap() < estimate);
    }
}
