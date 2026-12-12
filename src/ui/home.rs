use crate::state::{LibraryState, RecentBook};
use crate::theme::{BluePagesTheme, ThemePalette};
use crate::ui::icons;
use egui::{Align, Color32, Layout, Margin, RichText, Rounding, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;

pub enum HomeAction {
    None,
    OpenFileDialog,
    OpenBook(PathBuf),
    RemoveBook(PathBuf),
}

pub struct HomeView {
    pub search_query: String,
    pub active_tab: HomeTab,
    pub featured_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeTab {
    Inicio,
    Biblioteca,
}

impl Default for HomeView {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            active_tab: HomeTab::Inicio,
            featured_index: 0,
        }
    }
}

impl HomeView {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        library: &LibraryState,
        cover_textures: &HashMap<PathBuf, egui::TextureHandle>,
        app_icon: Option<&egui::TextureHandle>,
        error_banner: Option<&str>,
        pal: &ThemePalette,
    ) -> HomeAction {
        let mut action = HomeAction::None;

        // Barra superior minimalista harmonizada ao tema ativo
        egui::TopBottomPanel::top("blue_pages_home_navbar")
            .exact_height(58.0)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_surface)
                    .inner_margin(Margin::symmetric(24.0, 10.0)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(panel_rect.left() - 24.0, panel_rect.bottom() + 10.0),
                        egui::pos2(panel_rect.right() + 24.0, panel_rect.bottom() + 10.0),
                    ],
                    Stroke::new(1.0_f32, pal.border_subtle),
                );

                ui.horizontal_centered(|ui| {
                    if let Some(icon) = app_icon {
                        ui.image((icon.id(), Vec2::splat(30.0)));
                        ui.add_space(6.0);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(
                            RichText::new("BLUE")
                                .size(18.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new("PAGES")
                                .size(18.5)
                                .strong()
                                .color(pal.accent),
                        );
                    });

                    ui.add_space(28.0);

                    if nav_tab(ui, "Início", self.active_tab == HomeTab::Inicio, pal) {
                        self.active_tab = HomeTab::Inicio;
                    }
                    ui.add_space(16.0);
                    if nav_tab(ui, "Biblioteca", self.active_tab == HomeTab::Biblioteca, pal) {
                        self.active_tab = HomeTab::Biblioteca;
                    }

                    ui.add_space(28.0);

                    // Barra de busca limpa sem borda agressiva
                    egui::Frame::none()
                        .fill(pal.bg_input)
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .inner_margin(Margin::symmetric(12.0, 5.0))
                        .show(ui, |ui| {
                            ui.set_min_width(220.0);
                            ui.set_max_width(340.0);
                            ui.horizontal(|ui| {
                                icons::draw_search_icon(ui, pal.text_muted);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.search_query)
                                        .hint_text("Buscar obras, autores...")
                                        .frame(false)
                                        .desired_width(240.0),
                                );
                                if !self.search_query.is_empty()
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("×").color(pal.text_secondary),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                {
                                    self.search_query.clear();
                                }
                            });
                        });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let open_btn = ui.add_sized(
                            [160.0, 34.0],
                            BluePagesTheme::primary_button("+ Abrir livro", pal),
                        );
                        if open_btn.clicked() {
                            action = HomeAction::OpenFileDialog;
                        }
                    });
                });
            });

        // Área principal com rolagem
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_canvas)
                    .inner_margin(Margin::symmetric(28.0, 24.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(err) = error_banner {
                            egui::Frame::none()
                                .fill(pal.danger_bg)
                                .rounding(Rounding::same(10.0))
                                .stroke(Stroke::new(1.0_f32, pal.danger))
                                .inner_margin(Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("Aviso: {}", err))
                                            .color(pal.danger_text),
                                    );
                                });
                            ui.add_space(16.0);
                        }

                        let query = self.search_query.trim().to_lowercase();
                        let filtered: Vec<&RecentBook> = library
                            .recent_books
                            .iter()
                            .filter(|b| {
                                query.is_empty()
                                    || b.title.to_lowercase().contains(&query)
                                    || b.author.to_lowercase().contains(&query)
                                    || b.format.label().to_lowercase().contains(&query)
                            })
                            .collect();

                        if library.recent_books.is_empty() {
                            if let HomeAction::OpenFileDialog = draw_empty_state(ui, app_icon, pal) {
                                action = HomeAction::OpenFileDialog;
                            }
                            return;
                        }

                        if self.active_tab == HomeTab::Inicio && !filtered.is_empty() {
                            let max_featured = filtered.len().min(5);
                            if self.featured_index >= max_featured {
                                self.featured_index = 0;
                            }
                            let featured = filtered[self.featured_index];

                            if let Some(path) = draw_hero_section(
                                ui,
                                featured,
                                cover_textures,
                                max_featured,
                                &mut self.featured_index,
                                pal,
                            ) {
                                action = HomeAction::OpenBook(path);
                            }

                            ui.add_space(28.0);
                        }

                        ui.horizontal(|ui| {
                            let heading = if self.active_tab == HomeTab::Inicio {
                                "Continuar lendo"
                            } else {
                                "Todas as leituras recentes"
                            };
                            ui.label(
                                RichText::new(heading)
                                    .size(19.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("({})", filtered.len()))
                                    .size(13.5)
                                    .color(pal.text_muted),
                            );
                        });

                        ui.add_space(14.0);

                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("Nenhuma obra encontrada para essa busca.")
                                    .color(pal.text_secondary),
                            );
                        } else {
                            let avail_w = ui.available_width();
                            let gap = 16.0_f32;
                            let card_w = 340.0_f32.min(avail_w);
                            let cols = ((avail_w + gap) / (card_w + gap)).floor().max(1.0) as usize;

                            for row_books in filtered.chunks(cols) {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for book in row_books {
                                        let card_action = draw_continue_reading_card(
                                            ui,
                                            book,
                                            cover_textures,
                                            card_w,
                                            pal,
                                        );
                                        match card_action {
                                            HomeAction::None => {}
                                            other => action = other,
                                        }
                                    }
                                });
                                ui.add_space(gap);
                            }
                        }
                    });
            });

        action
    }
}

fn nav_tab(ui: &mut egui::Ui, label: &str, active: bool, pal: &ThemePalette) -> bool {
    let text_color = if active {
        pal.text_primary
    } else {
        pal.text_secondary
    };

    ui.vertical(|ui| {
        let btn = ui.add(
            egui::Button::new(RichText::new(label).size(14.0).color(text_color).strong())
                .frame(false),
        );
        if active {
            let rect = btn.rect;
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left(), rect.bottom() + 4.0),
                    egui::pos2(rect.right(), rect.bottom() + 4.0),
                ],
                Stroke::new(2.0_f32, pal.accent),
            );
        }
        btn.clicked()
    })
    .inner
}

fn draw_hero_section(
    ui: &mut egui::Ui,
    book: &RecentBook,
    cover_textures: &HashMap<PathBuf, egui::TextureHandle>,
    carousel_count: usize,
    featured_index: &mut usize,
    pal: &ThemePalette,
) -> Option<PathBuf> {
    let mut open_path = None;
    let total_w = ui.available_width();
    let left_w = (total_w * 0.50).clamp(300.0, 620.0);
    let right_w = (total_w - left_w - 32.0).max(260.0);
    let banner_h = 300.0;

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(left_w);

            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(left_w, banner_h), Sense::click());
            let painter = ui.painter_at(rect);

            painter.rect_filled(rect, Rounding::same(14.0), pal.bg_elevated);
            painter.rect_stroke(
                rect,
                Rounding::same(14.0),
                Stroke::new(1.0_f32, pal.border_subtle),
            );

            if let Some(tex) = cover_textures.get(&book.path) {
                let tex_size = tex.size_vec2();
                let scale = (rect.width() / tex_size.x).min(rect.height() / tex_size.y);
                let draw_size = tex_size * scale;
                let img_rect = egui::Rect::from_center_size(rect.center(), draw_size);
                painter.image(
                    tex.id(),
                    img_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.text(
                    rect.center() - Vec2::new(0.0, 14.0),
                    egui::Align2::CENTER_CENTER,
                    book.format.label(),
                    egui::FontId::proportional(34.0),
                    pal.accent,
                );
                painter.text(
                    rect.center() + Vec2::new(0.0, 24.0),
                    egui::Align2::CENTER_CENTER,
                    &book.title,
                    egui::FontId::proportional(17.0),
                    pal.text_secondary,
                );
            }

            if response.clicked() {
                open_path = Some(book.path.clone());
            }

            if carousel_count > 1 {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for i in 0..carousel_count {
                        let is_active = i == *featured_index;
                        let size = if is_active {
                            Vec2::new(20.0, 4.0)
                        } else {
                            Vec2::new(6.0, 4.0)
                        };
                        let (dot_rect, dot_resp) = ui.allocate_exact_size(size, Sense::click());
                        let color = if is_active {
                            pal.accent
                        } else {
                            pal.text_muted
                        };
                        ui.painter()
                            .rect_filled(dot_rect, Rounding::same(2.0), color);
                        if dot_resp.clicked() {
                            *featured_index = i;
                        }
                    }
                });
            }
        });

        ui.add_space(32.0);

        ui.vertical(|ui| {
            ui.set_width(right_w);
            ui.add_space(10.0);
            ui.label(
                RichText::new(format!("Leitura recente · {}", book.format.label()))
                    .size(12.5)
                    .color(pal.accent),
            );

            ui.add_space(6.0);

            ui.add(
                egui::Label::new(
                    RichText::new(&book.title)
                        .size(28.0)
                        .strong()
                        .color(pal.text_primary),
                )
                .wrap(),
            );

            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("por ")
                        .size(13.5)
                        .color(pal.text_secondary),
                );
                ui.label(
                    RichText::new(&book.author)
                        .size(13.5)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.label(RichText::new("  ·  ").color(pal.text_muted));
                ui.label(
                    RichText::new(book.progress_label())
                        .size(13.5)
                        .color(pal.text_secondary),
                );
            });

            ui.add_space(14.0);

            let desc = if book.description.chars().count() > 220 {
                format!(
                    "{}...",
                    book.description.chars().take(220).collect::<String>()
                )
            } else {
                book.description.clone()
            };

            ui.add(
                egui::Label::new(
                    RichText::new(desc)
                        .size(14.0)
                        .color(pal.text_secondary),
                )
                .wrap(),
            );

            ui.add_space(22.0);

            let cta_label = if book.current_index == 0 {
                "Ler agora"
            } else {
                "Continuar leitura"
            };

            let cta = icons::primary_play_button(ui, Vec2::new(200.0, 42.0), cta_label, pal);
            if cta.clicked() {
                open_path = Some(book.path.clone());
            }
        });
    });

    open_path
}

fn draw_continue_reading_card(
    ui: &mut egui::Ui,
    book: &RecentBook,
    cover_textures: &HashMap<PathBuf, egui::TextureHandle>,
    card_width: f32,
    pal: &ThemePalette,
) -> HomeAction {
    let mut action = HomeAction::None;
    let inner_w = (card_width - 32.0).max(200.0);
    let thumb_w = 64.0_f32;
    let thumb_h = 94.0_f32;
    let text_col_w = (inner_w - thumb_w - 14.0).max(120.0);

    BluePagesTheme::card_frame(pal).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(inner_w);

            ui.horizontal(|ui| {
                ui.set_width(inner_w);
                egui::Frame::none()
                    .fill(pal.accent_soft)
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(8.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(book.format.label())
                                .size(11.0)
                                .strong()
                                .color(pal.accent),
                        );
                    });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let remove_btn = ui.add(
                        egui::Button::new(
                            RichText::new("×")
                                .size(15.5)
                                .color(pal.text_muted),
                        )
                        .frame(false),
                    );
                    if remove_btn
                        .on_hover_text("Remover das leituras recentes")
                        .clicked()
                    {
                        action = HomeAction::RemoveBook(book.path.clone());
                    }
                });
            });

            ui.add_space(10.0);

            ui.horizontal_top(|ui| {
                ui.set_width(inner_w);

                let (thumb_rect, thumb_resp) =
                    ui.allocate_exact_size(Vec2::new(thumb_w, thumb_h), Sense::click());
                let painter = ui.painter_at(thumb_rect);
                painter.rect_filled(thumb_rect, Rounding::same(8.0), pal.bg_input);

                if let Some(tex) = cover_textures.get(&book.path) {
                    let tex_size = tex.size_vec2();
                    let scale =
                        (thumb_rect.width() / tex_size.x).min(thumb_rect.height() / tex_size.y);
                    let draw_size = tex_size * scale;
                    let img_rect = egui::Rect::from_center_size(thumb_rect.center(), draw_size);
                    painter.image(
                        tex.id(),
                        img_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    painter.text(
                        thumb_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        book.format.label(),
                        egui::FontId::proportional(13.5),
                        pal.accent,
                    );
                }

                if thumb_resp.clicked() {
                    action = HomeAction::OpenBook(book.path.clone());
                }

                ui.add_space(12.0);

                ui.vertical(|ui| {
                    ui.set_width(text_col_w);
                    ui.set_min_height(thumb_h);

                    let clean_title = if book.title.chars().count() > 42 {
                        format!("{}…", book.title.chars().take(42).collect::<String>())
                    } else {
                        book.title.clone()
                    };

                    ui.add(
                        egui::Label::new(
                            RichText::new(clean_title)
                                .size(14.5)
                                .strong()
                                .color(pal.text_primary),
                        )
                        .wrap(),
                    );

                    ui.add_space(4.0);

                    ui.label(
                        RichText::new(book.progress_label())
                            .size(12.0)
                            .color(pal.text_secondary),
                    );

                    ui.add_space(12.0);

                    icons::draw_slim_progress_bar(
                        ui,
                        text_col_w,
                        3.5,
                        book.progress_fraction(),
                        pal,
                    );
                });
            });

            ui.add_space(14.0);

            let btn = icons::primary_play_button(ui, Vec2::new(inner_w, 36.0), "Continuar", pal);
            if btn.clicked() {
                action = HomeAction::OpenBook(book.path.clone());
            }
        });
    });

    action
}

fn draw_empty_state(
    ui: &mut egui::Ui,
    app_icon: Option<&egui::TextureHandle>,
    pal: &ThemePalette,
) -> HomeAction {
    let mut action = HomeAction::None;

    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        BluePagesTheme::card_frame(pal).show(ui, |ui| {
            ui.set_max_width(520.0);
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                if let Some(icon) = app_icon {
                    ui.image((icon.id(), Vec2::splat(68.0)));
                    ui.add_space(12.0);
                }
                ui.label(
                    RichText::new("Blue Pages")
                        .size(24.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Arraste um arquivo .epub ou .pdf para esta janela ou clique no botão abaixo para começar a ler. Suas leituras recentes aparecerão automaticamente aqui.",
                        )
                        .size(14.0)
                        .color(pal.text_secondary),
                    )
                    .wrap(),
                );
                ui.add_space(22.0);
                if icons::primary_play_button(
                    ui,
                    Vec2::new(220.0, 42.0),
                    "Abrir primeiro livro",
                    pal,
                )
                .clicked()
                {
                    action = HomeAction::OpenFileDialog;
                }
                ui.add_space(12.0);
            });
        });
    });

    action
}
