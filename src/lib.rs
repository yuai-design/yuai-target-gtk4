use std::collections::BTreeMap;
use yuai::ir::StyleValue;
pub use yuai_source_rust::{
    Bundle, InputEvent, OutputBatch, RenderedNode, Route, SourceBinding, StreamDeliveryOp, Target,
    Value, YuaiHost,
};

#[cfg(feature = "gtk4")]
pub mod gtk4_render;

pub const PORT_MANIFEST_JSON: &str = include_str!("../gtk4.port.json");

/// Build the default GTK4 / Libadwaita Linux desktop Target descriptor.
pub fn default_target(scheme: impl Into<String>, width: u32) -> Target {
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
            "adwaita".into(),
        ],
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
                "hover" => ":hover",
                "active" | "pressed" => ":active",
                "focus" => ":focus",
                "disabled" => ":disabled",
                other => other,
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
            "background" => "background-color",
            "padding" | "margin" | "border" | "border-radius" | "color" | "font-family"
            | "font-weight" | "font-size" | "opacity" | "min-width" | "min-height"
            | "box-shadow" => k.as_str(),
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
        assert!(driver.gtk_css.contains("background-color: #1e1e1e;"), "{}", driver.gtk_css);
        assert!(driver.gtk_css.contains("border-radius: 8px;"), "{}", driver.gtk_css);
        assert!(driver.gtk_css.contains(":hover"), "{}", driver.gtk_css);
        assert!(driver.gtk_css.contains("1px solid #3584e4"), "{}", driver.gtk_css);

        driver.set_scheme("light", 1200);
        assert!(driver.gtk_css.contains("background-color: #fafafa;"), "{}", driver.gtk_css);
    }
}
