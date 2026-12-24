use super::*;

impl<C> App<C>
where
	C: Ctx,
{
	pub fn init_daemon(&mut self) -> Result<()> {
		tracing::info!("🕋 init_daemon");
		Ok(())
	}
}

impl App<Context> {
	pub fn api(&self) -> &ApiService {
		self.host.api()
	}
	pub fn run(&mut self) -> Result<()> {
		self.init_services()?;
		self.run_gui()?;
		if self.mode == AppMode::Daemon {
			let hid = self.host.start()?;
			self.workers.push(hid);
		}
		Ok(())
	}
	pub fn run_gui(&mut self) -> Result<()> {
		eprintln!("run_gui run_gui");
		let cancel = CancellationToken::new();
		let event_loop = EventLoop::<AppEvent>::with_user_event()
			.build()
			.expect("failed to build GUI event loop");
		let proxy = event_loop.create_proxy();
		let handle = self.start_app_events(proxy.clone())?;
		self.workers.push(handle);
		let event_rx = self.host.event_bus.subscribe_broadcast("app");
		let event_tx = self.host.event_bus.sender();
		self.host.runtime.attach_event_proxy(proxy);

		tracing::info!("app macos");
		// #[cfg(not(feature = "daemon"))]
		{
			let mut renderer = Renderer::<Context, <Context as Ctx>::AppState>::new(
				self.host.context(),
				self.state.clone(),
				Arc::new(self.settings.clone()),
				cancel,
				event_rx,
				event_tx,
			);
			event_loop
				.run_app(&mut renderer)
				.map_err(|err| anyhow::anyhow!("GUI event loop failed: {err}"))?;
		}
		Ok(())
	}
	// pub async fn run_daemon(&mut self) -> Result<()> {
	// 	let ipc = IpcServer::new(ESTATE_IPC_SOCKET, self.host.event_bus.clone());
	// 	let _handle = tokio::spawn(async move { ipc.start().await });
	// 	// self.workers.push(handle);
	// 	Ok(())
	// }
}

impl From<NativeEventKind> for e::EventKind {
	fn from(native: NativeEventKind) -> Self {
		match native {
			NativeEventKind::KeyDown { key_code } => e::EventKind::KeyDown { key_code },
			NativeEventKind::KeyUp { key_code } => e::EventKind::KeyUp { key_code },
			NativeEventKind::MouseDown { button, x, y } => e::EventKind::MouseDown { button, x, y },
			NativeEventKind::MouseUp { button, x, y } => e::EventKind::MouseUp { button, x, y },
			NativeEventKind::Scroll {
				vertical,
				horizontal,
			} => e::EventKind::Scroll {
				vertical,
				horizontal,
			},
			NativeEventKind::FlagsChanged { key_code } => e::EventKind::FlagsChanged { key_code },
			_ => {
				// Safe fallback while debugging inbound events.
				e::EventKind::Unknown
			}
		}
	}
}
impl TryFrom<NativeEvent> for e::Event {
	type Error = ();
	fn try_from(native: NativeEvent) -> Result<Self, Self::Error> {
		let kind = if let Some(app) = native.frontmost_app {
			e::EventKind::ActiveAppChanged {
				name: app.name,
				bundle_id: app.bundle_id,
				pid: app.pid as u32,
			}
		} else {
			match native.kind {
				NativeEventKind::KeyDown { key_code } => e::EventKind::KeyDown { key_code },
				NativeEventKind::KeyUp { key_code } => e::EventKind::KeyUp { key_code },
				NativeEventKind::MouseDown { button, x, y } => e::EventKind::MouseDown { button, x, y },
				NativeEventKind::MouseUp { button, x, y } => e::EventKind::MouseUp { button, x, y },
				NativeEventKind::Scroll {
					vertical,
					horizontal,
				} => e::EventKind::Scroll {
					vertical,
					horizontal,
				},

				NativeEventKind::FlagsChanged { key_code } => e::EventKind::FlagsChanged { key_code },

				_ => return Err(()),
			}
		};

		Ok(e::Event {
			id: 0,
			kind,
			source: EventSource::Daemon,
			timestamp: native.sent_at,
		})
	}
}

pub struct AppEventBridge {
	rx: BroadcastReceiver<AppEvent>,
	tx: EventSender<AppEvent>,
	proxy: EventLoopProxy<AppEvent>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeEvent {
	pub sent_at: u64,

	#[serde(flatten)]
	pub kind: NativeEventKind,

	#[serde(default)]
	pub modifiers: ModifierSnapshot,

	#[serde(default)]
	pub source: Option<String>,

	#[serde(default)]
	pub timestamp: Option<u64>,

	#[serde(default)]
	pub key_code: Option<u16>,

	#[serde(default)]
	pub name: Option<String>,

	pub scroll_x: Option<f64>,
	pub scroll_y: Option<f64>,

	#[serde(default)]
	pub direction: Option<keymap::KeyDirection>,

	#[serde(default)]
	pub frontmost_app: Option<FrontmostApp>,
}

/// Why each test exists: `doc/test.app-lifecycle.md`.
#[cfg(test)]
mod lifecycle_tests {
	use super::*;
	use crate::app::test_support::idle_host;

	fn native(kind: NativeEventKind) -> NativeEvent {
		NativeEvent {
			sent_at: 100,
			kind,
			modifiers: ModifierSnapshot::default(),
			source: None,
			timestamp: Some(999),
			key_code: None,
			name: None,
			scroll_x: None,
			scroll_y: None,
			direction: None,
			frontmost_app: None,
		}
	}

	/// Converts the way `hid/manager.rs` does before it emits an event.
	fn convert(kind: NativeEventKind) -> e::EventKind {
		e::Event::try_from(native(kind))
			.expect("event should be supported")
			.kind
	}

	/// Each event gets its own key code, so a mixed-up variant or a fixed value fails.
	#[test]
	fn keyboard_events_keep_their_type_and_key() {
		assert!(matches!(
			convert(NativeEventKind::KeyDown { key_code: 1 }),
			e::EventKind::KeyDown { key_code: 1 }
		));
		assert!(matches!(
			convert(NativeEventKind::KeyUp { key_code: 2 }),
			e::EventKind::KeyUp { key_code: 2 }
		));
		assert!(matches!(
			convert(NativeEventKind::FlagsChanged { key_code: 3 }),
			e::EventKind::FlagsChanged { key_code: 3 }
		));
	}

	/// `x` and `y` have the same type, so a swap compiles. Different values catch it.
	#[test]
	fn mouse_events_keep_button_and_position() {
		let (button, x, y) = (1, 20.5, 30.5);
		assert!(matches!(
			convert(NativeEventKind::MouseDown { button, x, y }),
			e::EventKind::MouseDown { button: 1, x, y } if (x, y) == (20.5, 30.5)
		));
		assert!(matches!(
			convert(NativeEventKind::MouseUp { button, x, y }),
			e::EventKind::MouseUp { button: 1, x, y } if (x, y) == (20.5, 30.5)
		));
	}

	/// Opposite signs, so a swapped axis or a lost sign both fail.
	#[test]
	fn scroll_axes_are_not_swapped() {
		assert!(matches!(
			convert(NativeEventKind::Scroll {
				vertical: 5,
				horizontal: -7,
			}),
			e::EventKind::Scroll {
				vertical: 5,
				horizontal: -7,
			}
		));
	}

	/// An event can carry both a key press and a newly focused app. The focus change
	/// takes priority.
	#[test]
	fn an_app_change_wins_over_the_input_kind() {
		let mut event = native(NativeEventKind::KeyDown { key_code: 1 });
		event.frontmost_app = Some(FrontmostApp {
			pid: 42,
			bundle_id: "com.example.editor".into(),
			name: "Editor".into(),
		});
		let e::EventKind::ActiveAppChanged {
			name,
			bundle_id,
			pid,
		} = e::Event::try_from(event).unwrap().kind
		else {
			panic!("expected ActiveAppChanged");
		};
		assert_eq!(
			(name.as_str(), bundle_id.as_str(), pid),
			("Editor", "com.example.editor", 42)
		);
	}

	/// The caller only emits on `Ok`, so `Err` is what keeps these off the event bus.
	#[test]
	fn unsupported_events_are_rejected() {
		assert!(e::Event::try_from(native(NativeEventKind::ModifierChanged)).is_err());
	}

	/// `From` has no way to fail, so it must be honest about not knowing the event.
	#[test]
	fn the_infallible_conversion_uses_unknown() {
		assert!(matches!(
			e::EventKind::from(NativeEventKind::ModifierChanged),
			e::EventKind::Unknown
		));
	}

	/// `native()` sets `sent_at` to 100 and `timestamp` to 999, so using the wrong one
	/// fails.
	#[test]
	fn events_keep_their_send_time_and_source() {
		let event = e::Event::try_from(native(NativeEventKind::KeyDown { key_code: 1 })).unwrap();
		assert_eq!(event.timestamp, 100);
		assert!(matches!(event.source, EventSource::Daemon));
	}

	/// The mapping is written out twice, in `From` and `TryFrom`. This fails if someone
	/// updates one and forgets the other. `EventKind` has no `PartialEq`, so compare the
	/// debug text.
	#[test]
	fn both_conversions_agree_on_supported_events() {
		let kinds = [
			NativeEventKind::KeyDown { key_code: 1 },
			NativeEventKind::KeyUp { key_code: 2 },
			NativeEventKind::FlagsChanged { key_code: 3 },
			NativeEventKind::MouseDown {
				button: 0,
				x: 1.0,
				y: 2.0,
			},
			NativeEventKind::MouseUp {
				button: 1,
				x: 3.0,
				y: 4.0,
			},
			NativeEventKind::Scroll {
				vertical: 5,
				horizontal: -7,
			},
		];
		for kind in kinds {
			assert_eq!(
				format!("{:?}", e::EventKind::from(kind.clone())),
				format!("{:?}", convert(kind))
			);
		}
	}

	/// The field names here are a contract with `native/os-observer.swift`. The compiler
	/// can't see across that boundary, so a rename there would only show up at runtime.
	#[test]
	fn swift_json_becomes_an_estate_event() {
		let swift: SwiftNativeEvent = serde_json::from_value(serde_json::json!({
			"source": "cgEvent",
			"kind": "scroll",
			"sent_at": 123,
			"vertical": 5,
			"horizontal": -7,
		}))
		.unwrap();
		let event = e::Event::try_from(swift.into_native_event().unwrap()).unwrap();
		assert_eq!(event.timestamp, 123);
		assert!(matches!(
			event.kind,
			e::EventKind::Scroll {
				vertical: 5,
				horizontal: -7,
			}
		));
	}

	/// The macOS app can exist before its API connects. Using it then should give a
	/// clear error, and `init_daemon` shouldn't start workers behind the caller's back.
	#[test]
	fn a_mac_app_works_before_the_api_connects() {
		let mut app = App::new(idle_host(Arc::new(Context::default()))).unwrap();
		app.init_daemon().unwrap();
		assert!(app.workers.is_empty());

		assert_eq!(app.api().connection_state(), "Disconnected");
		let error = pollster::block_on(app.api().load_problem(1)).unwrap_err();
		assert_eq!(error.to_string(), "API is disconnected");
	}
}
