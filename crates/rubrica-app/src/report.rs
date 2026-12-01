//! Headless numeric verification of a rendered document.
//!
//! Typography is a visual property, but the failure modes that matter most are
//! measurable: a justified line that stops short of the measure, an overfull line
//! hanging past it, a run of Chinese set in a Latin face. This reports those
//! numbers through the *same* `build_ops` the window draws from, so it describes
//! what is actually painted rather than what a second implementation would have
//! produced -- and it never touches the desktop.
//!
//! Run: `rubrica-app --report [file.md] [--width 1080] [--dpi 96] [--zoom 120] [--face 1] [--measure 0] [--shapes] [--no-html-images] [--no-highlights] [--page-stops 570]`

use std::collections::BTreeMap;

use crate::font::FontEngine;
use crate::theme::{ColorRole, LayoutOverrides, Measure, TableLines, TextFace, Theme, Zoom};
use crate::view::build_ops;
use crate::{Error, Result};

/// One text line reconstructed from its paint runs.
struct Line {
    left: f32,
    right: f32,
    /// The baseline the line was drawn on, which is what its text is found by.
    baseline: f32,
    families: Vec<String>,
}

/// The window the document would have been drawn in, and the reader's own choices about
/// the page. One argument because they are one kind of thing -- every field is a number
/// a live window would have supplied, and none of them says anything about the text.
#[derive(Clone)]
pub struct Options {
    pub width: f32,
    pub dpi: f32,
    pub hyphenate: bool,
    pub zoom: Zoom,
    pub face: usize,
    pub measure: usize,
    /// Print every piece of every formula with the coordinates it is drawn at. Off by
    /// default because it is a page of numbers per formula, not a summary.
    pub shapes: bool,
    pub keep_line_breaks: bool,
    /// Whether an `<img>` tag renders as the figure it names. Off turns it back into
    /// the words a tag with no tag would have said, so the same page can be reported
    /// both ways and the figures line below is the difference.
    pub html_images: bool,
    /// Whether `==marked==` is drawn as a highlighter band. Off leaves the equals
    /// signs the author typed, so the highlight line below is the difference.
    pub show_highlights: bool,
    /// Which rules a table draws around and inside itself. The default grid prints no
    /// line -- it is the design every page was drawn with before the switch -- so the
    /// `tables` line stands only when the reader asked for the printed table's three
    /// rules, and is itself the evidence that the other set was drawn.
    pub table_lines: TableLines,
    /// Whether an inline code span wears a capsule. Off is plain text in the code
    /// colour, which is how every page was drawn before the switch, so the
    /// `inline code` line stands only when capsules were asked for.
    pub code_capsule: bool,
    /// The four layout numbers the command line asked for, on top of whatever the
    /// profile carries. All `None` -- the design's own page -- prints no `layout` line
    /// at all, so a report of a page nobody moved is the report it always was.
    pub layout: LayoutOverrides,
    pub source_view: bool,
    pub plain: Option<bool>,
    pub text_options: rubrica_doc::plain::TextOptions,
    pub profile: Option<String>,
    /// What the report says about the colour theme in effect, when one was asked for:
    /// `--theme`, or a saved slot naming something. `None` on a machine that is drawing
    /// with the built-in default, and a run with nothing to say says nothing, so the
    /// report of a page nobody gave a theme to is the same report it always was.
    pub theme: Option<String>,
    /// Which grid cells to read back as the fields a spreadsheet pastes, in the form the
    /// command line takes them: `all`, `2`, or `2:B2:D3`. `None` -- the default -- prints
    /// nothing, so the report of a page nobody selected a table on is the report it was.
    pub table_select: Option<String>,
    /// The page height, in points, to measure the reader's own pagination at: where each
    /// page opens, which lines it holds, and where its last line ends. `None` -- the
    /// default -- prints nothing, so the report of a page nobody asked about the pages of
    /// is the report it was.
    pub page_stops: Option<f32>,
}

pub fn report(source: &str, path: Option<&str>, o: &Options) -> Result<()> {
    // Unpacked at the top so the rest reads as the numbers themselves rather than as a
    // struct named in front of every one.
    let Options {
        width,
        dpi,
        hyphenate,
        zoom,
        face,
        measure,
        shapes,
        keep_line_breaks,
        html_images,
        show_highlights,
        table_lines,
        code_capsule,
        layout,
        source_view,
        plain,
        text_options,
        profile,
        theme: theme_line,
        table_select,
        page_stops,
    } = o.clone();
    let mut font =
        FontEngine::new().map_err(|e| -> Error { format!("DirectWrite: {e}").into() })?;
    if !font.probe() {
        return Err("no usable font face".into());
    }
    let mut theme = Theme::default();
    theme.set_zoom(zoom);
    if let Some(name) = profile.as_deref() {
        // The preset layer, not the registry alone: a name may be a file the reader
        // wrote, and the flags a preset carries are applied here -- before the command
        // line's own switches below, which are the more explicit statement.
        crate::presets::apply(name, &mut theme);
    }
    if TextFace::ALL.get(face).is_some() {
        theme.set_face(face);
    }
    if Measure::ALL.get(measure).is_some() {
        theme.set_measure(measure);
    }
    // The two drawing switches, set before any layout runs: both reach only the
    // painter, never a measurement, so a report with either on lays out the very grid
    // and the very lines the default drew.
    theme.set_table_lines(table_lines);
    theme.set_code_capsule(code_capsule);
    // The four layout numbers, last, because a profile may carry its own and the command
    // line is the more explicit statement: an override is applied on top of whatever the
    // page already had, and an override nobody gave changes nothing at all.
    layout.apply(&mut theme);
    // The script geometry is the formula face's, so it is read here -- after the
    // profile and the command line have had their say about which face that is --
    // rather than inside `Theme::default`, which has no font engine to ask.
    theme.learn_scripts(&font);
    let plain = plain.unwrap_or_else(|| crate::reading::is_plain(path.map(std::path::Path::new)));
    // The same paragraph rule the window opens the file with, so a report and a
    // reader agree about where a log file's lines end.
    let text_options = if source_view {
        text_options
    } else {
        crate::reading::text_options_for(path.map(std::path::Path::new), text_options)
    };
    let doc = if source_view {
        rubrica_doc::Document::source(source)
    } else if plain {
        rubrica_doc::plain::parse(source, text_options)
    } else {
        rubrica_doc::Document::parse_with(
            source,
            rubrica_doc::ParseOptions { keep_line_breaks, html_images, show_highlights },
        )
    };
    // No render target exists here, so figures are measured from their files
    // through WIC but not decoded to bitmaps -- enough to lay out and report.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
    };
    let store = crate::images::ImageStore::new().ok();
    let base = path.map(std::path::Path::new).and_then(|p| p.parent());
    let mut math = crate::math::MathStore::new();
    let mut diagrams = crate::diagram::DiagramStore::new();
    let mut objects = crate::view::Objects::new(store.as_ref(), base, &mut math, &mut diagrams);
    let hyphenator = if hyphenate {
        crate::hyphen::shared()
    } else {
        None
    };
    let page = build_ops(
        &mut font,
        &theme,
        &doc,
        width,
        dpi,
        &mut objects,
        hyphenator,
    );
    let ops = &page.ops;
    let (height, column_pt, left_pt) = (page.height, page.column, page.left);
    let k = dpi / 72.0;

    let mut lines: Vec<Line> = Vec::new();
    let mut census: BTreeMap<String, usize> = BTreeMap::new();
    // Glyphs no face on this machine owns: a zero id is `.notdef`, which paints as an
    // empty box and is otherwise invisible from outside the window. Math is where it
    // bites first, because a change of lettering style there is a change of codepoint.
    let mut notdef: BTreeMap<String, usize> = BTreeMap::new();
    for op in ops {
        let crate::view::Op::Runs(runs) = op else {
            continue;
        };
        if runs.is_empty() {
            continue;
        }
        let mut l = Line {
            left: f32::INFINITY,
            right: f32::NEG_INFINITY,
            baseline: f32::INFINITY,
            families: Vec::new(),
        };
        for r in runs {
            let w: f32 = r.advances.iter().sum();
            l.left = l.left.min(r.x);
            l.right = l.right.max(r.x + w);
            l.baseline = l.baseline.min(r.baseline);
            let fam = r.family.clone();
            *census.entry(fam.clone()).or_default() += r.glyphs.len();
            let holes = r.glyphs.iter().filter(|g| **g == 0).count();
            if holes > 0 {
                *notdef.entry(fam.clone()).or_default() += holes;
            }
            if !l.families.contains(&fam) {
                l.families.push(fam);
            }
        }
        lines.push(l);
    }
    // A diagram's words do not travel as `Op::Runs` -- they ride inside the diagram's
    // own op, so that one scene's paint order (panels, boxes, edges, labels) survives
    // an op list that is searched in reading order -- so the census above is blind to
    // every label a diagram carries. They are shaped again here, through the very
    // requests the drawing shapes them with, and merged into the same two tables: a
    // diagram's words are glyphs drawn on this page exactly as a paragraph's are.
    diagrams.each_label(|text, role, size, italic, face| {
        let req = crate::diagram::label_request(face, role, italic);
        for r in font.shape_runs(text, 0..text.len(), &req, size, 0.0) {
            let fam = font.face_family(r.face);
            *census.entry(fam.clone()).or_default() += r.glyphs.len();
            let holes = r.glyphs.iter().filter(|g| **g == 0).count();
            if holes > 0 {
                *notdef.entry(fam).or_default() += holes;
            }
        }
    });

    let col_dip = column_pt * k;
    // The measure's right edge in device pixels: where every justified line ends,
    // whatever its own left happens to be.
    let edge = (left_pt + column_pt) * k;
    println!("document   : {}", path.unwrap_or("(built-in sample)"));
    println!(
        "size       : {:.2}pt body  ({}% of the design's)",
        theme.base,
        zoom.percent()
    );
    // Which pairing the page is set in, and which ones this machine could have set it in
    // -- so a face that came back as somebody else's substitute is visible here rather
    // than only on a screen.
    let f = TextFace::ALL.get(theme.face).unwrap_or(&TextFace::ALL[0]);
    let installed: Vec<&str> = TextFace::ALL
        .iter()
        .filter(|t| crate::view::face_drawable(&font, t))
        .map(|t| t.label)
        .collect();
    println!("face       : {}  ({} + {})", f.label, f.body, f.heading);
    println!("             installed: {}", installed.join(", "));
    println!(
        "measure    : {}  {:.1}pt ({:.1} em)  = {col_dip:.1}dip at {dpi}dpi",
        Measure::ALL.get(theme.measure).map_or("Custom", |m| m.label),
        column_pt,
        column_pt / theme.base
    );
    // The colour theme, when one was asked for by name or remembered in a slot. A
    // report a page set in the built-in default prints no line at all: the theme of
    // such a run is the absence of a choice, and saying so would put a line in every
    // report ever taken.
    if let Some(colour) = theme_line.as_deref() {
        println!("theme      : {colour}");
    }
    println!(
        "blocks     : {}   lines: {}   height {:.0}pt",
        doc.blocks.len(),
        lines.len(),
        height
    );
    println!();
    println!("  #      left    right    fill  faces                      the line");

    // A justified line must land on the measure; the last line of each block is
    // legitimately short, so report the tight cluster and the outliers separately.
    let mut fills: Vec<f32> = Vec::new();
    let mut off_measure = 0usize;
    for (i, l) in lines.iter().enumerate() {
        // Measure an edge, not a width: a line under a hanging marker or a first-line
        // indent starts further in, so its width is legitimately short while its right
        // edge sits exactly on the measure. Judging the width would report every hung
        // line as a ragged one.
        let fill = l.right / edge;
        let short = fill < 0.985;
        let over = (l.right - edge) / k;
        if !short {
            fills.push(fill);
        }
        if over > 0.6 {
            off_measure += 1;
        }
        // The line's own words, so a row means something on its own: which heading
        // went long, which fence came up short, without a second run to find out.
        //
        // Found by where the line sits rather than by the order it was drawn in. A grid
        // paints one column at a time, so the nth line drawn is not the nth line the
        // reader reads, and zipping the two orders printed a table's figures beside
        // somebody else's sentence.
        let excerpt = page
            .sel
            .iter()
            .find(|s| {
                s.y <= l.baseline
                    && l.baseline < s.y + s.h
                    && s.xs
                        .iter()
                        .any(|x| *x >= l.left - 1.0 && *x <= l.right + 1.0)
            })
            .map_or_else(String::new, |s| {
                let t: String = s.chars.iter().collect();
                let t = t.trim();
                match t.char_indices().nth(18) {
                    Some((at, _)) => format!("{}...", &t[..at]),
                    None => t.to_string(),
                }
            });
        println!(
            "{i:>3}  {:>8.1} {:>8.1} {:>6.3}{} {:<26} {excerpt}",
            l.left,
            l.right,
            fill,
            if short {
                " ragged"
            } else if over > 0.6 {
                " OVER"
            } else {
                "      "
            },
            l.families.join("+")
        );
    }

    // Compare RTL source coverage with the embedding levels actually sent to the
    // painter. Nested even levels represent numbers or LTR text inside an RTL run.
    let rtl: Vec<usize> = page
        .sel
        .iter()
        .map(|s| count_rtl(&s.chars))
        .filter(|n| *n > 0)
        .collect();
    if !rtl.is_empty() {
        let mut levels = BTreeMap::<u8, usize>::new();
        for op in ops {
            if let crate::view::Op::Runs(runs) = op {
                for run in runs { *levels.entry(run.bidi_level).or_default() += 1; }
            }
        }
        println!(
            "right-to-left: {} char(s) on {} line(s), Unicode bidi placement enabled",
            rtl.iter().sum::<usize>(),
            rtl.len()
        );
        println!("bidi runs    : {levels:?} (embedding level: painted runs)");
    }

    println!();
    if !fills.is_empty() {
        let mean = fills.iter().sum::<f32>() / fills.len() as f32;
        let var = fills.iter().map(|f| (f - mean) * (f - mean)).sum::<f32>() / fills.len() as f32;
        let worst = fills.iter().cloned().fold(0.0f32, f32::max);
        let best = fills.iter().cloned().fold(1.0f32, f32::min);
        println!(
            "justified lines: {}  mean fill {mean:.4}  spread {:.4}..{worst:.4}  stdev {:.4}",
            fills.len(),
            best,
            var.sqrt()
        );
    }
    if off_measure > 0 {
        println!("!! {off_measure} line(s) hang past the measure (overfull)");
    }
    // Which lines stand back from the margin, and by how much -- the work of a hanging
    // marker. A document whose list items wrap should never report none of these: that
    // the marker stopped being measured is a layout change too subtle to spot in a
    // glyph census.
    let mut offsets: BTreeMap<i32, usize> = BTreeMap::new();
    for l in &lines {
        let back = l.left / k - left_pt;
        if back > 1.0 {
            *offsets.entry((back * 10.0).round() as i32).or_default() += 1;
        }
    }
    if !offsets.is_empty() {
        let n: usize = offsets.values().sum();
        let steps: Vec<String> = offsets
            .iter()
            .map(|(t, c)| format!("{:.1}pt x{c}", *t as f32 / 10.0))
            .collect();
        println!(
            "hang         : {n} line(s) stand back from the margin at {}",
            steps.join(", ")
        );
    }
    println!("glyph census:");
    for (fam, n) in &census {
        println!("  {fam:<24} {n:>6} glyphs");
    }
    if !notdef.is_empty() {
        let n: usize = notdef.values().sum();
        let who = notdef
            .iter()
            .map(|(f, c)| format!("{f} x{c}"))
            .collect::<Vec<_>>()
            .join(", ");
        println!("notdef       : {n} drawn glyph(s) no face here has -- {who}");
    }
    let han: usize = source
        .chars()
        .filter(|c| matches!(*c as u32, 0x4E00..=0x9FFF))
        .count();
    let latin: usize = source.chars().filter(|c| c.is_ascii_alphabetic()).count();
    println!("source has {han} ideographs and {latin} latin letters");
    // Which of the page's code was read as a language, and how much of it the page then
    // wore: the two are counted apart because they fail apart. A fence naming nothing is
    // set plain by choice, a fence naming a language this build has not met is set plain
    // as a fact about the build, and a highlighter that was right about every token but
    // lost them between the layout and the display list would look perfect in the first
    // number and missing in the second.
    // Every block the page shows, a footnote's body included: these last lines are
    // about what the reader sees, and a formula or a fence inside a note is on the page
    // exactly as much as one in a paragraph. Counting only `Document::blocks` made the
    // two numbers below disagree and said nothing about why.
    let shown: Vec<&rubrica_doc::Block> = doc
        .blocks
        .iter()
        .chain(doc.footnotes.iter().flat_map(|f| f.blocks.iter()))
        .collect();
    {
        // A fence that was drawn as a diagram is not set as code at all: its words are
        // painted as diagram labels, and the `diagrams` line below is where it is
        // counted. A fence whose drawing failed is exactly what this census is about.
        let code: Vec<&rubrica_doc::Block> = shown
            .iter()
            .copied()
            .filter(|b| b.kind == rubrica_doc::BlockKind::Code && b.diagram.is_none())
            .collect();
        let named = code.iter().filter(|b| b.lang.is_some()).count();
        let read = code
            .iter()
            .filter(|b| b.lang.as_deref().is_some_and(crate::highlight::knows))
            .count();
        let mut inks: BTreeMap<&'static str, usize> = BTreeMap::new();
        for op in ops {
            let crate::view::Op::Runs(runs) = op else {
                continue;
            };
            for r in runs {
                let name = match r.color {
                    ColorRole::Keyword => "keyword",
                    ColorRole::String => "string",
                    ColorRole::Comment => "comment",
                    ColorRole::Number => "number",
                    ColorRole::Type => "type",
                    _ => continue,
                };
                *inks.entry(name).or_default() += 1;
            }
        }
        if !code.is_empty() {
            let names: Vec<String> = inks.iter().map(|(n, c)| format!("{n} x{c}")).collect();
            println!(
                "code         : {} block(s), {named} named a language, {read} of those a language \
                 this build reads; {} run(s) set in syntax ink [{}]",
                code.len(),
                inks.values().sum::<usize>(),
                names.join(", ")
            );
            let blind: Vec<&str> = code
                .iter()
                .filter(|b| !b.lang.as_deref().is_some_and(crate::highlight::knows))
                .map(|b| b.lang.as_deref().unwrap_or("(no language)"))
                .collect();
            if !blind.is_empty() {
                println!(
                    "  !! {} block(s) set plain: {}",
                    blind.len(),
                    blind.join(", ")
                );
            }
        }
    }
    // Counted from the source as well as from the cache: the two differ whenever a
    // formula repeats, and a formula that set from a face with no `MATH` table
    // still draws, just in the wrong shapes.
    let asked = shown
        .iter()
        .flat_map(|b| b.objects.iter())
        .filter(|o| matches!(o.kind, rubrica_doc::ObjectKind::Math { .. }))
        .count();
    if asked > 0 {
        let (set, bars, mut families, measured) = math.census();
        families.sort();
        families.dedup();
        println!(
            "math         : {asked} formulae, {set} set from [{}], {bars} rules drawn, {measured} measured from a MATH table",
            families.join(", ")
        );
    }
    // Scripts written as `x^2^` leave no mark of their own on the page: a raised run
    // is the very thing a citation's `¹` or an author's `<sup>` writes. The counts
    // therefore come from the reading itself, kept per block, and this line stands
    // only on a page that used the syntax -- a citation-only page prints none. What
    // follows the counts is where the two marks were set from, which is the formula
    // face when one on this machine carries a `MATH` table and the design's own
    // numbers when none does.
    let (raised, lowered) = shown.iter().fold((0usize, 0usize), |(r, l), b| {
        (r + b.scripts.raised, l + b.scripts.lowered)
    });
    if raised > 0 || lowered > 0 {
        let from = if theme.scripts_from.is_empty() {
            "the design's own numbers".to_string()
        } else {
            format!("the MATH table of {}", theme.scripts_from)
        };
        println!(
            "scripts      : {raised} raised, {lowered} lowered run(s); {:.3}em scale, {:.3}em raise, {:.3}em sink from {from}",
            theme.scripts.scale, theme.scripts.raise, theme.scripts.sink
        );
    }
    // A highlight is the one mark whose whole effect is a fill, and a `==` pair that
    // laid down no band is a mark the reader never sees. Counted from both sides for
    // the reason the strike rules are: the text says how many marks were read, the ops
    // say how many were drawn, and a page where the two disagree is the interesting
    // one. The reader's switch is visible here as well -- turned off, no pair is read
    // and this line does not stand at all -- as is a code span's own `==`, which is
    // never a mark.
    let (bands, marked) = shown.iter().fold((0usize, 0usize), |(b, k), blk| {
        (b + blk.highlights.bands, k + usize::from(blk.highlights.bands > 0))
    });
    if bands > 0 {
        let rects = ops
            .iter()
            .filter(|op| matches!(op, crate::view::Op::Rect { color: ColorRole::Highlight, .. }))
            .count();
        println!("highlight    : {bands} span(s) in {marked} block(s) -> {rects} band(s) drawn");
    }
    // A table's rules and an inline code span's capsule are both drawing choices of
    // the reader's rather than marks an author wrote, and both reach only the painter:
    // the grid the cells sit on is the same either way. Each line therefore stands only
    // when its switch is away from the design every page was drawn with before it
    // existed -- so a report of a page nobody switched stays the report it always was,
    // and a report that does carry the line is itself the record that the other set of
    // lines, or the plain code colour, was not what got drawn.
    if table_lines != TableLines::Grid {
        let tables = shown.iter().filter(|b| b.kind == rubrica_doc::BlockKind::Table).count();
        println!("tables       : {tables} table(s) drawn with the printed table's three rules");
    }
    if code_capsule {
        let spans: usize = shown
            .iter()
            .map(|b| {
                let prose = b
                    .spans
                    .iter()
                    .filter(|s| s.style.contains(rubrica_doc::InlineStyle::CODE))
                    .count();
                let cells = b.table.as_ref().map_or(0, |t| {
                    t.head
                        .iter()
                        .chain(t.rows.iter().flatten())
                        .map(|c| {
                            c.spans
                                .iter()
                                .filter(|s| s.style.contains(rubrica_doc::InlineStyle::CODE))
                                .count()
                        })
                        .sum::<usize>()
                });
                prose + cells
            })
            .sum();
        println!(
            "inline code  : {spans} code span(s), {} capsule(s) drawn",
            page.capsules_drawn
        );
    }
    // The numbers a typography preset may move, and the one switch that stands with
    // them, when they are not the design's own: a page whose markers hang where they
    // always hung prints no line, so the report of a reader who never opened a preset is
    // the report it always was. Only the ones that actually moved are named, because the
    // line is read to find out what changed.
    if !theme.layout_is_the_design() {
        let mut moved: Vec<String> = Vec::new();
        if theme.marker_inset_em != Theme::DESIGN_MARKER_INSET_EM {
            moved.push(format!("marker inset {:.2}em", theme.marker_inset_em));
        }
        if theme.list_marker_gap_em != Theme::DESIGN_LIST_MARKER_GAP_EM {
            moved.push(format!("list marker gap {:.2}em", theme.list_marker_gap_em));
        }
        if theme.list_bullet_size != Theme::DESIGN_LIST_BULLET_SIZE {
            moved.push(format!("bullet size {:.2}", theme.list_bullet_size));
        }
        if theme.quote_bar_gap_em != Theme::DESIGN_QUOTE_BAR_GAP_EM {
            moved.push(format!("quote bar gap {:.2}em", theme.quote_bar_gap_em));
        }
        if !theme.narrow_ragged {
            moved.push("narrow columns justified".to_string());
        }
        println!("layout       : {}", moved.join(", "));
    }
    // The two code switches, named for the same reason and on the same terms: a page
    // whose inks stand on the ladder, or whose fences are labelled, says so -- and a
    // reader of a page that turned neither on reads the report it always read.
    if theme.code_ladder {
        println!(
            "code ladder  : five code inks at least {:.1} L* apart",
            crate::view::CODE_LADDER_GAP
        );
    }
    if theme.code_lang_label {
        println!("code label   : each fence's language named in its corner");
    }
    // Diagrams, counted from the store and the source rather than from the ops: the
    // ops hold what was drawn, and a fence that did not parse has its source on the
    // page and no drawing at all -- the interesting document is the one where those
    // two disagree, and this is where a reader of the report can see it. The rows are
    // each scene's own arithmetic, one line per diagram, because a summary cannot
    // tell a box that wrapped from one that was placed a line too low.
    let fences = shown
        .iter()
        .filter(|b| b.diagram.is_some() || b.diagram_error.is_some())
        .count();
    if fences > 0 {
        let rows = diagrams.rows();
        let failed = shown.iter().filter(|b| b.diagram_error.is_some()).count();
        let elements: usize = rows.iter().map(|r| r.elements).sum();
        let edges: usize = rows.iter().map(|r| r.edges).sum();
        let count: (usize, usize) = rows
            .iter()
            .fold((0, 0), |(s, l), r| (s + r.shapes, l + r.labels));
        println!(
            "diagrams     : {fences} fence(s), {} drawn, {elements} element(s), {edges} link(s), {} shape(s), {} label(s), {failed} not drawn",
            rows.len(),
            count.0,
            count.1
        );
        for (i, r) in rows.iter().enumerate() {
            println!(
                "  [{i}] {:<10} {} element(s), {} link(s)  {:.1} x {:.1}pt  {} shape(s), {} label(s)",
                r.kind, r.elements, r.edges, r.width, r.height, r.shapes, r.labels
            );
        }
        for b in shown.iter().filter(|b| b.diagram_error.is_some()) {
            if let Some(reason) = b.diagram_error.as_deref() {
                println!("  !! not drawn: {reason}");
            }
        }
        // A diagram is scaled down to the column, so a shape outside its own scene box
        // is painted over whatever stands beside it with nothing on the page to say so.
        // The layout should never produce one, which is why it is checked.
        let outside = diagrams.outside();
        if outside.is_empty() && !rows.is_empty() {
            println!("  bounds     : every shape and label inside its scene");
        }
        if !outside.is_empty() {
            println!("!! {} piece(s) outside their scene box:", outside.len());
            for line in outside.iter().take(8) {
                println!("  {line}");
            }
        }
    }
    // Figures, one line each because a summary cannot tell a figure that kept the size
    // its author gave it from one the measure shrank -- and because the two ways a page
    // shows a picture, Markdown's `![]()` and HTML's `<img>`, are tallied apart: the
    // setting that turns the second back into its name is visible exactly here as the
    // count of tagged figures falling to zero while their words stay on the page.
    let figures: Vec<&rubrica_doc::ObjectKind> = shown
        .iter()
        .flat_map(|b| &b.objects)
        .map(|o| &o.kind)
        .filter(|k| matches!(k, rubrica_doc::ObjectKind::Image { .. }))
        .collect();
    if !figures.is_empty() {
        let mut html = 0usize;
        let mut zoomed = 0usize;
        let mut placed: Vec<String> = Vec::new();
        for kind in &figures {
            let rubrica_doc::ObjectKind::Image { src, html: from_tag, zoom, .. } = kind else {
                continue;
            };
            html += usize::from(*from_tag);
            zoomed += usize::from(zoom.is_some());
            // The size the page was laid out with, measured the very way the layout
            // measured it, so a figure that only shrinks on one of the two paths is
            // caught by the numbers rather than by an eye.
            let path = crate::images::ImageStore::resolve(base, src);
            let size = store.as_ref().and_then(|s| s.fit_zoomed(&path, column_pt, *zoom));
            let note = match zoom {
                Some(z) => format!(", zoom {z}%"),
                None => String::new(),
            };
            // An animated figure is a different thing on the page from a still one: it
            // moves, it holds a timer, and whether this reader plays it at all depends on
            // whether every frame is the whole picture. The count is printed only where
            // there is an animation, so a page of stills reads exactly as it did.
            let frames = store.as_ref().and_then(|s| s.frames(&path));
            let animation = match &frames {
                Some(f) if f.count > 1 && f.full => format!(", {} frames", f.count),
                Some(f) if f.count > 1 => format!(", {} frames, partial", f.count),
                _ => String::new(),
            };
            placed.push(match size {
                Some((w, h)) => format!("{src}{note}{animation}: {w:.1} x {h:.1}pt"),
                None => format!("{src}{note}{animation}: not measured"),
            });
        }
        println!(
            "images       : {} figure(s), {html} from an <img> tag, {zoomed} with a zoom",
            figures.len()
        );
        for (i, p) in placed.iter().enumerate() {
            println!("  [{i}] {p}");
        }
    }
    // A formula's arithmetic is invisible in a summary: a brace that was grown to its
    // grid and a brace drawn as one natural-size glyph are the same one line of the
    // census and a screen apart on the page. This prints the display list itself.
    if shapes {
        math.dump(&font);
        diagrams.dump(&font);
        for op in ops {
            let crate::view::Op::Runs(runs) = op else { continue };
            for run in runs {
                let width: f32 = run.advances.iter().sum();
                let origin = crate::view::glyph_origin(run.x, width, run.bidi_level);
                println!("glyph run    : level={} left={:.2} origin={:.2} width={:.2} baseline={:.2} face={} glyphs={:?}",
                    run.bidi_level, run.x, origin, width, run.baseline, run.family, run.glyphs);
            }
        }
        // The bands a highlighted page draws, with the geometry the reader sees. A
        // band is invisible to a census of glyphs and runs, so this is the only place
        // its reach and height can be read out of a report at all.
        for op in ops {
            let crate::view::Op::Rect { x, y, w, h, color: ColorRole::Highlight } = op else {
                continue;
            };
            println!("band         : left={x:.2} top={y:.2} width={w:.2} height={h:.2}");
        }
    }
    // Counted two ways on purpose: the marks in the text are what the reader can
    // follow, the entries in `footnotes` are what the author defined, and a document
    // where those disagree is the interesting one -- an uncited definition still has
    // to be set, and a citation with no note behind it has nothing to show.
    //
    // A raised number only counts with a citation action over it: a formula's
    // `mc<sup>2</sup>` wears the very same mark, and counting it here printed a
    // citation whose note never existed -- and whose rect the page cannot show.
    let cited = {
        let mut numbers: Vec<usize> = Vec::new();
        for (text, spans, actions) in all_spans(&doc) {
            for s in spans {
                if !s.style.contains(rubrica_doc::InlineStyle::SUPERSCRIPT) {
                    continue;
                }
                let reachable = actions.iter().any(|a| {
                    matches!(a.kind, rubrica_doc::ActionKind::Cite(_))
                        && a.range.start < s.range.end
                        && s.range.start < a.range.end
                });
                if !reachable {
                    continue;
                }
                if let Ok(n) = text[s.range.clone()].parse::<usize>() {
                    if !numbers.contains(&n) {
                        numbers.push(n);
                    }
                }
            }
        }
        numbers.len()
    };
    let defined = doc.footnotes.len();
    if cited > 0 || defined > 0 {
        let blocks: usize = doc.footnotes.iter().map(|f| f.blocks.len()).sum();
        println!("footnotes    : {cited} cited, {defined} defined, {blocks} blocks set");
    }
    // What a click can reach, counted on the page rather than in the source. A target
    // that wraps makes one rectangle per line, and a target the reader cannot follow
    // makes none at all -- so `rects` behind `ranges` by more than the wraps is a layout
    // that has lost a link, and `refused` climbing is a document full of `file:`.
    let ranges = all_actions(&doc).count();
    if ranges > 0 {
        // Every heading's address, in the order the page indexed them, so a fragment can
        // be asked whether anything on the page answers it.
        let slugs: Vec<String> = doc
            .blocks
            .iter()
            .filter(|b| matches!(b.kind, rubrica_doc::BlockKind::Heading(_)))
            .map(|b| crate::view::slug(&b.text))
            .collect();
        let refused = all_actions(&doc)
            .filter(|a| match &a.kind {
                rubrica_doc::ActionKind::Url(u) => {
                    !crate::view::openable(u)
                        && !u
                            .strip_prefix('#')
                            .is_some_and(|f| slugs.contains(&crate::view::slug(f)))
                        && crate::view::document_link(base, u).is_none()
                }
                _ => false,
            })
            .count();
        let links = page
            .hotspots
            .iter()
            .filter(|h| matches!(h.kind, crate::view::HotKind::Url(_)))
            .count();
        let jumps = page
            .hotspots
            .iter()
            .filter(|h| matches!(h.kind, crate::view::HotKind::Cite(_)))
            .count();
        let headings = page
            .hotspots
            .iter()
            .filter(|h| matches!(h.kind, crate::view::HotKind::Heading(_)))
            .count();
        let files = page
            .hotspots
            .iter()
            .filter(|h| matches!(h.kind, crate::view::HotKind::Document(_)))
            .count();
        // A fragment that names no heading is the interesting kind of dead link: the
        // address was spelled out by hand from a heading's own words, and one of the two
        // has since changed. Nothing on the page says so, so this does.
        let dead = all_actions(&doc)
            .filter(|a| match &a.kind {
                rubrica_doc::ActionKind::Url(u) => u
                    .strip_prefix('#')
                    .is_some_and(|f| !slugs.contains(&crate::view::slug(f))),
                _ => false,
            })
            .count();
        let on_page = slugs.len();
        println!(
            "targets      : {ranges} range(s) -> {links} link rect(s), {jumps} citation rect(s), {headings}/{on_page} heading jump(s), {files} document jump(s), {refused} refused"
        );
        if dead > 0 {
            println!("!! {dead} fragment link(s) name no heading on the page");
        }
        let tops: Vec<String> = page.note_tops.iter().map(|t| format!("{t:.1}")).collect();
        if !tops.is_empty() {
            println!("  notes at     : {} pt", tops.join(", "));
        }
    }
    // Struck runs are the only faint ink a page carries, so a faint rule in the op
    // list can only be a strike. Counted rather than trusted: a struck span that sets
    // no rule has lost the whole point of the mark, and one that sets a rule per
    // ideograph would be the same picture at a dozen times the ops.
    let struck = all_spans(&doc)
        .flat_map(|(_, spans, _)| spans)
        .filter(|s| s.style.contains(rubrica_doc::InlineStyle::STRIKETHROUGH))
        .count();
    if struck > 0 {
        let rules: Vec<f32> = ops
            .iter()
            .filter_map(|op| match op {
                crate::view::Op::Rect {
                    color: ColorRole::Faint,
                    h,
                    ..
                } => Some(*h / k),
                _ => None,
            })
            .collect();
        let thinnest = rules.iter().cloned().fold(f32::INFINITY, f32::min);
        println!(
            "strike       : {struck} span(s) -> {} rule(s), thinnest {thinnest:.2}pt",
            rules.len()
        );
        // Where each face on the page puts its own rule, in ems above the baseline:
        // read from `OS/2`, so a page that says these are all the same height has a
        // guessed number in it somewhere.
        let heights = census
            .keys()
            .filter_map(|fam| {
                let face = font.open_face(fam, 400, false)?;
                let (pos, weight) = font.strike_rule(face, theme.base);
                Some(format!("{fam} {:+.3}em/{:.2}pt", pos / theme.base, weight))
            })
            .collect::<Vec<_>>();
        println!("  heights    : {}", heights.join(", "));
    }
    // The two numbers are printed side by side because the failure is a disagreement
    // between them: a page whose solver took seventeen hyphenated breaks while its
    // painter drew no marks is a page of words cut in half with nothing to show where
    // they were cut, and every other number on this report reads as healthy.
    let crate::view::HyphenCount { breaks, marks } = page.hyphens;
    if breaks > 0 || marks > 0 {
        println!("hyphenation  : {breaks} break(s) taken, {marks} mark(s) drawn");
        if breaks != marks {
            println!(
                "  !! {breaks} split word(s) and {} mark(s): the split is not shown",
                marks
            );
        }
    }
    // The selectable text of the page, counted against the ink it is meant to describe.
    // A block that lays out without recording its lines is selectable everywhere except
    // where it was just laid out, which is invisible in a screenshot and shows up here
    // as a char count far behind the glyph count.
    {
        let chars: usize = page.sel.iter().map(|l| l.chars.len()).sum();
        let glyphs: usize = census.values().sum();
        let malformed = page
            .sel
            .iter()
            .filter(|l| l.xs.len() != l.chars.len() + 1 || l.ends.len() != l.chars.len()
                || l.xs.iter().chain(&l.ends).any(|x| !x.is_finite()))
            .count();
        let unordered = page.sel.windows(2).filter(|w| w[1].y < w[0].y).count();
        println!(
            "select       : {} line(s), {chars} char(s) indexed against {glyphs} drawn, {malformed} malformed, {unordered} out of order",
            page.sel.len()
        );
        // Read back the way `Ctrl`+`A` and a copy would: an index that satisfies its
        // invariants but yields nothing when asked for everything is still no use.
        let all = crate::view::Selection {
            from: crate::view::Caret { line: 0, ch: 0 },
            to: crate::view::Caret {
                line: page.sel.len().saturating_sub(1),
                ch: page.sel.last().map_or(0, |l| l.chars.len()),
            },
        };
        let copied = crate::view::selection_text(&page.sel, all);
        let bands = crate::view::selection_rects(&page.sel, all).len();
        // The separators counted apart from the text: a page with a grid on it has to
        // answer with tabs, and one whose blocks run together has lost the boundary
        // between them -- neither of which is visible in a total character count.
        let lines = copied.matches('\n').count();
        let tabs = copied.matches('\t').count();
        println!(
            "  whole page : {} char(s) copied in {bands} band(s), {lines} line break(s), {tabs} tab(s)",
            copied.chars().count()
        );
        let objects: usize = page.sel.iter().map(|l| l.copies.len()).sum();
        let placeholders = copied.chars().filter(|c| *c == '\u{fffc}').count();
        println!("  copy source: {objects} object(s) restored, {placeholders} unresolved placeholder(s)");
    }
    // A grid read back the way a copy of it hands it over, one field per cell and one
    // line per row -- the same text the clipboard would get, so the numbers above and
    // the fields below can be set against each other. The whole-page census says how
    // many tabs a page has; this says which fields they separate, and a field that
    // holds a tab or a break of its own is quoted rather than left to split the row.
    if let Some(asked) = table_select.as_deref() {
        let spec = crate::cells::parse_spec(asked).map_err(|e| -> Error { e.into() })?;
        let grids = crate::cells::grids(&page.cells);
        let (what, fields) = crate::cells::selection(&grids, spec).map_err(|e| -> Error { e.into() })?;
        println!("table select : {what}");
        print!("{fields}");
    }
    // Where the reader's own pages stand at the height a window of that size would give
    // them: the same walk the page stack, the page counter and a press of the space bar
    // all read. Printed as the numbers they are -- the stops, the lines each page holds,
    // and the step between one page and the next -- because the properties a page turn
    // is judged by are all of them arithmetic: a stop on a line's own top, no page
    // ending on half a line, and two lines carried over from the page before.
    if let Some(page_height) = page_stops {
        let bands = crate::view::table_page_bands(&page.sel, &page.ops, &page.cells, page_height * k);
        let pages = crate::view::reader_pages(&bands, &page.table_headers, &page.anchor_tops, height, page_height, k);
        println!(
            "page stops  : {} page(s) of {page_height}pt, {} line(s) of overlap",
            pages.len(),
            crate::view::PAGE_OVERLAP_LINES
        );
        let mut previous = 0.0;
        for (index, stop) in pages.iter().enumerate() {
            let step = if index == 0 { 0.0 } else { stop.top - previous };
            println!(
                "  [{index:>3}] top {:>9.2}pt  lines {:>6}..{:<6} foot {:>9.2}pt  step {step:>8.2}pt",
                stop.top, stop.first, stop.last, stop.foot
            );
            previous = stop.top;
        }
        let steps: Vec<f32> = pages.windows(2).map(|pair| pair[1].top - pair[0].top).collect();
        let min = steps.iter().copied().fold(f32::INFINITY, f32::min);
        let max = steps.iter().copied().fold(0.0, f32::max);
        let opens = pages
            .iter()
            .skip(1)
            .filter(|stop| bands.iter().any(|line| (line.0 / k - stop.top).abs() < 0.01))
            .count();
        let feet = pages
            .iter()
            .filter(|stop| {
                bands.iter().any(|line| (line.1 / k - stop.foot).abs() < 0.01)
            })
            .count();
        let inside = pages
            .iter()
            .filter(|stop| stop.foot <= stop.top + page_height + 0.01)
            .count();
        let shared = pages
            .windows(2)
            .filter(|pair| pair[0].last.saturating_sub(pair[1].first) == crate::view::PAGE_OVERLAP_LINES)
            .count();
        println!("page step   : min {min:.2}pt, max {max:.2}pt over {} step(s)", steps.len());
        // The first page opens at the document's own top rather than on a line, which is
        // what every page before it would have done: there is no line above the first.
        println!(
            "page opens  : {opens} of {} page(s) after the first on a line's own top; the first at the document's own top {:.2}pt",
            pages.len().saturating_sub(1),
            pages.first().map_or(0.0, |stop| stop.top)
        );
        println!("page feet   : {feet} of {} page(s) on a line's own bottom, {inside} inside their own height", pages.len());
        println!(
            "page share  : {shared} of {} boundary(ies) carry {} line(s) over",
            steps.len(),
            crate::view::PAGE_OVERLAP_LINES
        );
    }
    Ok(())
}

/// Every clickable range the source asks for, prose and grid alike. A table's targets
/// are recorded on its cells, so counting only the blocks' would report a document
/// whose clickable text vanishes as soon as it is put in a table.
fn all_actions(doc: &rubrica_doc::Document) -> impl Iterator<Item = &rubrica_doc::Action> {
    all_blocks(doc).flat_map(|b| {
        let cells = b
            .table
            .iter()
            .flat_map(|t| t.head.iter().chain(t.rows.iter().flatten()))
            .flat_map(|c| &c.actions);
        b.actions.iter().chain(cells)
    })
}

/// Every styled run, with the text its range indexes and the actions its block or
/// cell carries: a cell's spans count into its own cell's text, not into the block's.
fn all_spans(
    doc: &rubrica_doc::Document,
) -> impl Iterator<Item = (&str, &[rubrica_doc::Span], &[rubrica_doc::Action])> {
    all_blocks(doc).flat_map(|b| {
        let cells = b
            .table
            .iter()
            .flat_map(|t| t.head.iter().chain(t.rows.iter().flatten()))
            .map(|c| (c.text.as_str(), c.spans.as_slice(), c.actions.as_slice()));
        std::iter::once((b.text.as_str(), b.spans.as_slice(), b.actions.as_slice())).chain(cells)
    })
}

/// The page's blocks plus the blocks of its notes: a footnote is set by the same
/// layout, so a census that stops at `blocks` cannot see what it does.
fn all_blocks(doc: &rubrica_doc::Document) -> impl Iterator<Item = &rubrica_doc::Block> {
    doc.blocks
        .iter()
        .chain(doc.footnotes.iter().flat_map(|f| &f.blocks))
}

/// How many of these characters belong to a script that reads right to left.
fn count_rtl(chars: &[char]) -> usize {
    chars.iter().filter(|c| is_rtl(**c)).count()
}

/// True for the Unicode blocks whose default direction is right to left: Hebrew,
/// Arabic and its two supplements, Syriac, Thaana, NKo, Samaritan, Mandaic, and the
/// presentation forms of the first two.
///
/// Blocks rather than the generated `Bidi_Class` property, because the question this
/// answers is how much of a page the missing feature would have to carry. A property
/// file bought for that is a dependency nobody reads and everybody has to trust.
fn is_rtl(c: char) -> bool {
    matches!(
        c as u32,
        0x0590..=0x05FF
            | 0x0600..=0x06FF
            | 0x0700..=0x074F
            | 0x0780..=0x08FF
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFF
    )
}

#[cfg(test)]
mod tests {
    use super::{count_rtl, is_rtl};

    #[test]
    fn the_census_counts_the_scripts_that_read_backwards() {
        for c in [
            '\u{5D0}', '\u{627}', '\u{710}', '\u{7CA}', '\u{840}', '\u{FB4F}',
        ] {
            assert!(is_rtl(c), "{c:?} (U+{:04X}) reads right to left", c as u32);
        }
        // The scripts that already work, and the punctuation between them: a census
        // that counted a comma would report every English page as carrying the gap.
        for c in ['\u{4E2D}', 'a', '1', ' ', '-', '\u{2014}'] {
            assert!(!is_rtl(c), "{c:?} does not");
        }
    }

    #[test]
    fn a_line_counts_only_the_characters_it_holds() {
        let mixed: Vec<char> = "\u{627}\u{644}m".chars().collect();
        assert_eq!(count_rtl(&mixed), 2, "two Arabic letters and a Latin one");
        assert_eq!(count_rtl(&"plain".chars().collect::<Vec<_>>()), 0);
    }
}
