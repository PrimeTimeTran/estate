// cargo run  --example type_state
//
//
// ============================================================
// 1. STRUCTS / ENUMS
// ============================================================

#[derive(Debug)]
enum FooState {
	A,
	B,
	C,
	D,
	E,
}

struct Foo {
	state: FooState,
}

impl std::fmt::Display for FooState {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			FooState::A => write!(f, "A"),
			FooState::B => write!(f, "B"),
			FooState::C => write!(f, "C"),
			FooState::D => write!(f, "D"),
			FooState::E => write!(f, "E"),
		}
	}
}

fn one() {
	let mut foo = Foo { state: FooState::A };
	// Implementing Display enables Pretty Print
	println!("Print: foo.state {}", foo.state);
	foo.state = FooState::B;
	println!("Print: foo.state {}", foo.state);

	// #[derive(Debug)]
	// enables the debug print
	// The important distinction is who controls the formatting and
	// what the formatting is intended to communicate.
	foo.state = FooState::C;
	println!("Debug: foo.state {:?}", foo.state);
	foo.state = FooState::D;
	println!("Debug: foo.state {:?}", foo.state);

	// Implementing Display enables Pretty Print
	foo.state = FooState::E;
	println!("Pretty: foo.state {:#?}", foo.state);
	foo.state = FooState::A;
	println!("Pretty: foo.state {:#?}\n", foo.state);
}

// ============================================================
// 2. GENERIC PIPELINE / TYPE STATE
// ============================================================

struct Bar<S> {
	status: S,
}

// ------------------------------------------------------------
// STATUS TYPES
// ------------------------------------------------------------

struct Initialized;
struct Configured;
struct Ready;
struct Running;
struct Completed;

// ------------------------------------------------------------
// GENERIC PIPELINE METHODS
// Available regardless of lifecycle status.
// ------------------------------------------------------------

impl<S> Bar<S> {
	fn status(&self) -> &'static str {
		std::any::type_name::<S>()
	}

	fn inspect(&self) {
		println!("Pipeline status: {}", self.status());
	}
}

// ------------------------------------------------------------
// INITIALIZED
// ------------------------------------------------------------

impl Bar<Initialized> {
	fn new() -> Self {
		Self {
			status: Initialized,
		}
	}

	fn configure(self) -> Bar<Configured> {
		println!("Configuring pipeline...");

		Bar { status: Configured }
	}
}

// ------------------------------------------------------------
// CONFIGURED
// ------------------------------------------------------------

impl Bar<Configured> {
	fn validate(self) -> Bar<Ready> {
		println!("Validating pipeline...");

		Bar { status: Ready }
	}
}

// ------------------------------------------------------------
// READY
// ------------------------------------------------------------

impl Bar<Ready> {
	fn execute(self) -> Bar<Running> {
		println!("Executing pipeline...");

		Bar { status: Running }
	}
}

// ------------------------------------------------------------
// RUNNING
// ------------------------------------------------------------

impl Bar<Running> {
	fn complete(self) -> Bar<Completed> {
		println!("Completing pipeline...");

		Bar { status: Completed }
	}
}

// ------------------------------------------------------------
// COMPLETED
// ------------------------------------------------------------

impl Bar<Completed> {
	fn result(&self) {
		println!("Pipeline completed successfully!\n");
	}
}

// ------------------------------------------------------------
// DEMO
// ------------------------------------------------------------

fn two() {
	let bar = Bar::new();

	bar.inspect();

	let bar = bar.configure();
	bar.inspect();

	let bar = bar.validate();
	bar.inspect();

	let bar = bar.execute();
	bar.inspect();

	let bar = bar.complete();
	bar.inspect();

	bar.result();

	// These would not compile:

	// Bar::<Initialized>::new().execute();
	// Bar::<Configured>::new().complete();
	// Bar::<Completed>::new().execute();
}

// ============================================================
// 3. TYPE STATE WITH DATA
// ============================================================

struct Connection<S> {
	state: S,
}

struct Disconnected;

struct Connected {
	address: String,
}

impl Connection<Disconnected> {
	fn connect(self, address: &str) -> Connection<Connected> {
		Connection {
			state: Connected {
				address: address.to_string(),
			},
		}
	}
}

impl Connection<Connected> {
	fn send(&self, message: &str) {
		println!("Sending to {}: {}", self.state.address, message);
	}

	fn disconnect(self) -> Connection<Disconnected> {
		Connection {
			state: Disconnected,
		}
	}
}

fn three() {
	let connection = Connection {
		state: Disconnected,
	};

	let connection = connection.connect("127.0.0.1:8080");

	connection.send("Hello!\n");

	let _connection = connection.disconnect();
}

// ============================================================
// 4. TYPE STATE WITH MULTIPLE TRANSITIONS
// ============================================================

struct Document<S> {
	status: S,
}

struct Draft {
	content: String,
}

struct Reviewed {
	content: String,
	reviewer: String,
}

struct Published {
	content: String,
	reviewer: String,
}

impl Document<Draft> {
	fn new(content: &str) -> Self {
		Self {
			status: Draft {
				content: content.to_string(),
			},
		}
	}

	fn review(self, reviewer: &str) -> Document<Reviewed> {
		Document {
			status: Reviewed {
				content: self.status.content,
				reviewer: reviewer.to_string(),
			},
		}
	}
}

impl Document<Reviewed> {
	fn publish(self) -> Document<Published> {
		Document {
			status: Published {
				content: self.status.content,
				reviewer: self.status.reviewer,
			},
		}
	}
}

impl Document<Published> {
	fn display(&self) {
		println!(
			"Published by {}: {}\n",
			self.status.reviewer, self.status.content
		);
	}
}

fn four() {
	// Rust looks for an applicable associated function named new on Document.
	let document = Document::new("Hello world");

	// You could write the equivalent explicitly:
	// let document: Document<Draft> = Document::new("Hello world");
	//
	// Or even:
	// let document = Document::<Draft>::new("Hello world");

	let document = document.review("Alice");

	let document = document.publish();

	document.display();

	// Cannot publish a Draft directly.
	// Cannot review a Published document.
}

// ============================================================
// 5. TYPE STATE WITH SHARED BEHAVIOR
// ============================================================

trait State {
	fn name(&self) -> &'static str;
}

// struct Initialized;
struct Stopped;

impl State for Initialized {
	fn name(&self) -> &'static str {
		"Initialized"
	}
}

impl State for Running {
	fn name(&self) -> &'static str {
		"Running"
	}
}

impl State for Stopped {
	fn name(&self) -> &'static str {
		"Stopped"
	}
}

struct Application<S: State> {
	state: S,
}

impl<S: State> Application<S> {
	fn state(&self) -> &'static str {
		self.state.name()
	}
}

impl Application<Initialized> {
	fn new() -> Self {
		Self { state: Initialized }
	}

	fn start(self) -> Application<Running> {
		Application { state: Running }
	}
}

impl Application<Running> {
	fn stop(self) -> Application<Stopped> {
		Application { state: Stopped }
	}

	fn execute(&self) {
		println!("Executing");
	}
}

impl Application<Stopped> {
	fn restart(self) -> Application<Running> {
		Application { state: Running }
	}
}

fn five() {
	let app = Application::new();

	println!("New done: {}", app.state());

	let app = app.start();

	println!("Start Done: {}", app.state());

	app.execute();

	let app = app.stop();

	println!("Stop Done: {}", app.state());

	let app = app.restart();

	println!("Restart Done: {}", app.state());
}

// ============================================================
// MAIN
// ============================================================

fn main() {
	one();
	two();
	three();
	four();
	five();
}
