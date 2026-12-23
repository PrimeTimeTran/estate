// Estate Engine CLI.

// Install:
// ```sh
// cargo install --path . --bin estate
// ```

// Usage:
// Start Estate Engine:
// ```sh
// estate start
// ```

// ```sh
// estate fmt path/to/file.rs
// ```

use estate::prelude::*;

/// ## [Native Entry]
///
// #[cfg(feature = "native")]
fn main() -> Result<()> {
  // $ cargo run --bin native --no-default-features --features "native,daemon,macos"
  // 
	// let host = Host::init().unwrap_or_else(|err| {
	//     eprintln!("Host::init() failed:\n{err:#}");
	//     std::process::exit(1);
	// });
	let host = Host::init().expect("Host should start successfully.");
	let mut app = App::new(host)?;
	app.run()?;
	Ok(())
}
