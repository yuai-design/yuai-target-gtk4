//! Native GTK4 widget tree renderer built on `gtk4-rs`.
//! Enable with `--features gtk4` on Linux (requires `libgtk-4-dev`).

use crate::{Gtk4Driver, RenderedNode, Value};
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Mounts a `Gtk4Driver` inside a `gtk4::Box`, installs a `gtk4::CssProvider`,
/// and rebuilds the widget tree on every Yuai interaction.
pub struct YuaiGtkMount {
    pub driver: Rc<RefCell<Gtk4Driver>>,
    pub container: gtk4::Box,
    provider: gtk4::CssProvider,
}

impl YuaiGtkMount {
    pub fn new(driver: Gtk4Driver) -> Self {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(&driver.gtk_css);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let container = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let mount = Self {
            driver: Rc::new(RefCell::new(driver)),
            container,
            provider,
        };
        mount.rebuild();
        mount
    }

    pub fn rebuild(&self) {
        self.provider.load_from_data(&self.driver.borrow().gtk_css);
        while let Some(child) = self.container.first_child() {
            self.container.remove(&child);
        }
        let nodes = self.driver.borrow().host.rendered().to_vec();
        for node in &nodes {
            let widget = build_widget(node, self.driver.clone(), self.container.clone(), self.provider.clone());
            self.container.append(&widget);
        }
    }
}

fn build_widget(
    node: &RenderedNode,
    driver: Rc<RefCell<Gtk4Driver>>,
    root: gtk4::Box,
    provider: gtk4::CssProvider,
) -> gtk4::Widget {
    match node {
        RenderedNode::Text { text, .. } => gtk4::Label::new(Some(text)).upcast(),
        RenderedNode::Element {
            id,
            tag,
            style_id,
            extra_style_ids,
            attrs,
            children,
            ..
        } => {
            let node_id = *id;
            let widget: gtk4::Widget = match tag.as_str() {
                "Heading" | "h1" | "h2" | "h3" => {
                    let lbl = gtk4::Label::new(Some(&inline_text(children)));
                    lbl.add_css_class("title-2");
                    lbl.set_xalign(0.0);
                    lbl.upcast()
                }
                "Text" | "p" | "Span" | "span" | "Code" | "code" => {
                    let lbl = gtk4::Label::new(Some(&inline_text(children)));
                    lbl.set_xalign(0.0);
                    lbl.set_wrap(true);
                    lbl.upcast()
                }
                "Button" | "button" => {
                    let btn = gtk4::Button::with_label(&inline_text(children));
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    btn.connect_clicked(move |_| {
                        d.borrow_mut().click(node_id);
                        rehydrate(&d, &r, &p);
                    });
                    btn.upcast()
                }
                "Input" | "input" => {
                    let entry = gtk4::Entry::new();
                    if let Some(val) = attrs.get("value") {
                        entry.set_text(val);
                    }
                    if let Some(ph) = attrs.get("placeholder") {
                        entry.set_placeholder_text(Some(ph));
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    entry.connect_changed(move |e| {
                        d.borrow_mut().input(node_id, e.text().to_string());
                        rehydrate(&d, &r, &p);
                    });
                    entry.upcast()
                }
                "Checkbox" => {
                    let cb = gtk4::CheckButton::new();
                    cb.set_active(attrs.get("checked").map(String::as_str) == Some("true"));
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    cb.connect_toggled(move |c| {
                        d.borrow_mut().change(node_id, Value::Bool(c.is_active()));
                        rehydrate(&d, &r, &p);
                    });
                    cb.upcast()
                }
                "Toggle" => {
                    let sw = gtk4::Switch::new();
                    sw.set_active(attrs.get("checked").map(String::as_str) == Some("true"));
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    sw.connect_state_set(move |_, active| {
                        d.borrow_mut().change(node_id, Value::Bool(active));
                        rehydrate(&d, &r, &p);
                        gtk4::glib::Propagation::Proceed
                    });
                    sw.upcast()
                }
                "Spacer" => {
                    let sp = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    sp.set_hexpand(true);
                    sp.set_vexpand(true);
                    sp.upcast()
                }
                "Row" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                    for c in children {
                        row.append(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                    }
                    row.upcast()
                }
                _ => {
                    let col = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
                    for c in children {
                        col.append(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                    }
                    col.upcast()
                }
            };

            if let Some(sid) = style_id {
                widget.add_css_class(sid);
            }
            for extra in extra_style_ids {
                widget.add_css_class(extra);
            }
            if let Some(tip) = attrs.get("tooltip") {
                widget.set_tooltip_text(Some(tip));
            }
            widget
        }
    }
}

fn rehydrate(driver: &Rc<RefCell<Gtk4Driver>>, root: &gtk4::Box, provider: &gtk4::CssProvider) {
    provider.load_from_data(&driver.borrow().gtk_css);
    while let Some(child) = root.first_child() {
        root.remove(&child);
    }
    let nodes = driver.borrow().host.rendered().to_vec();
    for node in &nodes {
        root.append(&build_widget(node, driver.clone(), root.clone(), provider.clone()));
    }
}

fn inline_text(nodes: &[RenderedNode]) -> String {
    let mut parts = Vec::new();
    for n in nodes {
        match n {
            RenderedNode::Text { text, .. } => parts.push(text.clone()),
            RenderedNode::Element { children, .. } => {
                let s = inline_text(children);
                if !s.is_empty() {
                    parts.push(s);
                }
            }
        }
    }
    parts.join(" ")
}
