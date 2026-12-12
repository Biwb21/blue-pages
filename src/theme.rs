use crate::state::{EpubColorScheme, EpubFontChoice};
use egui::{
    Color32, FontData, FontDefinitions, FontFamily, FontId, Margin, Rounding, Stroke, TextStyle,
    Visuals,
};

const FONT_CALADEA: &[u8] = include_bytes!("../assets/fonts/Caladea-Regular.ttf");
const FONT_CARLITO: &[u8] = include_bytes!("../assets/fonts/Carlito-Regular.ttf");
const FONT_LIBERATION_SERIF: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf");
const FONT_DEJAVU_SERIF: &[u8] = include_bytes!("../assets/fonts/DejaVuSerif.ttf");
const FONT_LIBERATION_MONO: &[u8] = include_bytes!("../assets/fonts/LiberationMono-Regular.ttf");

/// Paleta unificada para toda a interface e área de leitura do Blue Pages,
/// derivada do tema escolhido pelo usuário para evitar contrastes duros.
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    // Superfícies de interface
    pub bg_canvas: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub bg_hover: Color32,
    pub bg_input: Color32,
    pub border_subtle: Color32,
    // Tipografia e acentos
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    // Progresso e alertas
    pub progress_track: Color32,
    pub progress_fill: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub danger_text: Color32,
    // Superfícies de leitura
    pub reader_bg: Color32,
    pub page_bg: Color32,
    pub page_border: Color32,
    pub page_text: Color32,
    pub page_heading: Color32,
    pub swatch_preview: Color32,
    pub floating_bg: Color32,
    pub floating_bg_hover: Color32,
}

/// Tema centralizado do Blue Pages (identidade visual fosca e minimalista da suíte Daijiro).
pub struct BluePagesTheme;

impl BluePagesTheme {
    /// Registra as 5 fontes TrueType embutidas para personalização de leitura de EPUBs.
    pub fn install_fonts(ctx: &egui::Context) {
        let mut fonts = FontDefinitions::default();

        let bundled: &[(&str, &[u8])] = &[
            ("caladea", FONT_CALADEA),
            ("carlito", FONT_CARLITO),
            ("liberation_serif", FONT_LIBERATION_SERIF),
            ("dejavu_serif", FONT_DEJAVU_SERIF),
            ("liberation_mono", FONT_LIBERATION_MONO),
        ];

        for (name, bytes) in bundled {
            fonts
                .font_data
                .insert((*name).to_string(), FontData::from_static(bytes));
            fonts.families.insert(
                FontFamily::Name((*name).into()),
                vec![(*name).to_string(), "Ubuntu-Light".to_string()],
            );
        }

        ctx.set_fonts(fonts);
    }

    pub fn epub_font_family(choice: EpubFontChoice) -> FontFamily {
        match choice {
            EpubFontChoice::DefaultSans => FontFamily::Proportional,
            EpubFontChoice::Caladea => FontFamily::Name("caladea".into()),
            EpubFontChoice::Carlito => FontFamily::Name("carlito".into()),
            EpubFontChoice::LiberationSerif => FontFamily::Name("liberation_serif".into()),
            EpubFontChoice::DejaVuSerif => FontFamily::Name("dejavu_serif".into()),
            EpubFontChoice::LiberationMono => FontFamily::Name("liberation_mono".into()),
        }
    }

    pub fn palette(scheme: EpubColorScheme) -> ThemePalette {
        match scheme {
            // Padrão: estilo escuro fosco / Catppuccin Mocha (Daijiro)
            EpubColorScheme::DarkBlue => ThemePalette {
                is_dark: true,
                bg_canvas: Color32::from_rgb(30, 30, 46),     // #1E1E2E
                bg_surface: Color32::from_rgb(24, 24, 37),    // #181825
                bg_elevated: Color32::from_rgb(38, 38, 56),   // #262638
                bg_hover: Color32::from_rgb(49, 50, 68),      // #313244
                bg_input: Color32::from_rgb(35, 35, 52),      // #232334
                border_subtle: Color32::from_rgb(49, 50, 68), // #313244
                text_primary: Color32::from_rgb(205, 214, 244),   // #CDD6F4
                text_secondary: Color32::from_rgb(166, 173, 200), // #A6ADC8
                text_muted: Color32::from_rgb(108, 112, 134),     // #6C7086
                accent: Color32::from_rgb(137, 180, 250),         // #89B4FA
                accent_hover: Color32::from_rgb(156, 194, 251),   // #9CC2FB
                accent_soft: Color32::from_rgb(41, 49, 73),
                accent_text: Color32::from_rgb(30, 30, 46),
                progress_track: Color32::from_rgb(49, 50, 68),
                progress_fill: Color32::from_rgb(137, 180, 250),
                danger: Color32::from_rgb(243, 139, 168),
                danger_bg: Color32::from_rgb(58, 34, 46),
                danger_text: Color32::from_rgb(245, 194, 211),
                reader_bg: Color32::from_rgb(24, 24, 37),
                page_bg: Color32::from_rgb(30, 30, 46),
                page_border: Color32::from_rgb(44, 45, 63),
                page_text: Color32::from_rgb(205, 214, 244),
                page_heading: Color32::from_rgb(137, 180, 250),
                swatch_preview: Color32::from_rgb(30, 30, 46),
                floating_bg: Color32::from_rgba_unmultiplied(38, 38, 56, 205),
                floating_bg_hover: Color32::from_rgba_unmultiplied(59, 61, 84, 235),
            },
            EpubColorScheme::Amoled => ThemePalette {
                is_dark: true,
                bg_canvas: Color32::from_rgb(8, 9, 12),
                bg_surface: Color32::from_rgb(13, 14, 19),
                bg_elevated: Color32::from_rgb(21, 23, 31),
                bg_hover: Color32::from_rgb(31, 34, 46),
                bg_input: Color32::from_rgb(17, 19, 26),
                border_subtle: Color32::from_rgb(32, 35, 46),
                text_primary: Color32::from_rgb(203, 211, 227),
                text_secondary: Color32::from_rgb(148, 158, 178),
                text_muted: Color32::from_rgb(96, 104, 124),
                accent: Color32::from_rgb(122, 168, 248),
                accent_hover: Color32::from_rgb(145, 185, 252),
                accent_soft: Color32::from_rgb(28, 40, 64),
                accent_text: Color32::from_rgb(10, 12, 18),
                progress_track: Color32::from_rgb(32, 35, 46),
                progress_fill: Color32::from_rgb(122, 168, 248),
                danger: Color32::from_rgb(243, 139, 168),
                danger_bg: Color32::from_rgb(48, 24, 34),
                danger_text: Color32::from_rgb(245, 194, 211),
                reader_bg: Color32::from_rgb(6, 7, 10),
                page_bg: Color32::from_rgb(12, 13, 18),
                page_border: Color32::from_rgb(30, 33, 44),
                page_text: Color32::from_rgb(203, 211, 227),
                page_heading: Color32::from_rgb(122, 168, 248),
                swatch_preview: Color32::from_rgb(12, 13, 18),
                floating_bg: Color32::from_rgba_unmultiplied(24, 27, 36, 210),
                floating_bg_hover: Color32::from_rgba_unmultiplied(41, 46, 62, 235),
            },
            EpubColorScheme::Sepia => ThemePalette {
                is_dark: false,
                bg_canvas: Color32::from_rgb(236, 226, 204),
                bg_surface: Color32::from_rgb(229, 217, 192),
                bg_elevated: Color32::from_rgb(243, 235, 217),
                bg_hover: Color32::from_rgb(219, 205, 177),
                bg_input: Color32::from_rgb(240, 231, 210),
                border_subtle: Color32::from_rgb(206, 191, 161),
                text_primary: Color32::from_rgb(58, 45, 30),
                text_secondary: Color32::from_rgb(105, 86, 62),
                text_muted: Color32::from_rgb(142, 123, 98),
                accent: Color32::from_rgb(142, 86, 46),
                accent_hover: Color32::from_rgb(124, 73, 38),
                accent_soft: Color32::from_rgb(217, 200, 170),
                accent_text: Color32::from_rgb(250, 244, 232),
                progress_track: Color32::from_rgb(209, 194, 165),
                progress_fill: Color32::from_rgb(142, 86, 46),
                danger: Color32::from_rgb(185, 58, 48),
                danger_bg: Color32::from_rgb(242, 218, 210),
                danger_text: Color32::from_rgb(125, 34, 28),
                reader_bg: Color32::from_rgb(232, 221, 198),
                page_bg: Color32::from_rgb(247, 240, 223),
                page_border: Color32::from_rgb(212, 198, 169),
                page_text: Color32::from_rgb(58, 45, 30),
                page_heading: Color32::from_rgb(142, 86, 46),
                swatch_preview: Color32::from_rgb(247, 240, 223),
                floating_bg: Color32::from_rgba_unmultiplied(222, 209, 182, 215),
                floating_bg_hover: Color32::from_rgba_unmultiplied(206, 190, 159, 240),
            },
            EpubColorScheme::Light => ThemePalette {
                is_dark: false,
                bg_canvas: Color32::from_rgb(239, 241, 245),   // #EFF1F5
                bg_surface: Color32::from_rgb(230, 233, 239),  // #E6E9EF
                bg_elevated: Color32::from_rgb(248, 249, 252), // #F8F9FC
                bg_hover: Color32::from_rgb(220, 224, 232),    // #DCE0E8
                bg_input: Color32::from_rgb(244, 246, 250),
                border_subtle: Color32::from_rgb(213, 218, 228),
                text_primary: Color32::from_rgb(76, 79, 105),   // #4C4F69
                text_secondary: Color32::from_rgb(108, 111, 133), // #6C6F85
                text_muted: Color32::from_rgb(140, 143, 161),   // #8C8FA1
                accent: Color32::from_rgb(79, 122, 232),
                accent_hover: Color32::from_rgb(63, 106, 216),
                accent_soft: Color32::from_rgb(214, 226, 250),
                accent_text: Color32::from_rgb(255, 255, 255),
                progress_track: Color32::from_rgb(213, 218, 228),
                progress_fill: Color32::from_rgb(79, 122, 232),
                danger: Color32::from_rgb(210, 15, 57),
                danger_bg: Color32::from_rgb(249, 226, 231),
                danger_text: Color32::from_rgb(148, 18, 46),
                reader_bg: Color32::from_rgb(230, 233, 239),
                page_bg: Color32::from_rgb(250, 251, 253),
                page_border: Color32::from_rgb(213, 218, 228),
                page_text: Color32::from_rgb(64, 68, 92),
                page_heading: Color32::from_rgb(63, 106, 216),
                swatch_preview: Color32::from_rgb(250, 251, 253),
                floating_bg: Color32::from_rgba_unmultiplied(230, 233, 239, 220),
                floating_bg_hover: Color32::from_rgba_unmultiplied(212, 217, 227, 242),
            },
            EpubColorScheme::SlateNight => ThemePalette {
                is_dark: true,
                bg_canvas: Color32::from_rgb(30, 36, 48),
                bg_surface: Color32::from_rgb(24, 29, 39),
                bg_elevated: Color32::from_rgb(38, 46, 61),
                bg_hover: Color32::from_rgb(49, 59, 77),
                bg_input: Color32::from_rgb(34, 41, 55),
                border_subtle: Color32::from_rgb(52, 63, 82),
                text_primary: Color32::from_rgb(216, 224, 238),
                text_secondary: Color32::from_rgb(156, 170, 192),
                text_muted: Color32::from_rgb(107, 121, 145),
                accent: Color32::from_rgb(126, 178, 244),
                accent_hover: Color32::from_rgb(148, 193, 248),
                accent_soft: Color32::from_rgb(42, 57, 82),
                accent_text: Color32::from_rgb(20, 26, 36),
                progress_track: Color32::from_rgb(52, 63, 82),
                progress_fill: Color32::from_rgb(126, 178, 244),
                danger: Color32::from_rgb(243, 139, 168),
                danger_bg: Color32::from_rgb(58, 36, 48),
                danger_text: Color32::from_rgb(245, 194, 211),
                reader_bg: Color32::from_rgb(26, 31, 42),
                page_bg: Color32::from_rgb(35, 42, 56),
                page_border: Color32::from_rgb(52, 63, 82),
                page_text: Color32::from_rgb(216, 224, 238),
                page_heading: Color32::from_rgb(126, 178, 244),
                swatch_preview: Color32::from_rgb(35, 42, 56),
                floating_bg: Color32::from_rgba_unmultiplied(38, 46, 61, 205),
                floating_bg_hover: Color32::from_rgba_unmultiplied(61, 73, 95, 235),
            },
        }
    }

    /// Centraliza `egui::Visuals` e `egui::Style` com estética limpa, botões planos e scrollbars finas.
    pub fn apply(ctx: &egui::Context, scheme: EpubColorScheme) {
        let pal = Self::palette(scheme);
        let mut style = (*ctx.style()).clone();

        let mut visuals = if pal.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.panel_fill = pal.bg_canvas;
        visuals.window_fill = pal.bg_surface;
        visuals.extreme_bg_color = pal.bg_input;
        visuals.faint_bg_color = pal.bg_elevated;
        visuals.override_text_color = None;

        visuals.selection.bg_fill = pal.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent);

        visuals.window_rounding = Rounding::same(12.0);
        visuals.menu_rounding = Rounding::same(10.0);
        visuals.window_stroke = Stroke::new(1.0_f32, pal.border_subtle);
        visuals.popup_shadow = egui::epaint::Shadow::NONE;
        visuals.window_shadow = egui::epaint::Shadow::NONE;

        visuals.widgets.noninteractive.bg_fill = pal.bg_surface;
        visuals.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
        visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

        // Estilo ghost / plano para controles inativos (sem bordas agressivas)
        visuals.widgets.inactive.bg_fill = pal.bg_elevated;
        visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_secondary);
        visuals.widgets.inactive.rounding = Rounding::same(8.0);
        visuals.widgets.inactive.expansion = 0.0;

        visuals.widgets.hovered.bg_fill = pal.bg_hover;
        visuals.widgets.hovered.weak_bg_fill = pal.bg_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::NONE;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
        visuals.widgets.hovered.rounding = Rounding::same(8.0);
        visuals.widgets.hovered.expansion = 0.0;

        visuals.widgets.active.bg_fill = pal.accent_soft;
        visuals.widgets.active.weak_bg_fill = pal.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::NONE;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.accent);
        visuals.widgets.active.rounding = Rounding::same(8.0);
        visuals.widgets.active.expansion = 0.0;

        visuals.widgets.open.bg_fill = pal.bg_elevated;
        visuals.widgets.open.weak_bg_fill = pal.bg_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
        visuals.widgets.open.rounding = Rounding::same(8.0);

        style.visuals = visuals;

        // Respiro visual e espaçamento consistente
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.window_margin = Margin::same(16.0);
        style.spacing.menu_margin = Margin::same(10.0);
        style.spacing.slider_width = 110.0;

        // Scrollbars finas e discretas
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating_width = 3.0;
        style.spacing.scroll.handle_min_length = 28.0;
        style.spacing.scroll.bar_inner_margin = 4.0;
        style.spacing.scroll.bar_outer_margin = 2.0;

        // Hierarquia tipográfica clara para a UI
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(22.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(14.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(13.5, FontFamily::Monospace),
        );

        ctx.set_style(style);
    }

    pub fn primary_button<'a>(text: &'a str, pal: &ThemePalette) -> egui::Button<'a> {
        egui::Button::new(
            egui::RichText::new(text)
                .color(pal.accent_text)
                .strong()
                .size(13.5),
        )
        .fill(pal.accent)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(10.0))
    }

    pub fn card_frame(pal: &ThemePalette) -> egui::Frame {
        egui::Frame::none()
            .fill(pal.bg_elevated)
            .rounding(Rounding::same(12.0))
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .inner_margin(Margin::same(16.0))
    }
}

#[cfg(test)]
mod tests {
    use super::BluePagesTheme;
    use crate::state::EpubColorScheme;

    #[test]
    fn palettes_preserve_dark_and_light_polarity() {
        assert!(BluePagesTheme::palette(EpubColorScheme::DarkBlue).is_dark);
        assert!(BluePagesTheme::palette(EpubColorScheme::Amoled).is_dark);
        assert!(BluePagesTheme::palette(EpubColorScheme::SlateNight).is_dark);
        assert!(!BluePagesTheme::palette(EpubColorScheme::Sepia).is_dark);
        assert!(!BluePagesTheme::palette(EpubColorScheme::Light).is_dark);
    }
}
