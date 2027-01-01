use crate::prelude::*;

pub enum CargoFeature {
	Native,
	None,
	Web,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalHost {
	JetBrains,
	Unknown,
	VsCode,
	Zed,
}

fn append_to_file(_str: String) {}
fn sleep(_str: String) {}
fn task() {
	println!(
		"The task asts the time that's used by the clock. {}",
		time_now()
	)
}
fn terminal_host() -> TerminalHost {
	let env = std::env::vars().collect::<std::collections::HashMap<_, _>>();
	if env.contains_key("VSCODE_INJECTION")
		|| env.contains_key("VSCODE_PID")
		|| env.contains_key("VSCODE_IPC_HOOK_CLI")
	{
		return TerminalHost::VsCode;
	}

	// Zed sets ZED_TERM in terminals launched from Zed.
	if env.contains_key("ZED_TERM") {
		return TerminalHost::Zed;
	}

	// JetBrains terminals commonly expose TERMINAL_EMULATOR.
	if env
		.get("TERMINAL_EMULATOR")
		.is_some_and(|v| v.contains("JetBrains"))
	{
		return TerminalHost::JetBrains;
	}

	TerminalHost::Unknown
}
fn time_now() -> String {
	use chrono::Utc;
	let now = Utc::now();
	let format = "%B %-d, %Y at %-I:%M:%S %p UTC";
	now.format(format).to_string()
}

impl Clock for HostClock {
	type Handle<C: Ctx, J> = WorkHandle<C, J>;

	// #[cfg(not(target_arch = "wasm32"))]
	// type WorkHandle<C: Ctx> = WorkHandle<C, tokio::task::JoinHandle<()>>;

	// #[cfg(target_arch = "wasm32")]
	// type Handle<C: Ctx> = WorkHandle<C, ()>;

	fn now(&self) -> String {
		time_now()
	}
	fn run_once(&self) -> String {
		let now = self.now();
		tracing::debug!("HostClock Tick: {}", now);
		now
	}

	#[cfg(not(target_arch = "wasm32"))]
	fn run_foreground(&self, interval: Duration) {
		loop {
			self.run_once();
			std::thread::sleep(interval);
		}
	}

	#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
	fn run_background<C, J>(&self, interval: Duration, msg: String) -> WorkHandle<C, J>
	where
		C: Ctx,
		J: From<tokio::task::JoinHandle<()>>,
	{
		let cancel = CancellationToken::new();
		let task_cancel = cancel.clone();
		let clock = self.clone();

		let join = self.handle.spawn(async move {
			loop {
				if task_cancel.is_cancelled() {
					break;
				}

				let now = clock.run_once();
				tracing::debug!("{msg}: {now}");
				tokio::select! {
						_ = task_cancel.cancelled() => break,
						_ = tokio::time::sleep(interval) => {}
				}
			}
		});

		WorkHandle::new(cancel, J::from(join))
	}

	#[cfg(all(feature = "web", target_arch = "wasm32"))]
	fn run_background<C, J>(&self, interval: Duration, msg: String) -> WorkHandle<C, J>
	where
		C: Ctx,
	{
		let cancel = CancellationToken::new();
		let task_cancel = cancel.clone();
		let clock = self.clone();

		wasm_bindgen_futures::spawn_local(async move {
			loop {
				if task_cancel.is_cancelled() {
					break;
				}

				let now = clock.run_once();
				tracing::info!("{msg}: {now}");

				gloo_timers::future::TimeoutFuture::new(interval.as_millis() as u32).await;
			}
		});

		WorkHandle::new(cancel)
	}
}
impl<C: Ctx> Host<C> {
	pub fn context_ref(&self) -> &C {
		&self.context
	}
	pub fn api(&self) -> &C::Api {
		self.context_ref().api()
	}
}
impl<C> HostWorker<C>
where
	C: Ctx,
{
	pub fn new() -> Self {
		Self {
			#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
			runtime: Arc::new(tokio::runtime::Runtime::new().unwrap()),

			#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
			shutdown: CancellationToken::new(),

			_phantom: PhantomData,
		}
	}

	#[cfg(all(not(feature = "web")))]
	pub fn block_on<F>(&self, future: F)
	where
		F: Future,
	{
		self.runtime.block_on(future);
	}

	#[cfg(all(not(feature = "web")))]
	pub fn spawn_ctrl_c<S>(&self, sink: S)
	where
		S: EventSink<AppEvent>,
	{
		self.runtime.block_on(async {
			#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
			{
				if tokio::signal::ctrl_c().await.is_ok() {
					sink.send(AppEvent::Shutdown);
				}
			}
			#[cfg(target_arch = "wasm32")]
			{
				// WASM has no process-level Ctrl+C signal.
				// Shutdown must be triggered externally.
			}
		});
	}
	#[cfg(not(feature = "web"))]
	pub fn wait_for_ctrl_c(&self) {
		let (tx, rx) = std::sync::mpsc::channel();
		self.spawn_ctrl_c(tx);
		let _ = rx.recv();
	}
	#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
	pub fn wait_for_shutdown(&self) {
		self.runtime.block_on(async {
			self.shutdown.cancelled().await;
		});
	}
}

impl<C> Provide<C> for Host<C>
where
	C: Ctx,
{
	fn clock(&self) -> &Self::Clock {
		&self.clock
	}
	fn worker(&self) -> &HostWorker<C> {
		&self.worker
	}
	type Clock = HostClock;
	type Worker = HostWorker<C>;
}

#[derive(Debug)]
pub struct Host<C>
where
	C: Ctx,
{
	pub context: Arc<C>,
	pub clock: HostClock,
	pub worker: HostWorker<C>,

	#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
	pub event_bus: EventBus,
	#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
	pub runtime: Arc<NativeRuntime<C>>,
	#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
	pub tokio: tokio::runtime::Runtime,
}

pub struct HostRenderer;

#[derive(Clone, Debug)]
pub struct HostWorker<C: Ctx> {
	pub _phantom: PhantomData<C>,
	#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
	pub runtime: Arc<tokio::runtime::Runtime>,
	#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
	pub shutdown: CancellationToken,
}

/// Why each test exists: `doc/test.app-lifecycle.md`.
#[cfg(all(test, feature = "native", target_os = "macos"))]
mod lifecycle_tests {
  // $ cargo test --lib app_macos::lifecycle_tests
	use super::*;
	use crate::app::test_support::*;
	use crate::traits::Worker as _;

	type ClockHandle = WorkHandle<FakeCtx, JoinHandle<()>>;

	fn clock_runtime() -> (tokio::runtime::Runtime, HostClock) {
		let tokio = tokio::runtime::Runtime::new().unwrap();
		let clock = HostClock::new(tokio.handle().clone());
		(tokio, clock)
	}

	/// `now()` returns text, so only parsing it back proves the format and time zone
	/// are right. The clock drops fractions of a second, hence the small tolerance.
	#[test]
	fn clock_reports_the_current_utc_time() {
		let (_tokio, clock) = clock_runtime();
		let text = clock.now();
		let shown = chrono::NaiveDateTime::parse_from_str(&text, "%B %d, %Y at %I:%M:%S %p UTC")
			.unwrap_or_else(|error| panic!("unexpected format {text:?}: {error}"));
		let age = Utc::now().naive_utc() - shown;
		assert!((0..=5).contains(&age.num_seconds()), "{text} is {age} old");
	}

	/// The clock should tick until told otherwise. The 1 ms interval gives it many
	/// chances to exit early before we check.
	#[test]
	fn background_clock_runs_until_stopped() {
		let (tokio, clock) = clock_runtime();
		let handle: ClockHandle = clock.run_background(Duration::from_millis(1), "test".into());
		std::thread::sleep(Duration::from_millis(50));
		assert!(!handle.join.is_finished(), "clock quit on its own");

		handle.stop();
		join_soon(&tokio, handle).unwrap();
	}

	/// With a one hour interval, this only passes if `stop()` wakes the clock up
	/// instead of waiting for the next tick. The pause lets it fall asleep first.
	#[test]
	fn stopping_a_clock_interrupts_its_sleep() {
		let (tokio, clock) = clock_runtime();
		let handle: ClockHandle = clock.run_background(Duration::from_secs(3600), "test".into());
		std::thread::sleep(Duration::from_millis(50));

		handle.stop();
		join_soon(&tokio, handle).unwrap();
	}

	/// Each handle must control only its own work. A shared token would stop both.
	#[test]
	fn stopping_one_clock_leaves_the_others_running() {
		let (tokio, clock) = clock_runtime();
		let first: ClockHandle = clock.run_background(Duration::from_millis(1), "first".into());
		let second: ClockHandle = clock.run_background(Duration::from_millis(1), "second".into());

		first.stop();
		join_soon(&tokio, first).unwrap();
		std::thread::sleep(Duration::from_millis(50));
		assert!(!second.join.is_finished(), "second clock stopped too");

		second.stop();
		join_soon(&tokio, second).unwrap();
	}

	/// Daemon mode stays alive by blocking here. If `block_on` returned early, the
	/// process would exit straight after starting.
	#[test]
	fn block_on_finishes_the_work_before_returning() {
		let worker = HostWorker::<FakeCtx>::new();
		let done = Arc::new(AtomicBool::new(false));
		let task_done = done.clone();
		worker.block_on(async move {
			tokio::time::sleep(Duration::from_millis(20)).await;
			task_done.store(true, Ordering::SeqCst);
		});
		assert!(done.load(Ordering::SeqCst));
	}

	/// A crash must be visible to whoever joins the worker, and must not affect
	/// other workers on the same runtime. The panic message in the output is expected.
	#[test]
	fn a_panicking_worker_reports_an_error_and_spares_the_rest() {
		let worker = HostWorker::<FakeCtx>::new();
		let healthy = worker.run_background(|cancel| async move { cancel.cancelled().await });
		let broken = worker.run_background(|_| async { panic!("expected by this test") });

		assert!(join_soon(&worker.runtime, broken).is_err());
		assert!(!healthy.join.is_finished(), "healthy worker died too");

		healthy.stop();
		join_soon(&worker.runtime, healthy).unwrap();
	}

	/// Workers are cloned freely, so a shutdown requested through one clone has to
	/// release a wait on another. It also must not return before that request.
	#[test]
	fn wait_for_shutdown_blocks_until_any_clone_cancels() {
		let worker = HostWorker::<FakeCtx>::new();
		let waiting = worker.clone();
		let (tx, rx) = std::sync::mpsc::channel();
		let thread = std::thread::spawn(move || {
			waiting.wait_for_shutdown();
			tx.send(()).unwrap();
		});
		assert!(
			rx.recv_timeout(Duration::from_millis(50)).is_err(),
			"returned before shutdown was requested"
		);

		worker.shutdown.cancel();
		rx.recv_timeout(Duration::from_secs(5))
			.expect("shutdown never reached the clone");
		thread.join().unwrap();
	}

	/// The host and runtime must point at the same context, not equal copies. A copy
	/// would have its own API connection.
	#[test]
	fn host_keeps_the_exact_context_it_was_given() {
		let context = Arc::new(FakeCtx::default());
		let host = idle_host(context.clone());
		assert!(Arc::ptr_eq(&context, &host.context()));
		assert!(std::ptr::eq(&*context, host.context_ref()));
		assert!(Arc::ptr_eq(&context, &host.runtime.context));
	}

	/// Dependency injection at work: `Host` never names `FakeApi`, yet its calls land
	/// there because the context decides which API is used.
	#[test]
	fn api_calls_go_to_the_injected_context() {
		let host = fake_host();
		assert_eq!(host.api().calls(), 0, "building a host made a request");

		let result = pollster::block_on(host.api().load_problem(1));
		assert_eq!(result.unwrap_err().to_string(), "fake api");
		assert_eq!(host.api().calls(), 1);
	}

	/// Events must cross between host and runtime in both directions, exactly once.
	/// Safe to emit here only because `fake_host` never runs its dispatcher.
	#[test]
	fn host_and_runtime_share_one_event_bus() {
		let host = fake_host();
		let mut on_host = host.subscribe();
		let mut on_runtime = host.runtime.events.subscribe();

		host
			.event_bus
			.emit(Event::daemon(e::Klass::KeyDown { key_code: 1 }));
		host
			.runtime
			.emit(Event::daemon(e::Klass::KeyDown { key_code: 2 }));

		for expected in [1, 2] {
			let seen = [on_host.rx.try_recv(), on_runtime.try_recv()];
			for event in seen {
				let kind = event.expect("event did not arrive").kind;
				assert!(
					matches!(kind, e::Klass::KeyDown { key_code } if key_code == expected),
					"expected key {expected}, got {kind:?}"
				);
			}
		}
		assert!(on_host.rx.try_recv().is_err(), "event delivered twice");
	}
}
