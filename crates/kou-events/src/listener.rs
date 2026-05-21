//! Listener attach options. Used by [`kou_renderer::Mutation::AttachListener`]
//! on hosts that support them (web).

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ListenerOptions {
    pub passive: bool,
    pub once: bool,
    pub capture: bool,
}
