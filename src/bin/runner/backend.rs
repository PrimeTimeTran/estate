//! What every backend shares: the `Runner` trait, process execution and telemetry.

use estate::{model::Language, prelude::*};

use super::{Run, TestCase};

/// Executes one test case of a run.
#[async_trait::async_trait]
pub trait Runner {
	async fn run(
		&self,
		run: &Run,
		language: Language,
		test_case: &TestCase,
	) -> anyhow::Result<RunTelemetry>;
}

pub struct Executor;
impl Executor {
	pub async fn execute(
		command: &str,
		args: &[&Path],
		input: &str,
	) -> anyhow::Result<(std::process::Output, u128)> {
		let start = Instant::now();

		let mut child = tokio::process::Command::new(command)
			.args(args)
			.stdin(std::process::Stdio::piped())
			.stdout(std::process::Stdio::piped())
			.stderr(std::process::Stdio::piped())
			.spawn()?;

		if let Some(mut stdin) = child.stdin.take() {
			use tokio::io::AsyncWriteExt;
			stdin.write_all(input.as_bytes()).await?;
		}

		let output = child.wait_with_output().await?;
		let execution_ms = start.elapsed().as_millis();

		Ok((output, execution_ms))
	}
	pub fn normalize_output(output: &str) -> String {
		output
			.trim()
			.chars()
			.filter(|c| !c.is_whitespace())
			.collect()
	}
}

/// Timings and output from executing one test case.
#[derive(Debug, Default)]
pub struct RunTelemetry {
	pub compile_ms: u128,
	pub execution_ms: u128,
	pub exit_code: Option<i32>,
	pub language: Language,
	pub setup_ms: u128,
	pub stderr: String,
	pub stdout: String,
}
impl RunTelemetry {
	pub fn new(
		language: Language,
		setup_ms: u128,
		compile_ms: u128,
		execution_ms: u128,
		exit_code: Option<i32>,
		stdout: String,
		stderr: String,
	) -> Self {
		Self {
			language,
			setup_ms,
			compile_ms,
			execution_ms,
			exit_code,
			stdout,
			stderr,
		}
	}
	pub fn from_compile(
		language: Language,
		setup_ms: u128,
		compile_ms: u128,
		exit_code: Option<i32>,
		stdout: String,
		stderr: String,
	) -> Self {
		Self {
			language,
			setup_ms,
			compile_ms,
			execution_ms: 0,
			exit_code,
			stdout,
			stderr,
		}
	}
	pub fn print(&self) {
		tracing::info!("Language:        {:?}", self.language);
		tracing::info!("Setup:           {} ms", self.setup_ms);
		tracing::info!("Compile:         {} ms", self.compile_ms);
		tracing::info!("Execution:       {} ms", self.execution_ms);
		tracing::info!("Exit code:       {:?}", self.exit_code);
		tracing::info!("Stdout:");
		tracing::info!("{}", self.stdout);
		tracing::info!("Stderr:");
		tracing::info!("{}", self.stderr);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	async fn sh(script: &str, input: &str) -> std::process::Output {
		let args = [Path::new("-c"), Path::new(script)];
		Executor::execute("sh", &args, input).await.unwrap().0
	}

	#[test]
	fn normalize_output_drops_all_whitespace() {
		assert_eq!(Executor::normalize_output(" [0, 1]\r\n"), "[0,1]");
		assert_eq!(Executor::normalize_output("\n\t "), "");
	}

	#[tokio::test]
	async fn execute_pipes_input_to_stdout() {
		let output = sh("cat", "[3, 3]\n6").await;
		assert!(output.status.success());
		assert_eq!(output.stdout, b"[3, 3]\n6");
	}

	#[tokio::test]
	async fn execute_captures_stderr_and_exit_code() {
		let output = sh("cat >/dev/null; echo oops >&2; exit 3", "x").await;
		assert_eq!(output.status.code(), Some(3));
		assert_eq!(output.stderr, b"oops\n");
		assert!(output.stdout.is_empty());
	}

	#[tokio::test]
	async fn execute_measures_time() {
		let args = [Path::new("-c"), Path::new("cat; sleep 0.1")];
		let (_, ms) = Executor::execute("sh", &args, "").await.unwrap();
		assert!(ms >= 100, "{ms} ms");
	}

	#[tokio::test]
	async fn execute_fails_for_a_missing_command() {
		assert!(
			Executor::execute("no-such-command-xyz", &[], "")
				.await
				.is_err()
		);
	}

	#[test]
	fn telemetry_keeps_each_timing_in_its_own_field() {
		let ran = RunTelemetry::new(Language::Rust, 1, 2, 3, Some(0), "out".into(), "err".into());
		assert_eq!((ran.setup_ms, ran.compile_ms, ran.execution_ms), (1, 2, 3));
		assert_eq!((ran.stdout.as_str(), ran.stderr.as_str()), ("out", "err"));

		let failed =
			RunTelemetry::from_compile(Language::Rust, 1, 2, Some(1), "out".into(), "err".into());
		assert_eq!(
			(failed.setup_ms, failed.compile_ms, failed.execution_ms),
			(1, 2, 0)
		);
		assert_eq!(failed.exit_code, Some(1));
	}
}
