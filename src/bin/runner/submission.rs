//! The code being judged, and the input a run needs to judge it.

use estate::{model::Language, prelude::*};

use super::{Problems, TestCase};

pub struct Submission<'p> {
	pub id: Uuid,
	pub problem: &'p Problems,
	pub source: String,
}

impl<'p> Submission<'p> {
	pub fn new(problem: &'p Problems, source: impl Into<String>) -> Self {
		Self {
			id: Uuid::new_v4(),
			problem,
			source: source.into(),
		}
	}
	pub fn for_success(problem: &'p Problems, language: Language) -> anyhow::Result<Self> {
		let source = problem.success_source(language)?;
		Ok(Self::new(problem, source))
	}
	pub fn for_failure(problem: &'p Problems, language: Language) -> Self {
		Self::new(
			problem,
			match language {
				Language::Rust => {
					r#"
fn main() {
	panic!("intentional failure");
}
"#
				}
				Language::Python => {
					r#"
raise Exception("intentional failure")
"#
				}
				Language::JavaScript => {
					r#"
throw new Error("intentional failure");
"#
				}
			},
		)
	}
	pub fn for_wrong_answer(problem: &'p Problems, language: Language) -> Self {
		Self::new(
			problem,
			match language {
				Language::Rust => {
					r#"
fn main() {
	println!("0");
}
"#
				}
				Language::Python => {
					r#"
print("0")
"#
				}
				Language::JavaScript => {
					r#"
console.log("0");
"#
				}
			},
		)
	}
}

#[derive(Clone, Debug)]
pub struct RunInput {
	pub solution: String,
	pub test_cases: Vec<TestCase>,
}

impl RunInput {
	pub fn new(solution: String, problem: &Problems) -> anyhow::Result<Self> {
		anyhow::ensure!(
			!problem.test_cases.is_empty(),
			"cannot run solution without test cases"
		);
		Ok(Self {
			solution,
			test_cases: problem.test_cases.clone(),
		})
	}
}

#[cfg(test)]
mod tests {
	use super::{super::fixture::*, *};

	#[tokio::test]
	async fn each_submission_gets_its_own_id() {
		let problem = two_sum(Language::Python).await;
		let a = Submission::new(&problem, "pass");
		let b = Submission::new(&problem, "pass");
		assert_ne!(a.id, b.id);
		assert_eq!(a.source, "pass");
	}

	#[tokio::test]
	async fn success_failure_and_wrong_answer_differ() {
		for language in LANGUAGES {
			let problem = two_sum(language).await;
			let success = Submission::for_success(&problem, language).unwrap().source;
			let failure = Submission::for_failure(&problem, language).source;
			let wrong = Submission::for_wrong_answer(&problem, language).source;

			assert_eq!(success, problem.success_source(language).unwrap());
			assert!(failure.contains("intentional failure"), "{language:?}");
			assert!(wrong.contains("\"0\""), "{language:?}");
		}
	}

	#[tokio::test]
	async fn run_input_copies_the_test_cases() {
		let problem = two_sum(Language::Python).await;
		let input = RunInput::new("pass".into(), &problem).unwrap();
		assert_eq!(input.solution, "pass");
		assert_eq!(input.test_cases.len(), problem.test_cases.len());
	}

	#[test]
	fn run_input_rejects_a_problem_without_test_cases() {
		let problem = Problems {
			id: 1,
			slug: "empty".into(),
			test_cases: vec![],
		};
		let error = RunInput::new("pass".into(), &problem).unwrap_err();
		assert!(error.to_string().contains("without test cases"), "{error}");
	}
}
