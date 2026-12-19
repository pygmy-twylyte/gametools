use gametools::{
    AddCard, BonePile, Deck, Die, Grid, GridSize, GridTopology, HeuristicWeight, MoveSet, Pile,
    Point, PointDelta, RefillingPool, Spinner, Wedge, a_star_weighted_with_rng,
    a_star_weighted_with_topology_and_rng, a_star_with_rng, a_star_with_topology_and_rng,
    cards::std_playing_cards::standard_52, dijkstra_map_with_rng,
    dijkstra_map_with_topology_and_rng,
};
use rand::{RngCore, SeedableRng, rngs::StdRng};

fn rng() -> StdRng {
    StdRng::seed_from_u64(38)
}

#[test]
fn dice_use_the_supplied_rng_for_every_roll_and_explosion() {
    for die in [Die::new(6).unwrap(), Die::exploding(2, 2).unwrap()] {
        let mut batch_rng = rng();
        let mut individual_rng = rng();
        let batch = die.roll_n_with_rng(100, &mut batch_rng);
        let individual: Vec<_> = (0..100)
            .map(|_| die.roll_with_rng(&mut individual_rng))
            .collect();
        assert_eq!(batch.as_slice(), individual);
        assert_eq!(batch_rng.next_u64(), individual_rng.next_u64());
    }

    // Force two explosions followed by a terminating roll: 2 + 2 + 1.
    struct ScriptedRng(std::vec::IntoIter<u64>);
    impl RngCore for ScriptedRng {
        fn next_u64(&mut self) -> u64 {
            self.0.next().expect("unexpected extra roll")
        }
        fn next_u32(&mut self) -> u32 {
            panic!("this die samples u64 values")
        }
        fn fill_bytes(&mut self, _: &mut [u8]) {
            panic!("this die samples u64 values")
        }
    }
    let mut scripted = ScriptedRng(vec![u64::MAX, u64::MAX, 0].into_iter());
    assert_eq!(
        Die::exploding(2, 2).unwrap().roll_with_rng(&mut scripted),
        5
    );
    assert!(scripted.0.next().is_none());
    let mut actual_rng = rng();
    let mut untouched_rng = rng();
    assert!(
        Die::new(6)
            .unwrap()
            .roll_n_with_rng(0, &mut actual_rng)
            .is_empty()
    );
    assert_eq!(actual_rng.next_u64(), untouched_rng.next_u64());
}

#[test]
fn seeded_shuffles_preserve_cards_and_repeat_across_multiple_shuffles() {
    let original = Deck::from_faces("standard", standard_52());
    let mut deck = original.clone();
    let mut replay = original.clone();
    let mut actual_rng = rng();
    let mut replay_rng = rng();
    for _ in 0..5 {
        deck.shuffle_with_rng(&mut actual_rng);
        replay.shuffle_with_rng(&mut replay_rng);
        assert_eq!(deck, replay);
        assert_eq!(deck.deck_id(), original.deck_id());
        assert_eq!(deck.cards().len(), original.cards().len());
        assert!(
            original
                .cards()
                .iter()
                .all(|card| deck.cards().contains(card))
        );
    }
    assert_ne!(deck.cards(), original.cards());

    let mut pile = Pile::new_pile("discard");
    for card in original.cards() {
        pile.add_card(card.clone());
    }
    let mut replay = pile.clone();
    let mut actual_rng = rng();
    let mut replay_rng = rng();
    for _ in 0..5 {
        pile.shuffle_with_rng(&mut actual_rng);
        replay.shuffle_with_rng(&mut replay_rng);
        assert_eq!(pile, replay);
        assert_eq!(pile.cards().len(), original.cards().len());
        assert!(
            original
                .cards()
                .iter()
                .all(|card| pile.cards().contains(card))
        );
    }
    assert_ne!(pile.cards(), original.cards());
}

#[test]
fn bone_piles_repeat_tile_order_and_preserve_the_full_set() {
    for most_pips in [0, 6, 255] {
        let mut pile = BonePile::new_with_rng(most_pips, &mut rng());
        let mut replay = BonePile::new_with_rng(most_pips, &mut rng());
        let mut tiles = Vec::new();
        while let Some(tile) = pile.draw_tile() {
            let other = replay.draw_tile().unwrap();
            assert_eq!(tile.as_tuple(), other.as_tuple());
            tiles.push(tile.as_tuple());
        }
        assert!(replay.draw_tile().is_none());
        tiles.sort_unstable();
        let max = most_pips.min(gametools::MAX_PIPS);
        let expected: Vec<_> = (0..=max)
            .flat_map(|left| (left..=max).map(move |right| (left, right)))
            .enumerate()
            .map(|(id, (left, right))| (left, right, id))
            .collect();
        assert_eq!(tiles, expected);
    }
}

#[test]
fn spinners_use_seeded_weights_and_preserve_covered_and_zero_width_behavior() {
    use rand::distr::{Distribution, weighted::WeightedIndex};
    let spinner = Spinner::new(vec![
        Wedge::new_weighted('a', 1),
        Wedge::new_weighted('b', 3).cover(),
        Wedge::new_weighted('c', 0),
        Wedge::new_weighted('d', 2),
    ]);
    let mut actual_rng = rng();
    let mut expected_rng = rng();
    let distribution = WeightedIndex::new([1, 3, 0, 2]).unwrap();
    for _ in 0..100 {
        let expected =
            [Some('a'), None, Some('c'), Some('d')][distribution.sample(&mut expected_rng)];
        assert_eq!(spinner.spin_with_rng(&mut actual_rng), expected);
    }
    assert_eq!(actual_rng.next_u64(), expected_rng.next_u64());
    assert_eq!(
        Spinner::<char>::new(vec![]).spin_with_rng(&mut actual_rng),
        None
    );
    assert_eq!(
        Spinner::new(vec![Wedge::new_weighted('a', 0)]).spin_with_rng(&mut actual_rng),
        None
    );
}

#[test]
fn pools_replay_draws_refills_and_mutations() {
    // Using a trait object also checks support for dynamically sized RNGs.
    fn run(rng: &mut dyn RngCore) -> Vec<i32> {
        let mut pool = RefillingPool::new_with_rng(0..10, rng).unwrap();
        let mut output = Vec::new();
        for _ in 0..3 {
            let cycle: Vec<_> = (0..10).map(|_| pool.draw_with_rng(rng)).collect();
            let mut sorted = cycle.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..10).collect::<Vec<_>>());
            output.extend(cycle);
        }
        // Each filtered draw starts from an exhausted pool, exercising its refill.
        output.push(pool.draw_where_with_rng(|_| true, rng).unwrap());
        output.extend((0..9).map(|_| pool.draw_with_rng(rng)));
        output.push(
            pool.draw_with_context_with_rng(&5, |limit, item| item < limit, rng)
                .unwrap(),
        );
        output.extend((0..9).map(|_| pool.draw_with_rng(rng)));
        output.push(pool.draw_with_context_or_any_with_rng(&100, |limit, item| item > limit, rng));
        output.extend((0..9).map(|_| pool.draw_with_rng(rng)));
        output.push(pool.draw_with_context_or_any_with_rng(&10, |limit, item| item < limit, rng));
        pool.add_with_rng(10, rng);
        output.extend((0..30).map(|_| pool.draw_with_rng(rng)));
        assert_eq!(pool.remove_index_with_rng(0, rng).unwrap(), 0);
        output.extend((0..30).map(|_| pool.draw_with_rng(rng)));
        assert_eq!(pool.remove_with_rng(&10, rng), Some(10));
        let remaining: Vec<_> = (0..30).map(|_| pool.draw_with_rng(rng)).collect();
        assert!(remaining.iter().all(|item| (1..10).contains(item)));
        output.extend(remaining);
        output
    }
    let mut actual_rng = rng();
    let mut replay_rng = rng();
    assert_eq!(run(&mut actual_rng), run(&mut replay_rng));
    assert_eq!(actual_rng.next_u64(), replay_rng.next_u64());
}

#[test]
fn seeded_pools_preserve_errors_and_no_match_behavior() {
    let mut actual_rng = rng();
    assert!(RefillingPool::<i32>::new_with_rng([], &mut actual_rng).is_err());
    let mut pool = RefillingPool::new_with_rng([1, 2], &mut actual_rng).unwrap();
    assert_eq!(
        pool.draw_where_with_rng(|i| *i == 1, &mut actual_rng),
        Some(1)
    );
    assert_eq!(pool.draw_where_with_rng(|i| *i == 1, &mut actual_rng), None);
    assert_eq!(
        pool.draw_with_context_with_rng(&1, |c, i| c == i, &mut actual_rng),
        None
    );
    assert!(pool.remove_index_with_rng(2, &mut actual_rng).is_err());
    assert_eq!(pool.remove_with_rng(&3, &mut actual_rng), None);
    assert_eq!(pool.remove_with_rng(&1, &mut actual_rng), Some(1));
    assert!(pool.remove_index_with_rng(0, &mut actual_rng).is_err());
    assert_eq!(pool.remove_with_rng(&2, &mut actual_rng), None);
    assert_eq!(pool.draw_with_rng(&mut actual_rng), 2);
}

#[test]
fn seeded_pathfinding_repeats_entire_routes_and_search_maps() {
    let map = Grid::new(GridSize::new(9, 9).unwrap(), ()).unwrap();
    let start = Point::new(0, 0);
    let goal = Point::new(8, 8);
    let edge = |_, _| Some(1);
    let heuristic = |_: Point, _: Point| 0;
    for seed in 0..10 {
        for moves in [
            MoveSet::Cardinal,
            MoveSet::Diagonal,
            MoveSet::EightWay,
            MoveSet::Custom(&PointDelta::CARDINALS),
            MoveSet::CardinalJump { distance: 2 },
            MoveSet::DiagonalJump { distance: 2 },
        ] {
            macro_rules! replay {
                ($function:ident, $($arg:expr),+ $(,)?) => {{
                    let mut actual_rng = StdRng::seed_from_u64(seed);
                    let mut replay_rng = StdRng::seed_from_u64(seed);
                    let actual = $function($($arg,)+ &mut actual_rng);
                    let repeated = $function($($arg,)+ &mut replay_rng);
                    assert_eq!(actual, repeated);
                    assert_eq!(actual_rng.next_u64(), replay_rng.next_u64());
                    actual
                }};
            }
            let search = replay!(dijkstra_map_with_rng, &map, &[goal], moves, edge);
            assert!(search.costs[start].is_some());
            assert!(replay!(a_star_with_rng, &map, start, goal, moves, edge, heuristic).is_some());
            for weight in [
                HeuristicWeight::Static(0.0),
                HeuristicWeight::Static(1.0),
                HeuristicWeight::Dynamic(1.5),
            ] {
                assert!(
                    replay!(
                        a_star_weighted_with_rng,
                        &map,
                        start,
                        goal,
                        moves,
                        edge,
                        heuristic,
                        weight
                    )
                    .is_some()
                );
                for topology in [GridTopology::Bounded, GridTopology::Toroidal] {
                    replay!(
                        dijkstra_map_with_topology_and_rng,
                        &map,
                        &[goal],
                        moves,
                        topology,
                        edge
                    );
                    assert!(
                        replay!(
                            a_star_with_topology_and_rng,
                            &map,
                            start,
                            goal,
                            moves,
                            topology,
                            edge,
                            heuristic
                        )
                        .is_some()
                    );
                    assert!(
                        replay!(
                            a_star_weighted_with_topology_and_rng,
                            &map,
                            start,
                            goal,
                            moves,
                            topology,
                            edge,
                            heuristic,
                            weight
                        )
                        .unwrap()
                        .is_some()
                    );
                }
            }
        }
    }
}
