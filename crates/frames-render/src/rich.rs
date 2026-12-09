//! Drawing text with styles inside it: paragraphs of runs, with lists.

use crate::stage::css_safe;
use frames_core::{markers, Align, Paragraph, RunStyle, TextStyle, Theme};
use leptos::prelude::*;

pub(crate) fn align_word(align: Align) -> &'static str {
    match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    }
}

/// What a run changes of the box's own look.
fn run_css(style: &RunStyle, theme: &Theme, scale: f64) -> String {
    let mut css = String::new();
    if let Some(px) = style.size {
        if (scale - 1.0).abs() < f64::EPSILON {
            css.push_str(&format!("font-size:{px}px;"));
        } else {
            css.push_str(&format!("font-size:{:.2}px;", f64::from(px) * scale));
        }
    }
    if let Some(bold) = style.bold {
        css.push_str(if bold {
            "font-weight:700;"
        } else {
            "font-weight:400;"
        });
    }
    if let Some(italic) = style.italic {
        css.push_str(if italic {
            "font-style:italic;"
        } else {
            "font-style:normal;"
        });
    }
    if let Some(underline) = style.underline {
        css.push_str(if underline {
            "text-decoration:underline;"
        } else {
            "text-decoration:none;"
        });
    }
    if let Some(colour) = style.ink.and_then(|i| theme.ink(i)) {
        css.push_str(&format!("color:{};", css_safe(colour)));
    }
    css
}

/// The words of one paragraph, each run in its own style, without a block around them.
pub(crate) fn runs_view(p: &Paragraph, theme: &Theme) -> AnyView {
    p.runs
        .iter()
        .map(|r| {
            let run = run_css(&r.style, theme, 1.0);
            let words = r.text.clone();
            if run.is_empty() {
                words.into_any()
            } else {
                view! { <span style=run>{words}</span> }.into_any()
            }
        })
        .collect_view()
        .into_any()
}

/// The paragraphs of a text box, with a mark in front of the ones in a list. `style` is the box's.
pub(crate) fn paragraphs_view(
    paragraphs: &[Paragraph],
    style: &TextStyle,
    theme: &Theme,
) -> AnyView {
    let marks = markers(paragraphs, style);
    paragraphs
        .iter()
        .zip(marks)
        .map(|(p, mark)| {
            let align = p.align.or(style.align).map(align_word);
            let mut css = align.map_or_else(String::new, |a| format!("text-align:{a};"));
            let runs = runs_view(p, theme);
            // An empty paragraph still takes its line.
            let empty = p.runs.is_empty().then_some("\u{200B}");
            if mark.is_empty() {
                view! { <div class="rt-p" style=css>{runs}{empty}</div> }.into_any()
            } else {
                css.push_str(&format!("padding-left:{}em;", f64::from(p.level) * 1.6));
                view! {
                    <div class="rt-p rt-item" style=css>
                        <span class="rt-mark">{mark}</span>
                        <span class="rt-text">{runs}{empty}</span>
                    </div>
                }
                .into_any()
            }
        })
        .collect_view()
        .into_any()
}

/// The same paragraphs as markup, for the typing surface: the marks cannot be edited, and sizes in
/// frame pixels are multiplied by `scale` (the surface is not inside the scaled slide).
pub fn paragraphs_html(
    paragraphs: &[Paragraph],
    style: &TextStyle,
    theme: &Theme,
    scale: f64,
) -> String {
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let marks = markers(paragraphs, style);
    let mut out = String::new();
    for (p, mark) in paragraphs.iter().zip(marks) {
        let align = p.align.or(style.align).map(align_word);
        let mut css = align.map_or_else(String::new, |a| format!("text-align:{a};"));
        let mut runs = String::new();
        for r in &p.runs {
            let run = run_css(&r.style, theme, scale);
            if run.is_empty() {
                runs.push_str(&escape(&r.text));
            } else {
                runs.push_str(&format!("<span style=\"{run}\">{}</span>", escape(&r.text)));
            }
        }
        if p.runs.is_empty() {
            runs.push('\u{200B}');
        }
        if mark.is_empty() {
            out.push_str(&format!("<div class=\"rt-p\" style=\"{css}\">{runs}</div>"));
        } else {
            css.push_str(&format!("padding-left:{}em;", f64::from(p.level) * 1.6));
            out.push_str(&format!(
                "<div class=\"rt-p rt-item\" style=\"{css}\"><span class=\"rt-mark\" contenteditable=\"false\">{mark}</span><span class=\"rt-text\">{runs}</span></div>"
            ));
        }
    }
    out
}

pub(crate) const CSS: &str = r#"
.rt-p{white-space:pre-wrap;min-height:1.35em}
.rt-item{display:flex;gap:.5em}
.rt-mark{flex:none;min-width:1.4em;text-align:right;white-space:pre}
.rt-text{flex:1;min-width:0;white-space:pre-wrap;text-align:inherit}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::{button_style_for_test, words_style_for_test};
    use frames_core::{
        paragraphs_of, ButtonLook, Ink, ListStyle, Run, RunStyle, TextRole, TextSize, TextStyle,
    };
    use leptos::tachys::view::RenderHtml;

    fn html(paragraphs: &[Paragraph], style: &TextStyle) -> String {
        paragraphs_view(paragraphs, style, &Theme::default()).to_html()
    }

    #[test]
    fn old_text_is_drawn_as_it_was() {
        let theme = Theme::default();
        let behind = theme.background.clone();
        for (role, size, factor) in [
            (TextRole::Plain, TextSize::M, 1.0),
            (TextRole::Heading, TextSize::L, 1.25),
            (TextRole::Body, TextSize::S, 0.8),
        ] {
            let style = TextStyle {
                size,
                ..TextStyle::default()
            };
            let css = words_style_for_test(&theme, style, role, &behind, 1.0);
            let var = match role {
                TextRole::Heading => "var(--fs-heading)",
                TextRole::Body => "calc(var(--fs-sub) * 1.15)",
                _ => "var(--fs-sub)",
            };
            assert!(
                css.starts_with(&format!("font-size:calc({var} * {factor});color:")),
                "{css}"
            );
            assert!(!css.contains("text-decoration"), "{css}");
        }
        let old_button = button_style_for_test(&theme, ButtonLook::default(), &behind);
        assert!(old_button.starts_with("font-size:calc(var(--fu,1px)*28.0);background:"));
        assert!(!old_button.contains("font-weight") && !old_button.contains("underline"));
        assert_eq!(crate::layer::text_css(TextStyle::default()), "");
    }

    #[test]
    fn a_set_size_is_drawn_in_frame_pixels() {
        let theme = Theme::default();
        let style = TextStyle {
            px: Some(44),
            underline: true,
            ..TextStyle::default()
        };
        let css = words_style_for_test(&theme, style, TextRole::Plain, &theme.background, 1.0);
        assert!(css.starts_with("font-size:44px;"), "{css}");
        assert!(css.contains("text-decoration:underline;"));
        assert!(crate::layer::text_css(style).starts_with("font-size:44px;"));
        let button = ButtonLook {
            text: TextStyle {
                px: Some(20),
                bold: Some(false),
                ..TextStyle::default()
            },
            ..ButtonLook::default()
        };
        let css = button_style_for_test(&theme, button, &theme.background);
        assert!(css.starts_with("font-size:20px;") && css.contains("font-weight:400"));
    }

    #[test]
    fn lists_are_marked_in_order() {
        for (list, want) in [
            (ListStyle::Numbers, ["1.", "2.", "3."]),
            (ListStyle::LowerAlpha, ["a.", "b.", "c."]),
            (ListStyle::UpperAlpha, ["A.", "B.", "C."]),
            (ListStyle::Roman, ["i.", "ii.", "iii."]),
        ] {
            let style = TextStyle {
                list,
                ..TextStyle::default()
            };
            let out = html(&paragraphs_of("x\ny\nz"), &style);
            let mut at = 0;
            for mark in want {
                let found = out[at..].find(&format!(">{mark}<"));
                assert!(found.is_some(), "{mark} missing or out of order in {out}");
                at += found.unwrap();
            }
        }
        let bullets = TextStyle {
            list: ListStyle::Squares,
            ..TextStyle::default()
        };
        assert!(html(&paragraphs_of("x"), &bullets).contains("\u{25AA}"));
        // No list: no marks.
        assert!(!html(&paragraphs_of("x"), &TextStyle::default()).contains("rt-mark"));
    }

    #[test]
    fn the_typing_surface_draws_what_the_slide_draws() {
        let paragraph = Paragraph {
            runs: vec![
                Run::plain("a "),
                Run {
                    text: "b<>".into(),
                    style: RunStyle {
                        bold: Some(true),
                        size: Some(60),
                        ..RunStyle::default()
                    },
                },
            ],
            ..Paragraph::default()
        };
        let style = TextStyle {
            list: ListStyle::Numbers,
            ..TextStyle::default()
        };
        let one = std::slice::from_ref(&paragraph);
        let drawn = html(one, &style);
        let typed = paragraphs_html(one, &style, &Theme::default(), 1.0);
        for part in [
            "font-weight:700;",
            "font-size:60px;",
            "1.",
            "rt-item",
            "b&lt;&gt;",
        ] {
            assert!(
                drawn.contains(part) && typed.contains(part),
                "{part}: {drawn} / {typed}"
            );
        }
        // On a scaled slide the sizes follow.
        let half = paragraphs_html(one, &style, &Theme::default(), 0.5);
        assert!(half.contains("font-size:30.00px;"));
    }

    #[test]
    fn an_old_button_and_its_shape_with_words_draw_alike() {
        use frames_core::{
            button_elements, ButtonShape, LayerShape, Slide, SlideElement, SlideKind, TextRole,
        };
        let theme = Theme::default();
        let behind = theme.background.clone();
        let part = |css: &str, name: &str| {
            css.split(';')
                .find_map(|p| p.strip_prefix(&format!("{name}:")))
                .map(str::to_string)
        };
        for shape in [
            ButtonShape::Pill,
            ButtonShape::Rounded,
            ButtonShape::Outline,
            ButtonShape::Text,
        ] {
            for text in [
                TextStyle::default(),
                TextStyle {
                    px: Some(40),
                    bold: Some(false),
                    italic: true,
                    underline: true,
                    ..TextStyle::default()
                },
            ] {
                let look = ButtonLook {
                    shape,
                    text,
                    ..ButtonLook::default()
                };
                let old = button_style_for_test(&theme, look, &behind);
                let button = SlideElement::new(
                    uuid::Uuid::new_v4(),
                    [10.0, 10.0, 12.0, 8.0],
                    SlideKind::Button {
                        label: "Go".into(),
                        look,
                    },
                );
                let made = button_elements(&button, "Go", &look, &theme, &behind, (1920, 1080));
                let words = made.last().unwrap();
                let slide = Slide {
                    id: uuid::Uuid::new_v4(),
                    name: String::new(),
                    welcome_loop: false,
                    background: None,
                    transition: Default::default(),
                    elements: made.clone(),
                };
                let SlideKind::Text { style, role, .. } = &words.kind else {
                    panic!("words")
                };
                assert_eq!(*role, TextRole::Plain);
                let on = slide.behind(words.id, &theme);
                let new = words_style_for_test(&theme, *style, *role, &on, 1.0);
                // The words: the same colour, weight, slant, underline and size.
                assert_eq!(
                    part(&old, "color"),
                    part(&new, "color"),
                    "{shape:?}: {old} / {new}"
                );
                // A button is bold unless it says otherwise (its stylesheet says so).
                assert_eq!(
                    look.text.bold.unwrap_or(true),
                    new.contains("font-weight:700")
                );
                assert_eq!(
                    old.contains("font-style:italic"),
                    new.contains("font-style:italic")
                );
                assert_eq!(
                    old.contains("text-decoration:underline"),
                    new.contains("text-decoration:underline")
                );
                let want = match look.text.px {
                    Some(px) => px,
                    None => frames_core::legacy_button_px(look.size, 1920, 1080).round() as u16,
                };
                assert!(new.starts_with(&format!("font-size:{want}px;")), "{new}");
                // The shape: the same fill, border colour and corners.
                let paint = look.paint(&theme, &behind);
                match made.first().map(|e| (&e.kind, e)) {
                    Some((
                        SlideKind::Shape {
                            shape: LayerShape::Rect,
                            ink,
                        },
                        e,
                    )) => {
                        let fill = (!e.no_fill).then(|| theme.ink(*ink).unwrap().to_string());
                        assert_eq!(fill, paint.fill, "{shape:?}");
                        let border =
                            (e.border > 0).then(|| theme.ink(e.border_ink).unwrap().to_string());
                        assert_eq!(border, paint.border, "{shape:?}");
                        assert_eq!(
                            e.radius,
                            Some(if shape == ButtonShape::Rounded {
                                16
                            } else {
                                999
                            })
                        );
                        assert_eq!(e.group, words.group);
                    }
                    _ => assert_eq!(shape, ButtonShape::Text),
                }
            }
        }
    }

    #[test]
    fn a_run_can_differ_from_its_box() {
        let paragraph = Paragraph {
            runs: vec![
                Run::plain("a "),
                Run {
                    text: "bold".into(),
                    style: RunStyle {
                        bold: Some(true),
                        underline: Some(true),
                        size: Some(60),
                        ink: Some(Ink::Accent),
                        ..RunStyle::default()
                    },
                },
            ],
            align: Some(Align::Justify),
            ..Paragraph::default()
        };
        let out = html(&[paragraph], &TextStyle::default());
        assert!(out.contains("font-weight:700;"));
        assert!(out.contains("text-decoration:underline;"));
        assert!(out.contains("font-size:60px;"));
        assert!(out.contains("text-align:justify;"));
    }
}
