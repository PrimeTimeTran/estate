//! [Macros]
//!
//! The macros used throughout our crate which are as generic as can be made
//!
//!

/// ## [problem_source!]
///
/// Parse  string file path quickly and easily.
#[macro_export]
macro_rules! problem_source {
	($problem:expr, Rust) => {
		include_str!(concat!(
			env!("CARGO_MANIFEST_DIR"),
			"/src/data/problems/",
			$problem,
			"/success.rs"
		))
	};
	($problem:expr, Python) => {
		include_str!(concat!(
			env!("CARGO_MANIFEST_DIR"),
			"/src/data/problems/",
			$problem,
			"/success.py"
		))
	};
	($problem:expr, JavaScript) => {
		include_str!(concat!(
			env!("CARGO_MANIFEST_DIR"),
			"/src/data/problems/",
			$problem,
			"/success.js"
		))
	};
}

#[macro_export]
macro_rules! default_problem {
	() => {
		"two-sum"
	};
}

#[macro_export]
macro_rules! default_problem_source {
	($language:ident) => {
		problem_source!(default_problem!(), $language)
	};
}

#[macro_export]
macro_rules! doc {
	($text:expr) => {{ $text }};
}

/// ## [awe!]
///
/// Acknowledge your awe are the state of affairs.
///
/// Acknowledge the current state of affairs.
#[macro_export]
macro_rules! awe {
	// Section
	($title:expr) => {
		$crate::helpers::print_section(
			$title,
			file!(),
			line!(),
		)
	};
	// Debug a value
	($level:ident, $value:expr) => {
		$crate::helpers::print_debug(
			$crate::helpers::Level::$level,
			stringify!($value),
			&$value,
		)
	};
	// Formatted message
	($level:ident, $($arg:tt)*) => {
		$crate::helpers::print(
			$crate::helpers::Level::$level,
			format_args!($($arg)*),
		)
	};
}
pub use awe;

/// ## [section!]
///
/// Print a section header for grouping output when reading through dense text.
#[macro_export]
macro_rules! section {
	($title:expr) => {
		$crate::helpers::print_section($title, file!(), line!())
	};
}
pub use section;

#[macro_export]
macro_rules! section_info {
    (
        $title:expr,
        metrics: [$($metric_key:expr => $metric_value:expr),* $(,)?],
        $($key:expr => $value:expr),* $(,)?
    ) => {
        $crate::helpers::print_section_info(
            $title,
            file!(),
            line!(),
            &[
                $(($metric_key, format!("{}", $metric_value))),*
            ],
            &[
                $(($key, format!("{}", $value))),*
            ],
        )
    };
}

pub use section_info;

/// ## [panic_section!]
///
/// Print a section header for grouping output when reading through dense text.
#[macro_export]
macro_rules! panic_section {
	($title:expr) => {
		$crate::helpers::print_section($title, file!(), line!())
	};
}
pub use panic_section;
