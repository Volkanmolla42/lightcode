use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2};
use egui_phosphor::regular as ph;

fn glyph(painter: &Painter, center: Pos2, icon: &str, size: f32, color: Color32) {
    painter.text(
        center,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(size),
        color,
    );
}

fn badge_text(painter: &Painter, center: Pos2, label: &str, size: f32, color: Color32) {
    painter.text(
        center,
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size),
        color,
    );
}

pub fn draw_file_icon(painter: &Painter, rect: Rect, filename: &str) {
    let lower = filename.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    let c = rect.center();
    let size = 14.5_f32;

    // .gitignore / .gitattributes -> coral-red git diamond
    if lower == ".gitignore" || lower == ".gitattributes" || lower == ".gitmodules" {
        let r = 5.6_f32;
        let pts = vec![
            Pos2::new(c.x, c.y - r),
            Pos2::new(c.x + r, c.y),
            Pos2::new(c.x, c.y + r),
            Pos2::new(c.x - r, c.y),
        ];
        painter.add(Shape::convex_polygon(
            pts,
            Color32::from_rgb(0xE4, 0x4D, 0x3A),
            Stroke::NONE,
        ));
        painter.line_segment(
            [Pos2::new(c.x - 1.5, c.y - 2.0), Pos2::new(c.x + 1.5, c.y + 1.5)],
            Stroke::new(1.2_f32, Color32::from_rgb(0x18, 0x18, 0x18)),
        );
        return;
    }

    // biome.json / biome.jsonc -> sky-blue Biome triangle
    if lower == "biome.json" || lower == "biome.jsonc" {
        let pts = vec![
            Pos2::new(c.x, c.y - 5.5),
            Pos2::new(c.x + 6.0, c.y + 4.8),
            Pos2::new(c.x - 6.0, c.y + 4.8),
        ];
        painter.add(Shape::convex_polygon(
            pts,
            Color32::from_rgb(0x60, 0xA5, 0xFA),
            Stroke::NONE,
        ));
        painter.line_segment(
            [Pos2::new(c.x - 3.0, c.y + 2.2), Pos2::new(c.x + 3.0, c.y + 2.2)],
            Stroke::new(1.3_f32, Color32::from_rgb(0x18, 0x18, 0x18)),
        );
        return;
    }

    // next.config.* -> Next.js sleek N
    if lower.starts_with("next.config.") {
        let col = Color32::from_rgb(0xD4, 0xD4, 0xD4);
        let s = Stroke::new(1.35_f32, col);
        painter.line_segment([Pos2::new(c.x - 3.8, c.y + 4.8), Pos2::new(c.x - 3.8, c.y - 4.8)], s);
        painter.line_segment([Pos2::new(c.x - 3.8, c.y - 4.8), Pos2::new(c.x + 4.5, c.y + 5.5)], s);
        painter.line_segment([Pos2::new(c.x + 3.8, c.y + 2.0), Pos2::new(c.x + 3.8, c.y - 4.8)], s);
        return;
    }

    // package.json / package-lock.json -> green Node.js hexagon with JS
    if lower == "package.json" || lower == "package-lock.json" {
        let green = Color32::from_rgb(0x8C, 0xC8, 0x4B);
        let r = 6.2_f32;
        let hex: Vec<Pos2> = (0..6)
            .map(|i| {
                let a = (i as f32) * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_2;
                Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        painter.add(Shape::closed_line(hex, Stroke::new(1.25_f32, green)));
        badge_text(painter, Pos2::new(c.x, c.y + 0.3), "JS", 7.4, green);
        return;
    }

    // pnpm-lock.yaml / pnpm-workspace.yaml -> pnpm 4-square grid
    if lower == "pnpm-lock.yaml" || lower == "pnpm-workspace.yaml" {
        let amber = Color32::from_rgb(0xF9, 0xAD, 0x00);
        let gray = Color32::from_rgb(0x7A, 0x7A, 0x7A);
        let sq = 4.2_f32;
        let gap = 1.2_f32;
        let x0 = c.x - sq - gap * 0.5;
        let y0 = c.y - sq - gap * 0.5;
        painter.rect_filled(Rect::from_min_size(Pos2::new(x0, y0), Vec2::splat(sq)), Rounding::same(0.8), amber);
        painter.rect_filled(Rect::from_min_size(Pos2::new(x0 + sq + gap, y0), Vec2::splat(sq)), Rounding::same(0.8), amber);
        painter.rect_filled(Rect::from_min_size(Pos2::new(x0, y0 + sq + gap), Vec2::splat(sq)), Rounding::same(0.8), gray);
        painter.rect_filled(Rect::from_min_size(Pos2::new(x0 + sq + gap, y0 + sq + gap), Vec2::splat(sq)), Rounding::same(0.8), amber);
        return;
    }

    // postcss.config.* -> PostCSS coral circle + triangle
    if lower.starts_with("postcss.config.") {
        let red = Color32::from_rgb(0xE0, 0x52, 0x52);
        painter.circle_stroke(c, 5.8, Stroke::new(1.25_f32, red));
        let tri = vec![
            Pos2::new(c.x, c.y - 4.0),
            Pos2::new(c.x + 3.8, c.y + 3.0),
            Pos2::new(c.x - 3.8, c.y + 3.0),
        ];
        painter.add(Shape::closed_line(tri, Stroke::new(1.1_f32, red)));
        return;
    }

    // tsconfig*.json -> TypeScript blue TS + tiny gear dot
    if lower.starts_with("tsconfig") && lower.ends_with(".json") {
        let blue = Color32::from_rgb(0x42, 0xA5, 0xF5);
        badge_text(painter, Pos2::new(c.x - 1.5, c.y - 0.5), "TS", 9.6, blue);
        glyph(painter, Pos2::new(c.x + 4.2, c.y + 3.5), ph::GEAR_SIX, 7.5, Color32::from_rgb(0x9C, 0xDC, 0xFE));
        return;
    }

    // *.d.ts -> TypeScript declaration green TS
    if lower.ends_with(".d.ts") {
        badge_text(painter, c, "TS", 10.2, Color32::from_rgb(0x4E, 0xC9, 0x70));
        return;
    }

    // *.md / *.mdx -> VS Code blue M↓
    if ext == "md" || ext == "mdx" {
        badge_text(painter, c, "M↓", 10.2, Color32::from_rgb(0x42, 0xA5, 0xF5));
        return;
    }

    if lower == "dockerfile" || lower.starts_with("docker-compose") || lower == ".dockerignore" {
        glyph(painter, c, ph::CUBE, size, Color32::from_rgb(0x24, 0x96, 0xED));
        return;
    }
    if lower.ends_with(".lock") || lower == "yarn.lock" {
        glyph(painter, c, ph::LOCK, size, Color32::from_rgb(0x8E, 0x92, 0x99));
        return;
    }
    if lower == "cargo.toml" {
        glyph(painter, c, ph::FILE_RS, size, Color32::from_rgb(0xDE, 0xA5, 0x84));
        return;
    }
    if lower.starts_with(".env") {
        glyph(painter, c, ph::GEAR, size, Color32::from_rgb(0xE5, 0xC0, 0x7B));
        return;
    }

    match ext {
        "ts" | "mts" | "cts" => {
            badge_text(painter, c, "TS", 10.2, Color32::from_rgb(0x31, 0x78, 0xC6));
            return;
        }
        "js" | "mjs" | "cjs" => {
            badge_text(painter, c, "JS", 10.2, Color32::from_rgb(0xF7, 0xDF, 0x1E));
            return;
        }
        _ => {}
    }

    let (icon, color) = match ext {
        "tsx" => (ph::ATOM, Color32::from_rgb(0x61, 0xDA, 0xFB)),
        "jsx" => (ph::ATOM, Color32::from_rgb(0x51, 0xC4, 0xE8)),
        "rs" => (ph::FILE_RS, Color32::from_rgb(0xDE, 0xA5, 0x84)),
        "py" | "pyw" | "pyi" => (ph::FILE_PY, Color32::from_rgb(0x4B, 0x8B, 0xBE)),
        "html" | "htm" => (ph::FILE_HTML, Color32::from_rgb(0xE3, 0x4F, 0x26)),
        "css" => (ph::FILE_CSS, Color32::from_rgb(0x37, 0x94, 0xFF)),
        "scss" | "sass" | "less" => (ph::FILE_CSS, Color32::from_rgb(0xCF, 0x64, 0x9A)),
        "vue" => (ph::FILE_VUE, Color32::from_rgb(0x41, 0xB8, 0x83)),
        "svelte" => (ph::FILE_CODE, Color32::from_rgb(0xFF, 0x3E, 0x00)),
        "json" | "jsonc" => (ph::BRACKETS_CURLY, Color32::from_rgb(0xCB, 0xCB, 0x41)),
        "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "xml" => {
            (ph::GEAR, Color32::from_rgb(0x9D, 0x9D, 0x9D))
        }
        "txt" | "log" => (ph::FILE_TEXT, Color32::from_rgb(0xAA, 0xB2, 0xBD)),
        "ps1" | "psm1" | "sh" | "bash" | "zsh" | "bat" | "cmd" => {
            (ph::TERMINAL, Color32::from_rgb(0x89, 0xE0, 0x51))
        }
        "svg" => (ph::FILE_SVG, Color32::from_rgb(0xFF, 0xB1, 0x3B)),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "ico" | "bmp" => {
            (ph::FILE_IMAGE, Color32::from_rgb(0xC5, 0x86, 0xC0))
        }
        "sql" | "sqlite" | "db" => (ph::FILE_SQL, Color32::from_rgb(0x4F, 0xC3, 0xF7)),
        "c" | "h" => (ph::FILE_C, Color32::from_rgb(0x51, 0x9A, 0xBA)),
        "cpp" | "cc" | "cxx" | "hpp" => (ph::FILE_CPP, Color32::from_rgb(0x56, 0x9C, 0xD6)),
        "cs" => (ph::FILE_C_SHARP, Color32::from_rgb(0x9B, 0x59, 0xB6)),
        "go" | "java" | "kt" | "kts" | "php" => (ph::FILE_CODE, Color32::from_rgb(0x4E, 0xC9, 0xB0)),
        _ => (ph::FILE, Color32::from_rgb(0x9D, 0x9D, 0x9D)),
    };

    glyph(painter, c, icon, size, color);
}

pub fn draw_folder_icon(painter: &Painter, rect: Rect, name: &str, expanded: bool) {
    let color = match name.to_lowercase().as_str() {
        "src" | "source" => Color32::from_rgb(0xE0, 0x6C, 0x75),
        "app" | "pages" => Color32::from_rgb(0xE0, 0x6C, 0x75),
        "components" | "ui" | "views" => Color32::from_rgb(0x73, 0xC9, 0x91),
        "lib" | "utils" | "helpers" => Color32::from_rgb(0xA9, 0x7B, 0xFF),
        "public" | "assets" | "images" | "img" | "static" => Color32::from_rgb(0x8E, 0x7C, 0xC3),
        "node_modules" => Color32::from_rgb(0x68, 0xA0, 0x63),
        ".next" | ".turbo" | ".cache" | ".github" | ".vscode" => Color32::from_rgb(0x70, 0x70, 0x70),
        "dist" | "build" | "target" | "out" => Color32::from_rgb(0x8E, 0x8E, 0x8E),
        "installer" | "scripts" => Color32::from_rgb(0xC5, 0x86, 0xC0),
        _ => Color32::from_rgb(0xDC, 0xB6, 0x7A),
    };
    let icon = if expanded { ph::FOLDER_OPEN } else { ph::FOLDER };
    glyph(painter, rect.center(), icon, 14.5, color);
}

pub fn is_dimmed_entry(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        ".next" | "node_modules" | "target" | "dist" | "build" | ".turbo" | "next-env.d.ts"
    )
}

pub fn draw_chevron(painter: &Painter, center: Pos2, expanded: bool, color: Color32) {
    let icon = if expanded { ph::CARET_DOWN } else { ph::CARET_RIGHT };
    glyph(painter, center, icon, 11.5, color);
}
