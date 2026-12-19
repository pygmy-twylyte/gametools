//! # gametools
//!
//! `gametools` provides reusable utilities for common game-building needs such as card decks,
//! dice, spinners, dominos, grids, field of view, pathfinding, ranked ordering, and bounded
//! resources. The goal is to
//! provide flexible, modular tools to simplify prototyping and building games and simulations.
//!
//! ## Features
//! - `cards`: generic card faces plus deck, hand, and pile abstractions, with standard 52-card and Uno helpers.
//! - `dice`: `Die` and `Rolls` support for regular and exploding dice along with common roll-analysis helpers.
//! - `grid`: point-addressed rectangular grids with bounded or toroidal row, column, and neighbor traversal helpers.
//! - `fov`: field-of-view maps with raycasting, shadowcasting, and rectangle-based algorithms.
//! - `pathfinding`: Dijkstra maps plus A* variants for bounded or toroidal grids.
//! - `ordering`: stable ranked lists (`RankedOrder`) and heap-backed queues (`PriorityQueue`) for turn order and scheduling.
//! - `metered_resource`: bounded unsigned counters with saturating increase and reduction helpers.
//! - `refilling_pool`: infinitely reusable random pools with conditional and contextual draw helpers.
//! - `spinners`: decision wheels with weighted, coverable wedges that can hold arbitrary values.
//! - `dominos`: domino set creation, train management, and longest-train solving.
//! - Module-specific error enums plus `GameError` / `GameResult` for aggregate error handling across the crate.
//!
//! ## Repeatable randomness
//!
//! Randomized operations offer RNG-taking variants such as [`Die::roll_with_rng`],
//! [`Deck::shuffle_with_rng`], [`BonePile::new_with_rng`], [`Spinner::spin_with_rng`],
//! and [`a_star_with_rng`]. Existing methods use [`rand::rng()`].
//!
//! ```
//! use gametools::{Die, RefillingPool};
//! use rand::{SeedableRng, rngs::StdRng};
//!
//! let mut rng = StdRng::seed_from_u64(38);
//! let mut replay_rng = StdRng::seed_from_u64(38);
//! let die = Die::exploding(6, 6)?;
//! assert_eq!(
//!     die.roll_n_with_rng(10, &mut rng),
//!     die.roll_n_with_rng(10, &mut replay_rng),
//! );
//!
//! let mut pool = RefillingPool::new_with_rng(0..5, &mut rng)?;
//! let mut replay = RefillingPool::new_with_rng(0..5, &mut replay_rng)?;
//! // Keep passing the RNG to cover automatic refills as well as the initial shuffle.
//! let draws: Vec<_> = std::iter::from_fn(|| Some(pool.draw_with_rng(&mut rng)))
//!     .take(20)
//!     .collect();
//! let repeated: Vec<_> = (0..20).map(|_| replay.draw_with_rng(&mut replay_rng)).collect();
//! assert_eq!(draws, repeated);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Repeatability requires the same initial state, RNG algorithm, seed, and sequence of
//! calls, including callbacks and pool mutations. Pool iteration via [`Iterator::next`]
//! uses the default RNG for refills; use `draw_with_rng` with iterator adapters as above
//! for seeded iteration. Card/deck UUIDs are generated independently; seeded shuffles
//! repeat card order, while preserving existing identifiers. Exact sequences are not
//! guaranteed across crate or dependency upgrades; pin versions for stored replays.

pub mod cards;
pub use cards::{
    AddCard, Card, CardCollection, CardFaces, CardHand, Deck, Hand, Pile, Rank, Suit, TakeCard,
};

pub mod dice;
pub use dice::{Die, DieResult, Rolls};

pub mod dominos;
pub use dominos::{BonePile, Domino, DominoHand, MAX_PIPS, Train};

pub mod metered_resource;
pub use metered_resource::MeteredResource;

pub mod refilling_pool;
pub use refilling_pool::RefillingPool;

pub mod spinners;
pub use spinners::{Spinner, Wedge, wedges_from_tuples, wedges_from_values};

pub mod gameerror;
pub use gameerror::{
    CardError, DiceError, DominoError, GameError, GridError, PathfindingError, RefillingPoolError,
    SpinnerError, ValueError,
};

pub mod grid;
pub use grid::{Grid, GridSize, GridTopology, Point, PointDelta};

pub mod fov;
pub use fov::{
    BlockingRect, FovMap, RectangleFov, perimeter_raycasting, perimeter_raycasting_into,
    rectangle_based_fov, rectangle_based_fov_into, recursive_shadowcasting,
    recursive_shadowcasting_into,
};

pub mod ordering;
pub use ordering::{
    AscendingOrder, DescendingOrder, Max, MaxPriorityQ, Min, MinPriorityQ, PriorityQueue,
    RankedOrder,
};

pub mod pathfinding;
pub use pathfinding::{
    Cost, HeuristicWeight, MoveSet, Path, SearchMap, a_star, a_star_weighted,
    a_star_weighted_with_rng, a_star_weighted_with_topology, a_star_weighted_with_topology_and_rng,
    a_star_with_rng, a_star_with_topology, a_star_with_topology_and_rng, dijkstra_map,
    dijkstra_map_with_rng, dijkstra_map_with_topology, dijkstra_map_with_topology_and_rng,
    path_from_search_map,
};

/// The crate-wide result type for APIs that can return [`GameError`].
pub type GameResult<T> = Result<T, GameError>;

/// Returns early with the supplied error when a condition is false.
///
/// The error is converted into the enclosing function's error type with [`Into`].
#[macro_export]
macro_rules! ensure {
    ($cond:expr, $err:expr) => {
        if !$cond {
            return Err($err.into());
        }
    };
}
