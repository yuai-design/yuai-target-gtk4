use std::collections::BTreeMap;
use yuai::ir::StyleValue;
pub use yuai_source_rust::{
    Bundle, InputEvent, OutputBatch, RenderedNode, Route, SourceBinding, StreamDeliveryOp, Target,
    Value, YuaiHost,
};

#[cfg(feature = "gtk4")]
pub mod gtk4_render;

pub mod bridge;

pub const PORT_MANIFEST_JSON: &str = include_str!("../gtk4.port.json");
pub const ADWAITA_PACK_MANIFEST_JSON: &str = include_str!("../adwaita.pack.json");

/// Build the default GTK4 Linux desktop Target descriptor.
pub fn default_target(scheme: impl Into<String>, width: u32) -> Target {
    #[cfg(feature = "gtk4")]
    let detected_version = Some(format!(
        "{}.{}.{}",
        gtk4::major_version(),
        gtk4::minor_version(),
        gtk4::micro_version()
    ));
    #[cfg(not(feature = "gtk4"))]
    let detected_version = Some("4.10".into());
    Target {
        port: "gtk4".into(),
        form: "desktop".into(),
        scheme: scheme.into(),
        width,
        capabilities: vec![
            "hover".into(),
            "pointer".into(),
            "rich_layout".into(),
            "native_tooltips".into(),
            "keybindings".into(),
            "csd".into(),
            "gtk_css".into(),
        ],
        packs: Vec::new(),
        version: detected_version,
        pack_versions: BTreeMap::new(),
    }
}

/// Generate a GTK4 `CssProvider`-compatible stylesheet from the VM's active theme tokens,
/// shared styles, component styles, and `:hover` / `:focus` / `:active` state rules.
pub fn generate_gtk_css(host: &YuaiHost) -> String {
    let target = &host.vm.target;
    let named = &host.vm.bundle.targets;

    let mut theme = BTreeMap::new();
    for th in &host.vm.bundle.themes {
        for (k, v) in &th.tokens {
            theme.insert(k.clone(), v.clone());
        }
        for rule in &th.rules {
            if target.matches(&rule.predicate, named) {
                for (k, v) in &rule.tokens {
                    theme.insert(k.clone(), v.clone());
                }
            }
        }
    }

    let mut css = String::new();
    let all_styles = host
        .vm
        .bundle
        .styles
        .iter()
        .chain(host.vm.bundle.components.iter().flat_map(|c| c.styles.iter()));

    for sdef in all_styles {
        let mut props = BTreeMap::new();
        for p in &sdef.props {
            if let StyleValue::Static(v) = &p.value {
                props.insert(p.name.clone(), expand_tokens(v, &theme));
            }
        }
        for rule in &sdef.rules {
            if target.matches(&rule.predicate, named) {
                for p in &rule.props {
                    if let StyleValue::Static(v) = &p.value {
                        props.insert(p.name.clone(), expand_tokens(v, &theme));
                    }
                }
            }
        }
        write_gtk_rule(&mut css, &format!(".{}", sdef.class_name), &props);

        for sr in &sdef.state_rules {
            let mut sprops = BTreeMap::new();
            for p in &sr.props {
                if let StyleValue::Static(v) = &p.value {
                    sprops.insert(p.name.clone(), expand_tokens(v, &theme));
                }
            }
            let pseudo = match sr.state.as_str() {
                "hover" => ":hover".to_string(),
                "active" | "pressed" => ":active".to_string(),
                "focus" => ":focus".to_string(),
                "focus-visible" => ":focus-visible".to_string(),
                "focus-within" => ":focus-within".to_string(),
                "disabled" => ":disabled".to_string(),
                "checked" => ":checked".to_string(),
                "selected" => ":selected".to_string(),
                "backdrop" => ":backdrop".to_string(),
                other if other.starts_with(':') => other.to_string(),
                other => format!(":{}", other),
            };
            write_gtk_rule(&mut css, &format!(".{}{}", sdef.class_name, pseudo), &sprops);
        }
    }

    css
}

fn write_gtk_rule(out: &mut String, selector: &str, props: &BTreeMap<String, String>) {
    let mut decls = Vec::new();
    for (k, v) in props {
        let gtk_prop = match k.as_str() {
            "corner-radius" => "border-radius",
            "gap" => "border-spacing",
            // Box model (native GTK4 CSS)
            "padding" | "padding-top" | "padding-right" | "padding-bottom" | "padding-left"
            | "margin" | "margin-top" | "margin-right" | "margin-bottom" | "margin-left"
            | "border" | "border-width" | "border-style" | "border-color"
            | "border-top" | "border-right" | "border-bottom" | "border-left"
            | "border-top-width" | "border-right-width" | "border-bottom-width" | "border-left-width"
            | "border-top-style" | "border-right-style" | "border-bottom-style" | "border-left-style"
            | "border-top-color" | "border-right-color" | "border-bottom-color" | "border-left-color"
            | "border-radius"
            | "border-top-left-radius" | "border-top-right-radius"
            | "border-bottom-right-radius" | "border-bottom-left-radius"
            | "border-image" | "border-image-source" | "border-image-repeat"
            | "border-image-slice" | "border-image-width"
            | "border-spacing"
            | "outline" | "outline-color" | "outline-width" | "outline-style" | "outline-offset"
            | "min-width" | "min-height"
            // Typography (native GTK4 CSS)
            | "color" | "caret-color"
            | "font" | "font-family" | "font-size" | "font-weight" | "font-style"
            | "font-variant" | "font-stretch" | "font-kerning"
            | "font-feature-settings" | "font-variation-settings"
            | "font-variant-ligatures" | "font-variant-position" | "font-variant-caps"
            | "font-variant-numeric" | "font-variant-alternates" | "font-variant-east-asian"
            | "letter-spacing" | "line-height"
            | "text-decoration" | "text-decoration-line" | "text-decoration-color" | "text-decoration-style"
            | "text-shadow" | "text-transform"
            // Backgrounds, filters, transforms, motion (native GTK4 CSS)
            | "background" | "background-color" | "background-image"
            | "background-size" | "background-position" | "background-repeat"
            | "background-clip" | "background-origin"
            | "opacity" | "box-shadow"
            | "filter" | "transform" | "transform-origin"
            | "transition" | "transition-property" | "transition-duration"
            | "transition-timing-function" | "transition-delay"
            | "animation" | "animation-name" | "animation-duration"
            | "animation-timing-function" | "animation-iteration-count"
            | "animation-direction" | "animation-play-state"
            | "animation-delay" | "animation-fill-mode" => k.as_str(),
            // Widget-level properties (display, flex-*, overflow, cursor, width/height, text-align, etc.)
            // are intentionally excluded from GtkCssProvider to avoid GTK CSS parse warnings.
            _ => continue,
        };
        decls.push(format!("  {}: {};", gtk_prop, v));
    }
    if !decls.is_empty() {
        out.push_str(selector);
        out.push_str(" {\n");
        for d in decls {
            out.push_str(&d);
            out.push('\n');
        }
        out.push_str("}\n");
    }
}

/// Core GTK4 target driver coordinating a `YuaiHost`, generated GTK CSS, and events/shortcuts.
pub struct Gtk4Driver {
    pub host: YuaiHost,
    pub gtk_css: String,
}

impl Gtk4Driver {
    pub fn new(host: YuaiHost) -> Self {
        let gtk_css = generate_gtk_css(&host);
        Self { host, gtk_css }
    }

    pub fn sync_css(&mut self) {
        self.gtk_css = generate_gtk_css(&self.host);
    }

    pub fn set_scheme(&mut self, scheme: impl Into<String>, width: u32) -> OutputBatch {
        let batch = self.host.set_target(default_target(scheme, width));
        self.sync_css();
        batch
    }

    pub fn click(&mut self, node_id: u32) -> OutputBatch {
        self.host.send_user_event(node_id, "click", Value::Null)
    }

    pub fn input(&mut self, node_id: u32, text: impl Into<String>) -> OutputBatch {
        self.host
            .send_user_event(node_id, "input", Value::String(text.into()))
    }

    pub fn change(&mut self, node_id: u32, value: Value) -> OutputBatch {
        self.host.send_user_event(node_id, "change", value)
    }

    pub fn trigger_shortcut(&mut self, spec: &str) -> Option<OutputBatch> {
        let id = self
            .host
            .vm
            .active_listeners
            .iter()
            .find(|(_, l)| l.kind == "shortcut" && l.spec.as_deref() == Some(spec))
            .map(|(id, _)| id.clone())?;
        Some(self.host.send_host_event(id, Value::Null))
    }
}

fn expand_tokens(raw: &str, theme: &BTreeMap<String, String>) -> String {
    if !raw.contains('$') || theme.is_empty() {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$'
            && i + 1 < chars.len()
            && (chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '_')
        {
            let start = i + 1;
            let mut end = start;
            while end < chars.len()
                && (chars[end].is_ascii_alphanumeric() || chars[end] == '_' || chars[end] == '-')
            {
                end += 1;
            }
            let name: String = chars[start..end].iter().collect();
            if let Some(val) = theme.get(&name) {
                out.push_str(val);
            } else {
                out.push('$');
                out.push_str(&name);
            }
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtk4_manifest_parses_and_generates_theme_aware_gtk_css() {
        let port = yuai::ports::port_def_from_json(PORT_MANIFEST_JSON)
            .expect("gtk4.port.json parses cleanly");
        assert_eq!(port.name, "gtk4");
        assert!(port.widgets.contains("HeaderBar"));

        let src = r##"
use generic.*

theme {
  bg: "#fafafa"
  accent: "#3584e4"
  when target {
    scheme(dark) => { bg: "#1e1e1e" }
  }
}

component Main {
  signal count : Int = 0
  style card {
    padding: 12px;
    background: $bg;
    corner-radius: 8px;
    when state {
      hover => { border: 1px solid $accent; }
    }
  }
  fun render {
    <Column::card>
      <Text>"GTK:#{count}"</Text>
      <Button onClick={count = count + 1}>"Add"</Button>
    </Column>
  }
}
"##;
        let bundle = yuai::compiler::compile(src).expect("compile");
        let host = YuaiHost::new(
            bundle,
            Route::default(),
            default_target("dark", 1200),
            BTreeMap::new(),
        );
        let mut driver = Gtk4Driver::new(host);
        assert!(driver.gtk_css.contains("background: #1e1e1e;"), "{}", driver.gtk_css);
        assert!(driver.gtk_css.contains("border-radius: 8px;"), "{}", driver.gtk_css);
        assert!(driver.gtk_css.contains(":hover"), "{}", driver.gtk_css);
        assert!(driver.gtk_css.contains("1px solid #3584e4"), "{}", driver.gtk_css);

        driver.set_scheme("light", 1200);
        assert!(driver.gtk_css.contains("background: #fafafa;"), "{}", driver.gtk_css);
    }

    #[test]
    fn gtk4_port_and_adwaita_pack_manifests_separate_cleanly_and_compose() {
        let gtk4_loaded = yuai::ports::load_manifest_from_json(PORT_MANIFEST_JSON)
            .expect("gtk4.port.json loads cleanly");
        assert_eq!(gtk4_loaded.ports.len(), 1);
        let gtk4 = &gtk4_loaded.ports[0];
        assert_eq!(gtk4.name, "gtk4");
        assert!(!gtk4.is_pack());
        assert_eq!(gtk4.components.len(), 60);
        assert!(gtk4.widgets.contains("Box"));
        assert!(gtk4.widgets.contains("HeaderBar"));
        assert!(gtk4.widgets.contains("Window"));
        assert!(!gtk4.widgets.contains("ToolbarView"));
        assert!(!gtk4.widgets.contains("NavigationSplitView"));

        let generic_bundle = gtk4_loaded.bundle.expect("gtk4.port.json embeds module generic bundle");
        let generic_names: Vec<&str> = generic_bundle.components.iter().map(|c| c.name.as_str()).collect();
        for expected in [
            "generic::Box",
            "generic::Column",
            "generic::Row",
            "generic::Text",
            "generic::Heading",
            "generic::Button",
            "generic::Image",
            "generic::ScrollView",
            "generic::Dialog",
        ] {
            assert!(generic_names.contains(&expected), "missing {}", expected);
        }

        let adw = yuai::ports::port_def_from_json(ADWAITA_PACK_MANIFEST_JSON)
            .expect("adwaita.pack.json parses cleanly");
        assert_eq!(adw.name, "adwaita");
        assert!(adw.is_pack());
        assert!(adw.is_compatible_with("gtk4"));
        assert!(!adw.is_compatible_with("web"));
        assert_eq!(adw.components.len(), 44);
        assert!(adw.widgets.contains("ToolbarView"));
        assert!(adw.widgets.contains("NavigationSplitView"));
        assert!(adw.widgets.contains("ActionRow"));

        let mut caps = yuai::ports::PortCapabilities::from_port_def(gtk4);
        caps.attach_pack(&adw).expect("attach adwaita onto gtk4");
        assert!(caps.provides_pack("adwaita"));
        assert!(caps.provides_widget("gtk4::Box"));
        assert!(caps.provides_widget("adwaita::ToolbarView"));
        assert!(caps.provides_widget("adwaita::HeaderBar"));
    }
}
