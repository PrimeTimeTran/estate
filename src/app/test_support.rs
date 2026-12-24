//! Fakes shared by the lifecycle tests. See `doc/test.app-lifecycle.md`.

use crate::prelude::*;
use std::sync::atomic::AtomicUsize;

/// Counts requests instead of talking to the gRPC server.
#[derive(Clone, Debug, Default)]
pub struct FakeApi {
	calls: Arc<AtomicUsize>,
}
impl FakeApi {
	pub fn calls(&self) -> usize {
		self.calls.load(Ordering::SeqCst)
	}
	fn answer<T>(&self) -> anyhow::Result<T> {
		self.calls.fetch_add(1, Ordering::SeqCst);
		anyhow::bail!("fake api")
	}
}

#[async_trait::async_trait]
impl Api for FakeApi {
	async fn load_problems(&self, _query: ProblemQuery) -> anyhow::Result<Vec<StoredProblem>> {
		self.answer()
	}
	async fn sample_problem(&self, _request: SampleProblemRequest) -> anyhow::Result<StoredProblem> {
		self.answer()
	}
	async fn load_problem(&self, _id: i64) -> anyhow::Result<StoredProblem> {
		self.answer()
	}
	fn clone_box(&self) -> Box<dyn Api> {
		Box::new(self.clone())
	}
}

/// The injected `C` in `App<C>` and `Host<C>`.
#[derive(Clone, Debug, Default)]
pub struct FakeCtx {
	api: FakeApi,
}
impl Ctx for FakeCtx {
	type Api = FakeApi;
	type AppState = &'static str;
	type EventReceiver = BroadcastReceiver<e::Event>;
	type EventSender = BroadcastSender<e::Event>;
	type GuiState = ();

	fn api(&self) -> &FakeApi {
		&self.api
	}
	fn api_mut(&mut self) -> &mut FakeApi {
		&mut self.api
	}
	fn initial_state() -> Self::AppState {
		"fake initial state"
	}
}

/// A host whose event dispatcher never runs.
///
/// `Host::new` spawns a dispatcher that saves the REAL `state.json` after every event.
/// A current-thread runtime only makes progress inside `block_on`, so events can be
/// emitted safely as long as the test doesn't call `host.tokio.block_on` afterwards.
pub fn idle_host<C: Ctx>(context: Arc<C>) -> Host<C> {
	let tokio = tokio::runtime::Builder::new_current_thread()
		.enable_all()
		.build()
		.expect("build tokio runtime");
	Host::new(context, tokio).expect("build host")
}

pub fn fake_host() -> Host<FakeCtx> {
	idle_host(Arc::new(FakeCtx::default()))
}

/// Waits for a worker to end, failing the test instead of hanging if it never does.
pub fn join_soon<C: Ctx>(
	tokio: &tokio::runtime::Runtime,
	handle: WorkHandle<C, JoinHandle<()>>,
) -> Result<()> {
	tokio
		.block_on(async { tokio::time::timeout(Duration::from_secs(5), handle.join()).await })
		.expect("worker did not stop within 5 seconds")
}
