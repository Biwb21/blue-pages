use crate::state::ReadingMode;
use crate::theme::ThemePalette;
use egui::{pos2, vec2, Color32, Rect, Rounding, Sense, Stroke, Vec2};

fn ghost_button_colors(hovered: bool, active: bool, pal: &ThemePalette) -> (Color32, Color32) {
    if active {
        (pal.accent_soft, pal.accent)
    } else if hovered {
        (pal.bg_hover, pal.text_primary)
    } else {
        (Color32::TRANSPARENT, pal.text_secondary)
    }
}

/// Botão ghost com seta vetorial para a esquerda (voltar).
pub fn back_arrow_button(ui: &mut egui::Ui, pal: &ThemePalette) -> egui::Response {
    let size = vec2(32.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg) = ghost_button_colors(resp.hovered(), false, pal);
    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);

    let c = rect.center();
    let stroke = Stroke::new(1.7_f32, fg);
    ui.painter()
        .line_segment([pos2(c.x + 5.5, c.y), pos2(c.x - 5.5, c.y)], stroke);
    ui.painter()
        .line_segment([pos2(c.x - 1.0, c.y - 4.5), pos2(c.x - 5.5, c.y)], stroke);
    ui.painter()
        .line_segment([pos2(c.x - 1.0, c.y + 4.5), pos2(c.x - 5.5, c.y)], stroke);
    resp
}

/// Botão ghost vetorial de pasta/arquivo para abrir outro livro diretamente do leitor.
pub fn open_file_button(ui: &mut egui::Ui, pal: &ThemePalette) -> egui::Response {
    let size = vec2(32.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg) = ghost_button_colors(resp.hovered(), false, pal);
    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);

    let c = rect.center();
    let s = Stroke::new(1.5_f32, fg);
    let left = c.x - 6.5;
    let right = c.x + 6.5;
    let top = c.y - 5.0;
    let bottom = c.y + 5.5;

    // Aba da pasta + corpo limpo
    ui.painter().line_segment([pos2(left, top + 2.0), pos2(left, bottom)], s);
    ui.painter().line_segment([pos2(left, bottom), pos2(right, bottom)], s);
    ui.painter().line_segment([pos2(right, bottom), pos2(right, top + 2.5)], s);
    ui.painter().line_segment([pos2(right, top + 2.5), pos2(c.x + 0.5, top + 2.5)], s);
    ui.painter().line_segment([pos2(c.x + 0.5, top + 2.5), pos2(c.x - 1.5, top)], s);
    ui.painter().line_segment([pos2(c.x - 1.5, top), pos2(left, top)], s);
    ui.painter().line_segment([pos2(left, top), pos2(left, top + 2.0)], s);

    resp
}

/// Ícone vetorial de lupa para a barra de busca.
pub fn draw_search_icon(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    let c = rect.center() - vec2(1.5, 1.5);
    let stroke = Stroke::new(1.6_f32, color);
    ui.painter().circle_stroke(c, 4.5, stroke);
    ui.painter()
        .line_segment([pos2(c.x + 3.2, c.y + 3.2), pos2(c.x + 6.8, c.y + 6.8)], stroke);
}

/// Botão ghost com ícone vetorial de Sumário (3 linhas de índice).
pub fn toc_toggle_button(ui: &mut egui::Ui, active: bool, pal: &ThemePalette) -> egui::Response {
    let size = vec2(96.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, fg) = ghost_button_colors(resp.hovered(), active, pal);
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);

    let x0 = rect.left() + 11.0;
    let cy = rect.center().y;
    let s = Stroke::new(1.5_f32, fg);
    for dy in [-3.8_f32, 0.0, 3.8] {
        ui.painter()
            .line_segment([pos2(x0, cy + dy), pos2(x0 + 11.0, cy + dy)], s);
    }

    ui.painter().text(
        pos2(x0 + 17.0, cy),
        egui::Align2::LEFT_CENTER,
        "Sumário",
        egui::FontId::proportional(13.0),
        fg,
    );
    resp
}

/// Botão ghost de chevron vetorial (`‹` ou `›`) para paginação na barra superior.
pub fn nav_chevron_button(
    ui: &mut egui::Ui,
    forward: bool,
    enabled: bool,
    pal: &ThemePalette,
) -> egui::Response {
    let size = vec2(30.0, 30.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    let (bg, fg) = if !enabled {
        (Color32::TRANSPARENT, pal.text_muted)
    } else {
        ghost_button_colors(resp.hovered(), false, pal)
    };

    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);

    let c = rect.center();
    let stroke = Stroke::new(1.7_f32, fg);
    if forward {
        ui.painter()
            .line_segment([pos2(c.x - 2.5, c.y - 4.5), pos2(c.x + 2.5, c.y)], stroke);
        ui.painter()
            .line_segment([pos2(c.x + 2.5, c.y), pos2(c.x - 2.5, c.y + 4.5)], stroke);
    } else {
        ui.painter()
            .line_segment([pos2(c.x + 2.5, c.y - 4.5), pos2(c.x - 2.5, c.y)], stroke);
        ui.painter()
            .line_segment([pos2(c.x - 2.5, c.y), pos2(c.x + 2.5, c.y + 4.5)], stroke);
    }
    resp
}

/// Botão ghost para alternar entre modo paginado e rolagem vertical.
pub fn mode_toggle_button(
    ui: &mut egui::Ui,
    mode: ReadingMode,
    pal: &ThemePalette,
) -> egui::Response {
    let label = match mode {
        ReadingMode::Paged => "Páginas",
        ReadingMode::Vertical => "Rolagem",
    };
    let size = vec2(96.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, fg) = ghost_button_colors(resp.hovered(), false, pal);
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);

    let x0 = rect.left() + 11.0;
    let cy = rect.center().y;
    let s = Stroke::new(1.5_f32, fg);

    match mode {
        ReadingMode::Paged => {
            let page_rect = Rect::from_min_size(pos2(x0, cy - 5.5), vec2(11.0, 11.0));
            ui.painter()
                .rect_stroke(page_rect, Rounding::same(2.0), s);
            ui.painter().line_segment(
                [pos2(x0 + 5.5, cy - 5.5), pos2(x0 + 5.5, cy + 5.5)],
                s,
            );
        }
        ReadingMode::Vertical => {
            let cx = x0 + 5.5;
            ui.painter()
                .line_segment([pos2(cx, cy - 5.5), pos2(cx, cy + 5.5)], s);
            ui.painter()
                .line_segment([pos2(cx - 2.8, cy - 2.8), pos2(cx, cy - 5.5)], s);
            ui.painter()
                .line_segment([pos2(cx + 2.8, cy - 2.8), pos2(cx, cy - 5.5)], s);
            ui.painter()
                .line_segment([pos2(cx - 2.8, cy + 2.8), pos2(cx, cy + 5.5)], s);
            ui.painter()
                .line_segment([pos2(cx + 2.8, cy + 2.8), pos2(cx, cy + 5.5)], s);
        }
    }

    ui.painter().text(
        pos2(x0 + 17.0, cy),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        fg,
    );
    resp
}

/// Botão ghost com ícone vetorial de Aparência / Ajustes (sliders horizontais).
pub fn settings_toggle_button(
    ui: &mut egui::Ui,
    active: bool,
    pal: &ThemePalette,
) -> egui::Response {
    let size = vec2(104.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, fg) = ghost_button_colors(resp.hovered(), active, pal);
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);

    let x0 = rect.left() + 11.0;
    let cy = rect.center().y;
    let s = Stroke::new(1.4_f32, fg);
    let offsets = [(-3.8_f32, 3.0_f32), (0.0, 8.0), (3.8, 4.5)];
    for (dy, dot_x) in offsets {
        ui.painter()
            .line_segment([pos2(x0, cy + dy), pos2(x0 + 11.0, cy + dy)], s);
        ui.painter().circle_filled(pos2(x0 + dot_x, cy + dy), 1.8, fg);
    }

    ui.painter().text(
        pos2(x0 + 17.0, cy),
        egui::Align2::LEFT_CENTER,
        "Aparência",
        egui::FontId::proportional(13.0),
        fg,
    );
    resp
}

/// Botão ghost vetorial para alternar o Modo Foco / Tela cheia (`F`).
pub fn focus_toggle_button(
    ui: &mut egui::Ui,
    active: bool,
    pal: &ThemePalette,
) -> egui::Response {
    let size = vec2(32.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, fg) = ghost_button_colors(resp.hovered(), active, pal);
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);

    let c = rect.center();
    let s = Stroke::new(1.5_f32, fg);
    let r = 5.5_f32;
    let arm = 3.2_f32;

    if active {
        // Cantos apontando para dentro (sair de tela cheia)
        let corners = [
            (pos2(c.x - r, c.y - r), vec2(1.0, 1.0)),
            (pos2(c.x + r, c.y - r), vec2(-1.0, 1.0)),
            (pos2(c.x - r, c.y + r), vec2(1.0, -1.0)),
            (pos2(c.x + r, c.y + r), vec2(-1.0, -1.0)),
        ];
        for (corner, dir) in corners {
            let inner = corner + dir * arm;
            ui.painter()
                .line_segment([inner, pos2(inner.x - dir.x * arm, inner.y)], s);
            ui.painter()
                .line_segment([inner, pos2(inner.x, inner.y - dir.y * arm)], s);
        }
    } else {
        // 4 cantos expandidos (entrar em modo foco / tela cheia)
        let corners = [
            (pos2(c.x - r, c.y - r), vec2(1.0, 1.0)),
            (pos2(c.x + r, c.y - r), vec2(-1.0, 1.0)),
            (pos2(c.x - r, c.y + r), vec2(1.0, -1.0)),
            (pos2(c.x + r, c.y + r), vec2(-1.0, -1.0)),
        ];
        for (corner, dir) in corners {
            ui.painter()
                .line_segment([corner, pos2(corner.x + dir.x * arm, corner.y)], s);
            ui.painter()
                .line_segment([corner, pos2(corner.x, corner.y + dir.y * arm)], s);
        }
    }

    resp
}

/// Botão de ação principal com triângulo vetorial limpo.
pub fn primary_play_button(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    pal: &ThemePalette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() {
        pal.accent_hover
    } else {
        pal.accent
    };
    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);

    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(14.0),
        pal.accent_text,
    );
    let icon_w = 9.0;
    let gap = 8.0;
    let total_w = icon_w + gap + galley.size().x;
    let start_x = rect.center().x - total_w * 0.5;
    let cy = rect.center().y;

    let tri = vec![
        pos2(start_x, cy - 5.0),
        pos2(start_x, cy + 5.0),
        pos2(start_x + 8.5, cy),
    ];
    ui.painter()
        .add(egui::Shape::convex_polygon(tri, pal.accent_text, Stroke::NONE));

    ui.painter().galley(
        pos2(start_x + icon_w + gap, cy - galley.size().y * 0.5),
        galley,
        pal.accent_text,
    );
    resp
}

/// Barra de progresso fina e discreta reutilizável no sumário e nos cartões.
pub fn draw_slim_progress_bar(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    fraction: f32,
    pal: &ThemePalette,
) {
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let radius = Rounding::same(height * 0.5);
    ui.painter()
        .rect_filled(bar_rect, radius, pal.progress_track);
    let clamped = fraction.clamp(0.0, 1.0);
    if clamped > 0.0 {
        let fill_w = (bar_rect.width() * clamped).max(height);
        let fill_rect =
            Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
        ui.painter()
            .rect_filled(fill_rect, radius, pal.progress_fill);
    }
}
