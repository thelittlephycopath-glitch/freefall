use freefall_brain_runtime::android_sim::train_android_heuristic_100;

fn main() {
    let seed = std::env::args()
        .nth(1)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0xFEE1);

    let result = train_android_heuristic_100(seed);
    println!("Freefall Android heuristic evolution");
    println!("seed={seed} generations={}", result.generations.len());
    println!(
        "scenarios: training={} held_out={} fault_training={} fault_held_out={}",
        result.scenarios_trained, result.scenarios_held_out,
        result.fault_scenarios_trained, result.fault_scenarios_held_out
    );
    println!("generation,best_training,mean_training,held_out");
    for row in &result.generations {
        println!(
            "{},{},{},{}",
            row.generation, row.best_score, row.mean_score, row.holdout_score
        );
    }
    println!("best_held_out_score={}", result.best_score());
}
