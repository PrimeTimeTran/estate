//! Parts of the `runner` bin, in the order a run uses them.
//!
//! | File            | Job                                                      |
//! | --------------- | -------------------------------------------------------- |
//! | `problem.rs`    | Load a problem and its test cases from `src/data`        |
//! | `submission.rs` | Source code to judge: success, failure, wrong answer     |
//! | `run.rs`        | One run: temp dir, test loop, pass/fail, report, cleanup |
//! | `backend.rs`    | `Runner` trait and telemetry shared by every backend     |
//! | `native.rs`     | Backend: run with the host's toolchains                  |
//! | `docker.rs`     | Backend: run in the sandboxed `leetcode-runner` image    |

mod backend;
mod docker;
mod native;
mod problem;
mod run;
mod submission;

pub use backend::{Executor, RunTelemetry, Runner};
pub use docker::DockerRunner;
pub use native::NativeRunner;
pub use problem::{Problems, TestCase};
pub use run::{Run, TestResult, TestStatus};
pub use submission::{RunInput, Submission};

/// Helpers shared by the tests in this folder.
#[cfg(test)]
mod fixture {
	use estate::{model::Language, prelude::*};

	use super::*;

	pub const LANGUAGES: [Language; 3] = [Language::Rust, Language::Python, Language::JavaScript];

	pub async fn two_sum(language: Language) -> Problems {
		Problems::load("two-sum", language).await.unwrap()
	}

	/// A prepared run whose temp dir is removed on drop, even when a test panics.
	pub struct TempRun(pub Run);
	impl TempRun {
		pub async fn new(problem: &Problems, language: Language, source: &str) -> Self {
			let input = RunInput::new(source.into(), problem).unwrap();
			let run = Self(Run::new(language, input.clone()).unwrap());
			run.0.prepare(input).await.unwrap();
			run
		}
	}
	impl Drop for TempRun {
		fn drop(&mut self) {
			let _ = std::fs::remove_dir_all(&self.0.dir);
		}
	}

	/// Judge `source` against every two-sum test case.
	pub async fn judge(
		runner: impl Runner + 'static,
		language: Language,
		source: &str,
	) -> anyhow::Result<Vec<TestStatus>> {
		let problem = two_sum(language).await;
		let run = TempRun::new(&problem, language, source).await;
		let results = run
			.0
			.run_tests(vec![], Box::new(runner), &problem, language)
			.await?;
		Ok(results.into_iter().map(|result| result.status).collect())
	}
}

#[cfg(test)]
mod tests {
	use estate::{
		model::Language,
		prelude::{logger::*, *},
	};

	use super::{NativeRunner, Submission, TestStatus, fixture::*};

	/// The same steps as `run()` in `[runner].rs`.
	#[tokio::test]
	async fn full_run_passes_and_cleans_up() {
		let language = Language::Python;
		let problem = two_sum(language).await;
		let submission = Submission::for_success(&problem, language).unwrap();
		let mut run = TempRun::new(&problem, language, &submission.source).await;

		let results = run
			.0
			.run_tests(vec![], Box::new(NativeRunner), &problem, language)
			.await
			.unwrap();
		assert_eq!(results.len(), problem.test_cases.len());
		assert!(results.iter().all(|r| r.status == TestStatus::Passed));

		let flow = Tracer::new("test").flow("execution");
		run.0.report_results(&flow, &results).await.unwrap();
		assert!(!run.0.dir.exists());
	}
}
