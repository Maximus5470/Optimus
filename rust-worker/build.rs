// Build script - No longer using Cap'n Proto schema
// Using JSON for message passing instead

fn main() {
    // No build steps required
    println!("cargo:rerun-if-changed=build.rs");
}
