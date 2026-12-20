//! HTML/CSS/JS is an initial output backend, not the Alpha language itself.
use crate::ir::*;
fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}
fn style(p: &Properties) -> String {
    let mut rules = Vec::new();
    if let Some(c) = p.background {
        rules.push(format!("background-color:{c}"));
    }
    if let Some(c) = p.color {
        rules.push(format!("color:{c}"));
    }
    if let Some(a) = p.align {
        rules.push(format!(
            "text-align:{}",
            match a {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            }
        ));
    }
    if let Some(s) = p.size {
        rules.push(format!(
            "font-size:{}",
            match s {
                Size::Small => "0.875rem",
                Size::Medium => "1rem",
                Size::Large => "1.6rem",
            }
        ));
    }
    if let Some(h) = p.height {
        rules.push(format!("height:{h}px"));
    }
    if let Some(w) = p.width {
        rules.push(format!("width:{w}px;max-width:100%"));
    }
    if p.fixed {
        rules.push(format!(
            "position:fixed;left:0;right:0;{}:0;z-index:10",
            match p.position {
                Some(Position::Bottom) => "bottom",
                _ => "top",
            }
        ));
    }
    if rules.is_empty() {
        String::new()
    } else {
        format!(" style=\"{}\"", rules.join(";"))
    }
}
fn render_children(program: &Program, children: &[usize], out: &mut String) {
    let mut ids = children.to_vec();
    ids.sort_by_key(|&idx| match program.components[idx].properties.position {
        Some(Position::Top) => -1,
        None => 0,
        Some(Position::Bottom) => 1,
    });
    for idx in ids {
        render_component(program, idx, out);
    }
}
fn render_component(program: &Program, id: usize, out: &mut String) {
    let n = &program.components[id];
    let p = &n.properties;
    let style = style(p);
    let text = escape(p.text.as_deref().unwrap_or(""));
    if n.kind == Kind::Button {
        if let Some(page) = &p.open {
            out.push_str(&format!(
                "<a class=\"alpha-button\"{style} href=\"#page-{}\">{text}</a>\n",
                escape(page)
            ));
        } else {
            out.push_str(&format!(
                "<button class=\"alpha-button\" type=\"button\"{style}>{text}</button>\n"
            ));
        }
        return;
    }
    let tag = match n.kind {
        Kind::Header => "header",
        Kind::Footer => "footer",
        Kind::Section => "section",
        Kind::Text => "p",
        Kind::Button => unreachable!(),
    };
    out.push_str(&format!("<{tag}{style}>{text}"));
    render_children(program, &n.children, out);
    out.push_str(&format!("</{tag}>\n"));
}
pub fn render_html(program: &Program) -> String {
    let mut out=format!("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{}</title>\n",escape(&program.name));
    out.push_str("<style>*{box-sizing:border-box}body{margin:0;background:white;color:#111;font:16px/1.5 system-ui,sans-serif}main{min-height:100vh;display:flex;flex-direction:column}main[hidden]{display:none}header,section,footer{padding:16px}footer{margin-top:auto}p{margin:0;padding:12px 16px}.alpha-button{display:inline-block;align-self:flex-start;margin:12px 16px;padding:12px 20px;color:inherit;background:#ddd;border:0;border-radius:6px;font:inherit;text-decoration:none;cursor:pointer}section .alpha-button,header .alpha-button{margin:8px 0}header p,section p,footer p{padding:4px 0}</style></head><body>\n");
    for (index, p) in program.pages.iter().enumerate() {
        out.push_str(&format!(
            "<main id=\"page-{}\" class=\"alpha-page\"{}{}>\n",
            escape(&p.id),
            style(&p.properties),
            if index > 0 { " hidden" } else { "" }
        ));
        render_children(program, &p.children, &mut out);
        out.push_str("</main>\n");
    }
    out.push_str("<script>(()=>{const pages=[...document.querySelectorAll('.alpha-page')];function show(hash=location.hash){const active=pages.find(p=>'#'+p.id===hash)||pages[0];for(const p of pages)p.hidden=p!==active;}window.addEventListener('hashchange',()=>show());if(window.parent!==window)document.addEventListener('click',e=>{const a=e.target.closest('a.alpha-button');if(a){e.preventDefault();show(a.getAttribute('href'));}});show();})();</script>\n</body></html>\n");
    out
}
