//! `origa_backend`: the Origa backend service library. One binary, one
//! deploy: the OAuth 2.1 authorization server in front of the TrailBase
//! login and the MCP endpoint for AI chat bots (task origa#3165).

pub mod analytics;
pub mod config;
pub mod db;
pub mod dictionary;
pub mod errors;
pub mod http;
pub mod learning;
pub mod oauth;
pub mod secrets;
pub mod sessions;
pub mod trailbase;
