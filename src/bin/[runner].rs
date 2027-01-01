//! Leetcode Module
//!
//! Proof of concept/Dry run for testing the entire suite of tools needed to
//! provision resources to execute runtime code and evaluate the results in a consistently.
//!
//! - [Rust]
//! - [Docker]
//! - [Bash/Shell]
//!
//! ## Host/Local Run (default)
//! cargo -q run --bin runner -- python
//! 
//! Specify the runner to be used.
//! RUNNER=native cargo -q run --bin runner -- python
//!
//! ## Docker Run
//!
//! 1. Build docker image
//! docker build -t leetcode-runner -f src/Dockerfile .
//! 
//! 2. Run the runner with docker 
//! RUNNER=docker cargo -q run --bin runner -- python
//! 
//! ## Run Tests
//! cargo test --bin runner
//! 
//! ## Run tests including Docker tests(fail if run in a machine without image built)
//! cargo test --bin runner -- --include-ignored

#![allow(warnings)]

use estate::{
	default_problem,
	model::Language,
	prelude::{logger::*, *},
};

#[cfg(not(target_arch = "wasm32"))]
#[path = "./runner/mod.rs"]
mod runner;

#[cfg(not(target_arch = "wasm32"))]
use runner::{DockerRunner, NativeRunner, Problems, Run, RunInput, Runner, Submission};

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let _result = setup_logging();
	match run().await {
		Ok(()) => {
			tracing::debug!("Runner completed successfully");
		}
		Err(error) => {
			tracing::error!("{error:#}");
			std::process::exit(1);
		}
	}
	Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[tracing::instrument]
async fn run() -> anyhow::Result<()> {
	let trace = Tracer::new("app");
	let flow = trace.flow("execution");
	let language = Language::from_arg(env::args().nth(1).as_deref())?;
	let backend = env::var("RUNNER").unwrap_or_else(|_| "native".into());
	tracing::info!("Language {:?}", language);
	tracing::info!("Execution environment {:?}", backend);

	let problem = Problems::load(default_problem!(), language).await?;

	let submission = Submission::for_success(&problem, language)?;
	let input = RunInput::new(submission.source.clone(), &problem)?;
	let mut run = Run::new(language, input.clone())?;
	run.prepare(input).await?;
	flow.debug(&format!(
		"Prepared: dir={}, exists={}",
		run.dir.display(),
		run.dir.exists()
	));
	let mut entries = tokio::fs::read_dir(&run.dir).await?;
	while let Some(entry) = entries.next_entry().await? {
		flow.debug(&format!("Prepared file: {}", entry.path().display()));
	}
	let runner: Box<dyn Runner> = match backend.as_str() {
		"native" => Box::new(NativeRunner),
		"docker" => Box::new(DockerRunner),
		other => anyhow::bail!("unknown runner: {other}"),
	};
	flow.debug(&format!(
		"Starting runner: backend={backend}, language={language:?}"
	));
	let cases = Vec::with_capacity(problem.test_cases.len());
	let results = run.run_tests(cases, runner, &problem, language).await?;
	run.report_results(&flow, &results).await?;
	flow.info("Runner completed successfully");
	Ok(())
}
