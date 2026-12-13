use crate::formats::epub_loader::{EpubBlock, EpubDocument};
use crate::formats::pdf_loader::{PageTextureState, PdfDocumentHandle};
use crate::state::{EpubColorScheme, EpubFontChoice, ReaderSettings, ReadingMode};
use crate::theme::{BluePagesTheme, ThemePalette};
use crate::ui::icons;
use egui::{Align, Color32, FontId, Key, Layout, Margin, RichText, Rounding, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;

pub enum ActiveDocument {
    Epub {
        doc: EpubDocument,
        inline_textures: HashMap<String, egui::TextureHandle>,
    },
    Pdf(PdfDocumentHandle),
}

impl ActiveDocument {
    pub fn path(&self) -> &PathBuf {
        match self {
            ActiveDocument::Epub { doc, .. } => &doc.path,
            ActiveDocument::Pdf(pdf) => &pdf.path,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            ActiveDocument::Epub { doc, .. } => &doc.title,
            ActiveDocument::Pdf(pdf) => &pdf.title,
        }
    }

    pub fn total_units(&self) -> usize {
        match self {
            ActiveDocument::Epub { doc, .. } => doc.chapters.len().max(1),
            ActiveDocument::Pdf(pdf) => pdf.page_count.max(1),
        }
    }

    pub fn subtitle(&self, index: usize) -> Option<String> {
        match self {
            ActiveDocument::Epub { doc, .. } => {
                doc.current_toc_title(index).map(|s| s.to_string())
            }
            ActiveDocument::Pdf(pdf) => Some(format!(
                "PÁGINA {} DE {}",
                index + 1,
                pdf.page_count.max(1)
            )),
        }
    }

    pub fn is_epub(&self) -> bool {
        matches!(self, ActiveDocument::Epub { .. })
    }

    /// Retorna `(pagina_atual, total_paginas, porcentagem_0_a_100)`
    pub fn page_and_percent(&self, index: usize) -> (usize, usize, f32) {
        match self {
            ActiveDocument::Epub { doc, .. } => doc.page_and_percent(index),
            ActiveDocument::Pdf(pdf) => {
                let total = pdf.page_count.max(1);
                let cur = (index + 1).min(total);
                let pct = (cur as f32 / total as f32) * 100.0;
                (cur, total, pct)
            }
        }
    }
}

pub enum ReaderAction {
    None,
    BackToHome,
    OpenFileDialog,
}

pub struct ReaderView {
    pub document: ActiveDocument,
    pub current_index: usize,
    pub show_settings_panel: bool,
    pub is_fullscreen: bool,
    pub page_input_buf: String,
    pub scroll_to_index: Option<usize>,
    skip_vertical_sync_frames: u8,
}

impl ReaderView {
    pub fn new(document: ActiveDocument, start_index: usize) -> Self {
        let clamped = start_index.min(document.total_units().saturating_sub(1));
        Self {
            document,
            current_index: clamped,
            show_settings_panel: false,
            is_fullscreen: false,
            page_input_buf: (clamped + 1).to_string(),
            scroll_to_index: Some(clamped),
            skip_vertical_sync_frames: if clamped > 0 { 2 } else { 0 },
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut ReaderSettings,
        pal: &ThemePalette,
    ) -> (ReaderAction, bool) {
        if let ActiveDocument::Pdf(pdf) = &mut self.document {
            pdf.poll_results(ctx);
        }

        let mut action = ReaderAction::None;
        let mut progress_changed = false;
        let total = self.document.total_units();

        // Atalhos de teclado (send_viewport_cmd sempre FORA de ctx.input para evitar deadlock)
        let mut toggle_fullscreen: Option<bool> = None;
        if !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                if i.key_pressed(Key::ArrowRight) && self.current_index + 1 < total {
                    self.current_index += 1;
                    self.page_input_buf = (self.current_index + 1).to_string();
                    self.scroll_to_index = Some(self.current_index);
                    self.skip_vertical_sync_frames = 2;
                    progress_changed = true;
                }
                if i.key_pressed(Key::ArrowLeft) && self.current_index > 0 {
                    self.current_index -= 1;
                    self.page_input_buf = (self.current_index + 1).to_string();
                    self.scroll_to_index = Some(self.current_index);
                    self.skip_vertical_sync_frames = 2;
                    progress_changed = true;
                }
                if i.key_pressed(Key::F) {
                    self.is_fullscreen = !self.is_fullscreen;
                    toggle_fullscreen = Some(self.is_fullscreen);
                }
                if i.key_pressed(Key::Escape) {
                    if self.is_fullscreen {
                        self.is_fullscreen = false;
                        toggle_fullscreen = Some(false);
                    } else if self.show_settings_panel {
                        self.show_settings_panel = false;
                    }
                }
                if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                    settings.zoom = (settings.zoom + 0.1).min(2.2);
                }
                if i.key_pressed(Key::Minus) {
                    settings.zoom = (settings.zoom - 0.1).max(0.5);
                }
                if i.modifiers.ctrl && i.key_pressed(Key::Num0) {
                    settings.zoom = 1.0;
                }

                // Zoom in/out via Ctrl + Scroll (mouse ou touchpad) e gesto de pinça no touchpad
                let zoom_delta = i.zoom_delta();
                if (zoom_delta - 1.0).abs() > 0.001 {
                    settings.zoom = (settings.zoom * zoom_delta).clamp(0.5, 2.2);
                }
            });
        }
        if let Some(fs) = toggle_fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fs));
        }

        let (cur_page, total_pages, percent) = self.document.page_and_percent(self.current_index);

        // Barra superior enxuta e minimalista (ações agrupadas com respiro)
        egui::TopBottomPanel::top("blue_pages_reader_topbar")
            .exact_height(50.0)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_surface)
                    .inner_margin(Margin::symmetric(14.0, 6.0)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(panel_rect.left() - 14.0, panel_rect.bottom() + 6.0),
                        egui::pos2(panel_rect.right() + 14.0, panel_rect.bottom() + 6.0),
                    ],
                    Stroke::new(1.0_f32, pal.border_subtle),
                );

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if icons::back_arrow_button(ui, pal)
                        .on_hover_text("Voltar para Início")
                        .clicked()
                    {
                        if self.is_fullscreen {
                            self.is_fullscreen = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                        }
                        action = ReaderAction::BackToHome;
                    }

                    if icons::open_file_button(ui, pal)
                        .on_hover_text("Abrir outro livro (.epub ou .pdf)")
                        .clicked()
                    {
                        action = ReaderAction::OpenFileDialog;
                    }

                    draw_toolbar_divider(ui, pal.border_subtle);

                    if icons::toc_toggle_button(ui, settings.show_toc_sidebar, pal)
                        .on_hover_text("Mostrar ou ocultar sumário")
                        .clicked()
                    {
                        settings.show_toc_sidebar = !settings.show_toc_sidebar;
                        progress_changed = true;
                    }

                    ui.add_space(6.0);

                    let title_text = truncate_chars(self.document.title(), 44);
                    if let Some(sub) = self.document.subtitle(self.current_index) {
                        let subtitle_text = truncate_chars(&sub, 52);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(title_text)
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                            ui.label(
                                RichText::new(subtitle_text)
                                    .size(13.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                        });
                    } else {
                        ui.label(
                            RichText::new(title_text)
                                .size(13.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        if icons::focus_toggle_button(ui, self.is_fullscreen, pal)
                            .on_hover_text("Modo foco / Tela cheia (F)")
                            .clicked()
                        {
                            self.is_fullscreen = !self.is_fullscreen;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.is_fullscreen));
                        }

                        if icons::settings_toggle_button(ui, self.show_settings_panel, pal)
                            .on_hover_text("Aparência, tema e fonte")
                            .clicked()
                        {
                            self.show_settings_panel = !self.show_settings_panel;
                        }

                        if icons::mode_toggle_button(ui, settings.mode, pal)
                            .on_hover_text("Alternar entre Por páginas e Rolagem vertical")
                            .clicked()
                        {
                            settings.mode = match settings.mode {
                                ReadingMode::Paged => ReadingMode::Vertical,
                                ReadingMode::Vertical => ReadingMode::Paged,
                            };
                            self.scroll_to_index = Some(self.current_index);
                            self.skip_vertical_sync_frames = 2;
                            progress_changed = true;
                        }

                        draw_toolbar_divider(ui, pal.border_subtle);

                        let next_enabled = self.current_index + 1 < total;
                        if icons::nav_chevron_button(ui, true, next_enabled, pal)
                            .on_hover_text("Próximo (→)")
                            .clicked()
                        {
                            self.current_index += 1;
                            self.page_input_buf = (self.current_index + 1).to_string();
                            self.scroll_to_index = Some(self.current_index);
                            self.skip_vertical_sync_frames = 2;
                            progress_changed = true;
                        }

                        let prev_enabled = self.current_index > 0;
                        if icons::nav_chevron_button(ui, false, prev_enabled, pal)
                            .on_hover_text("Anterior (←)")
                            .clicked()
                        {
                            self.current_index -= 1;
                            self.page_input_buf = (self.current_index + 1).to_string();
                            self.scroll_to_index = Some(self.current_index);
                            self.skip_vertical_sync_frames = 2;
                            progress_changed = true;
                        }
                    });
                });
            });

        // Rodapé minimalista: barra de progresso fina + metadados discretos + zoom
        egui::TopBottomPanel::bottom("blue_pages_reader_bottombar")
            .exact_height(40.0)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_surface)
                    .inner_margin(Margin::symmetric(16.0, 4.0)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                let bar_rect = egui::Rect::from_min_max(
                    egui::pos2(panel_rect.left() - 16.0, panel_rect.top() - 4.0),
                    egui::pos2(panel_rect.right() + 16.0, panel_rect.top() - 1.5),
                );
                let fill_w = bar_rect.width() * (percent / 100.0).clamp(0.0, 1.0);
                ui.painter()
                    .rect_filled(bar_rect, Rounding::ZERO, pal.progress_track);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height())),
                    Rounding::ZERO,
                    pal.progress_fill,
                );

                ui.horizontal_centered(|ui| {
                    let status_text = if self.document.is_epub() {
                        format!(
                            "Pág. ~{} de {}  ·  Seção {} de {}  ·  {:.1}%",
                            cur_page,
                            total_pages,
                            self.current_index + 1,
                            total,
                            percent
                        )
                    } else {
                        format!("Página {} de {}  ·  {:.1}%", cur_page, total_pages, percent)
                    };

                    ui.label(
                        RichText::new(status_text)
                            .size(12.5)
                            .color(pal.text_secondary),
                    )
                    .on_hover_text("Atalhos: Setas ←/→ navegar · F tela cheia · +/- ou Ctrl+Scroll zoom");

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let pct = (settings.zoom * 100.0).round() as i32;

                        let reset_btn = ui.add(
                            egui::Button::new(
                                RichText::new(format!("{}%", pct))
                                    .size(12.0)
                                    .color(pal.text_secondary),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(6.0)),
                        );
                        if reset_btn
                            .on_hover_text("Resetar zoom para 100% (Ctrl+0)")
                            .clicked()
                        {
                            settings.zoom = 1.0;
                        }

                        ui.scope(|ui| {
                            ui.visuals_mut().selection.bg_fill = pal.accent;
                            ui.visuals_mut().widgets.inactive.bg_fill = pal.progress_track;
                            ui.spacing_mut().slider_width = 96.0;
                            ui.add(
                                egui::Slider::new(&mut settings.zoom, 0.5..=2.2)
                                    .show_value(false)
                                    .trailing_fill(true),
                            );
                        });
                    });
                });
            });

        // Sumário lateral limpo e sem poluição visual
        if settings.show_toc_sidebar {
            egui::SidePanel::left("blue_pages_toc_sidebar")
                .exact_width(264.0)
                .frame(
                    egui::Frame::none()
                        .fill(pal.bg_surface)
                        .inner_margin(Margin::same(16.0)),
                )
                .show(ctx, |ui| {
                    let panel_rect = ui.max_rect();
                    ui.painter().line_segment(
                        [
                            egui::pos2(panel_rect.right() + 16.0, panel_rect.top() - 16.0),
                            egui::pos2(panel_rect.right() + 16.0, panel_rect.bottom() + 16.0),
                        ],
                        Stroke::new(1.0_f32, pal.border_subtle),
                    );

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Sumário")
                                .size(15.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×")
                                            .size(16.0)
                                            .color(pal.text_muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Ocultar sumário")
                                .clicked()
                            {
                                settings.show_toc_sidebar = false;
                                progress_changed = true;
                            }
                        });
                    });

                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        let page_lbl = if self.document.is_epub() {
                            format!("Pág. ~{} de {}", cur_page, total_pages)
                        } else {
                            format!("Página {} de {}", cur_page, total_pages)
                        };
                        ui.label(
                            RichText::new(page_lbl)
                                .size(12.0)
                                .color(pal.text_secondary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.0}%", percent))
                                    .size(12.5)
                                    .strong()
                                    .color(pal.accent),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    icons::draw_slim_progress_bar(
                        ui,
                        ui.available_width(),
                        3.5,
                        percent / 100.0,
                        pal,
                    );

                    ui.add_space(14.0);

                    let mut epub_jump_to: Option<usize> = None;
                    match &self.document {
                        ActiveDocument::Epub { doc, .. } => {
                            if doc.toc.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("Este EPUB não possui sumário.")
                                            .size(13.0)
                                            .color(pal.text_muted),
                                    )
                                    .wrap(),
                                );
                            } else {
                                let active_toc = doc.active_toc_index(self.current_index);
                                egui::ScrollArea::vertical()
                                    .id_salt("toc_epub_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        for (toc_idx, entry) in doc.toc.iter().enumerate() {
                                            let is_current = active_toc == Some(toc_idx);
                                            let (row_rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 32.0),
                                                Sense::click(),
                                            );

                                            let bg = if is_current {
                                                pal.accent_soft
                                            } else if resp.hovered() {
                                                pal.bg_hover
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            ui.painter().rect_filled(
                                                row_rect,
                                                Rounding::same(8.0),
                                                bg,
                                            );

                                            if is_current {
                                                let indicator = egui::Rect::from_min_size(
                                                    egui::pos2(
                                                        row_rect.left() + 2.0,
                                                        row_rect.top() + 7.0,
                                                    ),
                                                    Vec2::new(3.0, row_rect.height() - 14.0),
                                                );
                                                ui.painter().rect_filled(
                                                    indicator,
                                                    Rounding::same(2.0),
                                                    pal.accent,
                                                );
                                            }

                                            let depth_clamped = entry.depth.min(3);
                                            let indent = (depth_clamped as f32) * 12.0;
                                            let max_chars = 26usize.saturating_sub(depth_clamped * 2);
                                            let title_short = truncate_chars(&entry.title, max_chars);
                                            let text_col = if is_current {
                                                pal.text_primary
                                            } else {
                                                pal.text_secondary
                                            };

                                            ui.painter().text(
                                                egui::pos2(
                                                    row_rect.left() + 12.0 + indent,
                                                    row_rect.center().y,
                                                ),
                                                egui::Align2::LEFT_CENTER,
                                                &title_short,
                                                FontId::proportional(13.0),
                                                text_col,
                                            );

                                            let clicked = resp.clicked();
                                            if title_short != entry.title {
                                                resp.on_hover_text(&entry.title);
                                            }
                                            if clicked {
                                                epub_jump_to = Some(entry.chapter_index);
                                            }
                                        }
                                    });
                            }
                        }
                        ActiveDocument::Pdf(pdf) => {
                            let pdf_total = pdf.page_count;
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Ir para:")
                                        .size(12.5)
                                        .color(pal.text_secondary),
                                );
                                egui::Frame::none()
                                    .fill(pal.bg_input)
                                    .rounding(Rounding::same(8.0))
                                    .inner_margin(Margin::symmetric(8.0, 4.0))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.page_input_buf)
                                                .frame(false)
                                                .desired_width(44.0),
                                        );
                                    });
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Ir")
                                                .size(12.5)
                                                .color(pal.accent),
                                        )
                                        .fill(pal.accent_soft)
                                        .stroke(Stroke::NONE)
                                        .rounding(Rounding::same(8.0)),
                                    )
                                    .clicked()
                                {
                                    if let Ok(p) = self.page_input_buf.trim().parse::<usize>() {
                                        if p >= 1 && p <= pdf_total {
                                            self.current_index = p - 1;
                                            self.scroll_to_index = Some(self.current_index);
                                            self.skip_vertical_sync_frames = 2;
                                            progress_changed = true;
                                        }
                                    }
                                }
                            });
                            ui.add_space(10.0);

                            egui::ScrollArea::vertical()
                                .id_salt("toc_pdf_scroll")
                                .auto_shrink([false, false])
                                .show_rows(ui, 30.0, pdf_total, |ui, row_range| {
                                    for idx in row_range {
                                        let is_current = idx == self.current_index;
                                        let (row_rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 28.0),
                                            Sense::click(),
                                        );
                                        let bg = if is_current {
                                            pal.accent_soft
                                        } else if resp.hovered() {
                                            pal.bg_hover
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        ui.painter()
                                            .rect_filled(row_rect, Rounding::same(8.0), bg);

                                        if is_current {
                                            let indicator = egui::Rect::from_min_size(
                                                egui::pos2(row_rect.left() + 2.0, row_rect.top() + 6.0),
                                                Vec2::new(3.0, row_rect.height() - 12.0),
                                            );
                                            ui.painter().rect_filled(
                                                indicator,
                                                Rounding::same(2.0),
                                                pal.accent,
                                            );
                                        }

                                        let pct_page =
                                            ((idx + 1) as f32 / pdf_total.max(1) as f32) * 100.0;
                                        ui.painter().text(
                                            egui::pos2(row_rect.left() + 12.0, row_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            format!("Página {}", idx + 1),
                                            FontId::proportional(13.0),
                                            if is_current {
                                                pal.text_primary
                                            } else {
                                                pal.text_secondary
                                            },
                                        );
                                        ui.painter().text(
                                            egui::pos2(row_rect.right() - 10.0, row_rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            format!("{:.0}%", pct_page),
                                            FontId::proportional(11.5),
                                            pal.text_muted,
                                        );

                                        if resp.clicked() {
                                            self.current_index = idx;
                                            self.page_input_buf = (idx + 1).to_string();
                                            self.scroll_to_index = Some(idx);
                                            self.skip_vertical_sync_frames = 2;
                                            progress_changed = true;
                                        }
                                    }
                                });
                        }
                    }
                    if let Some(target_idx) = epub_jump_to {
                        self.current_index = target_idx;
                        self.page_input_buf = (target_idx + 1).to_string();
                        self.scroll_to_index = Some(target_idx);
                        self.skip_vertical_sync_frames = 2;
                        progress_changed = true;
                    }
                });
        }

        // Painel lateral DIREITO: Aparência, tema global, fontes e modo de leitura
        if self.show_settings_panel {
            egui::SidePanel::right("blue_pages_reader_settings")
                .exact_width(284.0)
                .frame(
                    egui::Frame::none()
                        .fill(pal.bg_surface)
                        .inner_margin(Margin::same(16.0)),
                )
                .show(ctx, |ui| {
                    let panel_rect = ui.max_rect();
                    ui.painter().line_segment(
                        [
                            egui::pos2(panel_rect.left() - 16.0, panel_rect.top() - 16.0),
                            egui::pos2(panel_rect.left() - 16.0, panel_rect.bottom() + 16.0),
                        ],
                        Stroke::new(1.0_f32, pal.border_subtle),
                    );

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Aparência e Leitura")
                                    .size(15.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×")
                                                .size(16.0)
                                                .color(pal.text_muted),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Fechar ajustes")
                                    .clicked()
                                {
                                    self.show_settings_panel = false;
                                }
                            });
                        });
                        ui.add_space(14.0);

                        // Modo de exibição
                        ui.label(
                            RichText::new("Modo de exibição")
                                .size(12.5)
                                .strong()
                                .color(pal.text_secondary),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let paged_sel = settings.mode == ReadingMode::Paged;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Por páginas")
                                            .size(13.0)
                                            .color(if paged_sel { pal.accent } else { pal.text_secondary }),
                                    )
                                    .fill(if paged_sel { pal.accent_soft } else { pal.bg_elevated })
                                    .stroke(Stroke::NONE)
                                    .rounding(Rounding::same(8.0)),
                                )
                                .clicked()
                            {
                                settings.mode = ReadingMode::Paged;
                                progress_changed = true;
                            }

                            let vert_sel = settings.mode == ReadingMode::Vertical;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Rolagem vertical")
                                            .size(13.0)
                                            .color(if vert_sel { pal.accent } else { pal.text_secondary }),
                                    )
                                    .fill(if vert_sel { pal.accent_soft } else { pal.bg_elevated })
                                    .stroke(Stroke::NONE)
                                    .rounding(Rounding::same(8.0)),
                                )
                                .clicked()
                            {
                                settings.mode = ReadingMode::Vertical;
                                self.scroll_to_index = Some(self.current_index);
                                self.skip_vertical_sync_frames = 2;
                                progress_changed = true;
                            }
                        });

                        ui.add_space(18.0);

                        // Tema visual harmonizado para toda a interface e leitura
                        ui.label(
                            RichText::new("Tema de cores")
                                .size(12.5)
                                .strong()
                                .color(pal.text_secondary),
                        );
                        ui.add_space(6.0);

                        for &scheme in EpubColorScheme::ALL {
                            let scheme_pal = BluePagesTheme::palette(scheme);
                            let selected = settings.epub_theme == scheme;
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 34.0),
                                Sense::click(),
                            );
                            let bg = if selected {
                                pal.accent_soft
                            } else if resp.hovered() {
                                pal.bg_hover
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, Rounding::same(8.0), bg);

                            let dot_center = egui::pos2(rect.left() + 18.0, rect.center().y);
                            ui.painter()
                                .circle_filled(dot_center, 8.0, scheme_pal.swatch_preview);
                            ui.painter().circle_stroke(
                                dot_center,
                                8.0,
                                Stroke::new(1.0_f32, scheme_pal.page_heading),
                            );

                            ui.painter().text(
                                egui::pos2(rect.left() + 36.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                scheme.label(),
                                FontId::proportional(13.5),
                                if selected {
                                    pal.accent
                                } else {
                                    pal.text_primary
                                },
                            );

                            if resp.clicked() {
                                settings.epub_theme = scheme;
                                progress_changed = true;
                            }
                            ui.add_space(3.0);
                        }

                        ui.add_space(16.0);

                        if self.document.is_epub() {
                            // Personalização de fontes do EPUB (preservada integralmente)
                            ui.label(
                                RichText::new("Fonte do livro")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(6.0);

                            for &font_choice in EpubFontChoice::ALL {
                                let selected = settings.epub_font == font_choice;
                                let family = BluePagesTheme::epub_font_family(font_choice);
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 32.0),
                                    Sense::click(),
                                );
                                let bg = if selected {
                                    pal.accent_soft
                                } else if resp.hovered() {
                                    pal.bg_hover
                                } else {
                                    Color32::TRANSPARENT
                                };
                                ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
                                ui.painter().text(
                                    egui::pos2(rect.left() + 12.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    font_choice.label(),
                                    FontId::new(14.0, family),
                                    if selected {
                                        pal.accent
                                    } else {
                                        pal.text_primary
                                    },
                                );
                                if resp.clicked() {
                                    settings.epub_font = font_choice;
                                    progress_changed = true;
                                }
                                ui.add_space(3.0);
                            }

                            ui.add_space(14.0);

                            ui.label(
                                RichText::new(format!(
                                    "Tamanho da fonte: {:.0} pt",
                                    settings.epub_font_size
                                ))
                                .size(12.5)
                                .strong()
                                .color(pal.text_secondary),
                            );
                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::Slider::new(&mut settings.epub_font_size, 13.0..=28.0)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                progress_changed = true;
                            }
                        } else if let ActiveDocument::Pdf(pdf) = &self.document {
                            ui.label(
                                RichText::new(format!("Motor PDF: {}", pdf.backend_name()))
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                        }
                    });
                });
        }

        // Área central harmonizada ao tema ativo
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.reader_bg))
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();

                match settings.mode {
                    ReadingMode::Paged => {
                        self.render_paged_mode(ctx, ui, settings, pal);

                        if self.current_index > 0
                            && draw_floating_nav_arrow(
                                ui,
                                egui::pos2(panel_rect.left() + 34.0, panel_rect.center().y),
                                false,
                                pal,
                            )
                        {
                            self.current_index -= 1;
                            self.page_input_buf = (self.current_index + 1).to_string();
                            progress_changed = true;
                        }

                        if self.current_index + 1 < total
                            && draw_floating_nav_arrow(
                                ui,
                                egui::pos2(panel_rect.right() - 34.0, panel_rect.center().y),
                                true,
                                pal,
                            )
                        {
                            self.current_index += 1;
                            self.page_input_buf = (self.current_index + 1).to_string();
                            progress_changed = true;
                        }
                    }
                    ReadingMode::Vertical => {
                        if self.render_vertical_mode(ctx, ui, settings, pal) {
                            progress_changed = true;
                        }
                    }
                }
            });

        (action, progress_changed)
    }

    fn render_paged_mode(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        settings: &ReaderSettings,
        pal: &ThemePalette,
    ) {
        let idx = self.current_index;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    match &mut self.document {
                        ActiveDocument::Pdf(pdf) => {
                            match pdf.get_or_request_page(idx, settings.zoom) {
                                PageTextureState::Ready(tex) => {
                                    let base_h = (ui.available_height() - 32.0).max(460.0);
                                    let aspect = tex.aspect_ratio();
                                    let target_h = base_h * settings.zoom;
                                    let target_w = target_h * aspect;
                                    ui.image((tex.id(), Vec2::new(target_w, target_h)));
                                }
                                PageTextureState::Loading => {
                                    ui.add_space(120.0);
                                    ui.spinner();
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(format!("Carregando página {}...", idx + 1))
                                            .color(pal.text_secondary),
                                    );
                                }
                                PageTextureState::Error(err) => {
                                    ui.label(
                                        RichText::new(format!("Erro ao renderizar página: {}", err))
                                            .color(pal.danger),
                                    );
                                }
                            }
                            pdf.prefetch(idx + 1, settings.zoom);
                            if idx > 0 {
                                pdf.prefetch(idx - 1, settings.zoom);
                            }
                        }
                        ActiveDocument::Epub {
                            doc,
                            inline_textures,
                        } => {
                            if let Some(chapter) = doc.chapters.get(idx) {
                                render_epub_chapter_card(
                                    ctx,
                                    ui,
                                    &chapter.blocks,
                                    inline_textures,
                                    settings,
                                    pal,
                                );
                            }
                        }
                    }
                    ui.add_space(24.0);
                });
            });
    }

    fn render_vertical_mode(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        settings: &ReaderSettings,
        pal: &ThemePalette,
    ) -> bool {
        let mut index_changed = false;
        let viewport_center_y = ui.clip_rect().center().y;
        let mut best_visible_idx: Option<(usize, f32)> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);

                    match &mut self.document {
                        ActiveDocument::Pdf(pdf) => {
                            let total = pdf.page_count;
                            let base_w = (760.0 * settings.zoom).clamp(360.0, 1800.0);
                            let est_h = base_w * 1.414;

                            for page_idx in 0..total {
                                let (slot_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(base_w, est_h),
                                    Sense::hover(),
                                );

                                if self.scroll_to_index == Some(page_idx) {
                                    ui.scroll_to_rect(slot_rect, Some(Align::TOP));
                                    self.scroll_to_index = None;
                                }

                                let expanded = slot_rect.expand(est_h * 0.35);
                                if ui.is_rect_visible(expanded) {
                                    match pdf.get_or_request_page(page_idx, settings.zoom) {
                                        PageTextureState::Ready(tex) => {
                                            let tex_size = tex.size_vec2();
                                            let scale = (slot_rect.width() / tex_size.x)
                                                .min(slot_rect.height() / tex_size.y);
                                            let draw_size = tex_size * scale;
                                            let img_rect = egui::Rect::from_center_size(
                                                slot_rect.center(),
                                                draw_size,
                                            );
                                            ui.painter().image(
                                                tex.id(),
                                                img_rect,
                                                egui::Rect::from_min_max(
                                                    egui::pos2(0.0, 0.0),
                                                    egui::pos2(1.0, 1.0),
                                                ),
                                                Color32::WHITE,
                                            );
                                        }
                                        PageTextureState::Loading => {
                                            ui.painter().rect_filled(
                                                slot_rect,
                                                Rounding::same(8.0),
                                                pal.bg_elevated,
                                            );
                                            ui.painter().text(
                                                slot_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                format!("Carregando página {}...", page_idx + 1),
                                                FontId::proportional(14.5),
                                                pal.text_muted,
                                            );
                                        }
                                        PageTextureState::Error(err) => {
                                            ui.painter().rect_filled(
                                                slot_rect,
                                                Rounding::same(8.0),
                                                pal.bg_elevated,
                                            );
                                            ui.painter().text(
                                                slot_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                format!("Erro pág. {}: {}", page_idx + 1, err),
                                                FontId::proportional(14.0),
                                                pal.danger,
                                            );
                                        }
                                    }

                                    let dist = (slot_rect.center().y - viewport_center_y).abs();
                                    if best_visible_idx
                                        .map(|(_, d)| dist < d)
                                        .unwrap_or(true)
                                    {
                                        best_visible_idx = Some((page_idx, dist));
                                    }
                                } else {
                                    ui.painter().rect_filled(
                                        slot_rect,
                                        Rounding::same(6.0),
                                        pal.bg_elevated,
                                    );
                                }

                                ui.add_space(settings.vertical_gap);
                            }
                        }
                        ActiveDocument::Epub {
                            doc,
                            inline_textures,
                        } => {
                            for (chap_idx, chapter) in doc.chapters.iter().enumerate() {
                                let resp = ui.scope(|ui| {
                                    render_epub_chapter_card(
                                        ctx,
                                        ui,
                                        &chapter.blocks,
                                        inline_textures,
                                        settings,
                                        pal,
                                    );
                                });

                                if self.scroll_to_index == Some(chap_idx) {
                                    ui.scroll_to_rect(resp.response.rect, Some(Align::TOP));
                                    self.scroll_to_index = None;
                                }

                                let dist = (resp.response.rect.center().y - viewport_center_y).abs();
                                if ui.is_rect_visible(resp.response.rect)
                                    && best_visible_idx.map(|(_, d)| dist < d).unwrap_or(true)
                                {
                                    best_visible_idx = Some((chap_idx, dist));
                                }

                                ui.add_space(settings.vertical_gap + 8.0);
                            }
                        }
                    }

                    ui.add_space(32.0);
                });
            });

        if self.skip_vertical_sync_frames > 0 {
            self.skip_vertical_sync_frames -= 1;
        } else if let Some((vis_idx, _)) = best_visible_idx {
            if vis_idx != self.current_index {
                self.current_index = vis_idx;
                self.page_input_buf = (vis_idx + 1).to_string();
                index_changed = true;
            }
        }

        index_changed
    }
}

fn render_epub_chapter_card(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    blocks: &[EpubBlock],
    inline_textures: &mut HashMap<String, egui::TextureHandle>,
    settings: &ReaderSettings,
    pal: &ThemePalette,
) {
    let col_width = (740.0 * settings.zoom).clamp(420.0, 1280.0);
    let font_size = settings.epub_font_size * settings.zoom.clamp(0.85, 1.5);
    let family = BluePagesTheme::epub_font_family(settings.epub_font);

    egui::Frame::none()
        .fill(pal.page_bg)
        .rounding(Rounding::same(12.0))
        .stroke(Stroke::new(1.0_f32, pal.page_border))
        .inner_margin(Margin::symmetric(44.0, 36.0))
        .show(ui, |ui| {
            ui.set_width(col_width);
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                for (block_idx, block) in blocks.iter().enumerate() {
                    match block {
                        EpubBlock::Heading { level, text } => {
                            if block_idx > 0 {
                                ui.add_space(12.0);
                            }
                            let scale = match level {
                                1 => 1.45,
                                2 => 1.28,
                                _ => 1.15,
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(text)
                                        .font(FontId::new(font_size * scale, family.clone()))
                                        .strong()
                                        .color(pal.page_heading),
                                )
                                .wrap(),
                            );
                            ui.add_space(10.0);
                        }
                        EpubBlock::Paragraph(text) => {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(text)
                                        .font(FontId::new(font_size, family.clone()))
                                        .color(pal.page_text),
                                )
                                .wrap(),
                            );
                            ui.add_space(12.0);
                        }
                        EpubBlock::Image {
                            id,
                            rgba,
                            width,
                            height,
                        } => {
                            let tex = inline_textures
                                .entry(id.clone())
                                .or_insert_with(|| {
                                    let img = egui::ColorImage::from_rgba_unmultiplied(
                                        [*width, *height],
                                        rgba,
                                    );
                                    ctx.load_texture(id, img, egui::TextureOptions::LINEAR)
                                })
                                .clone();

                            let max_w = col_width - 24.0;
                            let tex_size = tex.size_vec2();
                            let scale = (max_w / tex_size.x).min(1.0);
                            ui.vertical_centered(|ui| {
                                ui.image((tex.id(), tex_size * scale));
                            });
                            ui.add_space(14.0);
                        }
                    }
                }
            });
        });
}

fn draw_toolbar_divider(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 18.0), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
        Stroke::new(1.0_f32, color),
    );
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        format!("{}…", s.chars().take(max_chars).collect::<String>())
    } else {
        s.to_string()
    }
}

/// Botão circular flutuante de navegação lateral com chevron vetorial fino.
fn draw_floating_nav_arrow(
    ui: &mut egui::Ui,
    center: egui::Pos2,
    forward: bool,
    pal: &ThemePalette,
) -> bool {
    let radius = 19.0;
    let rect = egui::Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    let id = ui.make_persistent_id(if forward {
        "floating_arrow_next"
    } else {
        "floating_arrow_prev"
    });
    let response = ui.interact(rect, id, Sense::click());

    let bg = if response.hovered() {
        pal.floating_bg_hover
    } else {
        pal.floating_bg
    };

    ui.painter().circle_filled(center, radius, bg);
    let fg = if response.hovered() {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    let stroke = Stroke::new(1.8_f32, fg);
    if forward {
        ui.painter().line_segment(
            [
                egui::pos2(center.x - 3.0, center.y - 6.0),
                egui::pos2(center.x + 3.0, center.y),
            ],
            stroke,
        );
        ui.painter().line_segment(
            [
                egui::pos2(center.x + 3.0, center.y),
                egui::pos2(center.x - 3.0, center.y + 6.0),
            ],
            stroke,
        );
    } else {
        ui.painter().line_segment(
            [
                egui::pos2(center.x + 3.0, center.y - 6.0),
                egui::pos2(center.x - 3.0, center.y),
            ],
            stroke,
        );
        ui.painter().line_segment(
            [
                egui::pos2(center.x - 3.0, center.y),
                egui::pos2(center.x + 3.0, center.y + 6.0),
            ],
            stroke,
        );
    }

    response.clicked()
}
