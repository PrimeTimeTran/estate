use anyhow::{Context as CtxAnyhow, anyhow};
use jev_sdk::{Noul, Question, Score, TypeSafeClient};

use crate::{model::task::TaskResult, prelude::*};

mod r#const;
pub use r#const::*;

#[path = "./enum.rs"]
mod sdlc_enum;
pub use sdlc_enum::{Status, *};

mod evaluator;

pub mod r#fn;
pub use r#fn::*;

mod generator;

mod r#impl;

mod outcome;
use outcome::*;

mod pipeline;
pub use pipeline::*;

mod prompt;
use prompt as p;

mod r#struct;
pub use r#struct::{PLSession, *};

#[path = "./trait.rs"]
mod sdlc_trait;
pub use sdlc_trait::*;

mod stage;

mod workspace;

mod ui;
pub use ui::*;

impl Context {
	fn new(state: NativeState, api: ApiService) -> Self {
		Self { state, api }
	}
}
impl Ctx for Context {
	fn api(&self) -> &Self::Api {
		&self.api
	}
	fn api_mut(&mut self) -> &mut Self::Api {
		&mut self.api
	}
	fn initial_state() -> Self::AppState {
		structs::S {
			context: PhantomData,
			state: PhantomData,
			view: ViewType::MarkdownScreen,
		}
	}
	type Api = ApiService;
	type AppState = structs::S<Context>;
	type EventReceiver = BroadcastReceiver<crate::e::Event>;
	type EventSender = BroadcastSender<crate::e::Event>;
	type GuiState = NativeGuiState;
}
impl Default for Context {
	fn default() -> Self {
		Self::new(NativeState::default(), ApiService::default())
	}
}
#[derive(Clone)]
pub struct Context {
	pub state: NativeState,
	pub api: ApiService,
}

// cmd+alt+f
// - Search in all files overlay
// cmd+shift+f
// - Search in all files tab
// cmd+f
// - Search in file

// cargo nextest run -p estate -E 'test(/sdlc/)'
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn build_steps_are_small_and_sequential() {
		let steps = build_steps();
		assert!(!steps.is_empty());
		assert!(steps[0].contains("plan.md"));
		assert!(steps[1].contains("Inspect"));
		assert!(steps.iter().any(|s| s.contains("tests")));
		assert!(steps.iter().any(|s| s.contains("failures")));
		assert!(steps.last().unwrap().contains("remaining work"));
	}

	#[test]
	fn build_step_prompt_contains_step_and_context() {
		let prompt = build_step_prompt(
			"Read plan.md and identify the files that must be created or modified.",
			1,
			10,
			"Plan says to create hello-world.js.",
			"CWD: /project\nFILES:\nhello-world.js",
		);

		assert!(prompt.contains("BUILD STEP 1/10"));
		assert!(prompt.contains("hello-world.js"));
		assert!(prompt.contains("Plan says"));
	}
}
