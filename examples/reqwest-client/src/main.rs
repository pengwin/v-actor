//! Example client that calls remote virtual actors with reqwest.

#![allow(missing_docs)]

mod app;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run()
}
