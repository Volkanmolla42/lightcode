use egui::text::LayoutJob;
use egui::{Color32, FontId, TextFormat};
use syntect::easy::HighlightLines;
use syntect::highlighting::{Style, Theme, ThemeSet};
use syntect::parsing::{SyntaxReference, SyntaxSet};

use crate::theme::Palette;

pub struct SyntaxHighlighter {
    syntax_set: SyntaxSet,
    theme: Theme,
}

impl SyntaxHighlighter {
    pub fn new() -> Self {
        let syntax_set = SyntaxSet::load_defaults_newlines();
        let theme_set = ThemeSet::load_defaults();
        let theme = theme_set
            .themes
            .get("base16-ocean.dark")
            .or_else(|| theme_set.themes.values().next())
            .cloned()
            .expect("syntect ships default themes");
        Self { syntax_set, theme }
    }

    pub fn highlight_line_to_job(
        &self,
        syntax: Option<&SyntaxReference>,
        line: &str,
        font_id: FontId,
        search_highlight: Option<&str>,
    ) -> LayoutJob {
        let mut job = LayoutJob::default();
        let display_line = line.trim_end_matches(&['\r', '\n'][..]);

        if let Some(syn) = syntax {
            let mut h = HighlightLines::new(syn, &self.theme);
            if let Ok(ranges) = h.highlight_line(display_line, &self.syntax_set) {
                for (style, text) in ranges {
                    append_with_search(
                        &mut job,
                        text,
                        font_id.clone(),
                        to_color(style),
                        search_highlight,
                    );
                }
                return job;
            }
        }

        append_with_search(
            &mut job,
            display_line,
            font_id,
            Palette::TEXT,
            search_highlight,
        );
        job
    }

    pub fn find_syntax_for_path(&self, rel_path: &str) -> Option<&SyntaxReference> {
        let ext = rel_path
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_lowercase();
        let mapped = match ext.as_str() {
            "ts" | "tsx" | "mts" | "cts" => "js",
            "jsx" | "mjs" | "cjs" => "js",
            "toml" => "ini",
            _ => ext.as_str(),
        };
        self.syntax_set
            .find_syntax_by_extension(&ext)
            .or_else(|| self.syntax_set.find_syntax_by_extension(mapped))
    }

    pub fn syntax_set(&self) -> &SyntaxSet {
        &self.syntax_set
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }
}

fn to_color(style: Style) -> Color32 {
    Color32::from_rgb(style.foreground.r, style.foreground.g, style.foreground.b)
}

fn append_with_search(
    job: &mut LayoutJob,
    text: &str,
    font_id: FontId,
    fg: Color32,
    search_highlight: Option<&str>,
) {
    let Some(needle) = search_highlight.filter(|s| !s.is_empty()) else {
        job.append(
            text,
            0.0,
            TextFormat {
                font_id,
                color: fg,
                ..Default::default()
            },
        );
        return;
    };

    let lower_text = text.to_lowercase();
    let lower_needle = needle.to_lowercase();
    let mut cursor = 0usize;

    while let Some(pos) = lower_text[cursor..].find(&lower_needle) {
        let start = cursor + pos;
        let end = (start + lower_needle.len()).min(text.len());
        if start > cursor && text.is_char_boundary(start) {
            job.append(
                &text[cursor..start],
                0.0,
                TextFormat {
                    font_id: font_id.clone(),
                    color: fg,
                    ..Default::default()
                },
            );
        }
        if text.is_char_boundary(start) && text.is_char_boundary(end) {
            job.append(
                &text[start..end],
                0.0,
                TextFormat {
                    font_id: font_id.clone(),
                    color: Palette::TEXT_BRIGHT,
                    background: Palette::MATCH_BG,
                    ..Default::default()
                },
            );
        }
        cursor = end;
        if cursor >= text.len() {
            break;
        }
    }

    if cursor < text.len() {
        job.append(
            &text[cursor..],
            0.0,
            TextFormat {
                font_id,
                color: fg,
                ..Default::default()
            },
        );
    }
}
