//! Runs submissions in the sandboxed `leetcode-runner` image.
//!
//! Build it from `crates/estate`:
//! `docker build -t leetcode-runner -f src/Dockerfile .`

use anyhow::Context;
use estate::{model::Language, prelude::*};
use tokio::{
	process::Child,
	time::{Duration, timeout},
};

use super::{Run, RunTelemetry, Runner, TestCase};

pub struct DockerRunner;
#[async_trait::async_trait]
impl Runner for DockerRunner {
	async fn run(
		&self,
		run: &Run,
		language: Language,
		test: &TestCase,
	) -> anyhow::Result<RunTelemetry> {
		tracing::debug!("DockerRunner::run: language={language:?}");
		Self::docker_run(run, language, test).await
	}
}
impl DockerRunner {
	async fn docker_run(
		run: &Run,
		language: Language,
		test: &TestCase,
	) -> anyhow::Result<RunTelemetry> {
		let input_path = run.dir.join("input");
		tokio::fs::write(&input_path, &test.input).await?;
		tracing::debug!("DOCKER test input: {:?}", test.input);
		let child = Self::spawn_instance(run, language).await?;
		let output = timeout(Duration::from_secs(5), child.wait_with_output())
			.await
			.context("Docker execution timed out after 5 seconds")?
			.context("failed waiting for Docker")?;

		let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
		let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

		if !output.status.success() {
			anyhow::bail!(
				"Docker runner failed (exit code {:?})\n\
				 language: {:?}\n\
				 stderr:\n{stderr}\n\
				 stdout:\n{stdout}",
				output.status.code(),
				language,
			);
		}

		let result_path = run.dir.join("result.json");
		let raw_result = tokio::fs::read_to_string(&result_path)
			.await
			.with_context(|| {
				format!(
					"Docker runner completed but did not produce {}",
					result_path.display()
				)
			})?;

		let container: ContainerResult =
			serde_json::from_str(&raw_result).context("Docker runner produced invalid result.json")?;
		anyhow::ensure!(
			container.run_id == run.id.to_string(),
			"Docker runner returned mismatched run ID: expected {}, got {}",
			run.id,
			container.run_id
		);

		Ok(RunTelemetry::new(
			language,
			container.setup_ms,
			container.compile_ms,
			container.execution_ms,
			container.exit_code,
			stdout,
			stderr,
		))
	}
	async fn spawn_instance(run: &Run, language: Language) -> Result<Child> {
		let volume = format!("{}:/run:rw", run.dir.display());
		tracing::debug!("DOCKER volume: {volume}");
		tokio::process::Command::new("/usr/local/bin/docker")
			.args([
				"run",
				"--rm",
				"-i",
				"--network=none",
				"--read-only",
				"--tmpfs",
				"/tmp:rw,noexec,nosuid,size=64m",
				"--cpus=1",
				"--memory=256m",
				"--pids-limit=64",
				"--cap-drop=ALL",
				"--security-opt=no-new-privileges",
				"--user=1000:1000",
				"-e",
				&format!("RUN_ID={}", run.id),
				"-e",
				&format!("LANGUAGE={}", language.as_str()),
				"-v",
				&volume,
				"leetcode-runner",
			])
			.stdin(std::process::Stdio::piped())
			.stdout(std::process::Stdio::piped())
			.stderr(std::process::Stdio::piped())
			.spawn()
			.context("failed to start Docker")
	}
}

/// `result.json`, written by `src/runner.sh` inside the container.
#[derive(Debug, serde::Deserialize)]
struct ContainerResult {
	run_id: String,
	setup_ms: u128,
	compile_ms: u128,
	execution_ms: u128,
	exit_code: Option<i32>,
}

/// Tests marked `ignore` start real containers. Build the image, then run:
/// `cargo test --bin runner docker -- --ignored`
#[cfg(test)]
mod tests {
	use super::{
		super::{Submission, TestStatus, fixture::*},
		*,
	};

	async fn check_outcomes(language: Language) {
		let problem = two_sum(language).await;

		let success = Submission::for_success(&problem, language).unwrap();
		let statuses = judge(DockerRunner, language, &success.source)
			.await
			.unwrap();
		assert_eq!(statuses.len(), 3);
		assert!(
			statuses.iter().all(|s| *s == TestStatus::Passed),
			"{statuses:?}"
		);

		let wrong = Submission::for_wrong_answer(&problem, language);
		let statuses = judge(DockerRunner, language, &wrong.source).await.unwrap();
		assert!(
			statuses.iter().all(|s| *s == TestStatus::WrongAnswer),
			"{statuses:?}"
		);

		// Unlike `NativeRunner`, a crashing submission aborts the whole run.
		let failure = Submission::for_failure(&problem, language);
		let error = judge(DockerRunner, language, &failure.source)
			.await
			.unwrap_err();
		assert!(error.to_string().contains("intentional failure"), "{error}");
	}

	#[test]
	fn parses_result_json() {
		let result: ContainerResult = serde_json::from_str(
			r#"{"run_id": "abc", "setup_ms": 0, "compile_ms": 12, "execution_ms": 34, "exit_code": 0}"#,
		)
		.unwrap();
		assert_eq!(result.run_id, "abc");
		assert_eq!((result.compile_ms, result.execution_ms), (12, 34));
		assert_eq!(result.exit_code, Some(0));
	}

	#[test]
	fn rejects_result_json_without_a_run_id() {
		let raw = r#"{"setup_ms": 0, "compile_ms": 0, "execution_ms": 0, "exit_code": 0}"#;
		assert!(serde_json::from_str::<ContainerResult>(raw).is_err());
	}

	#[tokio::test]
	#[ignore = "needs Docker and the leetcode-runner image"]
	async fn docker_python_outcomes() {
		check_outcomes(Language::Python).await;
	}

	#[tokio::test]
	#[ignore = "needs Docker and the leetcode-runner image"]
	async fn docker_javascript_outcomes() {
		check_outcomes(Language::JavaScript).await;
	}

	#[tokio::test]
	#[ignore = "needs Docker and the leetcode-runner image"]
	async fn docker_rust_outcomes() {
		check_outcomes(Language::Rust).await;
	}
}
