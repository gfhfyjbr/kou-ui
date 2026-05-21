//! Namespace URIs for non-HTML element trees.
//!
//! HTML elements live in the null namespace and are created via
//! `document.createElement(tag)`. SVG, MathML and XLink-attributed nodes need
//! `document.createElementNS(ns, tag)` instead, so [`crate::ElementTag`] exposes
//! a [`crate::ElementTag::namespace`] that returns one of these constants.

pub const SVG_NS: &str = "http://www.w3.org/2000/svg";
pub const MATHML_NS: &str = "http://www.w3.org/1998/Math/MathML";
pub const XLINK_NS: &str = "http://www.w3.org/1999/xlink";
