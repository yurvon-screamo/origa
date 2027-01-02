//! Routing and the startup shell: the route table (app_routes), the
//! authenticated gate (protected_route), and the startup loading
//! pipeline (startup_pipeline). Public paths stay at `routes::`.

mod app_routes;
mod protected_route;
mod startup_pipeline;

pub use app_routes::AppRoutes;
pub(crate) use startup_pipeline::{PipelineOutcome, restart_load, run_startup_pipeline};

#[cfg(test)]
mod tests;
#[cfg(all(target_arch = "wasm32", test))]
mod wasm_tests;
