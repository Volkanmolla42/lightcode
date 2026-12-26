use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use egui::text::LayoutJob;
use egui::{Color32, FontId, TextFormat};
use syntect::easy::HighlightLines;
use syntect::highlighting::{
    Color as SynColor, FontStyle, ScopeSelectors, Style, StyleModifier, Theme, ThemeItem,
    ThemeSettings,
};
use syntect::parsing::{SyntaxReference, SyntaxSet};

use crate::services::git::SplitDiffRow;
use crate::theme::Palette;

const EDITOR_LINE_HEIGHT: f32 = 19.5;
const HIGHLIGHT_CACHE_CAP: usize = 12;

/// VS Code Dark Modern bracket pair colorization cycle.
const BRACKET_COLORS: [Color32; 3] = [
    Color32::from_rgb(0xFF, 0xD7, 0x00), // Level 0: Gold
    Color32::from_rgb(0xDA, 0x70, 0xD6), // Level 1: Orchid / Magenta
    Color32::from_rgb(0x17, 0x9F, 0xFF), // Level 2: Sky Blue
];

#[derive(Clone, PartialEq, Eq)]
struct CacheKey {
    rel_path: String,
    text_hash: u64,
    wrap_px: i32,
    font_px: i32,
}

pub type SplitHighlightJobs = Rc<(Vec<Option<LayoutJob>>, Vec<Option<LayoutJob>>)>;

pub struct SyntaxHighlighter {
    syntax_set: SyntaxSet,
    theme: Theme,
    cache: RefCell<Vec<(CacheKey, LayoutJob)>>,
    diff_cache: RefCell<Vec<((String, u64), SplitHighlightJobs)>>,
}

impl SyntaxHighlighter {
    pub fn new() -> Self {
        Self {
            syntax_set: SyntaxSet::load_defaults_newlines(),
            theme: vscode_dark_plus_theme(),
            cache: RefCell::new(Vec::with_capacity(HIGHLIGHT_CACHE_CAP)),
            diff_cache: RefCell::new(Vec::with_capacity(6)),
        }
    }

    pub fn highlight_split_diff(
        &self,
        rel_path: &str,
        rows: &[SplitDiffRow],
        font_id: &FontId,
    ) -> SplitHighlightJobs {
        let mut hasher = DefaultHasher::new();
        rows.len().hash(&mut hasher);
        for r in rows {
            r.left_num.hash(&mut hasher);
            r.left_text.hash(&mut hasher);
            r.right_num.hash(&mut hasher);
            r.right_text.hash(&mut hasher);
        }
        let key = (rel_path.to_string(), hasher.finish());

        if let Some(hit) = self
            .diff_cache
            .borrow()
            .iter()
            .find(|(k, _)| k == &key)
            .map(|(_, v)| Rc::clone(v))
        {
            return hit;
        }

        let left_jobs = self.highlight_diff_column(rel_path, rows, font_id, true);
        let right_jobs = self.highlight_diff_column(rel_path, rows, font_id, false);
        let result = Rc::new((left_jobs, right_jobs));

        let mut cache = self.diff_cache.borrow_mut();
        if cache.len() >= 6 {
            cache.remove(0);
        }
        cache.push((key, Rc::clone(&result)));
        result
    }

    fn highlight_diff_column(
        &self,
        rel_path: &str,
        rows: &[SplitDiffRow],
        font_id: &FontId,
        is_left: bool,
    ) -> Vec<Option<LayoutJob>> {
        let syntax = self.find_syntax_for_path(rel_path);
        let mut h = syntax.map(|s| HighlightLines::new(s, &self.theme));
        let mut bracket_depth: usize = 0;
        let mut out = Vec::with_capacity(rows.len());

        for row in rows {
            if row.is_banner {
                out.push(None);
                continue;
            }
            let (has_line, text) = if is_left {
                (row.left_num.is_some(), row.left_text.as_str())
            } else {
                (row.right_num.is_some(), row.right_text.as_str())
            };
            if !has_line {
                out.push(None);
                continue;
            }

            let mut job = LayoutJob::default();
            job.wrap.max_width = f32::INFINITY;

            if let Some(hl) = h.as_mut() {
                let mut line_nl = String::with_capacity(text.len() + 1);
                line_nl.push_str(text);
                line_nl.push('\n');
                if let Ok(ranges) = hl.highlight_line(&line_nl, &self.syntax_set) {
                    for (style, raw_piece) in ranges {
                        let piece = raw_piece.trim_end_matches(&['\r', '\n'][..]);
                        if piece.is_empty() {
                            continue;
                        }
                        let base_color = to_color(style);
                        let is_lit = is_literal_or_comment_color(base_color);
                        if is_lit || !contains_bracket(piece) {
                            append_piece(&mut job, piece, font_id, base_color);
                        } else {
                            append_with_bracket_colors(
                                &mut job,
                                piece,
                                font_id,
                                base_color,
                                &mut bracket_depth,
                            );
                        }
                    }
                } else {
                    append_piece(&mut job, text, font_id, Palette::TEXT);
                }
            } else {
                append_piece(&mut job, text, font_id, Palette::TEXT);
            }

            out.push(Some(job));
        }

        out
    }

    pub fn highlight_text(
        &self,
        rel_path: &str,
        text: &str,
        font_id: FontId,
        wrap_width: f32,
    ) -> LayoutJob {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let key = CacheKey {
            rel_path: rel_path.to_string(),
            text_hash: hasher.finish(),
            wrap_px: if wrap_width.is_finite() {
                wrap_width.round() as i32
            } else {
                -1
            },
            font_px: (font_id.size * 10.0).round() as i32,
        };

        if let Some(hit) = self
            .cache
            .borrow()
            .iter()
            .find(|(k, _)| k == &key)
            .map(|(_, j)| j.clone())
        {
            return hit;
        }

        let job = self.compute_highlight_job(rel_path, text, font_id, wrap_width);

        let mut cache = self.cache.borrow_mut();
        if cache.len() >= HIGHLIGHT_CACHE_CAP {
            cache.remove(0);
        }
        cache.push((key, job.clone()));
        job
    }

    fn compute_highlight_job(
        &self,
        rel_path: &str,
        text: &str,
        font_id: FontId,
        wrap_width: f32,
    ) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = wrap_width;

        let syntax = self.find_syntax_for_path(rel_path);
        let line_count = text.bytes().filter(|&b| b == b'\n').count() + 1;

        if let Some(syn) = syntax.filter(|_| line_count <= 4000) {
            let mut h = HighlightLines::new(syn, &self.theme);
            let mut bracket_depth: usize = 0;

            for segment in text.split_inclusive('\n') {
                if let Ok(ranges) = h.highlight_line(segment, &self.syntax_set) {
                    for (style, piece) in ranges {
                        let base_color = to_color(style);
                        let is_string_or_comment = is_literal_or_comment_color(base_color);
                        if is_string_or_comment || !contains_bracket(piece) {
                            append_piece(&mut job, piece, &font_id, base_color);
                        } else {
                            append_with_bracket_colors(
                                &mut job,
                                piece,
                                &font_id,
                                base_color,
                                &mut bracket_depth,
                            );
                        }
                    }
                } else {
                    append_piece(&mut job, segment, &font_id, Palette::TEXT);
                }
            }
            return job;
        }

        append_piece(&mut job, text, &font_id, Palette::TEXT);
        job
    }

    fn find_syntax_for_path(&self, rel_path: &str) -> Option<&SyntaxReference> {
        let ext = rel_path.rsplit('.').next().unwrap_or("").to_lowercase();
        let mapped = match ext.as_str() {
            "ts" | "tsx" | "mts" | "cts" | "jsx" | "mjs" | "cjs" => "js",
            "toml" => "ini",
            _ => ext.as_str(),
        };
        self.syntax_set
            .find_syntax_by_extension(&ext)
            .or_else(|| self.syntax_set.find_syntax_by_extension(mapped))
    }
}

fn append_piece(job: &mut LayoutJob, piece: &str, font_id: &FontId, color: Color32) {
    job.append(
        piece,
        0.0,
        TextFormat {
            font_id: font_id.clone(),
            color,
            line_height: Some(EDITOR_LINE_HEIGHT),
            ..Default::default()
        },
    );
}

fn contains_bracket(s: &str) -> bool {
    s.bytes()
        .any(|b| matches!(b, b'{' | b'}' | b'[' | b']' | b'(' | b')'))
}

fn is_literal_or_comment_color(c: Color32) -> bool {
    // String orange (#CE9178) or comment green (#6A9955)
    c == Color32::from_rgb(0xCE, 0x91, 0x78) || c == Color32::from_rgb(0x6A, 0x99, 0x55)
}

fn append_with_bracket_colors(
    job: &mut LayoutJob,
    piece: &str,
    font_id: &FontId,
    base_color: Color32,
    depth: &mut usize,
) {
    let mut start = 0usize;
    for (idx, ch) in piece.char_indices() {
        let bracket_color = match ch {
            '{' | '[' | '(' => {
                let col = BRACKET_COLORS[*depth % BRACKET_COLORS.len()];
                *depth = depth.saturating_add(1);
                Some(col)
            }
            '}' | ']' | ')' => {
                *depth = depth.saturating_sub(1);
                Some(BRACKET_COLORS[*depth % BRACKET_COLORS.len()])
            }
            _ => None,
        };
        if let Some(col) = bracket_color {
            if idx > start {
                append_piece(job, &piece[start..idx], font_id, base_color);
            }
            let end = idx + ch.len_utf8();
            append_piece(job, &piece[idx..end], font_id, col);
            start = end;
        }
    }
    if start < piece.len() {
        append_piece(job, &piece[start..], font_id, base_color);
    }
}

fn syn_color(r: u8, g: u8, b: u8) -> SynColor {
    SynColor { r, g, b, a: 0xFF }
}

fn scope_rule(selector: &str, r: u8, g: u8, b: u8, font_style: Option<FontStyle>) -> ThemeItem {
    let scope: ScopeSelectors = selector.parse().expect("valid syntect scope selector");
    ThemeItem {
        scope,
        style: StyleModifier {
            foreground: Some(syn_color(r, g, b)),
            background: None,
            font_style,
        },
    }
}

fn vscode_dark_plus_theme() -> Theme {
    Theme {
        name: Some("VS Code Dark Modern".to_string()),
        author: Some("lightcode".to_string()),
        settings: ThemeSettings {
            foreground: Some(syn_color(0xD4, 0xD4, 0xD4)),
            background: Some(syn_color(0x1F, 0x1F, 0x1F)),
            caret: Some(syn_color(0xAE, 0xAF, 0xAD)),
            ..Default::default()
        },
        scopes: vec![
            scope_rule("meta.brace, punctuation.section, punctuation.separator", 0xD4, 0xD4, 0xD4, None),
            scope_rule("punctuation.definition.tag", 0x80, 0x80, 0x80, None),
            scope_rule("comment, punctuation.definition.comment", 0x6A, 0x99, 0x55, Some(FontStyle::ITALIC)),
            scope_rule("string, string punctuation.definition.string, punctuation.definition.string.begin, punctuation.definition.string.end", 0xCE, 0x91, 0x78, None),
            scope_rule("constant.numeric", 0xB5, 0xCE, 0xA8, None),
            scope_rule("constant.language, constant.character.escape", 0x56, 0x9C, 0xD6, None),
            scope_rule("constant.other", 0x4F, 0xC1, 0xFF, None),
            scope_rule("keyword, storage, storage.type, storage.modifier", 0x56, 0x9C, 0xD6, None),
            scope_rule("keyword.control, keyword.operator.new, keyword.operator.expression", 0xC5, 0x86, 0xC0, None),
            scope_rule("keyword.operator", 0xD4, 0xD4, 0xD4, None),
            scope_rule("entity.name.function, support.function, meta.function-call", 0xDC, 0xDC, 0xAA, None),
            scope_rule("entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, entity.name.trait, support.type, support.class", 0x4E, 0xC9, 0xB0, None),
            scope_rule("entity.name.tag", 0x56, 0x9C, 0xD6, None),
            scope_rule("entity.other.attribute-name", 0x9C, 0xDC, 0xFE, None),
            scope_rule("variable, variable.parameter, variable.other, support.variable, meta.object-literal.key", 0x9C, 0xDC, 0xFE, None),
            scope_rule("variable.language", 0x56, 0x9C, 0xD6, None),
            scope_rule("entity.name.macro, support.macro", 0x56, 0x9C, 0xD6, None),
            scope_rule("markup.heading, entity.name.section", 0x56, 0x9C, 0xD6, Some(FontStyle::BOLD)),
            scope_rule("markup.bold", 0x56, 0x9C, 0xD6, Some(FontStyle::BOLD)),
            scope_rule("markup.inline.raw", 0xCE, 0x91, 0x78, None),
            // JSON property keys + their quotes in VS Code light blue (#9CDCFE)
            scope_rule(
                "meta.mapping.key.json, meta.mapping.key.json string, meta.mapping.key.json string.quoted.double.json, meta.mapping.key.json punctuation.definition.string, meta.mapping.key.json punctuation.definition.string.begin.json, meta.mapping.key.json punctuation.definition.string.end.json, meta.structure.dictionary.key.json, meta.structure.dictionary.key.json string, meta.structure.dictionary.key.json punctuation.definition.string, support.type.property-name, support.type.property-name.json",
                0x9C,
                0xDC,
                0xFE,
                None,
            ),
            // Keep JSON colon separator neutral white/gray
            scope_rule("punctuation.separator.mapping.key-value.json, punctuation.separator.dictionary.key-value.json", 0xD4, 0xD4, 0xD4, None),
        ],
    }
}

fn to_color(style: Style) -> Color32 {
    Color32::from_rgb(style.foreground.r, style.foreground.g, style.foreground.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_colorization_cycles_depths() {
        let mut job = LayoutJob::default();
        let mut depth = 0usize;
        append_with_bracket_colors(
            &mut job,
            "{[()]}",
            &FontId::monospace(14.0),
            Palette::TEXT,
            &mut depth,
        );
        assert_eq!(depth, 0);
        assert_eq!(job.sections.len(), 6);
        assert_eq!(job.sections[0].format.color, BRACKET_COLORS[0]);
        assert_eq!(job.sections[1].format.color, BRACKET_COLORS[1]);
        assert_eq!(job.sections[2].format.color, BRACKET_COLORS[2]);
        assert_eq!(job.sections[3].format.color, BRACKET_COLORS[2]);
        assert_eq!(job.sections[4].format.color, BRACKET_COLORS[1]);
        assert_eq!(job.sections[5].format.color, BRACKET_COLORS[0]);
    }
}
