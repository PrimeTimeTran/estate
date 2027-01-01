//! What generic type params buy you: `App<C, S>` and `Host<C, S>`.
//!
//! ```sh
//! cargo run  --example type_state_dependency_injection
//! cargo test --example type_state_dependency_injection
//! ```
//!
//! The two params answer two different questions:
//!
//! - `C` (context) = WHAT does it talk to? Real disk or fake?   -> dependency injection
//! - `S` (state)   = WHEN in its life is it? Stopped or running? -> type state
//!
//! `C` and `S` are placeholders, like function arguments but for types. They are
//! not structs: a `struct C;` elsewhere has nothing to do with the `C` in `App<C, S>`.
//! The caller fills them in: `App<Native, Stopped>`, `App<Fake, Running>`, ...

use std::{
	cell::Cell,
	collections::HashMap,
	fs,
	path::PathBuf,
	time::{SystemTime, UNIX_EPOCH},
};

// ───────────────────────── 1. What we need (traits) ─────────────────────────
// A trait says what a dependency can DO, without saying what it IS.

trait Api {
	fn load(&self, name: &str) -> Result<String, String>;
}

trait Clock {
	fn now(&self) -> u64; // seconds
}

/// Bundles every dependency, so we pass one `C` instead of one param per dependency.
/// Estate's own `Ctx` in `src/[trait].rs` is the same idea.
trait Ctx {
	// Associated types: each context picks exactly one Api and one Clock.
	type Api: Api;
	type Clock: Clock;

	fn api(&self) -> &Self::Api;
	fn clock(&self) -> &Self::Clock;
}

// ───────────────────────── 2. Real dependencies ─────────────────────────────

struct DiskApi {
	root: PathBuf,
}
impl Api for DiskApi {
	fn load(&self, name: &str) -> Result<String, String> {
		fs::read_to_string(self.root.join(name)).map_err(|e| format!("{name}: {e}"))
	}
}

struct SystemClock;
impl Clock for SystemClock {
	fn now(&self) -> u64 {
		SystemTime::now()
			.duration_since(UNIX_EPOCH)
			.map_or(0, |elapsed| elapsed.as_secs())
	}
}

struct Native {
	api: DiskApi,
	clock: SystemClock,
}

impl Native {
	fn new() -> Self {
		Self {
			api: DiskApi {
				root: env!("CARGO_MANIFEST_DIR").into(),
			},
			clock: SystemClock,
		}
	}
}
impl Ctx for Native {
	type Api = DiskApi;
	type Clock = SystemClock;
	fn api(&self) -> &DiskApi {
		&self.api
	}
	fn clock(&self) -> &SystemClock {
		&self.clock
	}
}

// ───────────────────────── 3. Fake dependencies ─────────────────────────────
// Same traits, but no disk and no real time, so results are always the same.

struct MemoryApi {
	files: HashMap<String, String>,
}
impl Api for MemoryApi {
	fn load(&self, name: &str) -> Result<String, String> {
		self
			.files
			.get(name)
			.cloned()
			.ok_or_else(|| format!("{name}: not found"))
	}
}

/// `Cell` lets us move time forward through a shared `&self`.
struct ManualClock(Cell<u64>);
impl Clock for ManualClock {
	fn now(&self) -> u64 {
		self.0.get()
	}
}

struct Fake {
	api: MemoryApi,
	clock: ManualClock,
}
impl Fake {
	fn with_file(name: &str, body: &str) -> Self {
		Self {
			api: MemoryApi {
				files: HashMap::from([(name.into(), body.into())]),
			},
			clock: ManualClock(Cell::new(0)),
		}
	}
}
impl Ctx for Fake {
	type Api = MemoryApi;
	type Clock = ManualClock;
	fn api(&self) -> &MemoryApi {
		&self.api
	}
	fn clock(&self) -> &ManualClock {
		&self.clock
	}
}

// ───────────────────────── 4. States ────────────────────────────────────────

/// Holds nothing. It exists only as a compile-time label.
struct Stopped;

/// A state can carry data that only makes sense in that state. Without type state
/// this would be an `Option<u64>` on `Host` that you'd have to unwrap everywhere.
struct Running {
	started_at: u64,
}

// ───────────────────────── 5. The generic structs ───────────────────────────
// Every param must be used by a field; `struct App<C, S> {}` is error E0392.

struct Host<C, S> {
	context: C,
	state: S,
}

/// `= Native` and `= Stopped` are defaults: a plain `App` in a type position
/// means `App<Native, Stopped>`.
struct App<C = Native, S = Stopped> {
	host: Host<C, S>,
	opened: Vec<String>,
}

// Read `impl<C: Ctx> Host<C, Stopped>` as:
// "for ANY context C, but ONLY while stopped, a Host has these methods."
impl<C: Ctx> Host<C, Stopped> {
	/// Takes `self`, not `&self`: the stopped host is consumed, so nobody can keep
	/// using it, or start it twice.
	fn start(self) -> Host<C, Running> {
		let started_at = self.context.clock().now();
		Host {
			context: self.context,
			state: Running { started_at },
		}
	}
}

impl<C: Ctx> Host<C, Running> {
	fn uptime(&self) -> u64 {
		// No Option, no unwrap: a running host always has `started_at`.
		self
			.context
			.clock()
			.now()
			.saturating_sub(self.state.started_at)
	}
	fn stop(self) -> Host<C, Stopped> {
		Host {
			context: self.context,
			state: Stopped,
		}
	}
}

impl<C: Ctx> App<C, Stopped> {
	/// The dependency comes in from outside. This is the "injection".
	fn new(context: C) -> Self {
		Self {
			host: Host {
				context,
				state: Stopped,
			},
			opened: Vec::new(),
		}
	}
	fn start(self) -> App<C, Running> {
		App {
			host: self.host.start(),
			opened: self.opened,
		}
	}
}

impl<C: Ctx> App<C, Running> {
	fn open(&mut self, name: &str) -> Result<usize, String> {
		let body = self.host.context.api().load(name)?;
		self.opened.push(name.into());
		Ok(body.lines().count())
	}
	fn stop(self) -> App<C, Stopped> {
		App {
			host: self.host.stop(),
			opened: self.opened,
		}
	}
}

/// Any context, any state: always available.
impl<C, S> App<C, S> {
	fn opened(&self) -> &[String] {
		&self.opened
	}
}

/// ONLY the fake app can control time. `App<Native, _>` has no such method, so
/// test helpers can't leak into production code.
impl<S> App<Fake, S> {
	fn advance_clock(&self, seconds: u64) {
		let clock = &self.host.context.clock.0;
		clock.set(clock.get() + seconds);
	}
}

// ───────────────────────── 6. Same job, four ways ───────────────────────────
// Each counts the lines in a file. Watch the signature and the body.

/// v1: no generics. It builds its own dependency, so it can only ever use the disk.
fn count_lines_v1(name: &str) -> Result<usize, String> {
	let api = DiskApi {
		root: env!("CARGO_MANIFEST_DIR").into(),
	};
	Ok(api.load(name)?.lines().count())
}

/// v2: the dependency is a param. Swappable, but each new dependency (clock,
/// logger, ...) adds another param here and at every call site.
fn count_lines_v2<A: Api>(api: &A, name: &str) -> Result<usize, String> {
	Ok(api.load(name)?.lines().count())
}

/// v3: one context carries all dependencies. Adding one doesn't change this signature.
/// `&impl Ctx` is short for `<C: Ctx>(context: &C)`.
fn count_lines_v3(context: &impl Ctx, name: &str) -> Result<usize, String> {
	Ok(context.api().load(name)?.lines().count())
}

/// v4: the app owns the context, and the type proves it has been started.
fn count_lines_v4(app: &mut App<impl Ctx, Running>, name: &str) -> Result<usize, String> {
	app.open(name)
}

// ───────────────────────── 7. Helpers used by main ──────────────────────────

/// One full life cycle, written once, for every context that will ever exist.
fn run_session<C: Ctx>(context: C, name: &str) -> String {
	let mut app = App::new(context).start();
	let result = match app.open(name) {
		Ok(lines) => format!("{name} has {lines} lines"),
		Err(error) => format!("failed: {error}"),
	};
	let app = app.stop();
	format!("{result} (opened {:?})", app.opened())
}

/// Thanks to the defaults, `App` here means `App<Native, Stopped>`.
fn production_app() -> App {
	App::new(Native::new())
}

fn main() {
	let file = "Cargo.toml";
	let fake = || Fake::with_file(file, "one\ntwo\nthree");

	println!("── Example 1: swap a dependency, keep the logic");
	// Same function. Only the argument changes; the compiler works out `C` from it.
	println!("  real: {}", run_session(Native::new(), file));
	println!("  fake: {}", run_session(fake(), file));

	println!("── Example 2: force a failure, no broken disk needed");
	println!("  fake: {}", run_session(fake(), "missing.md"));

	println!("── Example 3: control time instead of sleeping");
	let app = App::new(fake()).start();
	app.advance_clock(3600);
	println!("  uptime after a fake hour: {}s", app.host.uptime());

	println!("── Example 4: wrong order doesn't compile");
	let app = production_app();
	// Uncomment either line to see the compiler stop you:
	// app.host.uptime(); // E0599: no method `uptime` found for `Host<Native, Stopped>`
	// app.advance_clock(1); // E0599: no method `advance_clock` found for `App`
	let mut app = app.start(); // `app` is now a different TYPE: App<Native, Running>
	println!("  started, uptime: {}s", app.host.uptime());

	println!("── Example 5: the same job, four ways");
	println!("  v1 hardcoded:     {:?}", count_lines_v1(file));
	println!(
		"  v2 one param:     {:?}",
		count_lines_v2(&fake().api, file)
	);
	println!("  v3 context:       {:?}", count_lines_v3(&fake(), file));
	println!("  v4 app + state:   {:?}", count_lines_v4(&mut app, file));

	println!("── Example 6: what it costs at runtime");
	// Rust compiles a separate copy per concrete type ("monomorphization"), so calls
	// are direct and the `Stopped` label takes no memory. If you must pick the
	// dependency while the program is running, use `Box<dyn Api>` instead.
	println!("  size of Stopped: {} bytes", size_of::<Stopped>());
}

// ───────────────────────── 8. The payoff: easy tests ────────────────────────
// No temp files, no sleeping, no mocking library.

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn open_counts_lines_and_remembers_the_file() {
		let mut app = App::new(Fake::with_file("a.md", "one\ntwo")).start();
		assert_eq!(app.open("a.md"), Ok(2));
		assert_eq!(app.opened(), ["a.md"]);
	}

	#[test]
	fn failed_open_is_not_remembered() {
		let mut app = App::new(Fake::with_file("a.md", "")).start();
		assert_eq!(app.open("nope.md"), Err("nope.md: not found".into()));
		assert!(app.opened().is_empty());
	}

	#[test]
	fn restarting_resets_uptime() {
		let app = App::new(Fake::with_file("a.md", "")).start();
		app.advance_clock(60);
		assert_eq!(app.host.uptime(), 60);

		let app = app.stop().start();
		assert_eq!(app.host.uptime(), 0);
	}
}
