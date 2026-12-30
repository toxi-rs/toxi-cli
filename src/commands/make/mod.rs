//! `toxi make`: code generators for models, routes, controllers and friends.

mod generators;
mod naming;
mod orm_models;
mod scaffold;

pub use generators::{
    make_controller, make_event, make_job, make_middleware, make_model, make_policy, make_route,
    make_service, make_validator,
};

#[cfg(test)]
mod tests;
