use epub::doc::{EpubDoc, NavPoint};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone)]
pub enum EpubBlock {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(String),
    Image {
        id: String,
        rgba: Vec<u8>,
        width: usize,
        height: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpubTocEntry {
    pub title: String,
    pub chapter_index: usize,
    pub depth: usize,
}

#[derive(Clone)]
pub struct EpubChapter {
    pub title: Option<String>,
    pub blocks: Vec<EpubBlock>,
}

pub struct EpubDocument {
    pub path: PathBuf,
    pub title: String,
    pub author: String,
    pub description: String,
    pub chapters: Vec<EpubChapter>,
    pub toc: Vec<EpubTocEntry>,
    pub cover_bytes: Option<Vec<u8>>,
}

impl EpubDocument {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut doc = EpubDoc::new(path).map_err(|e| format!("Falha ao abrir EPUB: {}", e))?;

        let fallback_title = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Livro sem título".to_string());

        let title = doc
            .mdata("title")
            .map(|m| m.value.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback_title);

        let author = doc
            .mdata("creator")
            .map(|m| m.value.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Autor desconhecido".to_string());

        let description = doc
            .mdata("description")
            .map(|m| strip_html_tags(&m.value))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Livro em formato EPUB pronto para leitura.".to_string());

        let cover_bytes = doc.get_cover().map(|(bytes, _mime)| bytes);

        let num_chapters = doc.get_num_chapters();
        let mut chapters = Vec::with_capacity(num_chapters);
        let mut path_to_chapter_idx: HashMap<String, usize> = HashMap::new();
        let mut chapter_norm_paths: Vec<String> = Vec::with_capacity(num_chapters);

        for idx in 0..num_chapters {
            if !doc.set_current_chapter(idx) {
                continue;
            }

            let chapter_path = doc.get_current_path().unwrap_or_default();
            let chapter_dir = chapter_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_default();

            let html = match doc.get_current_str() {
                Some((content, _mime)) => content,
                None => continue,
            };

            let blocks = parse_xhtml_blocks(&html, idx, |raw_src| {
                let clean_src = raw_src.split('#').next().unwrap_or(raw_src).trim();
                let decoded_src = percent_decode(clean_src);
                let resolved = resolve_epub_relative_path(&chapter_dir, &decoded_src);
                let resolved_raw = resolve_epub_relative_path(&chapter_dir, clean_src);
                doc.get_resource_by_path(&resolved)
                    .or_else(|| doc.get_resource_by_path(&resolved_raw))
                    .or_else(|| doc.get_resource_by_path(clean_src))
            });

            if blocks.is_empty() {
                continue;
            }

            let chapter_index = chapters.len();
            let norm_path = normalize_epub_path(&chapter_path.to_string_lossy());
            if !norm_path.is_empty() {
                path_to_chapter_idx.entry(norm_path.clone()).or_insert(chapter_index);
            }
            chapter_norm_paths.push(norm_path);

            chapters.push(EpubChapter {
                title: None,
                blocks,
            });
        }

        let mut toc = Vec::new();
        let mut raw_toc_entries = Vec::new();
        collect_ncx_navpoints(&doc.toc, 0, &mut raw_toc_entries);

        if raw_toc_entries.is_empty() {
            let nav_path_opt = doc
                .resources
                .values()
                .find(|res| {
                    res.properties
                        .as_deref()
                        .is_some_and(|p| p.split_whitespace().any(|t| t == "nav"))
                })
                .or_else(|| {
                    doc.resources.values().find(|res| {
                        res.path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.eq_ignore_ascii_case("nav.xhtml"))
                    })
                })
                .map(|res| res.path.clone());

            if let Some(nav_path) = nav_path_opt {
                if let Some(nav_bytes) = doc.get_resource_by_path(&nav_path) {
                    let nav_html = String::from_utf8_lossy(&nav_bytes);
                    let nav_dir = nav_path.parent().unwrap_or_else(|| Path::new(""));
                    raw_toc_entries = parse_nav_xhtml_toc(&nav_html, nav_dir);
                }
            }
        }

        for (label, norm_path, depth) in raw_toc_entries {
            let resolved_idx = path_to_chapter_idx.get(&norm_path).copied().or_else(|| {
                let suffix = format!("/{}", norm_path);
                let mut matches = chapter_norm_paths
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| *p == &norm_path || p.ends_with(&suffix))
                    .map(|(i, _)| i);
                let first = matches.next()?;
                if matches.next().is_none() {
                    Some(first)
                } else {
                    None
                }
            });

            if let Some(chapter_index) = resolved_idx {
                toc.push(EpubTocEntry {
                    title: label.clone(),
                    chapter_index,
                    depth,
                });
                if chapters[chapter_index].title.is_none() {
                    chapters[chapter_index].title = Some(label);
                }
            }
        }

        if chapters.is_empty() {
            chapters.push(EpubChapter {
                title: None,
                blocks: vec![EpubBlock::Paragraph(
                    "Nenhum conteúdo legível encontrado neste arquivo EPUB.".to_string(),
                )],
            });
        }

        Ok(Self {
            path: path.to_path_buf(),
            title,
            author,
            description,
            chapters,
            toc,
            cover_bytes,
        })
    }
}

fn parse_xhtml_blocks<F>(
    html: &str,
    chapter_idx: usize,
    mut load_image_bytes: F,
) -> Vec<EpubBlock>
where
    F: FnMut(&str) -> Option<Vec<u8>>,
{
    static TAG_REGEX: OnceLock<Regex> = OnceLock::new();
    let tag_regex = TAG_REGEX.get_or_init(|| {
        Regex::new(
            r#"(?is)<(h[1-3])\b[^>]*>(.*?)</h[1-3]>|<(p|li|blockquote)\b[^>]*>(.*?)</(?:p|li|blockquote)>|<img\b[^>]+src=["']([^"']+)["'][^>]*>|<image\b[^>]+(?:xlink:href|href)=["']([^"']+)["'][^>]*>"#,
        )
        .unwrap()
    });

    let mut blocks = Vec::new();

    for (cap_idx, cap) in tag_regex.captures_iter(html).enumerate() {
        if let (Some(tag), Some(heading_inner)) = (cap.get(1), cap.get(2)) {
            let text = strip_html_tags(heading_inner.as_str());
            if !text.is_empty() {
                let level = match tag.as_str().to_ascii_lowercase().as_str() {
                    "h1" => 1,
                    "h2" => 2,
                    _ => 3,
                };
                blocks.push(EpubBlock::Heading { level, text });
            }
        } else if let Some(para_inner) = cap.get(4) {
            let text = strip_html_tags(para_inner.as_str());
            if !text.is_empty() {
                blocks.push(EpubBlock::Paragraph(text));
            }
        } else if let Some(img_src) = cap.get(5).or_else(|| cap.get(6)) {
            let raw_src = img_src.as_str().trim();
            if let Some(bytes) = load_image_bytes(raw_src) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let rgba_img = img.to_rgba8();
                    blocks.push(EpubBlock::Image {
                        id: format!("epub_img_{}_{}", chapter_idx, cap_idx),
                        width: rgba_img.width() as usize,
                        height: rgba_img.height() as usize,
                        rgba: rgba_img.into_raw(),
                    });
                }
            }
        }
    }

    // Fallback caso o item não use tags <p> padrão
    if blocks.is_empty() {
        let plain = strip_html_tags(html);
        if !plain.is_empty() {
            for line in plain.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    blocks.push(EpubBlock::Paragraph(trimmed.to_string()));
                }
            }
        }
    }

    blocks
}

fn collect_ncx_navpoints(
    navpoints: &[NavPoint],
    depth: usize,
    out: &mut Vec<(String, String, usize)>,
) {
    static WS_RE: OnceLock<Regex> = OnceLock::new();
    let ws_re = WS_RE.get_or_init(|| Regex::new(r"[ \t\r\n]+").unwrap());

    for nav in navpoints {
        let decoded = decode_html_entities(&nav.label);
        let label = ws_re.replace_all(&decoded, " ").trim().to_string();
        let norm_path = normalize_epub_path(&nav.content.to_string_lossy());
        if !label.is_empty() && !norm_path.is_empty() {
            out.push((label, norm_path, depth));
        }
        if !nav.children.is_empty() {
            collect_ncx_navpoints(&nav.children, depth + 1, out);
        }
    }
}

fn parse_nav_xhtml_toc(nav_html: &str, nav_dir: &Path) -> Vec<(String, String, usize)> {
    static NAV_RE: OnceLock<Regex> = OnceLock::new();
    static TOC_ATTR_RE: OnceLock<Regex> = OnceLock::new();
    static TOKEN_RE: OnceLock<Regex> = OnceLock::new();

    let nav_re = NAV_RE.get_or_init(|| Regex::new(r#"(?is)<nav\b([^>]*)>(.*?)</nav>"#).unwrap());
    let toc_attr_re = TOC_ATTR_RE.get_or_init(|| {
        Regex::new(r#"(?i)(?:epub:type\s*=\s*["'][^"']*\btoc\b[^"']*["']|role\s*=\s*["'][^"']*\bdoc-toc\b[^"']*["'])"#)
            .unwrap()
    });
    let token_re = TOKEN_RE.get_or_init(|| {
        Regex::new(
            r#"(?is)<ol\b[^>]*>|</ol\s*>|<a\b[^>]*href=["']([^"']+)["'][^>]*>(.*?)</a>"#,
        )
        .unwrap()
    });

    let mut first_nav_body: Option<&str> = None;
    let mut toc_nav_body: Option<&str> = None;

    for cap in nav_re.captures_iter(nav_html) {
        let attrs = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        let body = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        if first_nav_body.is_none() {
            first_nav_body = Some(body);
        }
        if toc_attr_re.is_match(attrs) {
            toc_nav_body = Some(body);
            break;
        }
    }

    let Some(body) = toc_nav_body.or(first_nav_body) else {
        return Vec::new();
    };

    let mut entries = Vec::new();
    let mut ol_depth: usize = 0;

    for cap in token_re.captures_iter(body) {
        let full = cap.get(0).map(|m| m.as_str()).unwrap_or("");
        if full.len() >= 3 && full[..3].eq_ignore_ascii_case("<ol") {
            ol_depth += 1;
        } else if full.len() >= 4 && full[..4].eq_ignore_ascii_case("</ol") {
            ol_depth = ol_depth.saturating_sub(1);
        } else if let (Some(href_m), Some(inner_m)) = (cap.get(1), cap.get(2)) {
            let raw_href = href_m.as_str().trim();
            let lower = raw_href.to_ascii_lowercase();
            if lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("mailto:")
            {
                continue;
            }

            let without_frag = raw_href.split('#').next().unwrap_or("");
            let without_query = without_frag.split('?').next().unwrap_or("");
            let decoded_href = percent_decode(without_query);
            let clean_href = decoded_href.trim();
            if clean_href.is_empty() {
                continue;
            }

            let title = strip_html_tags(inner_m.as_str());
            if title.is_empty() {
                continue;
            }

            let resolved = resolve_epub_relative_path(nav_dir, clean_href);
            let norm_path = normalize_epub_path(&resolved.to_string_lossy());
            if !norm_path.is_empty() {
                let depth = ol_depth.saturating_sub(1);
                entries.push((title, norm_path, depth));
            }
        }
    }

    entries
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn normalize_epub_path(raw: &str) -> String {
    let without_frag = raw.split('#').next().unwrap_or("");
    let without_query = without_frag.split('?').next().unwrap_or("");
    let decoded = percent_decode(without_query);
    let unified = decoded.trim().replace('\\', "/");

    let mut stack: Vec<&str> = Vec::new();
    for seg in unified.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    stack.join("/")
}

fn resolve_epub_relative_path(base_dir: &Path, rel: &str) -> PathBuf {
    let mut result = base_dir.to_path_buf();
    for part in rel.replace('\\', "/").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                result.pop();
            }
            seg => result.push(seg),
        }
    }
    result
}

fn strip_html_tags(input: &str) -> String {
    static TAG_RE: OnceLock<Regex> = OnceLock::new();
    static WS_RE: OnceLock<Regex> = OnceLock::new();

    let tag_re = TAG_RE.get_or_init(|| {
        Regex::new(
            r"(?is)<head\b[^>]*>.*?</head>|<script\b[^>]*>.*?</script>|<style\b[^>]*>.*?</style>|<[^>]+>",
        )
        .unwrap()
    });
    let ws_re = WS_RE.get_or_init(|| Regex::new(r"[ \t\r\n]+").unwrap());

    let without_tags = tag_re.replace_all(input, " ");
    let decoded = decode_html_entities(&without_tags);
    ws_re.replace_all(&decoded, " ").trim().to_string()
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…")
        .replace("&ldquo;", "“")
        .replace("&rdquo;", "”")
        .replace("&lsquo;", "‘")
        .replace("&rsquo;", "’")
}


impl EpubDocument {
    pub fn active_toc_index(&self, chap_idx: usize) -> Option<usize> {
        if let Some(exact) = self.toc.iter().position(|e| e.chapter_index == chap_idx) {
            return Some(exact);
        }
        self.toc
            .iter()
            .enumerate()
            .rev()
            .find(|(_, e)| e.chapter_index < chap_idx)
            .map(|(i, _)| i)
    }

    pub fn current_toc_title(&self, chap_idx: usize) -> Option<&str> {
        self.chapters
            .get(chap_idx)
            .and_then(|c| c.title.as_deref())
            .or_else(|| {
                self.active_toc_index(chap_idx)
                    .and_then(|toc_idx| self.toc.get(toc_idx))
                    .map(|e| e.title.as_str())
            })
    }

    fn chapter_page_layout(&self) -> (Vec<usize>, usize, usize) {
        let mut chapter_chars = Vec::with_capacity(self.chapters.len());
        let mut total_chars: usize = 0;

        for chap in &self.chapters {
            let mut c: usize = 0;
            for b in &chap.blocks {
                match b {
                    EpubBlock::Heading { text, .. } | EpubBlock::Paragraph(text) => {
                        c += text.chars().count()
                    }
                    EpubBlock::Image { .. } => c += 900,
                }
            }
            let weight = c.max(300);
            chapter_chars.push(weight);
            total_chars += weight;
        }

        let total_pages = ((total_chars as f32 / 1800.0).ceil() as usize)
            .max(self.chapters.len())
            .max(1);

        (chapter_chars, total_chars, total_pages)
    }

    /// Estima página virtual (~1800 caracteres/página) e porcentagem ponderada de leitura
    pub fn page_and_percent(&self, chap_idx: usize) -> (usize, usize, f32) {
        let (chapter_chars, total_chars, total_pages) = self.chapter_page_layout();

        let clamped = chap_idx.min(self.chapters.len().saturating_sub(1));
        let chars_up_to: usize = chapter_chars.iter().take(clamped + 1).sum();
        let fraction = if total_chars == 0 {
            1.0
        } else {
            (chars_up_to as f32 / total_chars as f32).clamp(0.0, 1.0)
        };

        let current_page = ((fraction * total_pages as f32).round() as usize)
            .clamp(1, total_pages);

        (current_page, total_pages, fraction * 100.0)
    }

    /// Converte um número de página virtual (base 1) para o índice do capítulo correspondente.
    pub fn chapter_index_for_page(&self, target_page: usize) -> usize {
        if self.chapters.is_empty() || target_page <= 1 {
            return 0;
        }

        let (chapter_chars, total_chars, total_pages) = self.chapter_page_layout();
        let target = target_page.clamp(1, total_pages);
        let mut chars_up_to = 0usize;

        for (idx, weight) in chapter_chars.iter().enumerate() {
            chars_up_to += *weight;
            let fraction = if total_chars == 0 {
                1.0
            } else {
                (chars_up_to as f32 / total_chars as f32).clamp(0.0, 1.0)
            };
            let page = ((fraction * total_pages as f32).round() as usize).clamp(1, total_pages);
            if page >= target {
                return idx;
            }
        }

        self.chapters.len().saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        normalize_epub_path, parse_nav_xhtml_toc, parse_xhtml_blocks, EpubBlock, EpubChapter,
        EpubDocument, EpubTocEntry,
    };
    use std::path::{Path, PathBuf};

    fn sample_epub() -> EpubDocument {
        let chapters = (1..=5)
            .map(|i| EpubChapter {
                title: Some(format!("Parte {i}")),
                blocks: vec![EpubBlock::Paragraph("a".repeat(3600))],
            })
            .collect();

        EpubDocument {
            path: PathBuf::from("/tmp/sample.epub"),
            title: "Sample".to_string(),
            author: "Autor".to_string(),
            description: String::new(),
            chapters,
            toc: Vec::new(),
            cover_bytes: None,
        }
    }

    #[test]
    fn maps_virtual_pages_back_to_expected_chapters() {
        let doc = sample_epub();
        for idx in 0..doc.chapters.len() {
            let (page, _, _) = doc.page_and_percent(idx);
            assert_eq!(doc.chapter_index_for_page(page), idx);
        }
    }

    #[test]
    fn clamps_out_of_bounds_target_pages() {
        let doc = sample_epub();
        assert_eq!(doc.chapter_index_for_page(0), 0);
        assert_eq!(doc.chapter_index_for_page(1), 0);
        assert_eq!(doc.chapter_index_for_page(9999), doc.chapters.len() - 1);
    }

    #[test]
    fn xhtml_without_headings_produces_no_heading_blocks() {
        let titlepage = r#"
            <html><head><title>Folha de rosto</title></head>
            <body>
                <p>Nome do Livro</p>
                <p>Autor Exemplo</p>
            </body></html>
        "#;
        let blocks = parse_xhtml_blocks(titlepage, 0, |_| None);
        assert_eq!(blocks.len(), 2);
        assert!(blocks
            .iter()
            .all(|b| matches!(b, EpubBlock::Paragraph(_))));

        let div_only = r#"
            <html><head><title>Dedicatória</title></head>
            <body><div>Para minha família.</div></body></html>
        "#;
        let div_blocks = parse_xhtml_blocks(div_only, 1, |_| None);
        assert_eq!(div_blocks.len(), 1);
        match &div_blocks[0] {
            EpubBlock::Paragraph(t) => assert_eq!(t, "Para minha família."),
            _ => panic!("Esperado Paragraph sem título artificial"),
        }
    }

    #[test]
    fn xhtml_extracts_real_heading_levels_only() {
        let html = r#"
            <h1 class="t">Prólogo</h1>
            <h2>Subseção A</h2>
            <h3>Detalhe</h3>
            <pre>Código</pre>
            <p>Texto normal.</p>
        "#;
        let blocks = parse_xhtml_blocks(html, 0, |_| None);
        assert_eq!(blocks.len(), 4);
        match &blocks[0] {
            EpubBlock::Heading { level, text } => {
                assert_eq!(*level, 1);
                assert_eq!(text, "Prólogo");
            }
            _ => panic!("Esperado Heading h1"),
        }
        match &blocks[1] {
            EpubBlock::Heading { level, text } => {
                assert_eq!(*level, 2);
                assert_eq!(text, "Subseção A");
            }
            _ => panic!("Esperado Heading h2"),
        }
        match &blocks[2] {
            EpubBlock::Heading { level, text } => {
                assert_eq!(*level, 3);
                assert_eq!(text, "Detalhe");
            }
            _ => panic!("Esperado Heading h3"),
        }
        match &blocks[3] {
            EpubBlock::Paragraph(t) => assert_eq!(t, "Texto normal."),
            _ => panic!("Esperado Paragraph"),
        }
    }

    #[test]
    fn normalizes_epub_paths_with_dot_segments_encoding_and_fragments() {
        assert_eq!(
            normalize_epub_path("OEBPS/Text/../Text/Meu%20Cap%C3%ADtulo.xhtml#sec1?a=b"),
            "OEBPS/Text/Meu Capítulo.xhtml"
        );
        assert_eq!(
            normalize_epub_path("./OEBPS\\cap01.html#top"),
            "OEBPS/cap01.html"
        );
    }

    #[test]
    fn parses_nav_xhtml_toc_with_nested_depths() {
        let nav_html = r#"
            <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
            <body>
                <nav epub:type="landmarks">
                    <ol><li><a href="Text/cover.xhtml">Capa</a></li></ol>
                </nav>
                <nav epub:type="toc" id="toc">
                    <ol>
                        <li><a href="Text/rosto.xhtml">Folha de Rosto</a></li>
                        <li>
                            <a href="../OEBPS/Text/parte1.xhtml#p1"><span>Parte I</span></a>
                            <ol>
                                <li><a href="Text/cap1.xhtml">Capítulo Um</a></li>
                            </ol>
                        </li>
                    </ol>
                </nav>
            </body>
            </html>
        "#;
        let entries = parse_nav_xhtml_toc(nav_html, Path::new("OEBPS"));
        assert_eq!(
            entries,
            vec![
                ("Folha de Rosto".to_string(), "OEBPS/Text/rosto.xhtml".to_string(), 0),
                ("Parte I".to_string(), "OEBPS/Text/parte1.xhtml".to_string(), 0),
                ("Capítulo Um".to_string(), "OEBPS/Text/cap1.xhtml".to_string(), 1),
            ]
        );
    }

    #[test]
    fn active_toc_and_subtitle_ignore_unlisted_front_matter() {
        let doc = EpubDocument {
            path: PathBuf::from("/tmp/book.epub"),
            title: "Livro".to_string(),
            author: "Autor".to_string(),
            description: String::new(),
            chapters: vec![
                EpubChapter { title: None, blocks: vec![] }, // 0: capa
                EpubChapter { title: None, blocks: vec![] }, // 1: folha de rosto
                EpubChapter { title: Some("Introdução".to_string()), blocks: vec![] }, // 2
                EpubChapter { title: None, blocks: vec![] }, // 3: continuação da introdução
                EpubChapter { title: Some("Desenvolvimento".to_string()), blocks: vec![] }, // 4
            ],
            toc: vec![
                EpubTocEntry {
                    title: "Introdução".to_string(),
                    chapter_index: 2,
                    depth: 0,
                },
                EpubTocEntry {
                    title: "Desenvolvimento".to_string(),
                    chapter_index: 4,
                    depth: 0,
                },
            ],
            cover_bytes: None,
        };

        assert_eq!(doc.active_toc_index(0), None);
        assert_eq!(doc.current_toc_title(0), None);
        assert_eq!(doc.active_toc_index(1), None);
        assert_eq!(doc.current_toc_title(1), None);

        assert_eq!(doc.active_toc_index(2), Some(0));
        assert_eq!(doc.current_toc_title(2), Some("Introdução"));

        assert_eq!(doc.active_toc_index(3), Some(0));
        assert_eq!(doc.current_toc_title(3), Some("Introdução"));

        assert_eq!(doc.active_toc_index(4), Some(1));
        assert_eq!(doc.current_toc_title(4), Some("Desenvolvimento"));
    }
}
