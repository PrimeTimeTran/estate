//! Minimal tray app: one winit event loop, one egui window, one menu bar icon.
//!
//! ```sh
//! cargo run --example tray
//! ```
//!
//! - Closing the window hides it; the app stays alive in the menu bar.
//! - The tray menu shows/hides the window and quits.
//!
//! It doesn't use the `estate` library, so it keeps working when the app is broken.

use std::{sync::Arc, time::Instant};

use anyhow::{Context as _, Result, anyhow};
use tray_icon::{
	Icon, TrayIcon, TrayIconBuilder,
	menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use winit::{
	application::ApplicationHandler,
	dpi::LogicalSize,
	event::{StartCause, WindowEvent},
	event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
	window::{Window, WindowId},
};

/// Rendered from `assets/estate.svg` by `build.rs`.
const TRAY_ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/estate-tray.png"));


// cargo run --examples tray
fn main() -> Result<()> {
	let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;

	// Menu clicks don't arrive as winit events. Forwarding them through the proxy
	// wakes the loop, so nothing has to poll `MenuEvent::receiver()`.
	let proxy = event_loop.create_proxy();
	MenuEvent::set_event_handler(Some(move |event| {
		let _ = proxy.send_event(UserEvent::Menu(event));
	}));

	let mut app = App::default();
	event_loop.run_app(&mut app)?;
	app.error.map_or(Ok(()), Err)
}

enum UserEvent {
	Menu(MenuEvent),
}

#[derive(Default)]
struct App {
	tray: Option<Tray>,
	window: Option<AppWindow>,
	/// Startup or drawing failure, returned from `main` once the loop has exited.
	error: Option<anyhow::Error>,
}

impl App {
	fn fail(&mut self, event_loop: &ActiveEventLoop, error: anyhow::Error) {
		self.error = Some(error);
		event_loop.exit();
	}

	fn set_window_visible(&mut self, visible: bool) {
		let (Some(tray), Some(window)) = (&self.tray, &mut self.window) else {
			return;
		};
		window.set_visible(visible);
		tray.toggle.set_text(toggle_label(visible));
	}
}

impl ApplicationHandler<UserEvent> for App {
	fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
		// egui asked for a delayed repaint (cursor blink, tooltip, ...).
		if let (StartCause::ResumeTimeReached { .. }, Some(window)) = (cause, &self.window) {
			window.window.request_redraw();
		}
	}

	// On macOS the tray icon and window must be created once the loop is running,
	// on the main thread. Creating them in `main` is too early.
	fn resumed(&mut self, event_loop: &ActiveEventLoop) {
		if self.window.is_some() {
			return;
		}
		match Tray::new().and_then(|tray| Ok((tray, AppWindow::new(event_loop)?))) {
			Ok((tray, window)) => {
				self.tray = Some(tray);
				self.window = Some(window);
				self.set_window_visible(true);
				println!("tray icon and window created");
			}
			Err(error) => self.fail(event_loop, error),
		}
	}

	fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
		let UserEvent::Menu(event) = event;
		let (Some(tray), Some(window)) = (&self.tray, &self.window) else {
			return;
		};
		if event.id() == tray.quit.id() {
			event_loop.exit();
		} else if event.id() == tray.toggle.id() {
			let visible = !window.visible;
			self.set_window_visible(visible);
		}
	}

	fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
		let Some(window) = &mut self.window else {
			return;
		};
		match event {
			WindowEvent::CloseRequested => self.set_window_visible(false),
			WindowEvent::RedrawRequested => {
				if let Err(error) = window.draw(event_loop) {
					self.fail(event_loop, error);
				}
			}
			event => window.on_event(&event),
		}
	}
}

fn toggle_label(visible: bool) -> &'static str {
	if visible { "Hide Window" } else { "Show Window" }
}

struct Tray {
	/// Dropping this removes the icon from the menu bar, so it must be kept.
	_icon: TrayIcon,
	toggle: MenuItem,
	quit: MenuItem,
}

impl Tray {
	fn new() -> Result<Self> {
		let toggle = MenuItem::new(toggle_label(true), true, None);
		let quit = MenuItem::new("Quit", true, None);
		let menu = Menu::with_items(&[&toggle, &PredefinedMenuItem::separator(), &quit])?;

		let image = image::load_from_memory(TRAY_ICON)?.into_rgba8();
		let (width, height) = image.dimensions();
		let icon = TrayIconBuilder::new()
			.with_icon(Icon::from_rgba(image.into_raw(), width, height)?)
			// Lets macOS recolor the icon for light and dark menu bars.
			.with_icon_as_template(true)
			.with_menu(Box::new(menu))
			.with_tooltip("Loi Tran tray example")
			.build()
			.context("failed to create tray icon")?;

		Ok(Self {
			_icon: icon,
			toggle,
			quit,
		})
	}
}

/// A winit window with everything egui needs to draw into it.
struct AppWindow {
	window: Arc<Window>,
	visible: bool,
	clicks: u32,

	egui: egui::Context,
	egui_state: egui_winit::State,

	surface: wgpu::Surface<'static>,
	config: wgpu::SurfaceConfiguration,
	device: wgpu::Device,
	queue: wgpu::Queue,
	renderer: egui_wgpu::Renderer,
}

impl AppWindow {
	fn new(event_loop: &ActiveEventLoop) -> Result<Self> {
		let window = Arc::new(
			event_loop.create_window(
				Window::default_attributes()
					.with_title("Estate Tray Example")
					.with_inner_size(LogicalSize::new(480.0, 320.0)),
			)?,
		);

		let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
		let surface = instance.create_surface(window.clone())?;
		let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
			compatible_surface: Some(&surface),
			..Default::default()
		}))?;
		let (device, queue) =
			pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;

		let size = window.inner_size();
		let mut config = surface
			.get_default_config(&adapter, size.width.max(1), size.height.max(1))
			.ok_or_else(|| anyhow!("the GPU can't draw to this window"))?;
		// egui does its own gamma handling, so it wants a non-sRGB format.
		config.format = config.format.remove_srgb_suffix();
		surface.configure(&device, &config);
		let renderer = egui_wgpu::Renderer::new(&device, config.format, Default::default());

		let egui = egui::Context::default();
		let egui_state = egui_winit::State::new(
			egui.clone(),
			egui::ViewportId::ROOT,
			event_loop,
			None,
			None,
			None,
		);

		Ok(Self {
			window,
			visible: true,
			clicks: 0,
			egui,
			egui_state,
			surface,
			config,
			device,
			queue,
			renderer,
		})
	}

	fn set_visible(&mut self, visible: bool) {
		self.visible = visible;
		self.window.set_visible(visible);
		if visible {
			self.window.focus_window();
			self.window.request_redraw();
		}
	}

	fn on_event(&mut self, event: &WindowEvent) {
		if let WindowEvent::Resized(size) = event {
			self.config.width = size.width.max(1);
			self.config.height = size.height.max(1);
			self.surface.configure(&self.device, &self.config);
		}
		let response = self.egui_state.on_window_event(&self.window, event);
		// A covered window has no surface to draw on; it gets redrawn when uncovered.
		if response.repaint && !matches!(event, WindowEvent::Occluded(true)) {
			self.window.request_redraw();
		}
	}

	/// Put your UI here.
	fn ui(ui: &mut egui::Ui, clicks: &mut u32) {
		egui::CentralPanel::default().show(ui, |ui| {
			ui.heading("Loi Tran example");
			ui.label("Close this window and it stays available from the menu bar icon.");
			ui.add_space(12.0);
			if ui.button("Click me").clicked() {
				*clicks += 1;
			}
			ui.label(format!("Clicks: {clicks}"));
		});
	}

	fn draw(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
		use wgpu::CurrentSurfaceTexture as Frame;
		let frame = match self.surface.get_current_texture() {
			Frame::Success(frame) | Frame::Suboptimal(frame) => frame,
			Frame::Occluded | Frame::Timeout => return Ok(()),
			Frame::Outdated | Frame::Lost => {
				self.surface.configure(&self.device, &self.config);
				self.window.request_redraw();
				return Ok(());
			}
			Frame::Validation => return Err(anyhow!("surface validation error")),
		};

		let input = self.egui_state.take_egui_input(&self.window);
		let clicks = &mut self.clicks;
		let mut output = self.egui.run_ui(input, |ui| Self::ui(ui, clicks));
		self
			.egui_state
			.handle_platform_output(&self.window, output.platform_output);

		let shapes = self
			.egui
			.tessellate(output.shapes, output.pixels_per_point);
		let screen = egui_wgpu::ScreenDescriptor {
			size_in_pixels: [self.config.width, self.config.height],
			pixels_per_point: output.pixels_per_point,
		};
		for (id, deltas) in &output.textures_delta.set {
			for delta in deltas {
				self
					.renderer
					.update_texture(&self.device, &self.queue, *id, delta);
			}
		}

		let mut encoder = self.device.create_command_encoder(&Default::default());
		self
			.renderer
			.update_buffers(&self.device, &self.queue, &mut encoder, &shapes, &screen);
		let view = frame.texture.create_view(&Default::default());
		{
			let mut pass = encoder
				.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("egui"),
					color_attachments: &[Some(wgpu::RenderPassColorAttachment {
						view: &view,
						depth_slice: None,
						resolve_target: None,
						ops: wgpu::Operations {
							load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
							store: wgpu::StoreOp::Store,
						},
					})],
					..Default::default()
				})
				.forget_lifetime();
			self.renderer.render(&mut pass, &shapes, &screen);
		}
		self.queue.submit([encoder.finish()]);
		self.queue.present(frame);
		for id in &output.textures_delta.free {
			self.renderer.free_texture(id);
		}
		output.textures_delta.clear();

		// Sleep until egui next needs a frame instead of redrawing constantly.
		let delay = output
			.viewport_output
			.get(&egui::ViewportId::ROOT)
			.map(|viewport| viewport.repaint_delay);
		match delay {
			Some(delay) if delay.is_zero() => self.window.request_redraw(),
			delay => event_loop.set_control_flow(
				delay
					.and_then(|delay| Instant::now().checked_add(delay))
					.map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
			),
		}
		Ok(())
	}
}
