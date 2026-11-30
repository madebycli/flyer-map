//! The piece of the made-up place for the cell of a point, for the browser flows: writes the bytes to a file and prints the cell and name.
//! `cargo run -p fm-maps --example piece -- <lng> <lat> <file>`
use fm_domain::map::CellId;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (lng, lat): (f64, f64) = (args[1].parse().expect("lng"), args[2].parse().expect("lat"));
    let cell = CellId::of([lng, lat]);
    let (bytes, name) = fm_maps::derive(&fm_maps::made_up::for_cell(cell), cell).expect("derives").seal();
    std::fs::write(&args[3], bytes).expect("written");
    let ring = fm_maps::made_up::blocks(0, 0, 2, 2, 2.0);
    // a second Gebiet next to it, one block apart, whose map the app makes itself
    let beside = fm_maps::made_up::blocks(3, 0, 2, 2, 2.0);
    println!("{}", serde_json::json!({ "cell": cell, "name": name, "ring": ring, "beside": beside }));
}
