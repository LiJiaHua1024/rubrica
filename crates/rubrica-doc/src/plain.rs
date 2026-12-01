//! Plain-text books retain punctuation and Markdown markers literally. Chapter byte
//! ranges let the reader lay out a small window without parsing the whole book again.

use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;
use rubrica_type::classify::{self, Role};
use crate::{Block, BlockKind, Document, SourceSpan};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParagraphRule {
    #[default]
    Auto,
    Lines,
    BlankLines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextOptions {
    pub paragraphs: ParagraphRule,
    pub chapters: bool,
}

impl Default for TextOptions {
    fn default() -> Self { Self { paragraphs: ParagraphRule::Auto, chapters: true } }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    pub range: Range<usize>,
}

/// Recognize standalone book headings, without interpreting Markdown syntax.
pub fn is_chapter(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() || line.chars().count() > 100 { return false; }
    if matches!(line, "序章" | "序言" | "前言" | "后记" | "尾声" | "楔子" | "终章") { return true; }
    if let Some(rest) = line.strip_prefix('第') {
        let number = |c: char| c.is_ascii_digit() || "零〇一二三四五六七八九十百千万两壹贰叁肆伍陆柒捌玖拾佰仟".contains(c);
        let count = rest.chars().take_while(|c| number(*c)).count();
        if count > 0 && rest.chars().nth(count).is_some_and(|c| "章回节卷部篇".contains(c)) {
            return true;
        }
    }
    let lower = line.to_ascii_lowercase();
    if matches!(lower.as_str(), "prologue" | "epilogue" | "preface" | "introduction") { return true; }
    for prefix in ["chapter ", "part ", "book "] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let token = rest.split_whitespace().next().unwrap_or("").trim_end_matches(['.', ':']);
            if !token.is_empty() && (token.chars().all(|c| c.is_ascii_digit())
                || token.chars().all(|c| "ivxlcdm".contains(c))) { return true; }
        }
    }
    false
}

pub fn chapters(source: &str, detect: bool) -> Vec<Chapter> {
    let mut out: Vec<Chapter> = Vec::new();
    let mut offset = 0;
    if detect {
        for line in source.split_inclusive('\n') {
            if is_chapter(line) {
                if let Some(last) = out.last_mut() { last.range.end = offset; }
                else if offset > 0 { out.push(Chapter { title: "Beginning".into(), range: 0..offset }); }
                out.push(Chapter { title: line.trim().into(), range: offset..source.len() });
            }
            offset += line.len();
        }
    }
    if out.is_empty() { out.push(Chapter { title: "Beginning".into(), range: 0..source.len() }); }
    out
}

/// A cheap, reusable index of chapter boundaries in a decoded TXT document.
///
/// The index stores only byte ranges and titles. Building it scans line boundaries;
/// laying out a window then parses just that range, while source positions remain
/// relative to the complete book rather than to the slice handed to the layout code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterIndex {
    chapters: Vec<Chapter>,
    decoded_starts: Vec<usize>,
    blank_separated: bool,
}

impl ChapterIndex {
    pub fn new(source: &str, detect: bool) -> Self {
        let chapters = chapters(source, detect);
        let decoded_starts = chapters.iter().map(|chapter| chapter.range.start).collect();
        Self {
            chapters,
            decoded_starts,
            blank_separated: source.lines().any(|line| line.trim().is_empty()),
        }
    }

    /// Build a chapter index by scanning a UTF-8 file line by line, without first
    /// materialising the complete book in memory. Legacy encodings use the decoded-string
    /// constructor because their code-page state cannot safely resume at an arbitrary byte
    /// offset.
    pub fn from_path(path: &Path, detect: bool) -> io::Result<Self> {
        let file = std::fs::File::open(path)?;
        let length = file.metadata()?.len() as usize;
        let mut reader = BufReader::new(file);
        let mut chapters: Vec<Chapter> = Vec::new();
        let mut decoded_starts: Vec<usize> = Vec::new();
        let mut offset = 0usize;
        let mut decoded_offset = 0usize;
        let mut blank_separated = false;
        let mut first = true;
        loop {
            let mut line = Vec::new();
            let read = reader.read_until(b'\n', &mut line)?;
            if read == 0 { break; }
            let mut text = std::str::from_utf8(&line)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "TXT window requires UTF-8"))?;
            if first {
                text = text.strip_prefix('\u{feff}').unwrap_or(text);
                first = false;
            }
            if text.trim().is_empty() { blank_separated = true; }
            if detect && is_chapter(text) {
                if let Some(last) = chapters.last_mut() {
                    last.range.end = offset;
                } else if offset > 0 {
                    chapters.push(Chapter { title: "Beginning".into(), range: 0..offset });
                    decoded_starts.push(0);
                }
                chapters.push(Chapter { title: text.trim().into(), range: offset..length });
                decoded_starts.push(decoded_offset);
            }
            offset += read;
            decoded_offset += text.len();
        }
        if chapters.is_empty() {
            chapters.push(Chapter { title: "Beginning".into(), range: 0..length });
            decoded_starts.push(0);
        } else if let Some(last) = chapters.last_mut() {
            last.range.end = length;
        }
        Ok(Self { chapters, decoded_starts, blank_separated })
    }

    pub fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    pub fn from_parts(chapters: Vec<Chapter>, blank_separated: bool) -> Self {
        let decoded_starts = chapters.iter().map(|chapter| chapter.range.start).collect();
        Self::from_parts_with_offsets(chapters, decoded_starts, blank_separated)
    }

    /// Build an index whose byte ranges address the encoded file while the parallel
    /// offsets address the decoded UTF-8 source used by layout and source maps.
    pub fn from_parts_with_offsets(
        chapters: Vec<Chapter>,
        decoded_starts: Vec<usize>,
        blank_separated: bool,
    ) -> Self {
        let mut decoded_starts = decoded_starts;
        decoded_starts.resize(chapters.len(), 0);
        Self { chapters, decoded_starts, blank_separated }
    }

    pub fn range(&self, index: usize) -> Range<usize> {
        self.chapters.get(index).map(|chapter| chapter.range.clone()).unwrap_or(0..0)
    }

    /// The chapter's start in the decoded UTF-8 source, rather than in the encoded file.
    pub fn decoded_start(&self, index: usize) -> usize {
        self.decoded_starts.get(index).copied().unwrap_or(0)
    }

    pub fn chapter_at(&self, source_byte: usize) -> usize {
        self.decoded_starts
            .iter()
            .rposition(|start| *start <= source_byte)
            .unwrap_or(0)
    }

    pub fn read_window(&self, path: &Path, index: usize, options: TextOptions) -> io::Result<Document> {
        let range = self.range(index);
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(range.start as u64))?;
        let mut bytes = vec![0; readable(&range, file.metadata()?.len())?];
        file.read_exact(&mut bytes)?;
        let source = std::str::from_utf8(&bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "TXT window is not UTF-8"))?;
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        Ok(parse_range(source, 0..source.len(), options, self.blank_separated, self.decoded_start(index)))
    }

    pub fn read_source_window(&self, path: &Path, index: usize) -> io::Result<String> {
        let range = self.range(index);
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(range.start as u64))?;
        let mut bytes = vec![0; readable(&range, file.metadata()?.len())?];
        file.read_exact(&mut bytes)?;
        let source = std::str::from_utf8(&bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "TXT window is not UTF-8"))?;
        Ok(source.strip_prefix('\u{feff}').unwrap_or(source).to_string())
    }

    pub fn window_text(&self, source: &str, index: usize, options: TextOptions) -> Document {
        parse_range(source, 0..source.len(), options, self.blank_separated, self.decoded_start(index))
    }

    pub fn window(&self, source: &str, index: usize, options: TextOptions) -> Document {
        let range = self
            .chapters
            .get(index)
            .map(|chapter| chapter.range.clone())
            .unwrap_or(0..source.len());
        let start = self.decoded_starts
            .get(index)
            .copied()
            .unwrap_or(range.start)
            .min(source.len());
        let end = range.end.min(source.len()).max(start);
        parse_range(source, start..end, options, self.blank_separated, start)
    }
}

/// How many bytes of `range` a file of `len` bytes still has behind it, or the end of
/// the file as an error when it does not have all of them.
///
/// A range is an address into a file, not a claim about how long the file is, and the
/// index that carries it was built at some earlier moment: a book truncated, replaced
/// or synced underneath the reader still hands back the length it used to be. Read
/// as an allocation that is a 2 GB novel reserving 2 GB before `read_exact` reports
/// the unexpected end; read as a number it is one `metadata` against the range, and
/// the error raised is the same one the read was going to raise anyway.
fn readable(range: &Range<usize>, len: u64) -> io::Result<usize> {
    let want = range.end.saturating_sub(range.start);
    let have = len.saturating_sub(range.start as u64);
    match u64::try_from(want) {
        Ok(want) if want <= have => Ok(want as usize),
        _ => Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "the document is shorter than the index built for it",
        )),
    }
}

/// Parse only one source window while preserving byte positions in the full source.
///
/// `range` must lie on UTF-8 character boundaries. Chapter ranges produced by
/// [`chapters`] always do; callers with arbitrary offsets get a safe empty document
/// rather than a panic in the middle of a book.
pub fn parse_window(source: &str, range: Range<usize>, options: TextOptions) -> Document {
    let start = range.start.min(source.len());
    let end = range.end.clamp(start, source.len());
    if !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return Document { blocks: Vec::new(), footnotes: Vec::new() };
    }
    parse_range(source, start..end, options, source.lines().any(|line| line.trim().is_empty()), start)
}

fn parse_range(
    source: &str,
    range: Range<usize>,
    options: TextOptions,
    blank_separated: bool,
    source_base: usize,
) -> Document {
    // Short lines in a book with blank paragraph separators are likely hard-wrapped.
    // With no blank separators each source line is a paragraph, as in novel TXT files.
    let merge = match options.paragraphs {
        ParagraphRule::Auto => blank_separated,
        ParagraphRule::Lines => false,
        ParagraphRule::BlankLines => true,
    };
    let mut blocks = Vec::new();
    let mut paragraph = String::new();
    let mut sources = Vec::new();
    let flush = |text: &mut String, sources: &mut Vec<SourceSpan>, blocks: &mut Vec<Block>| {
        if !text.is_empty() {
            let mut block = Block::literal(BlockKind::Paragraph, std::mem::take(text));
            block.sources = std::mem::take(sources);
            blocks.push(block);
        }
    };
    let mut offset = 0usize;
    for raw in source[range.clone()].split_inclusive('\n') {
        let line_start = source_base + offset;
        // ASCII whitespace and the newline are the air between words and come off
        // both ends -- but U+3000 stays: it is a glyph the author wrote, a
        // full-width indent, and peeling it as whitespace set every line of a
        // Chinese novel flush left with the indent deleted from the measure.
        let content_start = line_start + raw.len()
            - raw.trim_start_matches(['\r', '\n', ' ', '\t']).len();
        // Where the words themselves begin, past the indent as well: a chapter
        // title is trimmed of it, because an indent on a heading is the book's
        // paragraph convention and not part of a title.
        let title_start = line_start + raw.len() - raw.trim_start().len();
        offset += raw.len();
        let line = raw.trim_matches(['\r', '\n', ' ', '\t']);
        // A line of nothing but space is a break between paragraphs, whatever
        // width the space is.
        if line.trim().is_empty() {
            flush(&mut paragraph, &mut sources, &mut blocks);
            continue;
        }
        if options.chapters && is_chapter(line) {
            flush(&mut paragraph, &mut sources, &mut blocks);
            let mut block = Block::literal(BlockKind::Heading(1), line.trim().into());
            if let Some(first) = block.sources.first_mut() {
                first.source = title_start;
            }
            blocks.push(block);
        } else {
            // A full-width first-line indent marks a paragraph in many Chinese
            // TXT books even when other paragraphs are separated by blank lines.
            if matches!(options.paragraphs, ParagraphRule::Auto) && line.starts_with('\u{3000}') {
                flush(&mut paragraph, &mut sources, &mut blocks);
            }
            if !paragraph.is_empty() {
                // The classification the rest of the app uses, so that the two agree
                // on what a CJK character is: a reader told by the status bar that a
                // Korean or a rare-ideograph book has no word breaks in it must not
                // then be shown a space inserted at every wrapped line join.
                let cjk = |c: char| classify::is_cjk_punct(c) || classify::Role::of(c) == Role::Cjk;
                if !paragraph.chars().last().is_some_and(cjk) || !line.chars().next().is_some_and(cjk) {
                    sources.push(SourceSpan {
                        range: paragraph.len()..paragraph.len() + 1,
                        source: line_start.saturating_sub(1),
                    });
                    paragraph.push(' ');
                }
            }
            sources.push(SourceSpan {
                range: paragraph.len()..paragraph.len() + line.len(),
                source: content_start,
            });
            paragraph.push_str(line);
            if !merge {
                flush(&mut paragraph, &mut sources, &mut blocks);
            }
        }
    }
    flush(&mut paragraph, &mut sources, &mut blocks);
    Document { blocks, footnotes: Vec::new() }
}

pub fn parse(source: &str, options: TextOptions) -> Document {
    parse_window(source, 0..source.len(), options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_paragraphs_keep_indented_lines_separate() {
        let doc = parse("章节说明\n\n　　第一段。\n　　第二段。\n这一行继续第二段。\n", TextOptions::default());
        assert_eq!(doc.blocks.len(), 3);
        assert_eq!(doc.blocks[1].text, "　　第一段。");
        assert_eq!(doc.blocks[2].text, "　　第二段。这一行继续第二段。");
    }

    #[test]
    fn txt_markers_are_literal_and_chapters_have_byte_ranges() {
        let src = "前言\n# not Markdown\n* stars * and $money$\n\n第二章 开始\n1. literal list\n\nChapter IV: Return\nend";
        let parts = chapters(src, true);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts.iter().map(|c| &src[c.range.clone()]).collect::<String>(), src);
        let doc = parse(src, TextOptions { paragraphs: ParagraphRule::Lines, chapters: true });
        assert_eq!(doc.blocks[0].kind, BlockKind::Heading(1));
        assert_eq!(doc.blocks[1].text, "# not Markdown");
        assert!(doc.blocks.iter().all(|b| b.objects.is_empty() && b.list.is_none()));
        assert_eq!(doc.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Heading(_))).count(), 3);
    }

    /// The full-width space is a glyph the author wrote -- a first-line indent --
    /// and not whitespace to be peeled: trimmed as one, every line of a Chinese
    /// novel came out flush left with the indent deleted from the measure. A
    /// chapter line keeps the indent out of its title, because there it is the
    /// book's paragraph convention rather than part of the words.
    #[test]
    fn an_ideographic_indent_survives_the_line_break() {
        let src = "　第一章 开始\n　这是缩进段落。";
        let doc = parse(src, TextOptions { paragraphs: ParagraphRule::Lines, chapters: true });
        assert_eq!(doc.blocks[0].text, "第一章 开始", "the title is trimmed of the indent");
        assert_eq!(
            doc.blocks[1].text,
            "　这是缩进段落。",
            "the body keeps the indent the author wrote"
        );
        // And the source offset still points at the line's own first byte, indent
        // included, so a caret on the indent lands on the indent.
        assert_eq!(doc.blocks[1].sources[0].source, src.find('这').unwrap() - 3);
    }

    #[test]
    fn a_chapter_window_keeps_global_source_positions() {        let src = "前言\n开头\n\n第一章\n正文\n换行\n\n第二章\n结尾";
        let index = ChapterIndex::new(src, true);
        assert_eq!(index.chapters().len(), 3);
        let chapter = index.chapters()[1].clone();
        let doc = index.window(src, 1, TextOptions { paragraphs: ParagraphRule::Lines, chapters: true });
        assert_eq!(doc.blocks[0].text, "第一章");
        assert_eq!(doc.blocks[0].sources[0].source, chapter.range.start);
        assert_eq!(doc.blocks[1].text, "正文");
        assert_eq!(doc.blocks[2].text, "换行");
        assert!(doc.blocks.iter().all(|block| block.text != "结尾"));
    }

    #[test]
    fn automatic_paragraphs_use_the_whole_book_not_only_the_window() {
        let src = "序言\n第一行\n第二行\n\n第一章\n窗内第一行\n窗内第二行";
        let index = ChapterIndex::new(src, true);
        let doc = index.window(src, 1, TextOptions::default());
        assert_eq!(doc.blocks[1].text, "窗内第一行窗内第二行");
    }

    #[test]
    fn a_utf8_file_window_reads_only_the_requested_chapter() {
        let path = std::env::temp_dir().join(format!("rubrica-plain-window-{}.txt", std::process::id()));
        let source = "序言\n开头\n\n第一章\n正文\n换行\n\n第二章\n结尾";
        std::fs::write(&path, source).expect("write text fixture");
        let index = ChapterIndex::from_path(&path, true).expect("index file");
        assert_eq!(index.chapters().len(), 3);
        let doc = index.read_window(&path, 1, TextOptions { paragraphs: ParagraphRule::Lines, chapters: true }).expect("read window");
        assert_eq!(doc.blocks[0].text, "第一章");
        assert_eq!(doc.blocks[0].sources[0].source, index.chapters()[1].range.start);
        assert!(doc.blocks.iter().all(|block| block.text != "结尾"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_bom_does_not_shift_decoded_source_positions() {
        let path = std::env::temp_dir().join(format!("rubrica-plain-bom-{}.txt", std::process::id()));
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend_from_slice("序言\n开头\n\n第一章\n正文\n".as_bytes());
        std::fs::write(&path, bytes).expect("write BOM fixture");
        let index = ChapterIndex::from_path(&path, true).expect("index BOM file");
        assert_eq!(index.decoded_start(1), "序言\n开头\n\n".len());
        let doc = index.read_window(&path, 1, TextOptions { paragraphs: ParagraphRule::Lines, chapters: true })
            .expect("read BOM window");
        assert_eq!(doc.blocks[0].sources[0].source, index.decoded_start(1));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_invalid_window_is_empty_instead_of_panicking() {
        let doc = parse_window("中文", 1..2, TextOptions::default());
        assert!(doc.blocks.is_empty());
    }

    #[test]
    fn a_stale_range_is_measured_against_the_file_there_is() {
        // A range the file is long enough for, read exactly as the index wrote it.
        assert_eq!(readable(&(12..48), 1024).unwrap(), 36);
        // A 2 GB range against a 1 KB file: the length is not believed, and nothing is
        // reserved on the strength of it. This is the assertion that matters -- the old
        // `vec![0; range.end - range.start]` returned 2 GB here and only failed later.
        let huge = readable(&(0..2 * 1024 * 1024 * 1024usize), 1024).unwrap_err();
        assert_eq!(huge.kind(), io::ErrorKind::UnexpectedEof, "{huge}");
        assert!(readable(&(1024..2048), 1024).is_err(), "nothing is behind the end of the file");
        // The last byte of the file is still a range the file can fill.
        assert_eq!(readable(&(1023..1024), 1024).unwrap(), 1);
        // A range the file is long enough for is answered even when the arithmetic is
        // at its widest: a u64-length file really does have `usize::MAX` bytes behind
        // offset 0, so this is the answer, not an overflow. What must not happen is the
        // answer being BELIEF rather than measurement, which the 2 GB case above pins.
    }

    #[test]
    fn a_window_the_file_no_longer_holds_fails_instead_of_reserving_its_old_length() {
        let path = std::env::temp_dir()
            .join(format!("rubrica-plain-truncated-{}.txt", std::process::id()));
        let source = "Prologue\nbody text\n\nChapter 2\nlast line\n";
        std::fs::write(&path, source).expect("write a two-chapter book");
        let index = ChapterIndex::from_path(&path, true).expect("index the book");
        assert_eq!(index.chapters().len(), 2, "the fixture is not the two chapters it means to be");
        let options = TextOptions { paragraphs: ParagraphRule::Lines, chapters: true };
        index.read_window(&path, 1, options).expect("read the chapter the file has");
        index.read_source_window(&path, 1).expect("read the chapter the file has");
        // The same path, now a fraction of what the index says it is.
        std::fs::write(&path, "Prologue\nbody\n").expect("truncate the book");
        for error in [
            index.read_window(&path, 1, options).unwrap_err(),
            index.read_source_window(&path, 1).unwrap_err(),
        ] {
            assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof, "{error}");
        }
        // And a range that claims far more than any file could hold is refused on the
        // same terms, so nothing is reserved on the strength of the index alone.
        let claimed = ChapterIndex::from_parts_with_offsets(
            vec![Chapter { title: "Huge".into(), range: 0..2 * 1024 * 1024 * 1024usize }],
            vec![0],
            false,
        );
        assert_eq!(
            claimed.read_source_window(&path, 0).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn paragraph_rules_join_wrapped_prose_and_keep_chapters_separate() {
        let src = "第一章\n中文换行\n接在一起\n\nEnglish wraps\non a space\n";
        let doc = parse(src, TextOptions::default());
        assert_eq!(doc.blocks[1].text, "中文换行接在一起");
        assert_eq!(doc.blocks[2].text, "English wraps on a space");
        let doc = parse(src, TextOptions { paragraphs: ParagraphRule::Lines, chapters: false });
        assert_eq!(doc.blocks.len(), 5);
        assert!(doc.blocks.iter().all(|b| b.kind == BlockKind::Paragraph));
        assert!(!is_chapter("Chapter about recipes is not a chapter number."));
        assert!(!is_chapter("第一个人走来"));
    }

    #[test]
    fn a_wrapped_line_of_any_cjk_script_is_joined_without_a_space() {
        // The join asks the same question the status bar asks, so the two cannot
        // disagree about what counts: Hangul syllables, CJK extensions and the
        // kana extensions are all scripts the reader set without word spaces.
        for (first, second) in [
            ("\u{AC00}\u{D55C}", "\u{B2E4}\u{C74C}"),   // Hangul syllables
            ("\u{1100}\u{1161}", "\u{11A8}\u{AC00}"),   // Hangul jamo
            ("\u{20000}", "\u{2A6D6}"),                 // CJK extension B
            ("\u{30000}", "\u{3134A}"),                 // CJK extension G
            ("\u{1B100}\u{1B101}", "\u{1B001}\u{1B11F}"), // kana supplement
            ("\u{3002}", "\u{3001}"),                   // CJK punctuation
        ] {
            for c in [first, second] {
                let c = c.chars().next().expect("empty");
                assert_eq!(classify::Role::of(c), Role::Cjk, "{c:?} is not the CJK the app counts");
            }
            let src = format!("\u{7B2C}\u{4E00}\u{7AE0}\n{first}\n{second}\n");
            let doc = parse(&src, TextOptions { paragraphs: ParagraphRule::BlankLines, chapters: false });
            let text = &doc.blocks.last().expect("no block").text;
            assert!(!text.contains(' '), "a space was inserted at the join: {text:?} for {src:?}");
        }
        // Latin prose still gets its space: the join is not "never insert one".
        let doc = parse("word\nnext\n", TextOptions { paragraphs: ParagraphRule::BlankLines, chapters: false });
        assert_eq!(doc.blocks[0].text, "word next");
    }
}
