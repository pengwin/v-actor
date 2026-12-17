//! Example server that exposes virtual actors over HTTP with axum.

#![allow(missing_docs)]

mod actors;
mod app;
mod server;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run()
}
