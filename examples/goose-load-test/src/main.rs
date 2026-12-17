//! Load test of the example axum server, driven by goose.

#![allow(missing_docs)]
#![allow(clippy::unwrap_used)]

mod app;

use goose::prelude::GooseError;

fn main() -> Result<(), GooseError> {
    app::run()
}
