//! Prints the made-up Overpass answer for a box, for local test stacks that need a map source without network
//! (`scripts/rs-e2e/overpass-stub.mjs`): `overpass <south> <west> <north> <east>`.
fn main() {
    let args: Vec<f64> = std::env::args().skip(1).take(4).filter_map(|v| v.parse().ok()).collect();
    let [s, w, n, e] = args[..] else {
        eprintln!("usage: overpass <south> <west> <north> <east>");
        std::process::exit(2);
    };
    println!("{}", fm_maps::made_up::overpass([s, w, n, e]));
}
