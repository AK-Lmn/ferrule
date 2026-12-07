//! Prints a read-only scan of this machine's harness folders as JSON.
//! `cargo run --example scan > ../public/sample-scan.json` feeds the browser preview.

fn main() {
    let home = ferrule_lib::harness::home_dir().expect("no home folder");
    let result = ferrule_lib::scan::scan_all(&home);
    println!("{}", serde_json::to_string_pretty(&result).expect("serialize"));
}
