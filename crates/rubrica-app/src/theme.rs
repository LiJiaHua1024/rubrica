//! The typographic design: scale, spacing, and which family serves which script.
//!
//! Only families already installed on Windows are named. Shipping or extracting
//! someone else's font files is not on the table, and a reader that cannot render
//! without them is more fragile than one that picks good system faces.
//!
//! The default uses sans-serif faces so the Latin letters and numerals in a mixed
//! heading read at the same weight as the surrounding text. [`TextFace`] also offers
//! a serif pairing.

use rubrica_doc::{BlockKind, InlineStyle};
use rubrica_type::units::Pt;

/// A named role rather than a family, so a theme can remap per language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Body,
    Heading,
    Mono,
}

/// Per-role family choices. `cjk` wins for Han/Kana/Hangul nodes, which is how
/// one paragraph sets Latin and Chinese from two different faces.
#[derive(Clone, Debug)]
pub struct Fonts {
    pub latin: [String; 3],
    pub cjk: [String; 3],
    pub japanese: [String; 3],
    pub korean: [String; 3],
    /// Latin, Chinese, Japanese and Korean emphasis; empty means the normal family.
    pub emphasis: [String; 4],
    /// Tried when a family is missing or a face lacks a glyph.
    pub fallback: Vec<String>,
    /// The face formulas are set from, then a substitute.
    ///
    /// Named here rather than chosen per role because a `MATH` table is a property of
    /// a face: the layout constants that place every bar and script come from it, so
    /// the choice decides how a formula looks more than any size or weight does.
    pub math: [String; 2],
}

impl Default for Fonts {
    fn default() -> Self {
        // The two Latin reading faces are the first entry of the list the reader chooses
        // from, so the default cannot drift away from what the menu calls the default.
        let pair = TextFace::ALL[0];
        Self {
            latin: [pair.body.to_string(), pair.heading.to_string(), "Consolas".into()],
            cjk: ["Microsoft YaHei".into(), "Microsoft YaHei".into(), "Consolas".into()],
            japanese: ["Yu Gothic".into(), "Yu Gothic".into(), "MS Gothic".into()],
            korean: ["Malgun Gothic".into(), "Malgun Gothic".into(), "GulimChe".into()],
            emphasis: [String::new(), "KaiTi".into(), String::new(), String::new()],
            // The emoji face, after the symbol face rather than before it: a face no
            // list names is a face the reader never sees, and the glyph for ⚠️ or
            // 🎉 came out as an empty box because nothing on this list owned it. It
            // goes last because of how it draws without its palette: the emoji face
            // builds an emoji out of several stacked layers, and a page that paints
            // glyphs in one ink shows those layers as hatching, while the older symbol
            // face has the same characters as a single clean outline. Anything only
            // the emoji face owns still gets drawn (and is still better than a box).
            fallback: vec![
                "Segoe UI".into(),
                "Microsoft YaHei".into(),
                "Segoe UI Symbol".into(),
                "Segoe UI Emoji".into(),
            ],
            math: ["Cambria Math".into(), "Segoe UI Symbol".into()],
        }
    }
}

impl Fonts {
    pub fn family(&self, role: Role, cjk: bool) -> &str {
        let list = if cjk { &self.cjk } else { &self.latin };
        &list[role as usize]
    }
}

/// Everything a resolved run needs to be measured and painted.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedStyle {
    pub family: String,
    pub cjk_family: String,
    pub japanese_family: String,
    pub korean_family: String,
    pub cjk_italic: Option<bool>,
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    /// Letter spacing in ems, negative for large display sizes.
    pub tracking: f32,
    pub color: ColorRole,
    pub mono: bool,
    /// How far the run sits above the baseline of the line carrying it, in points.
    ///
    /// Positive is **up**, which is the direction the only thing that uses it needs:
    /// a raised citation mark. The painter negates it into the run's drop, and the
    /// line loop counts it into the ascent so a raised run cannot be clipped by the
    /// line above. Zero for prose.
    pub raise: Pt,
    /// Draw a rule through the run. Kept as a flag rather than a position because
    /// where the rule goes is the face's business: it comes from that font's `OS/2`
    /// table at paint time, so a struck Han span and a struck Latin span each sit at
    /// the height their own designer chose.
    pub strike: bool,
    /// Lay a band of the reader's highlighter behind the run's words, for `==marked==`
    /// text. A flag for the same reason as the two above: the band is geometry the
    /// painter works out from the size it is drawing at, not part of the run's face.
    pub highlight: bool,
    /// Draw a capsule behind the run's words, for inline code. A flag for the same
    /// reason as the three above, and one that says nothing about measurement: the
    /// capsule's box is painted from the run's own size, so the line breaks where it
    /// broke before it was drawn.
    pub capsule: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorRole {
    Text,
    Muted,
    Accent,
    Code,
    Faint,
    TableRule,
    /// A block surface (the code panel), not an ink: a text colour used as a fill
    /// reads as a smudge rather than a panel.
    Surface,
    /// The band a `==marked==` span sits on. A fill like [`ColorRole::Surface`], but
    /// drawn per span and under the words it marks rather than once per block, so
    /// what it has to satisfy is the page's own ink on top of it.
    Highlight,
    /// The paper a page-stack reader puts under the display list.
    PageSurface,
    /// The soft edge and shadow that lift a page-stack card off the reader background.
    PageShadow,
    /// The five inks a code block's words are told apart by. They are roles rather than
    /// colours because a theme has to answer for both its pages: what reads as a string
    /// on paper the colour of is a dull brown, and the same brown on a night page is
    /// invisible, so the reader of [`crate::view::Palette`] decides.
    ///
    /// Kept few on purpose. A highlighter with twelve inks makes a twenty-line function
    /// look like a bag of sweets, and the reader's eye gives up on the sixth distinction
    /// before the code's own shape is visible -- which is the shape these five exist to
    /// show: what is said, what is meant, and what is a comment on both.
    Keyword,
    String,
    Comment,
    Number,
    Type,
    /// The band the document tabs sit on. A strip the same colour as the page reads as
    /// part of it, which is how tab ink and page ink came to be read as one surface;
    /// its own colour is what makes the strip chrome and the page paper.
    TabStrip,
    /// An unselected tab's pill, lighter than the strip it sits on but darker than the
    /// page, so it reads as a control resting on the strip rather than as a hole in it.
    TabInactive,
    /// An unselected tab under the pointer.
    TabHover,
    /// The ink a selected tab's label is set in. A label in the page's own text colour
    /// on the accent would be chosen for the page's sake; this one is chosen for the
    /// accent's, which is a different question -- what can be read on that fill.
    OnAccent,
    /// The tree panel's own surface, and the ink on it. The six roles from here down
    /// are the window's furniture: a theme may name them, and one that says nothing
    /// gets them from the page's own colours -- the panel's colour for the sidebar,
    /// the quiet ink for its words -- so a theme of one key is still a whole window.
    Sidebar,
    SidebarText,
    /// An unselected tab's label.
    TabText,
    /// The fill under a selected tab's label, and the ink that fill asks for: the
    /// page's accent and its pairing, unless the theme has its own window in mind.
    TabActive,
    OnTabActive,
    /// The one-pixel rule that divides a strip from what it governs.
    Divider,
}

/// The reader's size preference, as a step on a ladder rather than a free ratio.
///
/// A ladder because a reset key has to be able to name the design size again: with
/// a multiplier carried from press to press, the rounding of the last press is the
/// error of the next `Ctrl`+`0`, and the page never quite comes back to what it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zoom(i32);

impl Zoom {
    /// The design's own size. `Ctrl`+`0` returns here and a fresh theme starts here.
    pub const DESIGN: Zoom = Zoom(0);
    /// Per step. Coarse on purpose, and the browser convention: two sizes the eye
    /// cannot separate are one wasted key press, while a jump big enough to be worth
    /// the press is still small enough not to lose the reader's place in a paragraph.
    const RATIO: f32 = 1.2;
    /// The ends of the ladder. Below the first a line is unreadable rather than
    /// merely small; above the last the measure — which is a number of em, so it
    /// grows with the size — has long since run into the window edge, and the page
    /// is a column of two-word lines.
    const MIN: i32 = -3;
    const MAX: i32 = 4;

    pub fn up(self) -> Zoom {
        Zoom((self.0 + 1).min(Self::MAX))
    }

    pub fn down(self) -> Zoom {
        Zoom((self.0 - 1).max(Self::MIN))
    }

    /// The multiplier to apply to the design's body size. Clamped, so a `Zoom` built
    /// from elsewhere cannot escape the ladder.
    pub fn factor(self) -> f32 {
        Self::RATIO.powi(self.0.clamp(Self::MIN, Self::MAX))
    }

    /// As a percentage of the design, which is the unit a reader is shown: 100 at
    /// [`Zoom::DESIGN`].
    pub fn percent(self) -> u32 {
        (f64::from(self.factor()) * 100.0).round() as u32
    }

    /// The step nearest a requested percentage, for input that is not key presses —
    /// a saved preference, or the headless report's `--zoom`.
    pub fn nearest_percent(pct: f32) -> Zoom {
        let mut best = Self::DESIGN;
        let mut closest = f32::INFINITY;
        for step in Self::MIN..=Self::MAX {
            let z = Zoom(step);
            let d = (z.percent() as f32 - pct).abs();
            if d < closest {
                closest = d;
                best = z;
            }
        }
        best
    }
}

/// Line height as a multiple of the font size. Chinese needs noticeably more
/// leading than Latin at the same point size: ideographs are full-square, so the
/// descender gap that separates Latin lines is absent.
#[derive(Clone, Debug)]
pub struct Leading {
    pub latin: f32,
    pub cjk: f32,
}

impl Leading {
    pub fn for_mixed(&self, mixed: bool) -> f32 {
        if mixed { self.cjk } else { self.latin }
    }
}

/// A face pairing the reader can ask for, and the name it is asked for by.
///
/// Body and heading are chosen as one pair rather than as two settings, because the
/// pairing is the thing that has been judged: a body face swapped on its own leaves the
/// headings in whatever face they had, and two serifs that were never picked to sit
/// together read as a mistake rather than as a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextFace {
    pub label: &'static str,
    pub body: &'static str,
    pub heading: &'static str,
}

impl TextFace {
    /// Everything the reader is offered, in the order they see it. The first entry is
    /// what a reader who never opens the menu gets, and [`Theme::set_face`] indexes
    /// these.
    pub const ALL: [TextFace; 4] = [
        TextFace { label: "Default", body: "Segoe UI", heading: "Segoe UI" },
        TextFace { label: "Serif", body: "Georgia", heading: "Georgia" },
        TextFace { label: "Humanist", body: "Candara", heading: "Candara" },
        TextFace { label: "Monospace", body: "Consolas", heading: "Consolas" },
    ];
}

/// One of the widths a line of prose is allowed to be set to.
///
/// Named choices rather than a slider or a number of characters, because the reader is
/// not tuning a length: they either want fewer words per line, the design's own, or are
/// willing to pay for a long line to fill a wide window. Three rungs is the most that
/// can be told apart at a glance in one reflow, and the middle one is the size the page
/// was designed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub label: &'static str,
    pub em: Pt,
}

impl Measure {
    /// What the reader is offered, in the order they see it, indexed by
    /// [`Theme::measure`]. `28em` is about fifty Latin characters or twenty-eight
    /// ideographs, which is a book column; `46em` is a newspaper's, which some readers
    /// on a wide monitor want and which the design would never have chosen for itself.
    pub const ALL: [Measure; 4] = [
        Measure { label: "Narrow", em: 28.0 },
        Measure { label: "Normal", em: 36.0 },
        Measure { label: "Wide", em: 46.0 },
        Measure { label: "Extra wide", em: 58.0 },
    ];

    /// The rung a fresh theme starts on, and the one [`Theme::default`] takes its
    /// [`Theme::max_measure_em`] from.
    pub const DESIGN: usize = 1;
}

/// Which rules a table draws around and inside itself.
///
/// A reader's choice rather than a document's, because both sets say the same thing
/// about the same grid -- where a column ends and a row begins -- and which one reads
/// better is a matter of taste: a spreadsheet of every boundary, or the three rules of
/// a printed table. Only the lines change between them; every coordinate a cell is
/// measured at is the same in both, so switching one for the other cannot move a row,
/// a column, or the reader's place on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableLines {
    /// A rule under every row and between every column, the design's original set.
    #[default]
    Grid,
    /// A rule above the table, under its header, and below its last row; nothing
    /// between rows and no vertical rules at all.
    Booktabs,
}

/// The layout numbers, and the one switch that belongs with them, a caller may set on
/// top of whatever the page already has.
///
/// `None` is "leave it": a page drawn from a preset that already carries a marker gap
/// keeps it when the command line says nothing, which is why these are not the numbers
/// themselves. The design's own values live on [`Theme`]; this is only the layer the
/// command line writes through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutOverrides {
    pub marker_inset_em: Option<Pt>,
    pub list_marker_gap_em: Option<Pt>,
    pub list_bullet_size: Option<f32>,
    pub quote_bar_gap_em: Option<Pt>,
    pub narrow_ragged: Option<bool>,
    /// Whether the five code inks stand on the lightness ladder. `None` is a command
    /// line that said nothing about it, which leaves whatever preset the page carries.
    pub code_ladder: Option<bool>,
    /// Whether a fence's language is named in its corner, on the same terms.
    pub code_lang_label: Option<bool>,
}

impl LayoutOverrides {
    pub fn apply(&self, t: &mut Theme) {
        if let Some(value) = self.marker_inset_em {
            t.marker_inset_em = value;
        }
        if let Some(value) = self.list_marker_gap_em {
            t.list_marker_gap_em = value;
        }
        if let Some(value) = self.list_bullet_size {
            t.list_bullet_size = value;
        }
        if let Some(value) = self.quote_bar_gap_em {
            t.quote_bar_gap_em = value;
        }
        if let Some(on) = self.narrow_ragged {
            t.narrow_ragged = on;
        }
        if let Some(on) = self.code_ladder {
            t.code_ladder = on;
        }
        if let Some(on) = self.code_lang_label {
            t.code_lang_label = on;
        }
    }
}

/// How a script is set against the word it belongs to: the fraction of the word's
/// size one is set at, and how far a raised one is lifted and a lowered one sunk,
/// as fractions of the word's own size.
///
/// The three come from the formula face's `MATH` table ([`Theme::learn_scripts`]),
/// because that is the face that knows where its own exponents sit; the default is
/// the design's own reading, for a machine whose faces carry no such table. They
/// are held together rather than apart so a raised citation mark, an author's
/// `x^2^` and a `<sup>` cannot drift to three different sizes on one page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptMetrics {
    pub scale: f32,
    pub raise: f32,
    pub sink: f32,
}

impl Default for ScriptMetrics {
    fn default() -> Self {
        // The design's own numbers, and the same for both marks: a raised mark sits
        // near the word's cap height, a lowered one is sunk by a fifth of the word.
        Self { scale: 0.7, raise: 0.62, sink: 0.2 }
    }
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub fonts: Fonts,
    /// The body size being read right now, in points: the design's own size scaled by
    /// [`Theme::zoom`]. Written only by [`Theme::set_zoom`], because everything else
    /// here is stated in ems of it.
    pub base: Pt,
    pub design_base: Pt,
    pub tracking_em: f32,
    /// Heading sizes as a multiple of `base`, index 0 = h1.
    pub heading_scale: [f32; 6],
    pub heading_leading: Leading,
    pub body_leading: Leading,
    /// Vertical space above a block, as multiples of the body line height.
    pub space_before_body: f32,
    pub space_before_heading: f32,
    pub space_before_code: f32,
    /// Longest readable measure, in ems of the body size.
    ///
    /// Ems rather than points, so it is a number of characters: a glyph is about half
    /// an em wide in Latin and a whole em in Chinese, so a measure that is a length in
    /// ems holds the same count of them at any size. Zooming changes the size of the
    /// page, not how much text a line carries.
    ///
    /// Written only by [`Theme::set_measure`], which is what keeps it in step with the
    /// [`Theme::measure`] index the menu reads.
    pub max_measure_em: Pt,
    pub first_line_indent_em: Pt,
    pub keep_korean_words: bool,
    /// Fraction of a full-width punctuation advance reclaimed by the paragraph core.
    pub punctuation_compression: f32,
    /// Maximum closing-punctuation overhang in ems of the current body size.
    pub hanging_punctuation_em: Pt,
    /// Stop justifying short columns where stretching overwhelms word spacing.
    pub ragged_below_em: Pt,
    /// Whether a column narrower than [`Theme::ragged_below_em`] is set ragged-right.
    ///
    /// The switch that belongs beside the width, and the reason it is a switch as well
    /// as a number: a reader who wants the fallback gone at every width says so here,
    /// rather than by setting the width to zero -- which is a width, and reads as one.
    /// On is the design's own behaviour: every narrow column this reader has ever set
    /// fell back to the left margin, and a page that stopped doing it would be a change
    /// nobody asked for.
    pub narrow_ragged: bool,
    pub quote_indent_em: Pt,
    pub list_indent_em: Pt,
    pub definition_indent_em: Pt,
    /// How far a quotation's bar stands to the left of the column it marks, in ems of
    /// the body size. Half an em is the design's own number, and the bar has been drawn
    /// there since the first page: the bar sits out in the margin, where it is over
    /// nothing, rather than in the measure the words were fitted to.
    pub quote_bar_gap_em: Pt,
    /// Extra air between a list's marker and the words of its item, in ems of the item's
    /// own size. Zero is the design's number: the marker ends with a word space, and the
    /// space it leaves is the air the author of the page already had.
    ///
    /// The marker leads the item's paragraph, so this is an advance inside that
    /// paragraph rather than a position the painter picks -- see the marker's own
    /// layout in `view`, which is the only place it can be spent.
    pub list_marker_gap_em: Pt,
    /// The least width a list marker's gutter may have, in ems: the distance from an
    /// item's left edge to the column its words are set at. Zero means the marker's own
    /// measured width and nothing more, which is what every page has always done; a
    /// larger number keeps the words of a list off the marker even when the marker is a
    /// narrow one, and is clamped by the marker when the marker is wider than it.
    pub marker_inset_em: Pt,
    /// The size a list's marker is set at, as a multiple of the item's prose size. One
    /// is the design's number: a marker is prose, and a bullet drawn at its own size
    /// beside the words it introduces is the shape the page was designed around.
    pub list_bullet_size: f32,
    /// Fraction of the available margin space a wide table may borrow, 0..=1.
    pub wide_table_factor: f32,
    /// The reader's size preference, applied to [`Theme::base`] by [`Theme::set_zoom`].
    /// Carried by the theme so a relayout needs only the theme it is already handed.
    pub zoom: Zoom,
    /// Which of [`TextFace::ALL`] the Latin faces were taken from. Kept as an index
    /// rather than read back off [`Theme::fonts`], because the menu has to check the row
    /// that is really on the page and two pairings could share a body face.
    pub face: usize,
    /// Which of [`Measure::ALL`] the width cap came from, kept for the same reason
    /// [`Theme::face`] is: the menu has to check the row that is on the page.
    pub measure: usize,
    /// How a superscript or a subscript is set, learned from a font engine by
    /// [`Theme::learn_scripts`].
    pub scripts: ScriptMetrics,
    /// The face [`Theme::scripts`] came from, or empty while the fallback numbers
    /// stand -- so a report can say where the marks were set from.
    pub scripts_from: String,
    /// Whether inline code is drawn as a capsule behind its words. The switch, not
    /// the geometry: a capsule is painted from the run's own size, so turning this
    /// on changes nothing about how the line was measured or where it broke. Off
    /// by default, which reads code as the face and ink the author asked for.
    pub code_capsule: bool,
    /// Which rules a table draws around and inside itself. Read by the grid's own
    /// layout, so switching it redraws nothing about a cell but its lines.
    pub table_lines: TableLines,
    /// Whether the five code inks are re-spaced on a lightness ladder. Off by default:
    /// the design's five are picked by hand, and every page a reader has seen was drawn
    /// with them. On, the five keep their hues and their own order but stand a fixed step
    /// apart in CIE L*, which is the distance that tells them apart at a glance on either
    /// page -- the hand-picked set is a fifth of that apart, which is a difference the eye
    /// reads as one ink rather than five.
    ///
    /// A switch rather than a new palette because the change is visible: a reader who
    /// wants the design's own inks keeps them, and the ladder is applied over whatever
    /// colour theme is on the page, because the spacing is what the reader asked for.
    pub code_ladder: bool,
    /// Whether a fence's language is named in the corner of its own panel. Off by
    /// default: the words are the author's, and a page that named the language is ink the
    /// design never put there. On, it is set small and quiet from the run's own size in
    /// the panel's top right, and not one line of the page moves for it.
    pub code_lang_label: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            fonts: Fonts::default(),
            base: Self::DESIGN_BASE,
            design_base: Self::DESIGN_BASE,
            tracking_em: 0.0,
            heading_scale: [2.0, 1.48, 1.26, 1.18, 1.12, 1.075],
            heading_leading: Leading { latin: 1.3, cjk: 1.4 },
            body_leading: Leading { latin: 1.65, cjk: 1.78 },
            space_before_body: 0.72,
            space_before_heading: 1.65,
            space_before_code: 1.0,
            max_measure_em: Measure::ALL[Measure::DESIGN].em,
            // Chinese prose conventionally indents the first line two ideographs;
            // Latin prose does not indent at all when paragraphs are separated by
            // space, so this stays small.
            first_line_indent_em: 0.0,
            keep_korean_words: true,
            // On out of the box, because the alternative is what a reader otherwise
            // meets on the first Chinese paragraph: a full-width mark is drawn with
            // its ink at one end of the box, so a comma or a full stop stands an em
            // away from the character after it. Half a mark is that blank and nothing
            // else, which is what this reclaims; a Latin page is untouched by it,
            // since no Latin face draws its punctuation that way.
            punctuation_compression: 0.5,
            hanging_punctuation_em: 0.0,
            ragged_below_em: 16.0,
            narrow_ragged: true,
            quote_indent_em: 1.2,
            list_indent_em: 1.6,
            definition_indent_em: 1.5,
            // The four numbers a typography preset can move without moving the page a
            // reader who never opened one is reading: each default is the number the
            // design had written into the layout by hand.
            quote_bar_gap_em: Self::DESIGN_QUOTE_BAR_GAP_EM,
            list_marker_gap_em: Self::DESIGN_LIST_MARKER_GAP_EM,
            marker_inset_em: Self::DESIGN_MARKER_INSET_EM,
            list_bullet_size: Self::DESIGN_LIST_BULLET_SIZE,
            wide_table_factor: 1.0,
            zoom: Zoom::DESIGN,
            face: 0,
            measure: Measure::DESIGN,
            scripts: ScriptMetrics::default(),
            scripts_from: String::new(),
            code_capsule: false,
            table_lines: TableLines::default(),
            code_ladder: false,
            code_lang_label: false,
        }
    }
}

impl Theme {
    /// 13.5pt is ~18px at 96 dpi, the size long-form CJK reading settles on.
    ///
    /// A constant rather than a value remembered on the instance: the live [`Theme::base`]
    /// is always this number times the zoom and never a step off the last press, so
    /// `Ctrl`+`0` lands exactly here however far the reader had wandered.
    pub const DESIGN_BASE: Pt = 13.5;

    /// The four layout numbers the design was drawn with. Named rather than written
    /// twice, because a report has to be able to say whether a page is still the
    /// design's own -- and because a default that drifted away from the number the
    /// layout used to carry by hand would be a page nobody asked for.
    pub const DESIGN_QUOTE_BAR_GAP_EM: Pt = 0.5;
    pub const DESIGN_LIST_MARKER_GAP_EM: Pt = 0.0;
    pub const DESIGN_MARKER_INSET_EM: Pt = 0.0;
    pub const DESIGN_LIST_BULLET_SIZE: f32 = 1.0;

    /// Whether every one of the layout numbers, and the narrow-column switch that stands
    /// beside them, is still the design's own -- the state every page was in before a
    /// preset or a command line could move them.
    pub fn layout_is_the_design(&self) -> bool {
        self.quote_bar_gap_em == Self::DESIGN_QUOTE_BAR_GAP_EM
            && self.list_marker_gap_em == Self::DESIGN_LIST_MARKER_GAP_EM
            && self.marker_inset_em == Self::DESIGN_MARKER_INSET_EM
            && self.list_bullet_size == Self::DESIGN_LIST_BULLET_SIZE
            && self.narrow_ragged
    }

    /// Read the page at a new size.
    ///
    /// One number carries the whole zoom because every other metric in a `Theme` is
    /// already an em of it: leading, block spacing, indents and the measure all follow
    /// the body size, so the page grows as a design rather than as text in a frame.
    pub fn set_zoom(&mut self, zoom: Zoom) {
        self.zoom = zoom;
        self.base = self.design_base * zoom.factor();
    }

    /// Set the page in one of the offered pairings, by its index in [`TextFace::ALL`].
    ///
    /// Only the Latin roles move. The Han faces stay as they are because no pairing here
    /// is a Han face: a reader asking for serif Latin prose still gets a Chinese
    /// paragraph in the one family that draws it properly.
    pub fn set_face(&mut self, face: usize) {
        let Some(f) = TextFace::ALL.get(face) else { return };
        self.face = face;
        self.fonts.latin[Role::Body as usize] = f.body.to_string();
        self.fonts.latin[Role::Heading as usize] = f.heading.to_string();
    }

    /// Set the page to one of the offered measures, by its index in [`Measure::ALL`].
    ///
    /// The cap and the index move together and nowhere else, so a layout and the menu
    /// row that describes it cannot disagree.
    pub fn set_measure(&mut self, measure: usize) {
        let Some(m) = Measure::ALL.get(measure) else { return };
        self.measure = measure;
        self.max_measure_em = m.em;
    }

    pub fn set_wide_table_factor(&mut self, factor: f32) {
        self.wide_table_factor = factor.clamp(0.0, 1.0);
    }

    /// Draw a capsule behind inline code, or read it as plain monospaced ink.
    ///
    /// A painting decision only: the flag travels to the painter through
    /// [`ResolvedStyle::capsule`] and never reaches the measurement a line was
    /// broken on, so a reader can turn it on mid-page without losing their place.
    pub fn set_code_capsule(&mut self, capsule: bool) {
        self.code_capsule = capsule;
    }

    /// Draw a table as a grid, or as the three rules of a printed table.
    ///
    /// Like [`Theme::set_code_capsule`] this chooses ink rather than geometry: both
    /// sets of rules stand on the same lines the layout already placed.
    pub fn set_table_lines(&mut self, lines: TableLines) {
        self.table_lines = lines;
    }

    /// Read how scripts are set from the faces a formula would be set in.
    ///
    /// A `MATH` table belongs to a face, so there is one place to ask and one moment
    /// to ask it: a theme learns the three numbers once, and every raised or lowered
    /// run on the page -- an author's `x^2^`, a `<sup>`, a citation's `¹` -- is
    /// afterwards set from the same entry, whatever the block and whatever the size.
    /// The faces in [`Fonts::math`] are tried in order, as the formula layout tries
    /// them, so the mark and the formula beside it come from one face.
    ///
    /// A caller that never asks keeps [`ScriptMetrics::default`], which is why this
    /// is a method and not part of construction: the numbers need a font engine, and
    /// a theme is built before one exists.
    pub fn learn_scripts(&mut self, font: &crate::font::FontEngine) {
        let found = self.fonts.math.iter().find_map(|family| {
            crate::math::script_constants(font, family)
                .map(|(scale, raise, sink)| (family.clone(), ScriptMetrics { scale, raise, sink }))
        });
        match found {
            Some((family, metrics)) => {
                self.scripts = metrics;
                self.scripts_from = family;
            }
            None => {
                self.scripts = ScriptMetrics::default();
                self.scripts_from.clear();
            }
        }
    }
}

impl Theme {
    pub fn body_size(&self, kind: BlockKind) -> Pt {
        match kind {
            BlockKind::Heading(l) => {
                let i = (l as usize).clamp(1, 6) - 1;
                self.base * self.heading_scale[i]
            }
            BlockKind::Code => self.base * 0.92,
            // A term and its definition use the body's size and line height.
            BlockKind::Paragraph | BlockKind::Rule | BlockKind::Table | BlockKind::Term | BlockKind::Definition => {
                self.base
            }
        }
    }

    pub fn line_spacing(&self, kind: BlockKind) -> Leading {
        match kind {
            BlockKind::Heading(_) => self.heading_leading.clone(),
            _ => self.body_leading.clone(),
        }
    }

    /// The size a footnote's prose is set at: smaller than the page, so the
    /// apparatus reads as apparatus rather than as more of the argument.
    pub fn note_size(&self) -> Pt {
        self.base * 0.82
    }

    /// As [`Theme::body_size`], for a block *inside* a note. A heading in a note
    /// keeps its ratio to body rather than collapsing to the note's size, because a
    /// definition's structure is the author's, not the reader's to flatten.
    pub fn note_body_size(&self, kind: BlockKind) -> Pt {
        self.note_size() * (self.body_size(kind) / self.base)
    }

    /// Leading for a note, tighter than body prose: the smaller size already closes
    /// the lines up, and a note is meant to read as one item rather than as a page.
    pub fn note_leading(&self) -> Leading {
        Leading { latin: 1.45, cjk: 1.6 }
    }

    /// Space above a note, or above the rule that opens the list when `first`.
    /// Takes the same `first` flag as [`Theme::space_before`] for the same job.
    pub fn note_space(&self, first: bool) -> Pt {
        self.base * if first { 1.4 } else { 0.45 }
    }

    /// Resolve a block kind plus inline flags into concrete run properties.
    pub fn resolve(&self, kind: BlockKind, inline: InlineStyle) -> ResolvedStyle {
        self.resolve_at(kind, inline, self.body_size(kind))
    }

    /// As [`Theme::resolve`], for a block whose size the caller has chosen rather
    /// than taken from its kind -- a footnote's prose, which is Markdown body text
    /// set at the note's scale.
    pub fn resolve_at(&self, kind: BlockKind, inline: InlineStyle, block: Pt) -> ResolvedStyle {
        let role = match inline {
            s if s.contains(InlineStyle::CODE) => Role::Mono,
            _ if kind == BlockKind::Code => Role::Mono,
            _ if matches!(kind, BlockKind::Heading(_)) => Role::Heading,
            _ => Role::Body,
        };
        let mut size = match kind {
            // Inline code inside a heading should not jump to the mono scale.
            BlockKind::Heading(_) => block * 0.94,
            _ => block,
        };
        // A raised mark: smaller than its word, and seated near its cap height,
        // which is where a superscript belongs whatever the surrounding size is.
        // A lowered one is its mirror, set at the same scale and sunk below the
        // baseline by a fifth of the word's size -- the depth a typed subscript sits
        // at, and shallow enough to stay clear of the line below's ascenders. A run
        // wearing both bits is one mis-nested tag rather than two marks, and reads as
        // raised: an exponent is the more meaningful of the two on the same glyph.
        //
        // The three numbers are the theme's, not this function's: they come from the
        // formula face's `MATH` table when one is installed, so `H~2~O` and the `2`
        // of `$x^2$` are one size and one depth.
        let mut raise = 0.0;
        if inline.contains(InlineStyle::SUPERSCRIPT) {
            size *= self.scripts.scale;
            raise = block * self.scripts.raise;
        } else if inline.contains(InlineStyle::SUBSCRIPT) {
            size *= self.scripts.scale;
            raise = -block * self.scripts.sink;
        }
        let mut weight = match kind {
            BlockKind::Heading(_) => 700,
            BlockKind::Rule => 400,
            BlockKind::Code => 400,
            BlockKind::Term => 600,
            BlockKind::Paragraph | BlockKind::Table | BlockKind::Definition => 400,
        };
        if inline.contains(InlineStyle::STRONG) {
            weight = weight.max(700);
        }
        let color = if inline.contains(InlineStyle::DELIMITER) {
            ColorRole::Muted
        } else if role == Role::Mono {
            // Code keeps its own ink even inside a link: a link is the promise of
            // somewhere to go, and its colour on a monospaced word read as a
            // third thing -- mono face in the link's accent -- where the code's
            // own ink is the stronger statement. The link's underline still says
            // where it leads.
            ColorRole::Code
        } else if inline.contains(InlineStyle::LINK) {
            ColorRole::Accent
        } else if matches!(kind, BlockKind::Heading(_)) {
            ColorRole::Text
        } else if inline.contains(InlineStyle::STRIKETHROUGH) {
            ColorRole::Faint
        } else {
            ColorRole::Text
        };
        // Display sizes lose their natural looseness, so tracking goes negative.
        let tracking = self.tracking_em + if size > self.base * 1.4 { -0.015 } else { 0.0 };
        let emphasis = inline.contains(InlineStyle::EMPHASIS) && role != Role::Mono;
        let family = |normal: &str, script: usize| {
            let alternative = &self.fonts.emphasis[script];
            if emphasis && !alternative.is_empty() { alternative.clone() } else { normal.to_string() }
        };
        ResolvedStyle {
            family: family(self.fonts.family(role, false), 0),
            cjk_family: family(self.fonts.family(role, true), 1),
            japanese_family: family(&self.fonts.japanese[role as usize], 2),
            korean_family: family(&self.fonts.korean[role as usize], 3),
            cjk_italic: Some(false),
            size,
            weight,
            italic: inline.contains(InlineStyle::EMPHASIS),
            tracking,
            color,
            mono: role == Role::Mono,
            raise,
            strike: inline.contains(InlineStyle::STRIKETHROUGH),
            highlight: inline.contains(InlineStyle::HIGHLIGHT),
            // Inline code only: a fence's own text is no `Event::Code` span, so a
            // capsule never reaches a code block. The switch decides, not the kind
            // of block the span is set in -- code is code in a heading too.
            capsule: self.code_capsule && inline.contains(InlineStyle::CODE),
        }
    }

    /// Space above a block, in points.
    pub fn space_before(&self, kind: BlockKind, first: bool) -> Pt {
        if first {
            return self.base * 0.6;
        }
        let lines = match kind {
            BlockKind::Heading(level) => {
                let scale = [1.08, 1.0, 0.82, 0.65, 0.52, 0.44];
                self.space_before_heading * scale[usize::from(level).clamp(1, 6) - 1]
            }
            BlockKind::Code => self.space_before_code,
            BlockKind::Rule => 1.4,
            BlockKind::Paragraph => self.space_before_body,
            BlockKind::Table => 1.2,
            // A term is one more item of the list's prose; a definition is not prose
            // after it but the answer to it, and belongs under the term's own line.
            BlockKind::Term => self.space_before_body,
            BlockKind::Definition => 0.15,
        };
        self.base * lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_are_larger_and_bolder_than_body() {
        let t = Theme::default();
        let body = t.resolve(BlockKind::Paragraph, InlineStyle::EMPTY);
        let h1 = t.resolve(BlockKind::Heading(1), InlineStyle::EMPTY);
        assert!(h1.size > body.size * 1.8);
        assert_eq!(h1.weight, 700);
        assert_eq!(body.weight, 400);
        assert!(t.body_size(BlockKind::Heading(1)) > t.body_size(BlockKind::Heading(6)));
        for level in 1..6 {
            assert!(t.space_before(BlockKind::Heading(level), false)
                > t.space_before(BlockKind::Heading(level + 1), false));
        }
        assert!(t.resolve(BlockKind::Heading(6), InlineStyle::EMPTY).size >= body.size);
    }

    #[test]
    fn definition_terms_stand_out_at_the_body_size() {
        let theme = Theme::default();
        let term = theme.resolve(BlockKind::Term, InlineStyle::EMPTY);
        let definition = theme.resolve(BlockKind::Definition, InlineStyle::EMPTY);
        assert_eq!(term.size, definition.size);
        assert!(term.weight > definition.weight);
    }

    #[test]
    fn a_chosen_face_moves_the_running_text_and_leaves_the_rest_alone() {
        let mut t = Theme::default();
        // What the reader gets without asking is the first thing the menu offers, read
        // from the same table the menu reads.
        assert_eq!(t.face, 0);
        assert_eq!(t.fonts.family(Role::Body, false), TextFace::ALL[0].body);
        assert_eq!(t.fonts.family(Role::Heading, false), TextFace::ALL[0].heading);

        t.set_face(3);
        assert_eq!(t.fonts.family(Role::Body, false), "Consolas");
        assert_eq!(t.fonts.family(Role::Heading, false), "Consolas");
        // A code span, a formula and a Chinese paragraph are set by their own rules, and
        // no Latin pairing has any business rewriting them.
        assert_eq!(t.fonts.family(Role::Mono, false), "Consolas");
        assert_eq!(t.fonts.family(Role::Body, true), "Microsoft YaHei");
        assert_eq!(t.fonts.math[0], "Cambria Math");
        // A face that is not on the list asks for nothing.
        t.set_face(TextFace::ALL.len() + 1);
        assert_eq!(t.face, 3);
    }

    #[test]
    fn a_chosen_measure_moves_the_cap_and_nothing_else() {
        let mut t = Theme::default();
        // The middle rung is the design's own width, read from the same table the menu
        // reads -- and the rungs are ordered, because the menu shows them in this order
        // and a list that wanders from narrow to wide to narrow is not a choice.
        assert_eq!(t.measure, Measure::DESIGN);
        assert_eq!(t.max_measure_em, Measure::ALL[Measure::DESIGN].em);
        assert!(Measure::ALL.windows(2).all(|w| w[0].em < w[1].em));

        t.set_measure(0);
        assert_eq!(t.max_measure_em, 28.0);
        assert_eq!(t.measure, 0);
        t.set_measure(2);
        assert_eq!(t.max_measure_em, 46.0);
        t.set_measure(3);
        assert_eq!(t.max_measure_em, 58.0);
        // Every other metric is still the design's: a wider column is not a bigger page.
        assert_eq!(t.base, Theme::DESIGN_BASE);
        assert_eq!(
            t.space_before(BlockKind::Paragraph, false),
            Theme::default().space_before(BlockKind::Paragraph, false)
        );
        assert_eq!(t.list_indent_em, Theme::default().list_indent_em);
        // And the number stays an em, so zooming moves the width of the column in points
        // while the line carries the same count of characters.
        t.set_zoom(Zoom::DESIGN.up().up());
        assert_eq!(t.max_measure_em, 58.0, "the measure is in em, not points");
        assert!(t.base > Theme::DESIGN_BASE);
        // A rung above the top of the ladder asks for nothing.
        t.set_measure(Measure::ALL.len() + 1);
        assert_eq!(t.measure, 3);
    }

    #[test]
    fn chinese_gets_more_leading_than_latin() {
        let t = Theme::default();
        assert!(t.body_leading.cjk > t.body_leading.latin);
        assert!(t.heading_leading.cjk > t.heading_leading.latin);
    }

    #[test]
    fn inline_code_and_links_take_their_own_colour() {
        let t = Theme::default();
        assert_eq!(t.resolve(BlockKind::Paragraph, InlineStyle::CODE).color, ColorRole::Code);
        assert_eq!(t.resolve(BlockKind::Paragraph, InlineStyle::LINK).color, ColorRole::Accent);
        assert_eq!(
            t.resolve(BlockKind::Paragraph, InlineStyle::CODE).family,
            t.fonts.family(Role::Mono, false)
        );
        // And code inside a link keeps the code's ink rather than borrowing the
        // link's: a monospaced word in the accent colour read as a third thing,
        // where the code's own colour is the stronger statement.
        assert_eq!(
            t.resolve(BlockKind::Paragraph, InlineStyle::CODE | InlineStyle::LINK).color,
            ColorRole::Code
        );
    }

    /// The two drawing switches the theme carries: which rules a table draws, and
    /// whether a code span wears a capsule. Neither is geometry -- the capsule flag
    /// reaches the painter through the resolved style and never a measurement -- so
    /// what is checked here is that each is remembered, defaults to the design as it
    /// stood, and lands on the span kinds it belongs to.
    #[test]
    fn the_two_drawing_switches_are_remembered_and_reach_only_the_marks_they_name() {
        let mut t = Theme::default();
        // The design as it stood: the grid, and code read as plain monospaced ink.
        assert_eq!(t.table_lines, TableLines::Grid);
        assert!(!t.code_capsule);
        assert!(!t.resolve_at(BlockKind::Paragraph, InlineStyle::CODE, t.base).capsule);

        t.set_table_lines(TableLines::Booktabs);
        t.set_code_capsule(true);
        assert_eq!(t.table_lines, TableLines::Booktabs);
        assert!(t.code_capsule);
        // The capsule marks inline code and nothing else: a plain word, a link and a
        // fenced block's own text all keep the painter they had.
        assert!(t.resolve(BlockKind::Paragraph, InlineStyle::CODE).capsule);
        assert!(t.resolve(BlockKind::Heading(2), InlineStyle::CODE).capsule, "code in a heading is still code");
        assert!(t.resolve_at(BlockKind::Table, InlineStyle::CODE, t.base).capsule);
        assert!(!t.resolve(BlockKind::Paragraph, InlineStyle::EMPTY).capsule);
        assert!(!t.resolve(BlockKind::Paragraph, InlineStyle::LINK).capsule);
        assert!(!t.resolve(BlockKind::Code, InlineStyle::EMPTY).capsule, "a fence is no inline code span");

        // And the capsule flag never reaches a measurement: the span is measured by its
        // glyphs with the switch on and off alike.
        let off = Theme::default();
        let mut on = Theme::default();
        on.set_code_capsule(true);
        let a = off.resolve(BlockKind::Paragraph, InlineStyle::CODE);
        let b = on.resolve(BlockKind::Paragraph, InlineStyle::CODE);
        assert_eq!((a.size, a.raise, a.weight), (b.size, b.raise, b.weight));
        assert_eq!(a.family, b.family);
        assert_ne!(a.capsule, b.capsule);
    }

    #[test]
    fn emphasis_only_changes_slant() {
        let t = Theme::default();
        let s = t.resolve(BlockKind::Paragraph, InlineStyle::EMPHASIS);
        assert!(s.italic);
        assert_eq!(s.weight, 400);
    }

    #[test]
    fn large_display_sizes_track_backwards() {
        let t = Theme::default();
        assert!(t.resolve(BlockKind::Heading(1), InlineStyle::EMPTY).tracking < 0.0);
        assert_eq!(t.resolve(BlockKind::Paragraph, InlineStyle::EMPTY).tracking, 0.0);
    }

    #[test]
    fn a_superscript_is_smaller_raised_and_keeps_its_words_voice() {
        let t = Theme::default();
        let body = t.resolve(BlockKind::Paragraph, InlineStyle::EMPTY);
        let sup = t.resolve(BlockKind::Paragraph, InlineStyle::SUPERSCRIPT);
        assert!((sup.size - body.size * 0.7).abs() < 0.01, "raised text is 0.7em of its word");
        assert!(sup.raise > 0.0, "a raised run must be lifted");
        assert_eq!(body.raise, 0.0, "only a raised run moves off the baseline");
        // The mark belongs to the word before it, so a different face or ink colour
        // would read as a second word rather than as a mark on the first.
        assert_eq!(sup.family, body.family);
        assert_eq!(sup.color, body.color);
        assert_eq!(sup.weight, body.weight);
        // In a heading it scales with the heading instead of collapsing to body.
        let h = t.resolve(BlockKind::Heading(1), InlineStyle::SUPERSCRIPT);
        assert!(h.size > sup.size * 1.5, "{h:?} vs {sup:?}");
        assert!(h.raise > sup.raise, "a bigger word needs a bigger lift");
    }

    #[test]
    fn a_subscript_is_small_sunk_and_the_same_size_as_its_raised_twin() {
        let t = Theme::default();
        let body = t.resolve(BlockKind::Paragraph, InlineStyle::EMPTY);
        let sub = t.resolve(BlockKind::Paragraph, InlineStyle::SUBSCRIPT);
        let sup = t.resolve(BlockKind::Paragraph, InlineStyle::SUPERSCRIPT);
        // One scale for both scripts: a reader meeting `H₂O` beside a citation's `¹`
        // should see two positions of one mark, not two differently sized things.
        assert!((sub.size - sup.size).abs() < 0.01, "scripts at different sizes");
        assert!((sub.size - body.size * 0.7).abs() < 0.01, "a lowered mark is 0.7em of its word");
        assert!(sub.raise < 0.0, "a lowered run must sink below the baseline");
        assert_eq!(body.raise, 0.0, "only a script run moves off the baseline");
        // The mark belongs to the word before it, so it wears the word's face and ink.
        assert_eq!(sub.family, body.family);
        assert_eq!(sub.color, body.color);
        assert_eq!(sub.weight, body.weight);
        // In a heading it scales with the heading instead of collapsing to body.
        let h = t.resolve(BlockKind::Heading(1), InlineStyle::SUBSCRIPT);
        assert!(h.size > sub.size * 1.5, "{h:?} vs {sub:?}");
        assert!(h.raise < sub.raise, "a bigger word needs a bigger sink");
        // A tag inside a tag is one mis-nested mark rather than two: the flags
        // together must not shrink the run twice or pull it both ways at once.
        let both = t.resolve(BlockKind::Paragraph, InlineStyle::SUPERSCRIPT | InlineStyle::SUBSCRIPT);
        assert_eq!(both.size, sup.size);
        assert_eq!(both.raise, sup.raise);
    }

    /// The numbers of a script come from the formula face when this machine has one,
    /// and from the design when it has not -- never from a mixture.
    #[test]
    fn script_metrics_are_learned_from_the_formula_face_or_fall_back_together() {
        let Ok(font) = crate::font::FontEngine::new() else { return };
        let mut t = Theme::default();
        t.learn_scripts(&font);
        if t.scripts_from.is_empty() {
            assert_eq!(t.scripts, ScriptMetrics::default(), "no face answered, so all three fall back");
        } else {
            assert!(t.fonts.math.contains(&t.scripts_from), "{} is not a formula face", t.scripts_from);
            assert!(t.scripts.scale > 0.0 && t.scripts.scale <= 1.0, "{:?}", t.scripts);
            assert!(t.scripts.raise > 0.0 && t.scripts.sink > 0.0, "{:?}", t.scripts);
        }
        // Either way the resolved marks wear the learned numbers and nothing else:
        // `x^2^`, a `<sup>` and a citation's `¹` are one size, because all three
        // come through here.
        let sup = t.resolve(BlockKind::Paragraph, InlineStyle::SUPERSCRIPT);
        let sub = t.resolve(BlockKind::Paragraph, InlineStyle::SUBSCRIPT);
        let body = t.resolve(BlockKind::Paragraph, InlineStyle::EMPTY);
        assert!((sup.size - body.size * t.scripts.scale).abs() < 0.01);
        assert!((sub.size - sup.size).abs() < 0.01);
        assert!((sup.raise - body.size * t.scripts.raise).abs() < 0.01);
        assert!((sub.raise + body.size * t.scripts.sink).abs() < 0.01);
    }

    #[test]
    fn notes_are_smaller_and_tighter_than_the_prose_they_annotate() {
        let t = Theme::default();
        let body = t.body_size(BlockKind::Paragraph);
        let note = t.note_body_size(BlockKind::Paragraph);
        assert!(note < body, "a note at {note} should sit under body prose at {body}");
        assert!(t.note_leading().latin < t.body_leading.latin);
        assert!(t.note_leading().cjk < t.body_leading.cjk);
        // A note's own structure survives the smaller size: a heading in a note is
        // still bigger than the note's prose, and still smaller than a real heading.
        let nh = t.note_body_size(BlockKind::Heading(1));
        assert!(nh > note);
        assert!(nh < t.body_size(BlockKind::Heading(1)));
        assert!(t.note_body_size(BlockKind::Heading(1)) > t.note_body_size(BlockKind::Heading(3)));
    }

    /// Zooming is one number, and that is the claim worth testing: if any metric were
    /// stated in absolute points instead of ems of the body size, it would stay behind
    /// and the page would reflow into a shape nobody designed.
    #[test]
    fn zoom_scales_every_metric_by_the_same_ratio() {
        let design = Theme::default();
        let ratio = Zoom::DESIGN.up().up().up().factor();
        assert_eq!(design.zoom, Zoom::DESIGN, "a fresh theme is the design size");
        assert_eq!(design.base, Theme::DESIGN_BASE);
        let mut t = design.clone();
        t.set_zoom(Zoom::DESIGN.up().up().up());
        assert!(
            (t.base - design.base * ratio).abs() < 1e-3,
            "body should be {}pt, got {}",
            design.base * ratio,
            t.base
        );
        for (a, b) in [
            (t.body_size(BlockKind::Heading(2)), design.body_size(BlockKind::Heading(2))),
            (t.body_size(BlockKind::Code), design.body_size(BlockKind::Code)),
            (t.note_size(), design.note_size()),
            (t.space_before(BlockKind::Paragraph, false), design.space_before(BlockKind::Paragraph, false)),
            (t.max_measure_em * t.base, design.max_measure_em * design.base),
        ] {
            assert!(
                (a - b * ratio).abs() < 0.02,
                "metric scaled by {} instead of {ratio}",
                a / b
            );
        }
        // Ratios the reader has not asked to change must not change: a heading is the
        // same multiple of body at every size, or zooming would be re-typesetting.
        assert!(
            (t.body_size(BlockKind::Heading(1)) / t.base
                - design.body_size(BlockKind::Heading(1)) / design.base)
                .abs()
                < 1e-4
        );
    }

    #[test]
    fn zoom_resets_exactly_and_cannot_run_away() {
        let mut t = Theme::default();
        for _ in 0..20 {
            t.set_zoom(t.zoom.up());
        }
        assert!(t.base < Theme::DESIGN_BASE * 2.5, "the ladder has a top: {}", t.base);
        let largest = t.zoom;
        for _ in 0..40 {
            t.set_zoom(t.zoom.down());
        }
        assert!(t.base > 6.0, "and a bottom, but not an unreadable one: {}", t.base);
        t.set_zoom(Zoom::DESIGN);
        assert_eq!(t.base, Theme::DESIGN_BASE, "Ctrl+0 must return to the design size");
        // Stepping back and forth lands on the same size each time, which is only true
        // because the factor comes from the step and not from the last press.
        let a = {
            let mut t = Theme::default();
            for _ in 0..5 {
                t.set_zoom(t.zoom.up());
            }
            for _ in 0..3 {
                t.set_zoom(t.zoom.down());
            }
            t.base
        };
        let b = {
            let mut t = Theme::default();
            t.set_zoom(t.zoom.down());
            t.set_zoom(t.zoom.up());
            t.set_zoom(t.zoom.up());
            t.base
        };
        assert!((a - b).abs() < 1e-4, "{a} vs {b}");
        assert!(largest.percent() > 100 && Zoom::DESIGN.percent() == 100);
    }

    #[test]
    fn a_requested_percentage_lands_on_the_nearest_step() {
        assert_eq!(Zoom::nearest_percent(100.0), Zoom::DESIGN);
        // 170% is not on the ladder; the steps around it are 144 and 173.
        assert_eq!(Zoom::nearest_percent(170.0), Zoom::DESIGN.up().up().up());
        assert_eq!(Zoom::nearest_percent(1.0), Zoom::nearest_percent(-50.0), "clamped at the bottom");
        assert_eq!(
            Zoom::nearest_percent(9999.0),
            Zoom::DESIGN.up().up().up().up(),
            "and at the top"
        );
    }
}
