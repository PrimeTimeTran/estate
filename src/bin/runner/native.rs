//! Runs submissions directly on the host using `rustc`, `python3` and `node`.

use estate::{model::Language, prelude::*};

use super::{Executor, Run, RunTelemetry, Runner, TestCase};

pub struct NativeRunner;
#[async_trait::async_trait]
impl Runner for NativeRunner {
	async fn run(
		&self,
		run: &Run,
		language: Language,
		test: &TestCase,
	) -> anyhow::Result<RunTelemetry> {
		tracing::debug!("NativeRunner::run: language={language:?}");
		let result = match language {
			Language::Rust => {
				tracing::debug!("starting rust runner");
				Self::run_rust(run, test).await
			}
			Language::Python => {
				tracing::debug!("starting python runner");
				Self::run_python(run, test).await
			}
			Language::JavaScript => {
				tracing::debug!("starting javascript runner");
				Self::run_javascript(run, test).await
			}
		};
		tracing::debug!("NativeRunner::run: finished");
		result
	}
}

impl NativeRunner {
	async fn run_rust(run: &Run, test: &TestCase) -> anyhow::Result<RunTelemetry> {
		let setup_start = Instant::now();

		let source = run.dir.join(run.language.entry());
		let binary = run.dir.join("solution");

		let setup_ms = setup_start.elapsed().as_millis();

		let compile_start = Instant::now();

		let mut rustc = tokio::process::Command::new("rustc");
		// Link with Xcode's own toolchain. If another one is selected in Xcode (e.g. a
		// swift.org release), `cc` can't find a linker and every build fails.
		#[cfg(target_os = "macos")]
		rustc.env("TOOLCHAINS", "com.apple.dt.toolchain.XcodeDefault");
		let output = rustc
			.arg(&source)
			.arg("-O")
			.arg("-o")
			.arg(&binary)
			.output()
			.await?;

		let compile_ms = compile_start.elapsed().as_millis();

		if !output.status.success() {
			return Ok(RunTelemetry::from_compile(
				Language::Rust,
				setup_ms,
				compile_ms,
				output.status.code(),
				String::from_utf8_lossy(&output.stdout).into_owned(),
				String::from_utf8_lossy(&output.stderr).into_owned(),
			));
		}

		let (output, execution_ms) =
			Executor::execute(&binary.to_string_lossy(), &[], &test.input).await?;

		Ok(RunTelemetry::new(
			Language::Rust,
			setup_ms,
			compile_ms,
			execution_ms,
			output.status.code(),
			String::from_utf8_lossy(&output.stdout).into_owned(),
			String::from_utf8_lossy(&output.stderr).into_owned(),
		))
	}
	async fn run_python(run: &Run, test: &TestCase) -> anyhow::Result<RunTelemetry> {
		let source = run.dir.join(run.language.entry());
		let (output, execution_ms) = Executor::execute("python3", &[&source], &test.input).await?;
		Ok(RunTelemetry::new(
			Language::Python,
			0,
			0,
			execution_ms,
			output.status.code(),
			String::from_utf8_lossy(&output.stdout).into_owned(),
			String::from_utf8_lossy(&output.stderr).into_owned(),
		))
	}
	async fn run_javascript(run: &Run, test: &TestCase) -> anyhow::Result<RunTelemetry> {
		let source = run.dir.join(run.language.entry());
		let (output, execution_ms) = Executor::execute("node", &[&source], &test.input).await?;
		Ok(RunTelemetry::new(
			Language::JavaScript,
			0,
			0,
			execution_ms,
			output.status.code(),
			String::from_utf8_lossy(&output.stdout).into_owned(),
			String::from_utf8_lossy(&output.stderr).into_owned(),
		))
	}
}

/// These tests need `rustc`, `python3` and `node` on `PATH`.
#[cfg(test)]
mod tests {
	use super::{
		super::{Submission, TestStatus, fixture::*},
		*,
	};

	/// Success, wrong answer and failure must each get their own status.
	async fn check_every_outcome(language: Language) {
		let problem = two_sum(language).await;
		let success = Submission::for_success(&problem, language).unwrap();
		let wrong = Submission::for_wrong_answer(&problem, language);
		let failure = Submission::for_failure(&problem, language);
		for (submission, expected) in [
			(success, TestStatus::Passed),
			(wrong, TestStatus::WrongAnswer),
			(failure, TestStatus::RuntimeError),
		] {
			let statuses = judge(NativeRunner, language, &submission.source)
				.await
				.unwrap();
			assert_eq!(statuses.len(), 3);
			assert!(
				statuses.iter().all(|s| *s == expected),
				"{language:?}: expected {expected:?}, got {statuses:?}"
			);
		}
	}

	#[tokio::test]
	async fn python_outcomes() {
		check_every_outcome(Language::Python).await;
	}

	#[tokio::test]
	async fn javascript_outcomes() {
		check_every_outcome(Language::JavaScript).await;
	}

	#[tokio::test]
	async fn rust_outcomes() {
		check_every_outcome(Language::Rust).await;
	}

	#[tokio::test]
	async fn rust_compile_error_is_returned_in_stderr() {
		let language = Language::Rust;
		let problem = two_sum(language).await;
		let run = TempRun::new(&problem, language, "fn main() { let x: i32 = \"no\"; }").await;
		let telemetry = NativeRunner
			.run(&run.0, language, &problem.test_cases[0])
			.await
			.unwrap();
		assert_eq!(telemetry.exit_code, Some(1));
		assert_eq!(telemetry.execution_ms, 0);
		assert!(
			telemetry.stderr.contains("mismatched types"),
			"{}",
			telemetry.stderr
		);
	}
}
