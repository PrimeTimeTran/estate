//! A single run: prepare a temp dir, execute each test case, report, clean up.

use estate::{
	model::Language,
	prelude::{logger::*, *},
};

use super::{Executor, Problems, RunInput, Runner, TestCase};

#[derive(Debug)]
pub struct Run {
	pub id: Uuid,
	pub language: Language,
	pub dir: PathBuf,
	pub input: RunInput,
}
impl Run {
	pub fn new(language: Language, input: RunInput) -> std::io::Result<Self> {
		let id = Uuid::new_v4();
		let dir = Path::new("/tmp/leetcode").join(id.to_string());
		std::fs::create_dir_all(&dir)?;
		Ok(Self {
			id,
			dir,
			language,
			input,
		})
	}
	pub async fn prepare(&self, input: RunInput) -> anyhow::Result<()> {
		let solution_filename = self.language.entry();
		tokio::fs::write(self.dir.join(solution_filename), input.solution).await?;
		tokio::fs::write(
			self.dir.join("test_cases.json"),
			serde_json::to_vec_pretty(&input.test_cases)?,
		)
		.await?;
		Ok(())
	}
	pub async fn run_tests(
		&self,
		mut results: Vec<TestResult>,
		runner: Box<dyn Runner>,
		problem: &Problems,
		language: Language,
	) -> Result<Vec<TestResult>> {
		for (index, test_case) in problem.test_cases.iter().enumerate() {
			let telemetry = runner.run(&self, language, test_case).await?;
			let actual = Executor::normalize_output(&telemetry.stdout);
			let expected = Executor::normalize_output(&test_case.expected);
			let status = match telemetry.exit_code {
				Some(0) if actual == expected => TestStatus::Passed,
				Some(0) => TestStatus::WrongAnswer,
				_ => TestStatus::RuntimeError,
			};

			results.push(TestResult {
				actual,
				execution_ms: telemetry.execution_ms,
				expected,
				index,
				input: test_case.input.clone(),
				status,
			});
		}
		Ok(results)
	}
	pub async fn report_results(
		&mut self,
		flow: &TraceFlow,
		results: &[TestResult],
	) -> anyhow::Result<()> {
		flow.debug(&format!("Runner finished: {} test cases", results.len()));
		for result in results {
			if result.status == TestStatus::Passed {
				flow.info(&format!(
					"Test case {} passed ({} ms)",
					result.index + 1,
					result.execution_ms,
				));
			} else {
				// flow_warn!(flow, "Test case {} failed", result.index + 1);
				flow.warn(&format!("  Expected: {}", result.expected));
				flow.warn(&format!("  Actual:   {}", result.actual));
			}
		}
		flow.debug(&format!("Removing Run: {}", self.dir.display()));
		tokio::fs::remove_dir_all(&self.dir).await?;
		flow.debug("Cleanup complete");

		Ok(())
	}
}

#[derive(Debug)]
pub struct TestResult {
	pub index: usize,
	pub input: String,
	pub expected: String,
	pub actual: String,
	pub status: TestStatus,
	pub execution_ms: u128,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TestStatus {
	Passed,
	WrongAnswer,
	RuntimeError,
}

#[cfg(test)]
mod tests {
	use super::{
		super::{RunTelemetry, fixture::*},
		*,
	};

	/// Returns the same output for every test case, so no process is started.
	struct FakeRunner {
		exit_code: Option<i32>,
		stdout: &'static str,
	}
	#[async_trait::async_trait]
	impl Runner for FakeRunner {
		async fn run(&self, _: &Run, language: Language, _: &TestCase) -> anyhow::Result<RunTelemetry> {
			let stdout = self.stdout.to_string();
			Ok(RunTelemetry::new(
				language,
				0,
				0,
				7,
				self.exit_code,
				stdout,
				String::new(),
			))
		}
	}

	#[tokio::test]
	async fn prepare_writes_the_solution_and_test_cases() {
		for language in LANGUAGES {
			let problem = two_sum(language).await;
			let run = TempRun::new(&problem, language, "the source").await;

			let solution = std::fs::read_to_string(run.0.dir.join(language.entry())).unwrap();
			assert_eq!(solution, "the source");

			let raw = std::fs::read(run.0.dir.join("test_cases.json")).unwrap();
			let cases: Vec<TestCase> = serde_json::from_slice(&raw).unwrap();
			assert_eq!(cases.len(), problem.test_cases.len());
		}
	}

	#[tokio::test]
	async fn output_is_compared_to_each_expected_answer() {
		use TestStatus::*;
		// Two-sum expects [0, 1], [1, 2], [0, 1]. Whitespace must not matter.
		let fake = FakeRunner {
			exit_code: Some(0),
			stdout: "[0,1]\n",
		};
		let statuses = judge(fake, Language::Python, "").await.unwrap();
		assert_eq!(statuses, [Passed, WrongAnswer, Passed]);
	}

	#[tokio::test]
	async fn bad_exit_is_a_runtime_error_even_with_the_right_output() {
		// `None` means the process was killed by a signal.
		for exit_code in [Some(1), None] {
			let fake = FakeRunner {
				exit_code,
				stdout: "[0, 1]",
			};
			let statuses = judge(fake, Language::Python, "").await.unwrap();
			assert!(statuses.iter().all(|s| *s == TestStatus::RuntimeError));
		}
	}

	#[tokio::test]
	async fn results_record_the_case_they_came_from() {
		let language = Language::Python;
		let problem = two_sum(language).await;
		let run = TempRun::new(&problem, language, "").await;
		let fake = FakeRunner {
			exit_code: Some(0),
			stdout: "[0, 1]",
		};
		let results = run
			.0
			.run_tests(vec![], Box::new(fake), &problem, language)
			.await
			.unwrap();
		for (index, result) in results.iter().enumerate() {
			assert_eq!(result.index, index);
			assert_eq!(result.input, problem.test_cases[index].input);
			assert_eq!(result.execution_ms, 7);
		}
	}

	#[tokio::test]
	async fn report_removes_the_run_dir() {
		let problem = two_sum(Language::Python).await;
		let mut run = TempRun::new(&problem, Language::Python, "").await;
		assert!(run.0.dir.exists());
		let flow = Tracer::new("test").flow("execution");
		run.0.report_results(&flow, &[]).await.unwrap();
		assert!(!run.0.dir.exists());
	}
}
