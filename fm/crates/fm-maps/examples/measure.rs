//! How long a whole cell takes to derive and how large its piece is, on made-up dense data (a street every 90 m, eight houses a block). `cargo run --release -p fm-maps --example measure`
use fm_domain::map::CellId;
use std::time::Instant;

fn main() {
    let cell = CellId::of([13.01, 51.21]);
    let answer = fm_maps::made_up::for_cell(cell);
    let raw_bytes = answer.to_string().len();
    let t = Instant::now();
    let piece = fm_maps::derive(&answer, cell).expect("derives");
    let derive_ms = t.elapsed().as_millis();
    let t = Instant::now();
    let (bytes, name) = piece.seal();
    let seal_ms = t.elapsed().as_millis();
    let gz = {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&bytes).unwrap();
        e.finish().unwrap().len()
    };
    println!("cell {cell:?}: raw answer {} kB; {} houses, {} street pieces", raw_bytes / 1024, piece.houses.len(), piece.streets.len());
    println!("derive {derive_ms} ms, seal {seal_ms} ms; piece {} kB, gzip {} kB; name {}…", bytes.len() / 1024, gz / 1024, &name[..12]);
    // what every device does when it opens the Gebiet: read the piece (checked against its name) and put the Gebiet together
    let t = Instant::now();
    let read = fm_maps::Piece::read(&bytes, &name).expect("reads");
    let read_ms = t.elapsed().as_millis();
    let b = cell.bounds();
    let ring = vec![[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]], [b[0], b[1]]];
    let t = Instant::now();
    let field = fm_maps::assemble(&[read], &ring);
    println!("read {read_ms} ms, assemble {} ms ({} houses)", t.elapsed().as_millis(), field.houses.len());
}
