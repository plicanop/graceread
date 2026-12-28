use super::{Blueprint, RenderError, TopologyRenderer};

pub struct Renderer;

impl TopologyRenderer for Renderer {
    fn render(&self, _blueprint: &Blueprint) -> Result<String, RenderError> {
        Err(RenderError::InvalidGraph)
    }
}
