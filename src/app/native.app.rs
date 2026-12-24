use crate::prelude::*;

struct DesktopApp {}

// TODO: doesn't compile yet: `DesktopApp` has no `windows` or `menu` fields. Remove this
// `cfg` once it does.
#[cfg(any())]
impl DesktopApp {
	fn bootstrap() -> Result<(TrayMenu, TrayIcon)> {
		bootstrap()
	}
	fn window_by_type(&mut self, kind: WindowType) -> Option<&mut AppWindow> {
		self.windows.iter_mut().find(|window| window.kind == kind)
	}
	fn handle_event(&mut self, event: MenuEvent, event_loop: &ActiveEventLoop) {
		let Some(menu) = self.menu.as_ref() else {
			return;
		};
		let id = event.id();
		if id == menu.quit.id() {
			tracing::debug!(">>> tray quit requested");
			self.request_shutdown(event_loop);
			tracing::debug!(">>> event_loop.exit() called");
		} else if id == menu.dev.id() {
			self.open_window(event_loop, WindowType::DashboardScreen);
		} else if id == menu.oracle.id() {
			self.open_window(event_loop, WindowType::OracleScreen);
		} else if id == menu.task_manager.id() {
			self.open_window(event_loop, WindowType::TaskManagerScreen);
		} else if id == menu.new_task.id() {
			self.new_task();
		} else if id == menu.list_tasks.id() {
			self.show_tasks();
		} else if id == menu.clear_tasks.id() {
			self.clear_tasks();
		} else if id == menu.problem_screen.id() {
			tracing::info!("🧭 Menu → ProblemsScreen");
			self
				.runtime()
				.emit(e::Event::app(e::Klass::Navigate(ViewType::ProblemsScreen)));
			self.open_window(event_loop, WindowType::ProblemsScreen);
		}
	}
}

impl NativeHost {
	fn new() -> Self {
		Self::default()
	}
	fn run() -> Self {
		todo!("")
		// Self::default()
	}
}

impl NativeServices {
	pub async fn connect() -> anyhow::Result<Self> {
		let api = ApiClient::connect().await?;
		Ok(Self {
			persistence: NativePersistence::default(),
			network: NativeNetwork::default(),
			api: Some(api),
		})
	}
}

impl Network for NativeNetwork {
	fn is_available(&self) -> bool {
		todo!("")
	}
}

impl Persistence for NativePersistence {
	fn load(&self, _key: &str) -> Result<Option<Vec<u8>>> {
		todo!("")
	}
	fn save(&self, _key: &str, _value: &[u8]) -> Result<()> {
		todo!("")
	}
}

impl Services for NativeServices {
	type Persistence = NativePersistence;
	type Network = NativeNetwork;
	type Client = ApiClient;
	fn persistence(&self) -> &Self::Persistence {
		todo!("");
	}
	fn network(&self) -> &Self::Network {
		todo!("")
	}
	fn api(&self) -> &Option<Self::Client> {
		&self.api
	}
}

#[derive(Debug, Default)]
pub struct NativeHost {
	window: NativeWindow,
	storage: NativeStorage,
}

#[derive(Debug, Default, Clone)]
pub struct NativeNetwork;

#[derive(Debug, Default, Clone)]
pub struct NativePersistence;

#[derive(Debug, Default, Clone)]
pub struct NativeStorage;

#[derive(Clone, Debug, Default)]
pub struct NativeServices {
	persistence: NativePersistence,
	network: NativeNetwork,
	api: Option<ApiClient>,
}

#[derive(Debug, Default, Clone)]
pub struct NativeWindow;

/// Tests for the live `App<C>`, which is defined in `src/modules/native/[impl].rs` and
/// `src/app/[impl].rs`. Why each test exists: `doc/test.app-lifecycle.md`.
#[cfg(all(test, feature = "native", target_os = "macos"))]
mod lifecycle_tests {
	use super::*;
	use crate::app::test_support::*;
	use crate::traits::Worker as _;

	fn fake_app() -> App<FakeCtx> {
		App::new(fake_host()).expect("build app")
	}

	/// A worker that runs until it's told to stop, like the app's real watchers.
	fn add_worker(app: &mut App<FakeCtx>) {
		let handle = app
			.worker()
			.run_background(|cancel| async move { cancel.cancelled().await });
		app.workers.push(handle);
	}

	/// `new` only builds the app; `run` starts it. If `new` launched anything, simply
	/// creating an app would have side effects.
	#[test]
	fn a_new_app_has_started_nothing() {
		let app = fake_app();
		assert!(app.workers.is_empty());
		assert!(app.menu_bar.is_none());
		assert!(app.tray_clock.is_none());
		assert!(app.tray_cursor.is_none());
		assert!(!app.cancel.is_cancelled());
	}

	/// The state type and its first value both come from the context. That's why `App`
	/// doesn't need a second `S` param.
	#[test]
	fn a_new_app_uses_its_contexts_initial_state() {
		assert_eq!(fake_app().state, FakeCtx::initial_state());
	}

	/// Run with and without `--features daemon` to check both sides.
	#[test]
	fn mode_follows_the_daemon_feature() {
		let expected = if cfg!(feature = "daemon") {
			AppMode::Daemon
		} else {
			AppMode::Gui
		};
		assert_eq!(fake_app().mode, expected);
	}

	/// Startup must work while the server is down, so preparing the API can't send a
	/// request.
	#[test]
	fn init_api_makes_no_requests() {
		let mut app = fake_app();
		app.init_api().unwrap();
		assert_eq!(app.host.api().calls(), 0);
	}

	/// `start_clock` doesn't register its own worker. The caller has to keep the handle,
	/// because a dropped handle leaves the clock running with no way to stop it.
	#[test]
	fn start_clock_hands_its_handle_to_the_caller() {
		let mut app = fake_app();
		let handle = app.start_clock().unwrap();
		assert!(app.workers.is_empty());

		handle.stop();
		join_soon(&app.host.tokio, handle).unwrap();
	}

	/// Several workers, because stopping only the first would pass with one.
	#[test]
	fn shutdown_stops_every_worker() {
		let mut app = fake_app();
		for _ in 0..3 {
			add_worker(&mut app);
		}
		app.shutdown();
		for handle in std::mem::take(&mut app.workers) {
			join_soon(&app.worker().runtime, handle).unwrap();
		}
	}

	/// Quit can be requested more than once, or before anything has started.
	#[test]
	fn shutdown_is_safe_when_empty_or_repeated() {
		let mut app = fake_app();
		app.shutdown();
		add_worker(&mut app);
		app.shutdown();
		app.shutdown();
		assert!(app.workers[0].cancel.is_cancelled());
	}

	/// `shutdown` asks workers to stop but doesn't wait, so a stuck one can't freeze
	/// quitting. This worker ignores the request until the test releases it.
	#[test]
	fn shutdown_does_not_wait_for_a_stubborn_worker() {
		let mut app = fake_app();
		let (release, released) = std::sync::mpsc::channel::<()>();
		let handle = app.worker().run_background_blocking(move |_ignored| {
			let _ = released.recv_timeout(Duration::from_secs(5));
		});
		app.workers.push(handle);

		app.shutdown();
		assert!(!app.workers[0].join.is_finished(), "shutdown waited");

		release.send(()).unwrap();
		let handle = app.workers.remove(0);
		join_soon(&app.worker().runtime, handle).unwrap();
	}

	/// The sender and receiver must be two ends of the same channel, and keep order.
	#[test]
	fn cursor_events_arrive_in_order() {
		let app = fake_app();
		for x in [1.0, 2.0, 3.0] {
			app
				.cursor_event_tx
				.send(CursorEvent::CursorPosition { x, y: 0.0 })
				.unwrap();
		}
		let seen: Vec<f64> = app
			.cursor_events
			.try_iter()
			.filter_map(|event| match event {
				CursorEvent::CursorPosition { x, .. } => Some(x),
				_ => None,
			})
			.collect();
		assert_eq!(seen, [1.0, 2.0, 3.0]);
	}

	/// The app hands back the context it was built with, not a copy.
	#[test]
	fn context_returns_the_injected_context() {
		let context = Arc::new(FakeCtx::default());
		let app = App::new(idle_host(context.clone())).unwrap();
		assert!(Arc::ptr_eq(&context, &app.context()));
	}
}
