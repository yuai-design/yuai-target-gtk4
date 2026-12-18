//! Native GTK4 widget tree renderer built on `gtk4-rs`.
//! Enable with `--features gtk4` on Linux (requires `libgtk-4-dev`).

use crate::{Gtk4Driver, RenderedNode, Value};
use gtk4::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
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

        let container = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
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
            let widget = build_widget(
                node,
                self.driver.clone(),
                self.container.clone(),
                self.provider.clone(),
            );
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
            let bare_tag = tag
                .strip_prefix("gtk4::")
                .or_else(|| tag.strip_prefix("adwaita::"))
                .unwrap_or(tag.as_str());

            let widget: gtk4::Widget = match bare_tag {
                // --- GTK4 Layout & Containers ---
                "Box" => {
                    let orient = parse_orientation(attrs.get("orientation"), gtk4::Orientation::Vertical);
                    let spacing = parse_i32(attrs.get("spacing"), 0);
                    let bx = gtk4::Box::new(orient, spacing);
                    if let Some(h) = parse_bool(attrs.get("homogeneous")) {
                        bx.set_homogeneous(h);
                    }
                    append_children(&bx, children, &driver, &root, &provider);
                    bx.upcast()
                }
                "CenterBox" => {
                    let cb = gtk4::CenterBox::new();
                    cb.set_orientation(parse_orientation(
                        attrs.get("orientation"),
                        gtk4::Orientation::Horizontal,
                    ));
                    if let Some(c0) = children.first() {
                        cb.set_start_widget(Some(&build_widget(c0, driver.clone(), root.clone(), provider.clone())));
                    }
                    if let Some(c1) = children.get(1) {
                        cb.set_center_widget(Some(&build_widget(c1, driver.clone(), root.clone(), provider.clone())));
                    }
                    if let Some(c2) = children.get(2) {
                        cb.set_end_widget(Some(&build_widget(c2, driver.clone(), root.clone(), provider.clone())));
                    }
                    cb.upcast()
                }
                "Grid" => {
                    let grid = gtk4::Grid::new();
                    if let Some(rs) = attrs.get("rowSpacing").and_then(|v| v.parse::<u32>().ok()) {
                        grid.set_row_spacing(rs);
                    }
                    if let Some(cs) = attrs.get("columnSpacing").and_then(|v| v.parse::<u32>().ok()) {
                        grid.set_column_spacing(cs);
                    }
                    if let Some(rh) = parse_bool(attrs.get("rowHomogeneous")) {
                        grid.set_row_homogeneous(rh);
                    }
                    if let Some(ch) = parse_bool(attrs.get("columnHomogeneous")) {
                        grid.set_column_homogeneous(ch);
                    }
                    for (idx, c) in children.iter().enumerate() {
                        let w = build_widget(c, driver.clone(), root.clone(), provider.clone());
                        grid.attach(&w, 0, idx as i32, 1, 1);
                    }
                    grid.upcast()
                }
                "Paned" => {
                    let paned = gtk4::Paned::new(parse_orientation(
                        attrs.get("orientation"),
                        gtk4::Orientation::Horizontal,
                    ));
                    if let Some(pos) = attrs.get("position").and_then(|v| v.parse::<i32>().ok()) {
                        paned.set_position(pos);
                    }
                    if let Some(wh) = parse_bool(attrs.get("wideHandle")) {
                        paned.set_wide_handle(wh);
                    }
                    if let Some(c0) = children.first() {
                        paned.set_start_child(Some(&build_widget(c0, driver.clone(), root.clone(), provider.clone())));
                    }
                    if let Some(c1) = children.get(1) {
                        paned.set_end_child(Some(&build_widget(c1, driver.clone(), root.clone(), provider.clone())));
                    }
                    paned.upcast()
                }
                "FlowBox" => {
                    let fb = gtk4::FlowBox::new();
                    if let Some(h) = parse_bool(attrs.get("homogeneous")) {
                        fb.set_homogeneous(h);
                    }
                    if let Some(cs) = attrs.get("columnSpacing").and_then(|v| v.parse::<u32>().ok()) {
                        fb.set_column_spacing(cs);
                    }
                    if let Some(rs) = attrs.get("rowSpacing").and_then(|v| v.parse::<u32>().ok()) {
                        fb.set_row_spacing(rs);
                    }
                    if let Some(min_c) = attrs.get("minChildrenPerLine").and_then(|v| v.parse::<u32>().ok()) {
                        fb.set_min_children_per_line(min_c);
                    }
                    if let Some(max_c) = attrs.get("maxChildrenPerLine").and_then(|v| v.parse::<u32>().ok()) {
                        fb.set_max_children_per_line(max_c);
                    }
                    for c in children {
                        fb.insert(&build_widget(c, driver.clone(), root.clone(), provider.clone()), -1);
                    }
                    fb.upcast()
                }
                "Fixed" => {
                    let fixed = gtk4::Fixed::new();
                    for c in children {
                        let w = build_widget(c, driver.clone(), root.clone(), provider.clone());
                        fixed.put(&w, 0.0, 0.0);
                    }
                    fixed.upcast()
                }
                "Overlay" => {
                    let ov = gtk4::Overlay::new();
                    if let Some((first, rest)) = children.split_first() {
                        ov.set_child(Some(&build_widget(first, driver.clone(), root.clone(), provider.clone())));
                        for c in rest {
                            ov.add_overlay(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                        }
                    }
                    ov.upcast()
                }
                "ScrolledWindow" => {
                    let sw = gtk4::ScrolledWindow::new();
                    if let Some(hf) = parse_bool(attrs.get("hasFrame")) {
                        sw.set_has_frame(hf);
                    }
                    if let Some(os) = parse_bool(attrs.get("overlayScrolling")) {
                        sw.set_overlay_scrolling(os);
                    }
                    if let Some(ks) = parse_bool(attrs.get("kineticScrolling")) {
                        sw.set_kinetic_scrolling(ks);
                    }
                    if let Some(pw) = parse_bool(attrs.get("propagateNaturalWidth")) {
                        sw.set_propagate_natural_width(pw);
                    }
                    if let Some(ph) = parse_bool(attrs.get("propagateNaturalHeight")) {
                        sw.set_propagate_natural_height(ph);
                    }
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        sw.set_child(Some(&child));
                    }
                    sw.upcast()
                }
                "Viewport" => {
                    let vp = gtk4::Viewport::new(gtk4::Adjustment::NONE, gtk4::Adjustment::NONE);
                    if let Some(sf) = parse_bool(attrs.get("scrollToFocus")) {
                        vp.set_scroll_to_focus(sf);
                    }
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        vp.set_child(Some(&child));
                    }
                    vp.upcast()
                }
                "Frame" => {
                    let frame = gtk4::Frame::new(attrs.get("label").filter(|s| !s.is_empty()).map(String::as_str));
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        frame.set_child(Some(&child));
                    }
                    frame.upcast()
                }
                "AspectFrame" => {
                    let xalign = parse_f32(attrs.get("xalign"), 0.5);
                    let yalign = parse_f32(attrs.get("yalign"), 0.5);
                    let ratio = parse_f32(attrs.get("ratio"), 1.0);
                    let obey = parse_bool(attrs.get("obeyChild")).unwrap_or(true);
                    let af = gtk4::AspectFrame::new(xalign, yalign, ratio, obey);
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        af.set_child(Some(&child));
                    }
                    af.upcast()
                }
                "Expander" => {
                    let exp = gtk4::Expander::new(attrs.get("label").map(String::as_str));
                    if let Some(e) = parse_bool(attrs.get("expanded")) {
                        exp.set_expanded(e);
                    }
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        exp.set_child(Some(&child));
                    }
                    exp.upcast()
                }
                "Notebook" => {
                    let nb = gtk4::Notebook::new();
                    if let Some(st) = parse_bool(attrs.get("showTabs")) {
                        nb.set_show_tabs(st);
                    }
                    if let Some(sb) = parse_bool(attrs.get("showBorder")) {
                        nb.set_show_border(sb);
                    }
                    if let Some(sc) = parse_bool(attrs.get("scrollable")) {
                        nb.set_scrollable(sc);
                    }
                    for c in children {
                        let w = build_widget(c, driver.clone(), root.clone(), provider.clone());
                        let tab_lbl = child_attr(c, "title").map(|t| gtk4::Label::new(Some(t)));
                        nb.append_page(&w, tab_lbl.as_ref());
                    }
                    if let Some(page) = attrs.get("currentPage").and_then(|v| v.parse::<u32>().ok()) {
                        nb.set_current_page(Some(page));
                    }
                    nb.upcast()
                }
                "Stack" => {
                    let stack = gtk4::Stack::new();
                    if let Some(h) = parse_bool(attrs.get("hhomogeneous")) {
                        stack.set_hhomogeneous(h);
                    }
                    if let Some(v) = parse_bool(attrs.get("vhomogeneous")) {
                        stack.set_vhomogeneous(v);
                    }
                    if let Some(dur) = attrs.get("transitionDuration").and_then(|v| v.parse::<u32>().ok()) {
                        stack.set_transition_duration(dur);
                    }
                    for (idx, c) in children.iter().enumerate() {
                        let w = build_widget(c, driver.clone(), root.clone(), provider.clone());
                        let name = child_attr(c, "name")
                            .map(str::to_string)
                            .unwrap_or_else(|| idx.to_string());
                        stack.add_named(&w, Some(&name));
                    }
                    if let Some(vis) = attrs.get("visibleChildName").filter(|s| !s.is_empty()) {
                        stack.set_visible_child_name(vis);
                    }
                    stack.upcast()
                }
                "StackSwitcher" => gtk4::StackSwitcher::new().upcast(),
                "StackSidebar" => gtk4::StackSidebar::new().upcast(),
                "Revealer" => {
                    let rev = gtk4::Revealer::new();
                    if let Some(r) = parse_bool(attrs.get("revealChild")) {
                        rev.set_reveal_child(r);
                    }
                    if let Some(dur) = attrs.get("transitionDuration").and_then(|v| v.parse::<u32>().ok()) {
                        rev.set_transition_duration(dur);
                    }
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        rev.set_child(Some(&child));
                    }
                    rev.upcast()
                }

                // --- GTK4 Text, Media & Indicators ---
                "Label" => {
                    let text = text_from_attr_or_children(attrs, "label", children);
                    let lbl = gtk4::Label::new(Some(&text));
                    if let Some(w) = parse_bool(attrs.get("wrap")) {
                        lbl.set_wrap(w);
                    }
                    if let Some(s) = parse_bool(attrs.get("selectable")) {
                        lbl.set_selectable(s);
                    }
                    if let Some(m) = parse_bool(attrs.get("useMarkup")) {
                        lbl.set_use_markup(m);
                    }
                    if let Some(u) = parse_bool(attrs.get("useUnderline")) {
                        lbl.set_use_underline(u);
                    }
                    lbl.upcast()
                }
                "EditableLabel" => {
                    let text = text_from_attr_or_children(attrs, "text", children);
                    let el = gtk4::EditableLabel::new(&text);
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    el.connect_changed(move |e| {
                        d.borrow_mut().input(node_id, e.text().to_string());
                        rehydrate(&d, &r, &p);
                    });
                    el.upcast()
                }
                "Inscription" => {
                    let text = text_from_attr_or_children(attrs, "text", children);
                    gtk4::Inscription::new(Some(&text)).upcast()
                }
                "Image" => {
                    let img = if let Some(icon) = attrs.get("iconName").filter(|s| !s.is_empty()) {
                        gtk4::Image::from_icon_name(icon)
                    } else if let Some(src) = attrs.get("src").filter(|s| !s.is_empty()) {
                        gtk4::Image::from_file(src)
                    } else {
                        gtk4::Image::new()
                    };
                    if let Some(ps) = attrs.get("pixelSize").and_then(|v| v.parse::<i32>().ok()) {
                        img.set_pixel_size(ps);
                    }
                    img.upcast()
                }
                "Picture" => {
                    let pic = if let Some(src) = attrs.get("src").filter(|s| !s.is_empty()) {
                        gtk4::Picture::for_filename(src)
                    } else {
                        gtk4::Picture::new()
                    };
                    if let Some(alt) = attrs.get("alternativeText").filter(|s| !s.is_empty()) {
                        pic.set_alternative_text(Some(alt));
                    }
                    if let Some(cs) = parse_bool(attrs.get("canShrink")) {
                        pic.set_can_shrink(cs);
                    }
                    pic.upcast()
                }
                "Video" => {
                    let vid = gtk4::Video::new();
                    if let Some(ap) = parse_bool(attrs.get("autoplay")) {
                        vid.set_autoplay(ap);
                    }
                    if let Some(lp) = parse_bool(attrs.get("loop")) {
                        vid.set_loop(lp);
                    }
                    vid.upcast()
                }
                "Spinner" => {
                    let sp = gtk4::Spinner::new();
                    if let Some(s) = parse_bool(attrs.get("spinning")) {
                        sp.set_spinning(s);
                    }
                    sp.upcast()
                }
                "ProgressBar" => {
                    let pb = gtk4::ProgressBar::new();
                    if let Some(f) = attrs.get("fraction").and_then(|v| v.parse::<f64>().ok()) {
                        pb.set_fraction(f.clamp(0.0, 1.0));
                    }
                    if let Some(t) = attrs.get("text").filter(|s| !s.is_empty()) {
                        pb.set_text(Some(t));
                    }
                    if let Some(st) = parse_bool(attrs.get("showText")) {
                        pb.set_show_text(st);
                    }
                    if let Some(inv) = parse_bool(attrs.get("inverted")) {
                        pb.set_inverted(inv);
                    }
                    pb.upcast()
                }
                "LevelBar" => {
                    let lb = gtk4::LevelBar::new();
                    if let Some(min) = attrs.get("minValue").and_then(|v| v.parse::<f64>().ok()) {
                        lb.set_min_value(min);
                    }
                    if let Some(max) = attrs.get("maxValue").and_then(|v| v.parse::<f64>().ok()) {
                        lb.set_max_value(max);
                    }
                    if let Some(val) = attrs.get("value").and_then(|v| v.parse::<f64>().ok()) {
                        lb.set_value(val);
                    }
                    if let Some(inv) = parse_bool(attrs.get("inverted")) {
                        lb.set_inverted(inv);
                    }
                    lb.upcast()
                }
                "Separator" => {
                    gtk4::Separator::new(parse_orientation(
                        attrs.get("orientation"),
                        gtk4::Orientation::Horizontal,
                    ))
                    .upcast()
                }

                // --- GTK4 Buttons, Toggles & Controls ---
                "Button" | "button" => {
                    let label = text_from_attr_or_children(attrs, "label", children);
                    let btn = if let Some(icon) = attrs.get("iconName").filter(|s| !s.is_empty()) {
                        gtk4::Button::from_icon_name(icon)
                    } else {
                        gtk4::Button::with_label(&label)
                    };
                    if let Some(hf) = parse_bool(attrs.get("hasFrame")) {
                        btn.set_has_frame(hf);
                    }
                    if let Some(u) = parse_bool(attrs.get("useUnderline")) {
                        btn.set_use_underline(u);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    btn.connect_clicked(move |_| {
                        d.borrow_mut().click(node_id);
                        rehydrate(&d, &r, &p);
                    });
                    btn.upcast()
                }
                "ToggleButton" => {
                    let label = text_from_attr_or_children(attrs, "label", children);
                    let tb = gtk4::ToggleButton::with_label(&label);
                    if let Some(a) = parse_bool(attrs.get("active")) {
                        tb.set_active(a);
                    }
                    if let Some(hf) = parse_bool(attrs.get("hasFrame")) {
                        tb.set_has_frame(hf);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    tb.connect_toggled(move |b| {
                        d.borrow_mut().change(node_id, Value::Bool(b.is_active()));
                        rehydrate(&d, &r, &p);
                    });
                    tb.upcast()
                }
                "LinkButton" => {
                    let uri = attrs.get("uri").map(String::as_str).unwrap_or("");
                    let label = text_from_attr_or_children(attrs, "label", children);
                    let lb = gtk4::LinkButton::with_label(uri, &label);
                    if let Some(v) = parse_bool(attrs.get("visited")) {
                        lb.set_visited(v);
                    }
                    lb.upcast()
                }
                "MenuButton" => {
                    let mb = gtk4::MenuButton::new();
                    if let Some(lbl) = attrs.get("label").filter(|s| !s.is_empty()) {
                        mb.set_label(lbl);
                    }
                    if let Some(icon) = attrs.get("iconName").filter(|s| !s.is_empty()) {
                        mb.set_icon_name(icon);
                    }
                    if let Some(pr) = parse_bool(attrs.get("primary")) {
                        mb.set_primary(pr);
                    }
                    if let Some(aa) = parse_bool(attrs.get("alwaysShowArrow")) {
                        mb.set_always_show_arrow(aa);
                    }
                    if let Some(hf) = parse_bool(attrs.get("hasFrame")) {
                        mb.set_has_frame(hf);
                    }
                    mb.upcast()
                }
                "Switch" | "Toggle" => {
                    let sw = gtk4::Switch::new();
                    let active = parse_bool(attrs.get("active"))
                        .or_else(|| parse_bool(attrs.get("checked")))
                        .unwrap_or(false);
                    sw.set_active(active);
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
                "CheckButton" | "Checkbox" => {
                    let cb = gtk4::CheckButton::new();
                    let label = text_from_attr_or_children(attrs, "label", children);
                    if !label.is_empty() {
                        cb.set_label(Some(&label));
                    }
                    let active = parse_bool(attrs.get("active"))
                        .or_else(|| parse_bool(attrs.get("checked")))
                        .unwrap_or(false);
                    cb.set_active(active);
                    if let Some(inc) = parse_bool(attrs.get("inconsistent")) {
                        cb.set_inconsistent(inc);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    cb.connect_toggled(move |c| {
                        d.borrow_mut().change(node_id, Value::Bool(c.is_active()));
                        rehydrate(&d, &r, &p);
                    });
                    cb.upcast()
                }
                "Scale" => {
                    let orient = parse_orientation(attrs.get("orientation"), gtk4::Orientation::Horizontal);
                    let min = parse_f64(attrs.get("min"), 0.0);
                    let max = parse_f64(attrs.get("max"), 100.0);
                    let step = parse_f64(attrs.get("step"), 1.0);
                    let sc = gtk4::Scale::with_range(orient, min, max, step);
                    if let Some(v) = attrs.get("value").and_then(|s| s.parse::<f64>().ok()) {
                        sc.set_value(v);
                    }
                    if let Some(dv) = parse_bool(attrs.get("drawValue")) {
                        sc.set_draw_value(dv);
                    }
                    if let Some(dg) = attrs.get("digits").and_then(|s| s.parse::<i32>().ok()) {
                        sc.set_digits(dg);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    sc.connect_value_changed(move |s| {
                        d.borrow_mut().change(node_id, Value::Float(s.value()));
                        rehydrate(&d, &r, &p);
                    });
                    sc.upcast()
                }
                "SpinButton" => {
                    let min = parse_f64(attrs.get("min"), 0.0);
                    let max = parse_f64(attrs.get("max"), 100.0);
                    let step = parse_f64(attrs.get("step"), 1.0);
                    let sb = gtk4::SpinButton::with_range(min, max, step);
                    if let Some(v) = attrs.get("value").and_then(|s| s.parse::<f64>().ok()) {
                        sb.set_value(v);
                    }
                    if let Some(dg) = attrs.get("digits").and_then(|s| s.parse::<u32>().ok()) {
                        sb.set_digits(dg);
                    }
                    if let Some(num) = parse_bool(attrs.get("numeric")) {
                        sb.set_numeric(num);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    sb.connect_value_changed(move |s| {
                        d.borrow_mut().change(node_id, Value::Float(s.value()));
                        rehydrate(&d, &r, &p);
                    });
                    sb.upcast()
                }

                // --- GTK4 Inputs & Pickers ---
                "Entry" | "Input" | "input" => {
                    let entry = gtk4::Entry::new();
                    if let Some(val) = attrs.get("text").or_else(|| attrs.get("value")) {
                        entry.set_text(val);
                    }
                    if let Some(ph) = attrs.get("placeholderText").or_else(|| attrs.get("placeholder")) {
                        entry.set_placeholder_text(Some(ph));
                    }
                    if let Some(ed) = parse_bool(attrs.get("editable")) {
                        entry.set_editable(ed);
                    }
                    if let Some(vis) = parse_bool(attrs.get("visibility")) {
                        entry.set_visibility(vis);
                    }
                    if let Some(ml) = attrs.get("maxLength").and_then(|v| v.parse::<i32>().ok()) {
                        entry.set_max_length(ml);
                    }
                    if let Some(hf) = parse_bool(attrs.get("hasFrame")) {
                        entry.set_has_frame(hf);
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
                "PasswordEntry" => {
                    let pe = gtk4::PasswordEntry::new();
                    if let Some(val) = attrs.get("text").or_else(|| attrs.get("value")) {
                        pe.set_text(val);
                    }
                    if let Some(ph) = attrs.get("placeholderText").or_else(|| attrs.get("placeholder")) {
                        pe.set_placeholder_text(Some(ph));
                    }
                    if let Some(sp) = parse_bool(attrs.get("showPeekIcon")) {
                        pe.set_show_peek_icon(sp);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    pe.connect_changed(move |e| {
                        d.borrow_mut().input(node_id, e.text().to_string());
                        rehydrate(&d, &r, &p);
                    });
                    pe.upcast()
                }
                "SearchEntry" => {
                    let se = gtk4::SearchEntry::new();
                    if let Some(val) = attrs.get("text").or_else(|| attrs.get("value")) {
                        se.set_text(val);
                    }
                    if let Some(ph) = attrs.get("placeholderText").or_else(|| attrs.get("placeholder")) {
                        se.set_placeholder_text(Some(ph));
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    se.connect_search_changed(move |e| {
                        d.borrow_mut().input(node_id, e.text().to_string());
                        rehydrate(&d, &r, &p);
                    });
                    se.upcast()
                }
                "SearchBar" => {
                    let sb = gtk4::SearchBar::new();
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        sb.set_child(Some(&child));
                    }
                    sb.upcast()
                }
                "TextView" => {
                    let tv = gtk4::TextView::new();
                    let text = text_from_attr_or_children(attrs, "text", children);
                    tv.buffer().set_text(&text);
                    if let Some(ed) = parse_bool(attrs.get("editable")) {
                        tv.set_editable(ed);
                    }
                    tv.upcast()
                }
                "DropDown" => {
                    let items: Vec<String> = attrs
                        .get("items")
                        .or_else(|| attrs.get("model"))
                        .map(|raw| parse_list(raw))
                        .unwrap_or_default();
                    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
                    let dd = gtk4::DropDown::from_strings(&refs);
                    if let Some(sel) = attrs.get("selected").and_then(|v| v.parse::<u32>().ok()) {
                        dd.set_selected(sel);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    dd.connect_selected_notify(move |combo| {
                        d.borrow_mut().change(node_id, Value::Int(combo.selected() as i64));
                        rehydrate(&d, &r, &p);
                    });
                    dd.upcast()
                }
                "Calendar" => {
                    let cal = gtk4::Calendar::new();
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    cal.connect_day_selected(move |c| {
                        let dt = c.date();
                        let iso = format!("{:04}-{:02}-{:02}", dt.year(), dt.month(), dt.day_of_month());
                        d.borrow_mut().change(node_id, Value::String(iso));
                        rehydrate(&d, &r, &p);
                    });
                    cal.upcast()
                }
                "ColorDialogButton" => {
                    gtk4::ColorDialogButton::new(Some(gtk4::ColorDialog::new())).upcast()
                }
                "FontDialogButton" => {
                    gtk4::FontDialogButton::new(Some(gtk4::FontDialog::new())).upcast()
                }

                // --- GTK4 Lists & Views ---
                "ListBox" => {
                    let lb = gtk4::ListBox::new();
                    for c in children {
                        lb.append(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                    }
                    lb.upcast()
                }
                "ListView" | "ColumnView" | "GridView" => {
                    let lb = gtk4::ListBox::new();
                    for c in children {
                        lb.append(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                    }
                    lb.upcast()
                }

                // --- GTK4 Bars, Popovers, Drawing, Windows & Dialogs ---
                "HeaderBar" => {
                    let hb = gtk4::HeaderBar::new();
                    if let Some(st) = parse_bool(attrs.get("showTitleButtons")) {
                        hb.set_show_title_buttons(st);
                    }
                    for c in children {
                        hb.pack_start(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                    }
                    hb.upcast()
                }
                "ActionBar" => {
                    let ab = gtk4::ActionBar::new();
                    if let Some(rv) = parse_bool(attrs.get("revealed")) {
                        ab.set_revealed(rv);
                    }
                    for c in children {
                        ab.pack_start(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                    }
                    ab.upcast()
                }
                "Popover" => {
                    let pop = gtk4::Popover::new();
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        pop.set_child(Some(&child));
                    }
                    pop.upcast()
                }
                "PopoverMenu" => gtk4::PopoverMenu::from_model(gtk4::gio::MenuModel::NONE).upcast(),
                "PopoverMenuBar" => gtk4::PopoverMenuBar::from_model(gtk4::gio::MenuModel::NONE).upcast(),
                "InfoBar" => {
                    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    append_children(&bar, children, &driver, &root, &provider);
                    bar.upcast()
                }
                "DrawingArea" => gtk4::DrawingArea::new().upcast(),
                "GLArea" => gtk4::GLArea::new().upcast(),
                "Window" | "Dialog" | "AlertDialog" | "FileDialog" => {
                    let bx = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    if let Some(title) = attrs.get("title").or_else(|| attrs.get("heading")).filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(title)));
                    }
                    if let Some(body) = attrs.get("body").or_else(|| attrs.get("message")).filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(body)));
                    }
                    append_children(&bx, children, &driver, &root, &provider);
                    bx.upcast()
                }

                // --- Adwaita Pack Containers & Navigation ---
                "ApplicationWindow" | "ToolbarView" | "NavigationView" | "NavigationPage"
                | "Clamp" | "PreferencesPage" | "PreferencesGroup" | "Bin" | "BreakpointBin"
                | "BottomSheet" | "Flap" | "Leaflet" | "Squeezer" | "PreferencesDialog"
                | "AboutDialog" => {
                    let bx = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    if let Some(title) = attrs.get("title").filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(title)));
                    }
                    if let Some(desc) = attrs.get("description").filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(desc)));
                    }
                    append_children(&bx, children, &driver, &root, &provider);
                    bx.upcast()
                }
                "ClampScrollable" => {
                    let sw = gtk4::ScrolledWindow::new();
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        sw.set_child(Some(&child));
                    }
                    sw.upcast()
                }
                "NavigationSplitView" | "OverlaySplitView" => {
                    let paned = gtk4::Paned::new(gtk4::Orientation::Horizontal);
                    if let Some(c0) = children.first() {
                        paned.set_start_child(Some(&build_widget(c0, driver.clone(), root.clone(), provider.clone())));
                    }
                    if let Some(c1) = children.get(1) {
                        paned.set_end_child(Some(&build_widget(c1, driver.clone(), root.clone(), provider.clone())));
                    }
                    paned.upcast()
                }
                "WindowTitle" => {
                    let bx = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    if let Some(title) = attrs.get("title").filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(title)));
                    }
                    if let Some(sub) = attrs.get("subtitle").filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(sub)));
                    }
                    bx.upcast()
                }
                "ViewStack" => {
                    let stack = gtk4::Stack::new();
                    for (idx, c) in children.iter().enumerate() {
                        let w = build_widget(c, driver.clone(), root.clone(), provider.clone());
                        let name = child_attr(c, "name")
                            .map(str::to_string)
                            .unwrap_or_else(|| idx.to_string());
                        stack.add_named(&w, Some(&name));
                    }
                    if let Some(vis) = attrs.get("visibleChildName").filter(|s| !s.is_empty()) {
                        stack.set_visible_child_name(vis);
                    }
                    stack.upcast()
                }
                "ViewSwitcher" | "ViewSwitcherBar" | "TabBar" | "CarouselIndicatorDots"
                | "CarouselIndicatorLines" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    append_children(&row, children, &driver, &root, &provider);
                    row.upcast()
                }
                "TabView" | "TabOverview" | "Carousel" => {
                    let bx = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    append_children(&bx, children, &driver, &root, &provider);
                    bx.upcast()
                }
                "ToastOverlay" => {
                    let ov = gtk4::Overlay::new();
                    if let Some((first, rest)) = children.split_first() {
                        ov.set_child(Some(&build_widget(first, driver.clone(), root.clone(), provider.clone())));
                        for c in rest {
                            ov.add_overlay(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
                        }
                    }
                    ov.upcast()
                }
                "Banner" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    if let Some(title) = attrs.get("title").filter(|s| !s.is_empty()) {
                        row.append(&gtk4::Label::new(Some(title)));
                    }
                    if let Some(btn_lbl) = attrs.get("buttonLabel").filter(|s| !s.is_empty()) {
                        let btn = gtk4::Button::with_label(btn_lbl);
                        let d = driver.clone();
                        let r = root.clone();
                        let p = provider.clone();
                        btn.connect_clicked(move |_| {
                            d.borrow_mut().click(node_id);
                            rehydrate(&d, &r, &p);
                        });
                        row.append(&btn);
                    }
                    append_children(&row, children, &driver, &root, &provider);
                    row.upcast()
                }
                "StatusPage" => {
                    let bx = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    if let Some(icon) = attrs.get("iconName").filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Image::from_icon_name(icon));
                    }
                    if let Some(title) = attrs.get("title").filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(title)));
                    }
                    if let Some(desc) = attrs.get("description").filter(|s| !s.is_empty()) {
                        bx.append(&gtk4::Label::new(Some(desc)));
                    }
                    append_children(&bx, children, &driver, &root, &provider);
                    bx.upcast()
                }
                "ActionRow" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    let titles = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    if let Some(t) = attrs.get("title").filter(|s| !s.is_empty()) {
                        titles.append(&gtk4::Label::new(Some(t)));
                    }
                    if let Some(sub) = attrs.get("subtitle").filter(|s| !s.is_empty()) {
                        titles.append(&gtk4::Label::new(Some(sub)));
                    }
                    row.append(&titles);
                    append_children(&row, children, &driver, &root, &provider);
                    row.upcast()
                }
                "ExpanderRow" => {
                    let exp = gtk4::Expander::new(attrs.get("title").map(String::as_str));
                    if let Some(e) = parse_bool(attrs.get("expanded")) {
                        exp.set_expanded(e);
                    }
                    if let Some(child) = single_or_box(children, &driver, &root, &provider) {
                        exp.set_child(Some(&child));
                    }
                    exp.upcast()
                }
                "EntryRow" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    if let Some(t) = attrs.get("title").filter(|s| !s.is_empty()) {
                        row.append(&gtk4::Label::new(Some(t)));
                    }
                    let entry = gtk4::Entry::new();
                    if let Some(val) = attrs.get("text") {
                        entry.set_text(val);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    entry.connect_changed(move |e| {
                        d.borrow_mut().input(node_id, e.text().to_string());
                        rehydrate(&d, &r, &p);
                    });
                    row.append(&entry);
                    row.upcast()
                }
                "PasswordEntryRow" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    if let Some(t) = attrs.get("title").filter(|s| !s.is_empty()) {
                        row.append(&gtk4::Label::new(Some(t)));
                    }
                    let pe = gtk4::PasswordEntry::new();
                    if let Some(val) = attrs.get("text") {
                        pe.set_text(val);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    pe.connect_changed(move |e| {
                        d.borrow_mut().input(node_id, e.text().to_string());
                        rehydrate(&d, &r, &p);
                    });
                    row.append(&pe);
                    row.upcast()
                }
                "ComboRow" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    if let Some(t) = attrs.get("title").filter(|s| !s.is_empty()) {
                        row.append(&gtk4::Label::new(Some(t)));
                    }
                    let items = attrs.get("items").map(|raw| parse_list(raw)).unwrap_or_default();
                    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
                    let dd = gtk4::DropDown::from_strings(&refs);
                    if let Some(sel) = attrs.get("selected").and_then(|v| v.parse::<u32>().ok()) {
                        dd.set_selected(sel);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    dd.connect_selected_notify(move |combo| {
                        d.borrow_mut().change(node_id, Value::Int(combo.selected() as i64));
                        rehydrate(&d, &r, &p);
                    });
                    row.append(&dd);
                    row.upcast()
                }
                "SwitchRow" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    if let Some(t) = attrs.get("title").filter(|s| !s.is_empty()) {
                        row.append(&gtk4::Label::new(Some(t)));
                    }
                    let sw = gtk4::Switch::new();
                    if let Some(a) = parse_bool(attrs.get("active")) {
                        sw.set_active(a);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    sw.connect_state_set(move |_, active| {
                        d.borrow_mut().change(node_id, Value::Bool(active));
                        rehydrate(&d, &r, &p);
                        gtk4::glib::Propagation::Proceed
                    });
                    row.append(&sw);
                    row.upcast()
                }
                "SpinRow" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    if let Some(t) = attrs.get("title").filter(|s| !s.is_empty()) {
                        row.append(&gtk4::Label::new(Some(t)));
                    }
                    let min = parse_f64(attrs.get("min"), 0.0);
                    let max = parse_f64(attrs.get("max"), 100.0);
                    let step = parse_f64(attrs.get("step"), 1.0);
                    let sb = gtk4::SpinButton::with_range(min, max, step);
                    if let Some(v) = attrs.get("value").and_then(|s| s.parse::<f64>().ok()) {
                        sb.set_value(v);
                    }
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    sb.connect_value_changed(move |s| {
                        d.borrow_mut().change(node_id, Value::Float(s.value()));
                        rehydrate(&d, &r, &p);
                    });
                    row.append(&sb);
                    row.upcast()
                }
                "ButtonRow" => {
                    let label = text_from_attr_or_children(attrs, "title", children);
                    let btn = gtk4::Button::with_label(&label);
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    btn.connect_clicked(move |_| {
                        d.borrow_mut().click(node_id);
                        rehydrate(&d, &r, &p);
                    });
                    btn.upcast()
                }
                "SplitButton" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    let label = text_from_attr_or_children(attrs, "label", children);
                    let btn = gtk4::Button::with_label(&label);
                    let d = driver.clone();
                    let r = root.clone();
                    let p = provider.clone();
                    btn.connect_clicked(move |_| {
                        d.borrow_mut().click(node_id);
                        rehydrate(&d, &r, &p);
                    });
                    row.append(&btn);
                    row.append(&gtk4::MenuButton::new());
                    row.upcast()
                }
                "Avatar" => {
                    if let Some(icon) = attrs.get("iconName").filter(|s| !s.is_empty()) {
                        gtk4::Image::from_icon_name(icon).upcast()
                    } else {
                        let txt = attrs.get("text").map(String::as_str).unwrap_or("");
                        gtk4::Label::new(Some(txt)).upcast()
                    }
                }

                // --- Standard Portable Fallback Tags ---
                "Heading" | "h1" | "h2" | "h3" => {
                    gtk4::Label::new(Some(&inline_text(children))).upcast()
                }
                "Text" | "p" | "Span" | "span" | "Code" | "code" => {
                    gtk4::Label::new(Some(&inline_text(children))).upcast()
                }
                "Spacer" => {
                    let sp = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    sp.set_hexpand(true);
                    sp.set_vexpand(true);
                    sp.upcast()
                }
                "Row" => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    append_children(&row, children, &driver, &root, &provider);
                    row.upcast()
                }
                _ => {
                    let col = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    append_children(&col, children, &driver, &root, &provider);
                    col.upcast()
                }
            };

            if let Some(sid) = style_id {
                widget.add_css_class(sid);
            }
            for extra in extra_style_ids {
                widget.add_css_class(extra);
            }
            if let Some(tip) = attrs.get("tooltipText").or_else(|| attrs.get("tooltip")) {
                if !tip.is_empty() {
                    widget.set_tooltip_text(Some(tip));
                }
            }
            if let Some(vis) = parse_bool(attrs.get("visible")) {
                widget.set_visible(vis);
            }
            if let Some(sens) = parse_bool(attrs.get("sensitive")) {
                widget.set_sensitive(sens);
            }
            if let Some(hexp) = parse_bool(attrs.get("hexpand")) {
                widget.set_hexpand(hexp);
            }
            if let Some(vexp) = parse_bool(attrs.get("vexpand")) {
                widget.set_vexpand(vexp);
            }
            widget
        }
    }
}

fn append_children(
    container: &gtk4::Box,
    children: &[RenderedNode],
    driver: &Rc<RefCell<Gtk4Driver>>,
    root: &gtk4::Box,
    provider: &gtk4::CssProvider,
) {
    for c in children {
        container.append(&build_widget(c, driver.clone(), root.clone(), provider.clone()));
    }
}

fn single_or_box(
    children: &[RenderedNode],
    driver: &Rc<RefCell<Gtk4Driver>>,
    root: &gtk4::Box,
    provider: &gtk4::CssProvider,
) -> Option<gtk4::Widget> {
    match children {
        [] => None,
        [only] => Some(build_widget(only, driver.clone(), root.clone(), provider.clone())),
        many => {
            let bx = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            append_children(&bx, many, driver, root, provider);
            Some(bx.upcast())
        }
    }
}

fn parse_orientation(val: Option<&String>, default: gtk4::Orientation) -> gtk4::Orientation {
    match val.map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("horizontal") => gtk4::Orientation::Horizontal,
        Some("vertical") => gtk4::Orientation::Vertical,
        _ => default,
    }
}

fn parse_bool(val: Option<&String>) -> Option<bool> {
    match val?.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn parse_i32(val: Option<&String>, default: i32) -> i32 {
    val.and_then(|s| s.parse::<i32>().ok()).unwrap_or(default)
}

fn parse_f32(val: Option<&String>, default: f32) -> f32 {
    val.and_then(|s| s.parse::<f32>().ok()).unwrap_or(default)
}

fn parse_f64(val: Option<&String>, default: f64) -> f64 {
    val.and_then(|s| s.parse::<f64>().ok()).unwrap_or(default)
}

fn parse_list(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    inner
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn child_attr<'a>(node: &'a RenderedNode, key: &str) -> Option<&'a str> {
    match node {
        RenderedNode::Element { attrs, .. } => attrs.get(key).map(String::as_str),
        _ => None,
    }
}

fn text_from_attr_or_children(
    attrs: &BTreeMap<String, String>,
    key: &str,
    children: &[RenderedNode],
) -> String {
    attrs
        .get(key)
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| inline_text(children))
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
