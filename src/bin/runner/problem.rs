//! Problems and their test cases, loaded from `src/data/problems`.

use anyhow::Context;
use estate::{
	default_problem, default_problem_source, model::Language, prelude::*, problem_source,
};

#[derive(Clone, Debug)]
pub struct Problems {
	pub id: i64,
	pub slug: String,
	pub test_cases: Vec<TestCase>,
}

impl Problems {
	pub async fn load(slug: impl Into<String>, language: Language) -> anyhow::Result<Self> {
		let slug = slug.into();

		let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
			.join("src/data/problems")
			.join(format!("{slug}.json"));

		let raw = tokio::fs::read_to_string(&path)
			.await
			.with_context(|| format!("failed to read {}", path.display()))?;

		let file: ProblemFile =
			serde_json::from_str(&raw).with_context(|| format!("failed to parse {}", path.display()))?;

		let test_cases = file
			.test_cases
			.get(&language)
			.cloned()
			.ok_or_else(|| anyhow::anyhow!("problem {slug} has no test cases for {language:?}"))?;

		anyhow::ensure!(
			!test_cases.is_empty(),
			"problem {slug} has no test cases for {language:?}"
		);

		Ok(Self {
			id: file
				.id
				.unwrap_or_else(|| estate::NEXT_PROBLEM_ID.fetch_add(1, Ordering::Relaxed)),
			slug: file.slug,
			test_cases,
		})
	}
	pub fn success_source(&self, language: Language) -> anyhow::Result<String> {
		Ok(
			match language {
				Language::Rust => default_problem_source!(Rust),
				Language::Python => default_problem_source!(Python),
				Language::JavaScript => default_problem_source!(JavaScript),
			}
			.into(),
		)
	}
}

/// On-disk shape of `src/data/problems/<slug>.json`.
#[derive(Debug, Deserialize)]
struct ProblemFile {
	pub id: Option<i64>,
	pub slug: String,
	pub test_cases: HashMap<Language, Vec<TestCase>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestCase {
	pub input: String,
	pub expected: String,
}

#[cfg(test)]
mod tests {
	use super::{super::fixture::*, *};

	#[tokio::test]
	async fn loads_two_sum_for_every_language() {
		for language in LANGUAGES {
			let problem = Problems::load("two-sum", language).await.unwrap();
			assert_eq!(problem.id, 1);
			assert_eq!(problem.slug, "two-sum");
			assert_eq!(problem.test_cases.len(), 3, "{language:?}");
			assert_eq!(problem.test_cases[0].input, "[2, 7, 11, 15]\n9");
			assert_eq!(problem.test_cases[0].expected, "[0, 1]");
		}
	}

	#[tokio::test]
	async fn unknown_problem_names_the_missing_file() {
		let error = Problems::load("no-such-problem", Language::Rust)
			.await
			.unwrap_err();
		assert!(
			error.to_string().contains("no-such-problem.json"),
			"{error}"
		);
	}

	#[tokio::test]
	async fn success_source_matches_the_language() {
		let problem = two_sum(Language::Rust).await;
		let source = |language| problem.success_source(language).unwrap();
		assert!(source(Language::Rust).contains("fn main"));
		assert!(source(Language::Python).contains("import json"));
		assert!(source(Language::JavaScript).contains("console.log"));
	}

	#[test]
	fn problem_file_id_is_optional() {
		let file: ProblemFile = serde_json::from_str(
			r#"{"slug": "x", "test_cases": {"python": [{"input": "1", "expected": "2"}]}}"#,
		)
		.unwrap();
		assert_eq!(file.id, None);
		assert_eq!(file.test_cases[&Language::Python].len(), 1);
		assert!(!file.test_cases.contains_key(&Language::Rust));
	}
}
