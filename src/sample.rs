//! Made-up books for the Store screenshots: one short invented novel with
//! real chapters to read, and a shelf of other invented titles with
//! generated covers. Nothing here touches the disk or the network, and no
//! title, author or text belongs to a real book.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;

use crate::book::{Align, Block, BlockKind, Book, Chapter, ImageSource, Meta, Position, Span, SpanStyle, TocEntry};
use crate::library::{Bookmark, Entry};

/// A word that occurs throughout the novel, for the search scene.
pub const SEARCH_WORD: &str = "lantern";

pub const NOVEL_TITLE: &str = "A Harbour of Small Lights";
pub const NOVEL_AUTHOR: &str = "Edith Varrow";

pub fn novel_path() -> PathBuf {
    PathBuf::from(r"C:\Users\Reader\Books\A Harbour of Small Lights.epub")
}

/// A paragraph, with `*...*` for italics.
fn para(text: &str) -> Block {
    let mut block = Block::new(BlockKind::Paragraph);
    for (i, piece) in text.split('*').enumerate() {
        if piece.is_empty() {
            continue;
        }
        block.spans.push(Span {
            text: piece.to_owned(),
            style: SpanStyle { italic: i % 2 == 1, ..Default::default() },
            link: None,
        });
    }
    block
}

fn quote(text: &str) -> Block {
    let mut block = para(text);
    block.quote_depth = 1;
    block
}

fn rule() -> Block {
    Block::new(BlockKind::Rule)
}

fn centred(mut block: Block) -> Block {
    block.align = Align::Center;
    block
}

fn chapter(n: usize, number: &str, title: &str, body: Vec<Block>) -> Chapter {
    let mut blocks = vec![centred(Block::heading(3, number)), centred(Block::heading(1, title))];
    blocks.extend(body);
    Chapter {
        href: format!("OEBPS/text/chapter{n:02}.xhtml"),
        title: title.to_owned(),
        blocks,
        anchors: HashMap::new(),
    }
}

/// "A Harbour of Small Lights" by Edith Varrow: four chapters, invented for
/// these screenshots.
pub fn novel() -> Book {
    let one = chapter(1, "One", "The Tide Clock", vec![
        para("The tide clock on the harbour wall had been wrong for eleven years, and in Vell everyone set their lives by it anyway. It said high water when the boats were sitting on mud. It said low water when the sea came up over the slipway and nosed at the doors of the chandlery. Nobody minded. The clock was older than the lifeboat house, older than the church roof, and it had a face the colour of weak tea that people liked to look at on their way to somewhere else."),
        para("Nell Garrow looked at it every morning from the window above the post office, where she had lived since she was nine. She did not trust it, exactly. She trusted it the way you trust an aunt who tells the same story wrong every Christmas: *you know where it will go astray, and that is a kind of reliability.*"),
        para("That spring she was twenty-six and keeper of the harbour lights, which in Vell meant something smaller and stranger than it sounds. There was no lighthouse. There were forty-one lanterns, give or take, hung from posts and brackets and the ends of the two stone piers, and each of them had to be lit at dusk and trimmed at midnight and put out when the light came grey over the water."),
        para("Her mother had done it before her, and her grandfather before that, and the job came with a key to the lamp store, a ledger bound in green cloth, and a pension that would not have kept a cat. It also came with the view. From the end of the north pier on a still night you could see every lantern in the town at once, a loose necklace laid along the dark, and Nell had never found anything else that made her feel so plainly that she belonged to a place."),
        para("On the first Tuesday in April the clock stopped altogether."),
        para("It was Mr Pell from the bakery who noticed. He came up the post office stairs with flour on his sleeves and said, without saying good morning, that the hands had not moved since ten past six and that he had nearly let his bread over-prove waiting for them. Nell went to the window. The hands said ten past six. Below them a gull stood on the rim of the dial with the air of someone who had been told to wait there."),
        para("\u{201C}It\u{2019}s only the clock,\u{201D} she said."),
        para("\u{201C}It\u{2019}s never only the clock,\u{201D} said Mr Pell, and went back down to his ovens."),
        para("She thought about that all through the morning sorting. She thought about it while she weighed a parcel of knitting bound for a daughter in Leeds, and while she sold Mrs Abbot four stamps and listened to the latest instalment of Mrs Abbot\u{2019}s hip. By noon she had decided that Mr Pell was being dramatic, and by one she had put on her coat and walked down to the harbour wall to look at the thing properly."),
        para("Close to, the clock was smaller than she remembered. The glass over the face was crazed with salt. Someone had scratched initials into the stone beside it, *R.T. 1962*, and below them, fainter, a little drawing of a lantern with rays coming out of it like a child\u{2019}s sun."),
        para("She had walked past that wall ten thousand times. She had never once seen the lantern."),
        rule(),
        para("That evening she lit the lights in the usual order, north pier first, then the front, then the steps up past the chapel, and when she reached the bracket by the clock she stood for a while with the taper burning down toward her fingers, looking at the scratched lantern in the wavering light and trying to remember who R.T. might have been."),
    ]);
    let two = chapter(2, "Two", "Lanterns in the Rigging", vec![
        para("The *Margaret Dunne* came in on the evening tide with her lanterns already lit, which was not how things were done in Vell."),
        para("Nell saw her from the end of the north pier: a broad, low ketch with tan sails furled and a string of small lights hung from the forestay to the masthead, swinging a little as she came round the point. They were not electric. Nell could tell that even at a distance. Electric light sits still in its glass; flame moves, and these moved, each one breathing on its own."),
        para("She walked back along the pier to meet the boat at the steps. A woman was at the tiller, grey-haired and broad-shouldered, in a jumper so darned it had become mostly darning. She threw Nell a line without asking whether Nell knew what to do with it, and Nell, who did, made it fast round the bollard and waited."),
        para("\u{201C}You\u{2019}ll be the lamp keeper,\u{201D} said the woman."),
        para("\u{201C}I\u{2019}ll be the postmistress,\u{201D} said Nell. \u{201C}The lamps are in the evenings.\u{201D}"),
        para("The woman laughed, a short bark that set a dog going somewhere up in the town. She stepped onto the stone with the ease of someone who had been stepping off boats for half a century and held out a hand that felt like old rope. Her name, she said, was Ruth Tallis, and she had not been to Vell since she was a girl, and she had come because of a letter."),
        para("She took it out of her pocket. It had been folded so often that the creases had gone soft as cloth. Nell knew the handwriting before she read a word, because she had seen it every evening of her life on the first page of the green ledger."),
        para("It was her grandfather\u{2019}s. And it said:"),
        quote("If you ever come back, come on the spring tide, and bring a light of your own. The clock will tell you when. *It has always known more than it lets on.*"),
        para("Nell read it twice. The paper had gone the colour of the tide clock\u{2019}s face, and her grandfather\u{2019}s capitals leaned forward the way they always had, as if each line were hurrying to reach the end before the ink ran out."),
        para("\u{201C}I don\u{2019}t understand,\u{201D} she said. \u{201C}He never left Vell in his life. He never wrote to anyone that I know of, except the council, about the brackets.\u{201D}"),
        para("\u{201C}He wrote this one,\u{201D} said Ruth, and took it back, and folded it along its tired creases with great care, as if the folding were part of the message."),
        para("\u{201C}He wrote that in nineteen sixty-two,\u{201D} said Ruth Tallis. \u{201C}I was seventeen and leaving on the morning boat, and I thought it was the most romantic nonsense I had ever read. I kept it for sixty years. Then last week a man I\u{2019}ve never met rang me from a phone box and told me your clock had stopped.\u{201D}"),
        para("A gull came down on the bollard beside them, looked at the boat, looked at the two women, and left again with the air of someone who had seen enough. Up in the town the bakery lights went off one by one. Somebody laughed in the doorway of the Anchor, and the sound came down the hill and out across the water and was gone."),
        para("Ruth did not seem to need an answer. She stood with her hands in the pockets of the darned jumper and looked up at the town as if she were counting it, the chapel, the chandlery, the crooked line of the front, and Nell had the odd feeling that she was finding each thing exactly where she had left it."),
        para("Nell opened her mouth and found nothing in it. Overhead the little lanterns in the rigging knocked gently against the stays, and every one of them was a different colour of gold."),
        para("\u{201C}I think,\u{201D} Ruth said, \u{201C}you\u{2019}d better show me this ledger.\u{201D}"),
    ]);
    let three = chapter(3, "Three", "What the Ledger Said", vec![
        para("The lamp store was a stone shed at the back of the lifeboat house, built against the cliff so that one wall was raw rock and wept a little in wet weather. Nell had always liked it. It smelled of paraffin and rope and the cold particular smell of the cliff, and the light came in through one small window set so high that it fell on the floor in a single square, like something put down there for safekeeping."),
        para("The ledger lived on a shelf beside the wicks. It was the third of its kind; the first two, crumbling, were in a box in the chapel vestry. This one began in 1948 in her grandfather\u{2019}s tall, slanting hand and passed to her mother\u{2019}s rounder one in 1979, and then, on a page she still could not look at without a small catch somewhere under her ribs, to her own."),
        para("Every night had a line. The date, the time the lights were lit, the weather, and the number of lanterns burning. *Forty-one. Forty-one. Forty, bracket at chapel steps broken by wind. Forty-one.* Most of it was exactly as dull as it sounds. That was the point of it, her mother used to say: the ledger was there so that nothing surprising could happen without being written down."),
        para("Ruth turned the pages slowly, with the care of someone handling an old chart. She stopped in the spring of 1962 and laid a finger on the margin."),
        para("There, beside the ordinary line, her grandfather had drawn the same small lantern Nell had found scratched into the harbour wall. Rays coming out of it. A child\u{2019}s sun."),
        para("\u{201C}He did that every time the clock stopped,\u{201D} Ruth said. \u{201C}Look.\u{201D}"),
        para("She turned back. Nell leaned over her shoulder. The little lantern appeared in 1951, and again in 1955, and twice in 1958, always in the spring, always on a night when the line beside it read not forty-one but forty-two."),
        para("\u{201C}There were never forty-two lanterns,\u{201D} said Nell. \u{201C}There aren\u{2019}t the brackets.\u{201D}"),
        para("\u{201C}No,\u{201D} said Ruth. \u{201C}There aren\u{2019}t.\u{201D}"),
        para("Outside, the tide was turning. They could hear it through the stone, the long indrawn breath of the harbour emptying, and somewhere over it the small knock of the *Margaret Dunne*\u{2019}s lights against her stays. Nell found she was holding the edge of the shelf. She let go of it and wiped her palm on her coat, and felt foolish, and did not feel foolish at all."),
        para("\u{201C}What was the forty-second?\u{201D} she asked."),
        para("Ruth closed the ledger with both hands, gently, the way you close a door on a sleeping child. \u{201C}That,\u{201D} she said, \u{201C}is what I came back to find out.\u{201D}"),
    ]);
    let four = chapter(4, "Four", "The Long Night Shift", vec![
        para("They waited for dark on the end of the north pier with a flask of tea and two of Mr Pell\u{2019}s cheese scones, which he had pressed on them without a word when he saw them pass, as if he knew exactly what they were about and disapproved of it on principle."),
        para("The evening came in slowly. First the sky went thin over the headland, then the colour drained out of the water, and then, one by one, as Nell walked the round with her taper and came back again, the lanterns of Vell woke along the front. Forty-one of them. She counted twice."),
        para("\u{201C}Now what?\u{201D} she said."),
        para("\u{201C}Now we watch the clock,\u{201D} said Ruth."),
        para("From the end of the pier the clock was only a pale coin on the harbour wall, lit from beside by the lantern on its bracket. Nell watched it until her eyes ached. She watched it while the tea went cold and the scones went and the last of the light went out of the west, and she had begun to think that sixty years was a long time to keep a letter for nothing, when the hands moved."),
        para("They did not tick forward. They swept, both together, all the way round, and stopped again at ten past six; and in the same moment, on the water just inside the harbour mouth, a light came on that had not been there before."),
        para("It was low and steady and the colour of a candle seen through honey. It sat on the black water without a boat beneath it, without a post or a buoy or anything at all, and it did not move with the swell the way a moored light moves. It simply was, as if it had always been there and they had only now been allowed to notice it."),
        para("Nell realised she had stopped breathing, and started again."),
        para("\u{201C}Forty-two,\u{201D} said Ruth Tallis quietly, and Nell heard in her voice the seventeen-year-old who had stood on this pier with a letter in her pocket and decided not to believe it."),
        para("Neither of them said anything for a long time. The light on the water burned on. Behind them the town went about its evening, doors closing, a radio somewhere, a child being called in; and the forty-one lanterns of Vell swung gently on their brackets as if they were leaning, all of them together, toward the one that had come home."),
        rule(),
        para("Much later, when the tide had gone all the way out and the strange light had gone with it, Nell walked back to the lamp store alone. She took down the green ledger, uncapped her pen, and wrote the date, the time, the weather. Then she sat for a while with the nib above the page."),
        para("*Forty-two*, she wrote at last. And in the margin, carefully, so that whoever came after her would know where to look, she drew a small lantern with rays coming out of it, like a child\u{2019}s sun."),
    ]);
    let toc = vec![
        TocEntry { title: "Part One: The Harbour".into(), depth: 0, chapter: 0, block: 0 },
        TocEntry { title: "The Tide Clock".into(), depth: 1, chapter: 0, block: 0 },
        TocEntry { title: "Lanterns in the Rigging".into(), depth: 1, chapter: 1, block: 0 },
        TocEntry { title: "Part Two: The Ledger".into(), depth: 0, chapter: 2, block: 0 },
        TocEntry { title: "What the Ledger Said".into(), depth: 1, chapter: 2, block: 0 },
        TocEntry { title: "The Long Night Shift".into(), depth: 1, chapter: 3, block: 0 },
    ];
    Book {
        meta: Meta {
            title: NOVEL_TITLE.into(),
            author: NOVEL_AUTHOR.into(),
            language: "en".into(),
            publisher: String::new(),
            description: String::new(),
            identifier: "sample-harbour".into(),
        },
        chapters: vec![one, two, three, four],
        toc,
        cover: Some(cover_png(&COVERS[0])),
        images: ImageSource::none(),
    }
}

/// Where the reading scenes open the novel: mid-way through chapter two.
pub fn reading_position() -> Position {
    Position { chapter: 1, block: 11 }
}

#[derive(Clone, Copy)]
enum Motif {
    /// A glowing lamp over water.
    Lamp,
    /// A compass rose drawn as a diamond and a ring.
    Compass,
    /// Glasshouse panes.
    Panes,
    /// A hill.
    Hill,
    /// A row of doors.
    Doors,
    /// Rings.
    Rings,
    /// A low sun over furrows.
    Sun,
}

struct CoverSpec {
    title: &'static [&'static str],
    author: &'static str,
    bg: [u8; 3],
    ink: [u8; 3],
    band: [u8; 3],
    motif: Motif,
}

const COVERS: [CoverSpec; 13] = [
    CoverSpec { title: &["A HARBOUR", "OF SMALL", "LIGHTS"], author: "EDITH VARROW", bg: [0x1E, 0x36, 0x45], ink: [0xF3, 0xE7, 0xCF], band: [0xB4, 0x53, 0x2A], motif: Motif::Lamp },
    CoverSpec { title: &["THE", "CARTOGRAPHER'S", "WINTER"], author: "TOMAS RIEVE", bg: [0xE9, 0xE2, 0xD3], ink: [0x23, 0x2B, 0x3A], band: [0x5D, 0x7A, 0x8C], motif: Motif::Compass },
    CoverSpec { title: &["NOTES FROM", "A GLASSHOUSE"], author: "INES CALLOWAY", bg: [0x52, 0x6E, 0x58], ink: [0xF1, 0xEE, 0xE2], band: [0x2F, 0x44, 0x35], motif: Motif::Panes },
    CoverSpec { title: &["UNDER THE", "COPPER HILL"], author: "RUTH HALLAM", bg: [0xC8, 0x7F, 0x3E], ink: [0x2A, 0x1A, 0x10], band: [0x7A, 0x3E, 0x1A], motif: Motif::Hill },
    CoverSpec { title: &["SEVEN ROOMS,", "ONE KEY"], author: "DANIEL OYELARAN", bg: [0x6B, 0x24, 0x2A], ink: [0xF5, 0xE3, 0xD3], band: [0xD9, 0xA4, 0x41], motif: Motif::Doors },
    CoverSpec { title: &["THE QUIET", "ENGINE"], author: "MARCUS HALE", bg: [0x3C, 0x45, 0x52], ink: [0xE6, 0xEA, 0xEE], band: [0xC9, 0x6A, 0x3A], motif: Motif::Rings },
    CoverSpec { title: &["BREAD AND", "WEATHER"], author: "SIGNE HOLM", bg: [0xF1, 0xE4, 0xC6], ink: [0x3B, 0x2A, 0x1C], band: [0x9C, 0x6B, 0x2E], motif: Motif::Sun },
    CoverSpec { title: &["TWELVE KINDS", "OF RAIN"], author: "CLARA BENN", bg: [0x2F, 0x4F, 0x6E], ink: [0xE8, 0xEE, 0xF2], band: [0x8F, 0xB3, 0xC9], motif: Motif::Rings },
    CoverSpec { title: &["THE WEAVER'S", "ARITHMETIC"], author: "JONAH MIRREN", bg: [0xEE, 0xE6, 0xDA], ink: [0x4A, 0x22, 0x2C], band: [0xA0, 0x3E, 0x52], motif: Motif::Panes },
    CoverSpec { title: &["HOLLOW", "BELL ROAD"], author: "HANA OKAFOR", bg: [0x8A, 0x9A, 0x5B], ink: [0x1F, 0x24, 0x14], band: [0x4E, 0x5A, 0x2E], motif: Motif::Hill },
    CoverSpec { title: &["THE LONG FIELD", "AT ASHBY"], author: "PETER LINDQVIST", bg: [0xD9, 0xB8, 0x5C], ink: [0x2C, 0x22, 0x0E], band: [0x6E, 0x55, 0x1C], motif: Motif::Sun },
    CoverSpec { title: &["SALTWORK"], author: "ODILE FENN", bg: [0x1D, 0x2B, 0x2A], ink: [0xE4, 0xEF, 0xEA], band: [0x3F, 0x8A, 0x7E], motif: Motif::Lamp },
    CoverSpec { title: &["THE NINTH", "WINTER"], author: "GWEN ASHBY", bg: [0xDD, 0xE3, 0xE8], ink: [0x1C, 0x2A, 0x3A], band: [0x2E, 0x4A, 0x66], motif: Motif::Compass },
];

/// The other books on the made-up shelf: (title, author, progress, days
/// since last read).
const SHELF: [(&str, &str, f32, u64); 12] = [
    ("The Cartographer\u{2019}s Winter", "Tomas Rieve", 0.72, 1),
    ("Notes from a Glasshouse", "Ines Calloway", 0.12, 3),
    ("Under the Copper Hill", "Ruth Hallam", 1.0, 9),
    ("Seven Rooms, One Key", "Daniel Oyelaran", 0.0, 16),
    ("The Quiet Engine", "Marcus Hale", 0.46, 40),
    ("Bread and Weather", "Signe Holm", 0.89, 75),
    ("Twelve Kinds of Rain", "Clara Benn", 0.31, 96),
    ("The Weaver\u{2019}s Arithmetic", "Jonah Mirren", 1.0, 130),
    ("Hollow Bell Road", "Hana Okafor", 0.05, 158),
    ("The Long Field at Ashby", "Peter Lindqvist", 0.58, 201),
    ("Saltwork", "Odile Fenn", 0.0, 260),
    ("The Ninth Winter", "Gwen Ashby", 0.77, 330),
];

const DAY: u64 = 24 * 60 * 60;

/// The made-up library at time `now`: entries, most recent first, each with
/// its cover as PNG bytes. The novel comes first, opened an hour ago at
/// `reading_position`, with two bookmarks.
pub fn library(now: u64, novel: &Book) -> Vec<(Entry, Vec<u8>)> {
    let position = reading_position();
    let mut out = Vec::new();
    let bookmark = |pos: Position, created: u64| Bookmark {
        position: pos,
        label: crate::library::bookmark_label(novel, pos),
        created,
    };
    out.push((
        Entry {
            path: novel_path(),
            title: NOVEL_TITLE.into(),
            author: NOVEL_AUTHOR.into(),
            position,
            progress: novel.fraction(position),
            added: now - 6 * DAY,
            last_opened: now - 3600,
            bookmarks: vec![
                bookmark(Position { chapter: 0, block: 11 }, now - 5 * DAY),
                bookmark(Position { chapter: 1, block: 10 }, now - 3600),
            ],
            cover: None,
        },
        cover_png(&COVERS[0]),
    ));
    for (i, (title, author, progress, days)) in SHELF.iter().enumerate() {
        out.push((
            Entry {
                path: PathBuf::from(format!(r"C:\Users\Reader\Books\{}.epub", title.replace('\u{2019}', "'"))),
                title: (*title).into(),
                author: (*author).into(),
                position: Position::default(),
                progress: *progress,
                added: now - (days + 20) * DAY,
                last_opened: now - days * DAY,
                bookmarks: Vec::new(),
                cover: None,
            },
            cover_png(&COVERS[i + 1]),
        ));
    }
    out
}

// ---- Covers -------------------------------------------------------------

const COVER_W: usize = 360;
const COVER_H: usize = 540;

/// Strokes of a letter on a 4 x 6 grid (y down), and its width in grid units.
fn glyph(c: char) -> (f32, &'static [&'static [(f32, f32)]]) {
    match c {
        'A' => (4.0, &[&[(0.0, 6.0), (2.0, 0.0), (4.0, 6.0)], &[(0.7, 4.0), (3.3, 4.0)]]),
        'B' => (4.0, &[&[(0.0, 3.0), (0.0, 0.0), (2.8, 0.0), (3.7, 0.8), (3.7, 2.2), (2.8, 3.0), (0.0, 3.0), (0.0, 6.0), (3.0, 6.0), (4.0, 5.1), (4.0, 3.9), (3.0, 3.0)]]),
        'C' => (4.0, &[&[(4.0, 1.0), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 5.0), (1.0, 6.0), (3.0, 6.0), (4.0, 5.0)]]),
        'D' => (4.0, &[&[(0.0, 0.0), (0.0, 6.0), (2.2, 6.0), (4.0, 4.4), (4.0, 1.6), (2.2, 0.0), (0.0, 0.0)]]),
        'E' => (3.6, &[&[(3.6, 0.0), (0.0, 0.0), (0.0, 6.0), (3.6, 6.0)], &[(0.0, 3.0), (3.0, 3.0)]]),
        'F' => (3.6, &[&[(3.6, 0.0), (0.0, 0.0), (0.0, 6.0)], &[(0.0, 3.0), (3.0, 3.0)]]),
        'G' => (4.0, &[&[(4.0, 1.0), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 5.0), (1.0, 6.0), (3.0, 6.0), (4.0, 5.0), (4.0, 3.2), (2.2, 3.2)]]),
        'H' => (4.0, &[&[(0.0, 0.0), (0.0, 6.0)], &[(4.0, 0.0), (4.0, 6.0)], &[(0.0, 3.0), (4.0, 3.0)]]),
        'I' => (0.0, &[&[(0.0, 0.0), (0.0, 6.0)]]),
        'J' => (3.6, &[&[(3.6, 0.0), (3.6, 5.0), (2.6, 6.0), (1.0, 6.0), (0.0, 5.0)]]),
        'K' => (3.8, &[&[(0.0, 0.0), (0.0, 6.0)], &[(3.8, 0.0), (0.0, 3.6)], &[(1.2, 2.5), (3.8, 6.0)]]),
        'L' => (3.4, &[&[(0.0, 0.0), (0.0, 6.0), (3.4, 6.0)]]),
        'M' => (4.6, &[&[(0.0, 6.0), (0.0, 0.0), (2.3, 4.0), (4.6, 0.0), (4.6, 6.0)]]),
        'N' => (4.0, &[&[(0.0, 6.0), (0.0, 0.0), (4.0, 6.0), (4.0, 0.0)]]),
        'O' => (4.2, &[&[(1.1, 0.0), (3.1, 0.0), (4.2, 1.1), (4.2, 4.9), (3.1, 6.0), (1.1, 6.0), (0.0, 4.9), (0.0, 1.1), (1.1, 0.0)]]),
        'P' => (4.0, &[&[(0.0, 6.0), (0.0, 0.0), (3.0, 0.0), (4.0, 0.9), (4.0, 2.4), (3.0, 3.3), (0.0, 3.3)]]),
        'Q' => (4.2, &[&[(1.1, 0.0), (3.1, 0.0), (4.2, 1.1), (4.2, 4.9), (3.1, 6.0), (1.1, 6.0), (0.0, 4.9), (0.0, 1.1), (1.1, 0.0)], &[(2.6, 4.4), (4.4, 6.4)]]),
        'R' => (4.0, &[&[(0.0, 6.0), (0.0, 0.0), (3.0, 0.0), (4.0, 0.9), (4.0, 2.4), (3.0, 3.3), (0.0, 3.3)], &[(2.2, 3.3), (4.0, 6.0)]]),
        'S' => (4.0, &[&[(4.0, 0.9), (3.1, 0.0), (0.9, 0.0), (0.0, 0.9), (0.0, 2.1), (0.9, 3.0), (3.1, 3.0), (4.0, 3.9), (4.0, 5.1), (3.1, 6.0), (0.9, 6.0), (0.0, 5.1)]]),
        'T' => (4.0, &[&[(0.0, 0.0), (4.0, 0.0)], &[(2.0, 0.0), (2.0, 6.0)]]),
        'U' => (4.0, &[&[(0.0, 0.0), (0.0, 5.0), (1.0, 6.0), (3.0, 6.0), (4.0, 5.0), (4.0, 0.0)]]),
        'V' => (4.2, &[&[(0.0, 0.0), (2.1, 6.0), (4.2, 0.0)]]),
        'W' => (5.2, &[&[(0.0, 0.0), (1.3, 6.0), (2.6, 1.6), (3.9, 6.0), (5.2, 0.0)]]),
        'X' => (4.0, &[&[(0.0, 0.0), (4.0, 6.0)], &[(4.0, 0.0), (0.0, 6.0)]]),
        'Y' => (4.0, &[&[(0.0, 0.0), (2.0, 3.0), (4.0, 0.0)], &[(2.0, 3.0), (2.0, 6.0)]]),
        'Z' => (4.0, &[&[(0.0, 0.0), (4.0, 0.0), (0.0, 6.0), (4.0, 6.0)]]),
        '\'' => (0.0, &[&[(0.0, 0.0), (0.0, 1.6)]]),
        ',' => (0.0, &[&[(0.3, 5.4), (-0.3, 7.0)]]),
        _ => (1.4, &[]),
    }
}

/// Coverage mask for drawing antialiased shapes into a cover.
struct Mask {
    w: usize,
    h: usize,
    a: Vec<f32>,
}

impl Mask {
    fn new(w: usize, h: usize) -> Self {
        Self { w, h, a: vec![0.0; w * h] }
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), half: f32) {
        let pad = half + 1.0;
        let x0 = (ax.min(bx) - pad).floor().max(0.0) as usize;
        let x1 = ((ax.max(bx) + pad).ceil() as usize).min(self.w);
        let y0 = (ay.min(by) - pad).floor().max(0.0) as usize;
        let y1 = ((ay.max(by) + pad).ceil() as usize).min(self.h);
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
                let (qx, qy) = (ax + dx * t - px, ay + dy * t - py);
                let d = (qx * qx + qy * qy).sqrt();
                let cover = (half + 0.5 - d).clamp(0.0, 1.0);
                let a = &mut self.a[y * self.w + x];
                *a = a.max(cover);
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32) {
        self.ring(cx, cy, r, r + 1.0);
    }

    /// A ring of outer radius `r` and thickness `t` (a disc when t >= r).
    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32) {
        let x0 = (cx - r - 1.0).max(0.0) as usize;
        let x1 = ((cx + r + 2.0) as usize).min(self.w);
        let y0 = (cy - r - 1.0).max(0.0) as usize;
        let y1 = ((cy + r + 2.0) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let outer = (r + 0.5 - d).clamp(0.0, 1.0);
                let inner = (d - (r - t) + 0.5).clamp(0.0, 1.0);
                let a = &mut self.a[y * self.w + x];
                *a = a.max(outer.min(inner));
            }
        }
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (x0, x1) = (x.max(0.0) as usize, ((x + w) as usize).min(self.w));
        let (y0, y1) = (y.max(0.0) as usize, ((y + h) as usize).min(self.h));
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.a[yy * self.w + xx] = 1.0;
            }
        }
    }

    /// Paints the mask onto `img` in `color` at `alpha`, then clears it.
    fn paint(&mut self, img: &mut [u8], color: [u8; 3], alpha: f32) {
        for (i, a) in self.a.iter_mut().enumerate() {
            if *a > 0.0 {
                let k = *a * alpha;
                for c in 0..3 {
                    let px = &mut img[i * 4 + c];
                    *px = (*px as f32 * (1.0 - k) + color[c] as f32 * k).round() as u8;
                }
                *a = 0.0;
            }
        }
    }
}

/// Lays out a line of capitals centred on `cy`, letters `h` tall, fitting
/// in `max_w`. Returns the letter height used.
fn text_line(mask: &mut Mask, text: &str, cx: f32, top: f32, h: f32, max_w: f32, weight: f32) -> f32 {
    let advance = |unit: f32| -> f32 {
        text.chars().map(|c| (glyph(c).0 + 1.7) * unit).sum::<f32>() - 1.7 * unit
    };
    let mut unit = h / 6.0;
    let natural = advance(unit);
    if natural > max_w {
        unit *= max_w / natural;
    }
    let half = (unit * weight).max(0.9);
    let mut x = cx - advance(unit) / 2.0;
    for c in text.chars() {
        let (w, strokes) = glyph(c);
        for stroke in strokes {
            for pair in stroke.windows(2) {
                let a = (x + pair[0].0 * unit, top + pair[0].1 * unit);
                let b = (x + pair[1].0 * unit, top + pair[1].1 * unit);
                mask.line(a, b, half);
            }
        }
        x += (w + 1.7) * unit;
    }
    unit * 6.0
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 * (1.0 - t) + b[i] as f32 * t).round() as u8)
}

fn cover_png(spec: &CoverSpec) -> Vec<u8> {
    let (w, h) = (COVER_W, COVER_H);
    let mut img = vec![0u8; w * h * 4];
    for px in img.chunks_exact_mut(4) {
        px.copy_from_slice(&[spec.bg[0], spec.bg[1], spec.bg[2], 255]);
    }
    let mut mask = Mask::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    let soft = mix(spec.bg, spec.ink, 0.18);

    // The motif, in the middle of the cover.
    let (mx, my) = (wf / 2.0, hf * 0.58);
    match spec.motif {
        Motif::Lamp => {
            for (r, t) in [(92.0, 0.10), (66.0, 0.16), (44.0, 0.28)] {
                mask.disc(mx, my - 10.0, r);
                mask.paint(&mut img, spec.band, t);
            }
            mask.disc(mx, my - 10.0, 22.0);
            mask.paint(&mut img, mix(spec.band, spec.ink, 0.55), 1.0);
            for i in 0..5 {
                let y = my + 70.0 + i as f32 * 13.0;
                let half_len = 120.0 - i as f32 * 16.0;
                mask.line((mx - half_len, y), (mx + half_len, y), 1.6);
            }
            mask.paint(&mut img, soft, 1.0);
        }
        Motif::Compass => {
            mask.ring(mx, my, 74.0, 3.0);
            mask.ring(mx, my, 58.0, 1.5);
            mask.paint(&mut img, spec.band, 1.0);
            let pts = [(mx, my - 96.0), (mx + 18.0, my), (mx, my + 96.0), (mx - 18.0, my), (mx, my - 96.0)];
            for pair in pts.windows(2) {
                mask.line(pair[0], pair[1], 1.8);
            }
            mask.line((mx - 96.0, my), (mx + 96.0, my), 1.2);
            mask.paint(&mut img, spec.ink, 1.0);
        }
        Motif::Panes => {
            let (x0, y0, pw, ph) = (mx - 96.0, my - 92.0, 192.0, 170.0);
            // An arched glasshouse end: posts, glazing bars, a curved roof.
            for i in 0..=4 {
                let x = x0 + pw * i as f32 / 4.0;
                mask.line((x, y0 + 40.0), (x, y0 + ph), 1.8);
            }
            for j in 0..3 {
                let y = y0 + 40.0 + (ph - 40.0) * j as f32 / 2.0;
                mask.line((x0, y), (x0 + pw, y), 1.4);
            }
            // The curved roof: the top half of a circle through the eaves.
            let (cx, cy, r) = (mx, y0 + 96.0, pw / 2.0);
            let arc: Vec<(f32, f32)> = (0..=32)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 32.0);
                    (cx + r * a.cos(), cy + r * 0.62 * a.sin())
                })
                .collect();
            for pair in arc.windows(2) {
                mask.line(pair[0], pair[1], 1.8);
            }
            mask.line((x0, cy), (x0, y0 + 40.0), 1.8);
            mask.line((x0 + pw, cy), (x0 + pw, y0 + 40.0), 1.8);
            mask.paint(&mut img, spec.ink, 0.85);
            mask.rect(x0 - 30.0, y0 + ph, pw + 60.0, 14.0);
            mask.paint(&mut img, spec.band, 1.0);
        }
        Motif::Hill => {
            for (i, (half, rise, color)) in [(170.0, 120.0, spec.band), (110.0, 70.0, mix(spec.band, spec.ink, 0.4))].iter().enumerate() {
                let base = my + 70.0 + i as f32 * 8.0;
                let peak = base - rise;
                for y in (peak as usize)..(base as usize) {
                    let t = (y as f32 - peak) / rise;
                    let hw = half * t;
                    mask.line((mx - hw + i as f32 * 30.0, y as f32), (mx + hw + i as f32 * 30.0, y as f32), 0.6);
                }
                mask.paint(&mut img, *color, 1.0);
            }
            mask.disc(mx - 70.0, my - 70.0, 18.0);
            mask.paint(&mut img, spec.ink, 0.9);
        }
        Motif::Doors => {
            for i in 0..7 {
                let x = mx - 3.0 * 30.0 + i as f32 * 30.0;
                let (top, bottom) = (my - 60.0, my + 60.0);
                mask.line((x - 9.0, bottom), (x - 9.0, top + 9.0), 1.6);
                mask.line((x + 9.0, bottom), (x + 9.0, top + 9.0), 1.6);
                mask.ring(x, top + 9.0, 10.6, 3.2);
            }
            mask.paint(&mut img, spec.ink, 0.9);
            mask.disc(mx, my + 18.0, 5.0);
            mask.paint(&mut img, spec.band, 1.0);
        }
        Motif::Rings => {
            for (i, r) in [100.0, 78.0, 56.0, 34.0].iter().enumerate() {
                mask.ring(mx, my, *r, if i % 2 == 0 { 3.0 } else { 1.5 });
            }
            mask.paint(&mut img, spec.ink, 0.7);
            mask.disc(mx + 56.0, my, 9.0);
            mask.paint(&mut img, spec.band, 1.0);
        }
        Motif::Sun => {
            mask.disc(mx, my + 10.0, 62.0);
            mask.paint(&mut img, spec.band, 0.9);
            mask.rect(mx - 120.0, my + 12.0, 240.0, 70.0);
            mask.paint(&mut img, spec.bg, 1.0);
            for i in 0..5 {
                let y = my + 24.0 + i as f32 * 14.0;
                mask.line((mx - 120.0 + i as f32 * 8.0, y), (mx + 120.0 - i as f32 * 8.0, y), 1.6);
            }
            mask.paint(&mut img, spec.ink, 0.75);
        }
    }

    // The title, top; the author on a band at the foot.
    let mut top = 52.0;
    for line in spec.title {
        let used = text_line(&mut mask, line, wf / 2.0, top, 36.0, wf - 56.0, 0.32);
        top += used + used * 0.42;
    }
    mask.paint(&mut img, spec.ink, 1.0);
    mask.rect(0.0, hf - 74.0, wf, 74.0);
    mask.paint(&mut img, spec.band, 1.0);
    let author_ink = if luminance(spec.band) > 0.5 { spec.ink } else { [0xFA, 0xF6, 0xEE] };
    text_line(&mut mask, spec.author, wf / 2.0, hf - 46.0, 17.0, wf - 64.0, 0.3);
    mask.paint(&mut img, author_ink, 1.0);

    let mut bytes = Vec::new();
    if let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, img) {
        let _ = buffer.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png);
    }
    bytes
}

fn luminance(c: [u8; 3]) -> f32 {
    (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_novel_is_a_real_looking_book() {
        let book = novel();
        assert!(book.chapters.len() >= 4);
        for chapter in &book.chapters {
            let paragraphs = chapter.blocks.iter().filter(|b| b.kind == BlockKind::Paragraph).count();
            assert!(paragraphs >= 8, "{} has {paragraphs}", chapter.title);
        }
        assert!(book.chapters.iter().flat_map(|c| &c.blocks).any(|b| b.quote_depth > 0));
        assert!(book.chapters.iter().flat_map(|c| &c.blocks).any(|b| b.kind == BlockKind::Rule));
        assert!(book.chapters.iter().flat_map(|c| &c.blocks).flat_map(|b| &b.spans).any(|s| s.style.italic));
        let mentions = book.chapters.iter().flat_map(|c| &c.blocks).filter(|b| b.text().to_lowercase().contains(SEARCH_WORD)).count();
        assert!(mentions >= 6, "{mentions}");
        assert_eq!(book.chapter_title(reading_position()), "Lanterns in the Rigging");
    }

    #[test]
    fn italics_markup_splits_into_spans() {
        let b = para("plain *slanted* plain");
        assert_eq!(b.spans.len(), 3);
        assert!(b.spans[1].style.italic && !b.spans[0].style.italic);
        assert_eq!(b.text(), "plain slanted plain");
    }

    #[test]
    fn covers_are_pngs() {
        let png = cover_png(&COVERS[1]);
        let image = image::load_from_memory(&png).expect("decodes");
        assert_eq!((image.width(), image.height()), (COVER_W as u32, COVER_H as u32));
    }

    #[test]
    fn shelf_is_most_recent_first() {
        let book = novel();
        let shelf = library(1_000_000_000, &book);
        assert_eq!(shelf.len(), 13);
        assert!(shelf.windows(2).all(|w| w[0].0.last_opened >= w[1].0.last_opened));
    }
}
