use crate::prelude::*;

pub struct MarkdownScreen {
	markdown: String,
	cache: CommonMarkCache,
}

impl MarkdownScreen {
	pub fn new(markdown: impl Into<String>) -> Self {
		Self {
			markdown: markdown.into(),
			cache: CommonMarkCache::default(),
		}
	}

	pub fn draw(&mut self, ui: &mut Ui) {
		egui::ScrollArea::vertical().show(ui, |ui| {
			CommonMarkViewer::new().show(ui, &mut self.cache, &mut self.markdown);
		});
	}
}
impl<C, S> traits::View<C, S> for MarkdownScreen
where
	C: Ctx,
{
	fn draw(&mut self, ui: &mut Ui, _ctx: &mut AppContext<'_, C, S>) {
		self.draw(ui);
	}
}
impl<C, S> Screen<C, S> for MarkdownScreen
where
	C: Ctx,
{
	fn configure(&mut self, layout: &mut Layout<C, S>, _ctx: &mut AppContext<'_, C, S>) {
		layout.main.content = Box::new(MarkdownScreen::new(self.markdown.clone()));
	}
	fn update(&mut self, _layout: &mut Layout<C, S>, _ctx: &mut AppContext<'_, C, S>) {}
	fn event(
		&mut self,
		_event: &e::Event,
		_layout: &mut Layout<C, S>,
		_ctx: &mut AppContext<'_, C, S>,
	) {
	}
}
